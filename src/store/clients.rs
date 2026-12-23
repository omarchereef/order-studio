use serde_json::{json, Value};

use super::{blank, insert, one, only, projects, update};
use crate::args;
use crate::db::Db;
use crate::fail::{Fail, Res};
use crate::value::{Get, Row};

const FIELDS: &[&str] = &[
    "full_name", "company_name", "phone", "email", "address", "photo_url", "folder_path", "facebook", "instagram", "linkedin", "twitter", "tiktok",
    "youtube", "website", "notes", "tax_id", "avatar_icon",
];

pub fn all(db: &Db) -> Res<Vec<Row>> {
    Ok(db.all(
        "SELECT c.*, COUNT(p.id) AS project_count FROM clients c LEFT JOIN projects p ON c.id = p.client_id GROUP BY c.id ORDER BY c.created_at DESC",
        &[],
    )?)
}

/// A client with their projects and numbers.
pub fn get(db: &Db, id: i64) -> Res<Row> {
    let mut client = one(db, "clients", "Client", id)?;
    let list = db.all("SELECT * FROM projects WHERE client_id = ?", args![id])?;
    let revenue: f64 = list.iter().map(|p| p.n("price")).sum();
    let active = list.iter().filter(|p| p.s("status") == "Active").count();
    client.insert("stats".into(), json!({ "totalRevenue": crate::value::number(revenue), "totalProjects": list.len(), "activeProjects": active }));
    client.insert("projects".into(), list.into_iter().map(Value::Object).collect());
    Ok(client)
}

pub fn stats(db: &Db, id: i64) -> Res<Row> {
    let list = projects::of_client(db, id)?;
    let paid = |status: &str| -> Res<Value> {
        let r = db.get("SELECT COALESCE(SUM(p.amount), 0) AS s FROM payments p JOIN projects pr ON p.project_id = pr.id WHERE pr.client_id = ? AND p.status = ?", args![id, status])?;
        Ok(r.map_or(Value::from(0), |r| r.v("s").clone()))
    };
    let count = |status: &str| list.iter().filter(|p| p.s("status") == status).count();
    Ok(crate::row! {
        "totalProjects": list.len(), "activeProjects": count("Active"), "completedProjects": count("Completed"),
        "totalRevenue": paid("Received")?, "pendingPayments": paid("Pending")?,
    })
}

/// New clients start as "Potential" until they have projects.
pub fn create(db: &Db, data: &Row) -> Res<Row> {
    if blank(data.v("full_name")) {
        return Err(Fail::from("full_name is required"));
    }
    let mut values = only(data, FIELDS);
    values.entry("avatar_icon").or_insert_with(|| "user".into());
    values.insert("status".into(), "Potential".into());
    one(db, "clients", "Client", insert(db, "clients", &values)?)
}

pub fn edit(db: &Db, id: i64, data: &Row) -> Res<Row> {
    one(db, "clients", "Client", id)?;
    if data.get("full_name").is_some_and(blank) {
        return Err(Fail::from("full_name is required"));
    }
    update(db, "clients", id, &only(data, FIELDS))?;
    refresh_status(db, id)?;
    one(db, "clients", "Client", id)
}

/// Delete a client with all their projects and tasks; returns the number of projects deleted.
pub fn delete(db: &Db, id: i64) -> Res<i64> {
    let n = db.count("SELECT COUNT(*) AS c FROM projects WHERE client_id = ?", args![id])?;
    db.run("DELETE FROM tasks WHERE project_id IN (SELECT id FROM projects WHERE client_id = ?)", args![id])?;
    db.run("DELETE FROM projects WHERE client_id = ?", args![id])?;
    db.run("DELETE FROM clients WHERE id = ?", args![id])?;
    Ok(n)
}

/// Client status follows their projects: any active → Active, none at all → Potential, only inactive → Inactive,
/// anything else (completed, postponed, canceled) → Archived.
pub fn refresh_status(db: &Db, id: i64) -> Res<()> {
    let Some(c) = db.get(
        "SELECT COUNT(*) AS total, COALESCE(SUM(status = 'Active'), 0) AS active, COALESCE(SUM(status = 'Inactive'), 0) AS inactive FROM projects WHERE client_id = ?",
        args![id],
    )?
    else {
        return Ok(());
    };
    let status = match (c.i("total"), c.i("active"), c.i("inactive")) {
        (_, a, _) if a > 0 => "Active",
        (0, ..) => "Potential",
        (t, _, i) if i == t => "Inactive",
        _ => "Archived",
    };
    db.run("UPDATE clients SET status = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND status IS NOT ?", args![status, id, status])?;
    Ok(())
}
