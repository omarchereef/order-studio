//! What Order Studio knows how to do with its data. The interface and the MCP server both go through here, so the
//! same rules (automatic statuses, invoice numbers, stock…) always apply.
//!
//! Every function takes the fields that change as a [`Row`]; fields that are not in it keep their value.
pub mod boards;
pub mod clients;
pub mod files;
pub mod import;
pub mod invoices;
pub mod modules;
pub mod money;
pub mod notes;
pub mod orders;
pub mod projects;
pub mod seed;
pub mod settings;
pub mod tasks;

use serde_json::Value;

use crate::args;
use crate::db::Db;
use crate::fail::{Fail, Res};
use crate::value::{Get, Row};

/// The row with this id, or "`what` not found".
pub(crate) fn one(db: &Db, table: &str, what: &str, id: i64) -> Res<Row> {
    db.get(&format!("SELECT * FROM {table} WHERE id = ?"), args![id])?.ok_or_else(|| Fail(format!("{what} not found")))
}

/// The new value of a field: the one given, or the current one when it was not given.
pub(crate) fn pick(new: &Row, current: &Row, key: &str) -> Value {
    new.get(key).unwrap_or_else(|| current.v(key)).clone()
}

pub(crate) fn blank(v: &Value) -> bool {
    crate::value::text(v).trim().is_empty()
}

/// Insert the columns of `values`; returns the new id.
pub(crate) fn insert(db: &Db, table: &str, values: &Row) -> Res<i64> {
    let columns: Vec<&str> = values.keys().map(String::as_str).collect();
    let marks = vec!["?"; columns.len()].join(", ");
    let params: Vec<Value> = values.values().cloned().collect();
    Ok(db.run(&format!("INSERT INTO {table} ({}) VALUES ({marks})", columns.join(", ")), &params)?)
}

/// Update the columns of `values` (and `updated_at`) of one row.
pub(crate) fn update(db: &Db, table: &str, id: i64, values: &Row) -> Res<()> {
    if values.is_empty() {
        return Ok(());
    }
    let sets: Vec<String> = values.keys().map(|k| format!("{k} = ?")).collect();
    let mut params: Vec<Value> = values.values().cloned().collect();
    params.push(id.into());
    db.run(&format!("UPDATE {table} SET {}, updated_at = CURRENT_TIMESTAMP WHERE id = ?", sets.join(", ")), &params)?;
    Ok(())
}

/// Only the given columns of `values`, in that order.
pub(crate) fn only(values: &Row, columns: &[&str]) -> Row {
    columns.iter().filter_map(|c| values.get(*c).map(|v| ((*c).to_owned(), v.clone()))).collect()
}
