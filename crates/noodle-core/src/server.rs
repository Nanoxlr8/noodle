//! A very small HTTP server for the local API: one short answer per connection.

use crate::api::{response, route, Refusal, Route, MAX_HEAD};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

/// A client gets this long to send its request.
const PATIENCE: Duration = Duration::from_secs(2);
/// More connections than this at once are dropped.
const MAX_CLIENTS: usize = 8;

/// Answers a request. It runs on the connection's own thread.
type Handler = Arc<dyn Fn(Route) -> String + Send + Sync>;

/// A running server. It stops when this is dropped.
pub struct Server {
    port: u16,
    stopping: Arc<AtomicBool>,
}

impl Server {
    /// Listens on 127.0.0.1. Port 0 picks a free one.
    pub fn start(port: u16, handler: impl Fn(Route) -> String + Send + Sync + 'static) -> io::Result<Server> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let port = listener.local_addr()?.port();
        let stopping = Arc::new(AtomicBool::new(false));
        let (stop, handler): (_, Handler) = (stopping.clone(), Arc::new(handler));
        thread::Builder::new().name("api".into()).spawn(move || accept(&listener, port, &stop, &handler))?;
        Ok(Server { port, stopping })
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::SeqCst);
        // Wakes up `accept`, which then sees the flag.
        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port));
    }
}

fn accept(listener: &TcpListener, port: u16, stopping: &AtomicBool, handler: &Handler) {
    let clients = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        if stopping.load(Ordering::SeqCst) {
            return;
        }
        let Ok(stream) = stream else {
            thread::sleep(Duration::from_millis(100));
            continue;
        };
        if clients.fetch_add(1, Ordering::SeqCst) >= MAX_CLIENTS {
            clients.fetch_sub(1, Ordering::SeqCst);
            continue;
        }
        let (handler, seat) = (handler.clone(), clients.clone());
        let spawned = thread::Builder::new().name("api client".into()).spawn(move || {
            // A client that hangs up early is not an error worth reporting.
            let _ = serve(stream, port, &*handler);
            seat.fetch_sub(1, Ordering::SeqCst);
        });
        if spawned.is_err() {
            clients.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

fn serve(mut stream: TcpStream, port: u16, handler: &dyn Fn(Route) -> String) -> io::Result<()> {
    stream.set_write_timeout(Some(PATIENCE))?;
    let answer = match read_head(&mut stream)? {
        Some(head) => route(&head, port).map(handler),
        None => Err(Refusal(431, "Request Header Fields Too Large", "too large")),
    };
    stream.write_all(response(answer).as_bytes())?;
    stream.shutdown(Shutdown::Write)?;
    // Taking in what the client still sends lets it read the answer before the connection resets.
    let mut rest = [0; 1024];
    let deadline = Instant::now() + PATIENCE;
    while Instant::now() < deadline && matches!(stream.read(&mut rest), Ok(1..)) {}
    Ok(())
}

/// Reads up to the empty line after the headers. `None` if there is none within [`MAX_HEAD`].
fn read_head(stream: &mut TcpStream) -> io::Result<Option<String>> {
    let deadline = Instant::now() + PATIENCE;
    let mut head = Vec::new();
    let mut chunk = [0; 1024];
    loop {
        if head.len() > MAX_HEAD {
            return Ok(None);
        }
        if let Some(end) = head.windows(4).position(|w| w == b"\r\n\r\n") {
            head.truncate(end + 4);
            return Ok(Some(String::from_utf8_lossy(&head).into_owned()));
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        stream.set_read_timeout(Some(left))?;
        match stream.read(&mut chunk)? {
            0 => return Err(io::ErrorKind::UnexpectedEof.into()),
            count => head.extend_from_slice(&chunk[..count]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> Server {
        Server::start(0, |route| format!("{route:?}")).unwrap()
    }

    fn ask(port: u16, text: &str) -> String {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        stream.write_all(text.as_bytes()).unwrap();
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);
        answer
    }

    #[test]
    fn answers_over_a_real_socket() {
        let server = server();
        let port = server.port();
        let head = |extra: &str| format!("POST /show HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{extra}\r\n");
        let answer = ask(port, &head(""));
        assert!(answer.starts_with("HTTP/1.1 200 OK\r\n") && answer.ends_with("\r\n\r\nCall(Show)"), "{answer}");
        assert!(ask(port, &head("Origin: http://a.example\r\n")).starts_with("HTTP/1.1 403 "));
        assert!(ask(port, &head(&format!("X: {}\r\n", "x".repeat(MAX_HEAD)))).starts_with("HTTP/1.1 431 "));
    }

    #[test]
    fn a_client_that_says_nothing_blocks_nobody() {
        let server = server();
        let _silent: Vec<_> = (0..3).map(|_| TcpStream::connect((Ipv4Addr::LOCALHOST, server.port())).unwrap()).collect();
        let started = Instant::now();
        let request = format!("GET /status HTTP/1.1\r\nHost: localhost:{}\r\n\r\n", server.port());
        assert!(ask(server.port(), &request).ends_with("Status"));
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn dropping_the_server_frees_the_port() {
        let server = server();
        let port = server.port();
        assert!(Server::start(port, |_| String::new()).is_err());
        drop(server);
        let again = (0..50).find_map(|_| {
            thread::sleep(Duration::from_millis(20));
            Server::start(port, |_| String::new()).ok()
        });
        assert!(again.is_some());
    }
}
