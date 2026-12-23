use std::collections::HashMap;

use serde_json::{json, Value};

use super::{insert, one, update};
use crate::db::Db;
use crate::fail::Res;
use crate::value::{flag, num, parse_list, Get, Row};
use crate::{args, row};

/// Notes, newest first; each tag carries the name and photo of what it points to. Tags of deleted items are left out.
pub fn all(db: &Db) -> Res<Vec<Row>> {
    let index = |sql: &str| -> Res<HashMap<i64, Row>> { Ok(db.all(sql, &[])?.into_iter().map(|r| (r.id(), r)).collect()) };
    let clients = index("SELECT id, full_name, company_name, photo_url, avatar_icon FROM clients")?;
    let projects = index(
        "SELECT p.id, p.title, p.client_id, c.full_name AS client_name, c.photo_url AS client_photo_url, c.avatar_icon AS client_avatar_icon
         FROM projects p LEFT JOIN clients c ON c.id = p.client_id",
    )?;
    let tasks = index("SELECT t.id, t.title, t.completed, p.title AS project_title FROM tasks t LEFT JOIN projects p ON p.id = t.project_id")?;
    let resolve = |tag: &Value| -> Option<Value> {
        let id = num(&tag["id"]) as i64;
        let mut out = match tag["kind"].as_str()? {
            "client" => clients.get(&id).map(|c| json!({ "label": c["full_name"], "sub": c["company_name"], "photo": c["photo_url"], "icon": c["avatar_icon"] })),
            "project" => projects.get(&id).map(|p| {
                json!({ "label": p["title"], "sub": p["client_name"], "photo": p["client_photo_url"], "icon": p["client_avatar_icon"], "client_id": p["client_id"] })
            }),
            "task" => tasks.get(&id).map(|t| json!({ "label": t["title"], "sub": t["project_title"], "done": t.b("completed") })),
            _ => None,
        }?;
        out["kind"] = tag["kind"].clone();
        out["id"] = id.into();
        Some(out)
    };
    let mut notes = db.all("SELECT * FROM notes ORDER BY pinned DESC, important DESC, updated_at DESC, id DESC", &[])?;
    for n in &mut notes {
        let tags: Vec<Value> = parse_list(n.v("tags")).iter().filter_map(resolve).collect();
        n.insert("tags".into(), tags.into());
        n.insert("important".into(), n.b("important").into());
        n.insert("pinned".into(), n.b("pinned").into());
    }
    Ok(notes)
}

pub fn get(db: &Db, id: i64) -> Res<Row> {
    Ok(all(db)?.into_iter().find(|n| n.id() == id).ok_or("Note not found")?)
}

fn values(data: &Row) -> Row {
    let mut out = Row::new();
    for (k, v) in data {
        let v = match k.as_str() {
            "content" | "color" if !v.is_null() => v.clone(),
            "important" | "pinned" => flag(v),
            "tags" => {
                let tags: Vec<Value> = v.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().map(|t| json!({ "kind": t["kind"], "id": num(&t["id"]) as i64 })).collect();
                Value::from(Value::from(tags).to_string())
            }
            _ => continue,
        };
        out.insert(k.clone(), v);
    }
    out
}

pub fn create(db: &Db, data: &Row) -> Res<Row> {
    let mut v = row! { "content": "" };
    v.extend(values(data));
    get(db, insert(db, "notes", &v)?)
}

pub fn edit(db: &Db, id: i64, data: &Row) -> Res<Row> {
    one(db, "notes", "Note", id)?;
    update(db, "notes", id, &values(data))?;
    get(db, id)
}

pub fn delete(db: &Db, id: i64) -> Res<()> {
    db.run("DELETE FROM notes WHERE id = ?", args![id])?;
    Ok(())
}
