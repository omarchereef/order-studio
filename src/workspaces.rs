//! Workspaces: separate spaces (Freelance, Content creator, Small business, custom…). Each one has its own
//! database file, so their data never mixes. The list lives in data/workspaces.json.
use std::io;
use std::path::PathBuf;

use serde_json::{json, Value};

use crate::fail::Res;
use crate::paths::{write_atomic, Paths};
use crate::value::{now_ms, or, text};

pub const MAIN: &str = "main";

fn registry(paths: &Paths) -> PathBuf {
    paths.data.join("workspaces.json")
}

fn defaults() -> Value {
    json!({ "active": MAIN, "list": [{ "id": MAIN, "name": "Freelance", "template": "freelance", "icon": "briefcase", "color": "indigo", "modules": null, "labels": {} }] })
}

fn has(reg: &Value, id: &str) -> bool {
    reg["list"].as_array().is_some_and(|l| l.iter().any(|w| w["id"] == id))
}

pub fn read(paths: &Paths) -> Value {
    let Some(mut reg) = std::fs::read(registry(paths)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return defaults() };
    let Some(first) = reg["list"].as_array().and_then(|l| l.first()).map(|w| w["id"].clone()) else { return defaults() };
    if !has(&reg, reg["active"].as_str().unwrap_or("")) {
        reg["active"] = first;
    }
    reg
}

fn write(paths: &Paths, reg: &Value) -> io::Result<()> {
    write_atomic(&registry(paths), serde_json::to_string_pretty(reg)?.as_bytes())
}

pub fn active(reg: &Value) -> &str {
    reg["active"].as_str().unwrap_or(MAIN)
}

pub fn db_path(paths: &Paths, id: &str) -> PathBuf {
    if id == MAIN { paths.main_db() } else { paths.data.join("workspaces").join(format!("{id}.db")) }
}

pub fn create(paths: &Paths, data: &Value) -> Res<Value> {
    let mut reg = read(paths);
    std::fs::create_dir_all(paths.data.join("workspaces"))?;
    let mut id = [0u8; 5];
    getrandom::fill(&mut id).map_err(|e| e.to_string())?;
    let id: String = id.iter().map(|b| format!("{b:02x}")).collect();
    let ws = json!({
        "id": id,
        "name": text(&or(&data["name"], "Workspace")).chars().take(60).collect::<String>(),
        "template": or(&data["template"], "custom"),
        "icon": or(&data["icon"], "layers"),
        "color": or(&data["color"], "indigo"),
        "modules": if data["modules"].is_array() { data["modules"].clone() } else { Value::Null },
        "labels": or(&data["labels"], json!({})),
    });
    if let Some(list) = reg["list"].as_array_mut() {
        list.push(ws.clone());
    }
    write(paths, &reg)?;
    Ok(ws)
}

pub fn update(paths: &Paths, id: &str, data: &Value) -> Res<Value> {
    let mut reg = read(paths);
    let ws = reg["list"].as_array_mut().and_then(|l| l.iter_mut().find(|w| w["id"] == id)).ok_or("Workspace not found")?;
    for key in ["name", "icon", "color", "modules", "labels", "template"] {
        if let Some(v) = data.get(key) {
            ws[key] = v.clone();
        }
    }
    let ws = ws.clone();
    write(paths, &reg)?;
    Ok(ws)
}

/// Remove a workspace from the list. Its database is renamed and kept, never deleted.
pub fn remove(paths: &Paths, id: &str) -> Res<Value> {
    if id == MAIN {
        return Err("The first workspace cannot be deleted".into());
    }
    let mut reg = read(paths);
    if !has(&reg, id) {
        return Err("Workspace not found".into());
    }
    let file = db_path(paths, id);
    let stamp = now_ms();
    for ext in ["", "-wal", "-shm"] {
        let from = PathBuf::from(format!("{}{ext}", file.display()));
        if from.exists() {
            std::fs::rename(&from, format!("{}.deleted-{stamp}{ext}", file.display()))?;
        }
    }
    if let Some(list) = reg["list"].as_array_mut() {
        list.retain(|w| w["id"] != id);
    }
    if reg["active"] == id {
        reg["active"] = json!(MAIN);
    }
    write(paths, &reg)?;
    Ok(reg)
}

pub fn reorder(paths: &Paths, ids: &[Value]) -> Res<Value> {
    let mut reg = read(paths);
    if let Some(list) = reg["list"].as_array_mut() {
        list.sort_by_key(|w| ids.iter().position(|id| *id == w["id"]).map_or(-1, |i| i as i64));
    }
    write(paths, &reg)?;
    Ok(reg)
}

pub fn set_active(paths: &Paths, id: &str) -> Res<Value> {
    let mut reg = read(paths);
    if !has(&reg, id) {
        return Err("Workspace not found".into());
    }
    reg["active"] = json!(id);
    write(paths, &reg)?;
    Ok(reg)
}
