//! Settings kept with the workspace's data (invoice details), as JSON per key.
use serde_json::Value;

use crate::db::Db;
use crate::fail::Res;
use crate::value::{Get, Row};
use crate::{args, row};

fn defaults(key: &str) -> Row {
    match key {
        "invoice" => row! {
            "name": "", "address": "", "city": "", "tax_code": "", "email": "", "phone": "", "bank": "", "iban": "",
            "prefix": "FAC-{YYYY}-", "next_number": 1, "pad": 6, "currency": "DT", "decimals": 3, "tva": 0, "language": "fr",
            "signature_url": "", "stamp_url": "", "logo_url": "", "footer_note": "", "accent": "#111111",
        },
        _ => Row::new(),
    }
}

pub fn read(db: &Db, key: &str) -> Res<Row> {
    let mut out = defaults(key);
    let saved = db.get("SELECT value FROM settings WHERE key = ?", args![key])?;
    if let Some(Ok(Value::Object(v))) = saved.map(|r| serde_json::from_str(r.s("value"))) {
        out.extend(v);
    }
    Ok(out)
}

pub fn save(db: &Db, key: &str, patch: &Row) -> Res<Row> {
    let mut next = read(db, key)?;
    next.extend(patch.clone());
    db.run("INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value", args![key, Value::Object(next.clone()).to_string()])?;
    Ok(next)
}
