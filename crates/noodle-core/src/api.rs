//! The local HTTP API as text in and text out. Only programs on this computer may use it: requests
//! that come from a web page carry an `Origin` header, or a `Host` that is not this server, and are refused.

use crate::engine::ApiCall;

/// Longest request head accepted.
pub const MAX_HEAD: usize = 8 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Call(ApiCall),
    Status,
}

/// Why a request was refused: status code, reason phrase and body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refusal(pub u16, pub &'static str, pub &'static str);

const BAD: Refusal = Refusal(400, "Bad Request", "bad request");
const FORBIDDEN: Refusal = Refusal(403, "Forbidden", "forbidden");
const NOT_FOUND: Refusal = Refusal(404, "Not Found", "not found");

/// Reads the head of a request to the server on `port`.
pub fn route(head: &str, port: u16) -> Result<Route, Refusal> {
    let mut lines = head.split("\r\n");
    let mut request = lines.next().unwrap_or_default().split(' ');
    let (Some(method), Some(target), Some(version), None) = (request.next(), request.next(), request.next(), request.next())
    else {
        return Err(BAD);
    };
    if !version.starts_with("HTTP/1.") {
        return Err(BAD);
    }
    let mut host = None;
    for line in lines.take_while(|line| !line.is_empty()) {
        let (name, value) = line.split_once(':').ok_or(BAD)?;
        if name.eq_ignore_ascii_case("origin") {
            return Err(FORBIDDEN);
        }
        if name.eq_ignore_ascii_case("host") && host.replace(value.trim()).is_some() {
            return Err(BAD);
        }
    }
    let is_ours = |host: &str| {
        host.rsplit_once(':').is_some_and(|(name, number)| {
            (name == "127.0.0.1" || name.eq_ignore_ascii_case("localhost")) && number.parse() == Ok(port)
        })
    };
    if !host.is_some_and(is_ours) {
        return Err(FORBIDDEN);
    }
    match (method, target.split('?').next().unwrap_or_default()) {
        ("POST", "/show") => Ok(Route::Call(ApiCall::Show)),
        ("POST", "/start") => Ok(Route::Call(ApiCall::Start)),
        ("POST", "/stop") => Ok(Route::Call(ApiCall::Stop)),
        ("GET", "/status") => Ok(Route::Status),
        _ => Err(NOT_FOUND),
    }
}

/// A complete response. The connection closes after it.
pub fn response(result: Result<String, Refusal>) -> String {
    let (code, reason, body) = match &result {
        Ok(body) => (200, "OK", body.as_str()),
        Err(Refusal(code, reason, body)) => (*code, *reason, *body),
    };
    let kind = if body.starts_with('{') { "application/json" } else { "text/plain" };
    format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(first: &str, headers: &[&str]) -> Result<Route, Refusal> {
        route(&format!("{first}\r\n{}\r\n\r\n", headers.join("\r\n")), 47321)
    }

    #[test]
    fn known_requests() {
        let host = ["Host: 127.0.0.1:47321"];
        assert_eq!(ask("POST /show HTTP/1.1", &host), Ok(Route::Call(ApiCall::Show)));
        assert_eq!(ask("POST /start?x=1 HTTP/1.1", &host), Ok(Route::Call(ApiCall::Start)));
        assert_eq!(ask("POST /stop HTTP/1.0", &["host:localhost:47321"]), Ok(Route::Call(ApiCall::Stop)));
        assert_eq!(ask("GET /status HTTP/1.1", &host), Ok(Route::Status));
        assert_eq!(ask("GET /show HTTP/1.1", &host), Err(NOT_FOUND));
        assert_eq!(ask("POST / HTTP/1.1", &host), Err(NOT_FOUND));
    }

    #[test]
    fn web_pages_are_refused() {
        let post = "POST /show HTTP/1.1";
        assert_eq!(ask(post, &["Host: 127.0.0.1:47321", "Origin: https://example.com"]), Err(FORBIDDEN));
        assert_eq!(ask(post, &["Host: 127.0.0.1:47321", "origin: null"]), Err(FORBIDDEN));
        assert_eq!(ask(post, &["Host: evil.example:47321"]), Err(FORBIDDEN));
        assert_eq!(ask(post, &["Host: 127.0.0.1:80"]), Err(FORBIDDEN));
        assert_eq!(ask(post, &["Accept: */*"]), Err(FORBIDDEN));
    }

    #[test]
    fn nonsense_is_refused() {
        assert_eq!(ask("hello", &[]), Err(BAD));
        assert_eq!(ask("POST /show SPDY", &["Host: 127.0.0.1:47321"]), Err(BAD));
        assert_eq!(ask("POST /show HTTP/1.1", &["Host: 127.0.0.1:47321", "Host: evil:1"]), Err(BAD));
        assert_eq!(route("", 1), Err(BAD));
    }
}
