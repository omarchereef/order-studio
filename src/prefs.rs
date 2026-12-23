//! Small choices of the interface, kept in `data/prefs.json`. The versions before 3.0 kept them in the browser
//! storage of Electron: they are taken from there the first time.
use std::path::Path;

use serde_json::Value;

use crate::fail::Res;
use crate::paths::{Paths, write_atomic};
use crate::value::Row;

pub fn load(paths: &Paths) -> Row {
    let file = paths.data.join("prefs.json");
    if let Ok(bytes) = std::fs::read(&file) {
        return serde_json::from_slice(&bytes).unwrap_or_default();
    }
    let Some(old) = paths.data.parent().map(|d| d.join("Local Storage").join("leveldb")).filter(|d| d.is_dir()) else { return Row::new() };
    let prefs = from_electron(&old).unwrap_or_default();
    if !prefs.is_empty() {
        let _ = write_atomic(&file, format!("{:#}", Value::Object(prefs.clone())).as_bytes());
    }
    prefs
}

/// Our keys start with `os-`. Works on a copy, because opening a LevelDB folder changes it.
fn from_electron(old: &Path) -> Res<Row> {
    let copy = std::env::temp_dir().join(format!("order-studio-prefs-{}", std::process::id()));
    std::fs::create_dir_all(&copy)?;
    for f in std::fs::read_dir(old)?.flatten() {
        if f.file_name() != "LOCK" && f.path().is_file() { std::fs::copy(f.path(), copy.join(f.file_name()))?; }
    }
    let prefs = read_leveldb(&copy);
    let _ = std::fs::remove_dir_all(&copy);
    prefs
}

fn read_leveldb(dir: &Path) -> Res<Row> {
    use rusty_leveldb::{DB, LdbIterator, Options};
    let mut db = DB::open(dir, Options { create_if_missing: false, ..Default::default() }).map_err(|e| e.to_string())?;
    let mut rows = db.new_iter().map_err(|e| e.to_string())?;
    let mut out = Row::new();
    while let Some((key, value)) = rows.next() {
        // `_http://127.0.0.1:47815`, a zero, then the key; the port was another one when 47815 was taken
        let Some(rest) = key.strip_prefix(b"_http://127.0.0.1:") else { continue };
        let Some((port, name)) = rest.iter().position(|b| *b == 0).map(|i| (&rest[..i], text(&rest[i + 1..]))) else { continue };
        if !name.starts_with("os-") || (port != b"47815" && out.contains_key(&name)) { continue; }
        let value = text(&value);
        // most are JSON; the language and the theme are plain words
        out.insert(name, serde_json::from_str(&value).unwrap_or(Value::String(value)));
    }
    Ok(out)
}

/// Text as Chromium stores it: one byte that tells the encoding, then UTF-16 (0) or Latin-1 (1).
fn text(bytes: &[u8]) -> String {
    match bytes.split_first() {
        Some((0, rest)) => String::from_utf16_lossy(&rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        Some((_, rest)) => rest.iter().map(|b| *b as char).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_choices_of_the_electron_version_once() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("data"));
        paths.create().unwrap();
        let old = dir.path().join("Local Storage").join("leveldb");
        {
            let mut db = rusty_leveldb::DB::open(&old, rusty_leveldb::Options::default()).unwrap();
            let utf16 = |s: &str| [0].into_iter().chain(s.encode_utf16().flat_map(u16::to_le_bytes)).collect::<Vec<u8>>();
            db.put(b"_http://127.0.0.1:47815\0\x01os-lang", b"\x01ar").unwrap();
            db.put(b"_http://127.0.0.1:47815\0\x01os-settings", &utf16(r#"{"name":"عمر","currency":"د.ت"}"#)).unwrap();
            db.put(b"_http://127.0.0.1:47816\0\x01os-lang", b"\x01fr").unwrap();
            db.put(b"_http://127.0.0.1:47815\0\x01other", b"\x01x").unwrap();
            db.flush().unwrap();
        }
        let prefs = load(&paths);
        assert_eq!(Value::Object(prefs.clone()), serde_json::json!({ "os-lang": "ar", "os-settings": { "name": "عمر", "currency": "د.ت" } }));
        std::fs::remove_dir_all(&old).unwrap();
        assert_eq!(load(&paths), prefs);
    }
}
