//! Reading and writing the files in `%APPDATA%\noodle`.

use serde::de::DeserializeOwned;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const SETTINGS: &str = "settings.json";
pub const STATE: &str = "state.json";
pub const HISTORY: &str = "history.json";
pub const EXERCISES: &str = "exercises.json";

#[derive(Debug, PartialEq, Eq)]
pub enum Loaded<T> {
    Missing,
    Ok(T),
    /// The file was damaged and has been renamed to this name.
    Reset(String),
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> io::Result<Store> {
        fs::create_dir_all(&dir)?;
        Ok(Store { dir })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Reads a text file as UTF-8 or UTF-16, with or without a byte order mark. `None` if it does not exist or cannot be read.
    pub fn read(&self, name: &str) -> Option<String> {
        fs::read(self.dir.join(name)).ok().map(|bytes| decode(&bytes))
    }

    /// Reads a file Noodle wrote. A damaged one is kept under another name instead of being overwritten.
    pub fn load<T: DeserializeOwned>(&self, name: &str) -> Loaded<T> {
        let Some(text) = self.read(name) else { return Loaded::Missing };
        match serde_json::from_str(&text) {
            Ok(value) => Loaded::Ok(value),
            Err(_) => {
                let kept = format!("{name}.damaged");
                // If renaming fails the damaged file is replaced at the next save, which is all that is left to do.
                let _ = fs::rename(self.dir.join(name), self.dir.join(&kept));
                Loaded::Reset(kept)
            }
        }
    }

    /// Writes a file completely or not at all.
    pub fn write(&self, name: &str, text: &str) -> io::Result<()> {
        let temp = self.dir.join(format!("{name}.new"));
        let mut file = fs::File::create(&temp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, self.dir.join(name))
    }
}

pub fn decode(bytes: &[u8]) -> String {
    let utf16 = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = rest.chunks_exact(2).map(|pair| unit([pair[0], pair[1]])).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

#[cfg(test)]
pub mod testing {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A store in a new temporary folder that is deleted afterwards.
    pub struct TempStore(pub Store);

    impl TempStore {
        pub fn create() -> TempStore {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let name = format!("noodle-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
            TempStore(Store::new(std::env::temp_dir().join(name)).unwrap())
        }
    }

    impl Drop for TempStore {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(self.0.dir());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::TempStore;
    use super::*;
    use serde_json::{json, Value};

    #[test]
    fn writes_replace_the_whole_file() {
        let temp = TempStore::create();
        temp.0.write("a.json", "[1,2,3]").unwrap();
        temp.0.write("a.json", "[4]").unwrap();
        assert_eq!(temp.0.load::<Vec<u32>>("a.json"), Loaded::Ok(vec![4]));
        assert_eq!(fs::read_dir(temp.0.dir()).unwrap().count(), 1, "no temporary file is left");
    }

    #[test]
    fn a_damaged_file_is_kept() {
        let temp = TempStore::create();
        assert_eq!(temp.0.load::<Value>("a.json"), Loaded::Missing);
        temp.0.write("a.json", "{\"half").unwrap();
        assert_eq!(temp.0.load::<Value>("a.json"), Loaded::Reset("a.json.damaged".into()));
        assert_eq!(temp.0.read("a.json.damaged").unwrap(), "{\"half");
        assert_eq!(temp.0.load::<Value>("a.json"), Loaded::Missing);
    }

    #[test]
    fn files_saved_by_notepad_and_powershell_are_read() {
        let temp = TempStore::create();
        let text = "{\"a\":\"é\"}";
        let utf16: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        for bytes in [[&[0xEF, 0xBB, 0xBF], text.as_bytes()].concat(), [&[0xFF, 0xFE], utf16.as_slice()].concat()] {
            fs::write(temp.0.dir().join("a.json"), bytes).unwrap();
            assert_eq!(temp.0.load::<Value>("a.json"), Loaded::Ok(json!({"a": "é"})));
        }
    }
}
