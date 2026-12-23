//! Named manual orders (projects, clients) and saved toolbar layouts.
use serde_json::Value;

use crate::args;
use crate::db::Db;
use crate::fail::Res;
use crate::value::{num, parse_list, Get, Row};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Projects,
    Clients,
}
impl Kind {
    fn table(self) -> (&'static str, &'static str) {
        match self {
            Self::Projects => ("custom_sorts", "project_order"),
            Self::Clients => ("client_custom_sorts", "client_order"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Saved {
    pub id: i64,
    pub name: String,
    pub ids: Vec<i64>,
}

pub fn all(db: &Db, kind: Kind) -> Res<Vec<Saved>> {
    let (table, column) = kind.table();
    let rows = db.all(&format!("SELECT * FROM {table} ORDER BY created_at DESC, id DESC"), &[])?;
    Ok(rows.iter().map(|r| Saved { id: r.id(), name: r.s("name").to_owned(), ids: parse_list(r.v(column)).iter().map(|v| num(v) as i64).collect() }).collect())
}

pub fn create(db: &Db, kind: Kind, name: &str, ids: &[i64]) -> Res<i64> {
    let (table, column) = kind.table();
    Ok(db.run(&format!("INSERT INTO {table} (name, {column}) VALUES (?, ?)"), args![name, Value::from(ids).to_string()])?)
}

pub fn save(db: &Db, kind: Kind, id: i64, ids: &[i64]) -> Res<()> {
    let (table, column) = kind.table();
    db.run(&format!("UPDATE {table} SET {column} = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?"), args![Value::from(ids).to_string(), id])?;
    Ok(())
}

pub fn delete(db: &Db, kind: Kind, ids: &[i64]) -> Res<()> {
    for id in ids {
        db.run(&format!("DELETE FROM {} WHERE id = ?", kind.table().0), args![*id])?;
    }
    Ok(())
}

/* Toolbar layouts: config = {scope, items: [{id, visible}]} */

pub fn layouts(db: &Db, scope: &str) -> Res<Vec<Row>> {
    let mut rows = db.all("SELECT * FROM toolbar_configs ORDER BY created_at DESC, id DESC", &[])?;
    rows.retain_mut(|r| {
        let config: Value = serde_json::from_str(r.s("config")).unwrap_or_default();
        let items = match &config {
            Value::Object(c) if c.s("scope") == scope => config["items"].clone(),
            // layouts saved by Ordio: a plain list, for the projects page
            Value::Array(list) if scope == "projects" => {
                let mut list: Vec<&Value> = list.iter().filter(|x| x["type"] != "ghost").collect();
                list.sort_by_key(|x| x["row"].as_i64().unwrap_or(1));
                list.iter().map(|x| serde_json::json!({ "id": x["id"], "visible": x["visible"] != false })).collect()
            }
            _ => return false,
        };
        r.insert("items".into(), items);
        true
    });
    Ok(rows)
}

pub fn save_layout(db: &Db, id: Option<i64>, name: &str, scope: &str, items: &Value) -> Res<i64> {
    let config = serde_json::json!({ "scope": scope, "items": items }).to_string();
    Ok(match id {
        Some(id) => { db.run("UPDATE toolbar_configs SET name = ?, config = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?", args![name, config, id])?; id }
        None => db.run("INSERT INTO toolbar_configs (name, config) VALUES (?, ?)", args![name, config])?,
    })
}

pub fn delete_layout(db: &Db, id: i64) -> Res<()> {
    db.run("DELETE FROM toolbar_configs WHERE id = ?", args![id])?;
    Ok(())
}
