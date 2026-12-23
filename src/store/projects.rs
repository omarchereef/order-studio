use serde_json::Value;

use super::{blank, clients, insert, one, only, pick, tasks, update};
use crate::args;
use crate::db::Db;
use crate::fail::{Fail, Res};
use crate::value::{or, or_null, percent, Get, Row};

const FIELDS: &[&str] =
    &["client_id", "title", "description", "type", "price", "start_date", "deadline", "status", "image_url", "notes", "priority", "folder_path"];
const SELECT: &str = "SELECT p.*, c.full_name AS client_name, c.company_name, c.photo_url AS client_photo_url, c.avatar_icon AS client_avatar_icon
  FROM projects p LEFT JOIN clients c ON p.client_id = c.id";

fn with_progress(mut project: Row, tasks: Vec<Row>) -> Row {
    let done = tasks.iter().filter(|t| t.b("completed")).count();
    project.insert("progress".into(), percent(done, tasks.len()).into());
    project.insert("completedTasks".into(), done.into());
    project.insert("totalTasks".into(), tasks.len().into());
    project.insert("tasks".into(), tasks.into_iter().map(Value::Object).collect());
    project
}

/// All projects with their client, tasks and progress.
pub fn all(db: &Db) -> Res<Vec<Row>> {
    let mut by_project: std::collections::HashMap<i64, Vec<Row>> = Default::default();
    for t in db.all("SELECT * FROM tasks ORDER BY due_date", &[])? {
        by_project.entry(t.i("project_id")).or_default().push(t);
    }
    let list = db.all(&format!("{SELECT} ORDER BY p.created_at DESC"), &[])?;
    Ok(list.into_iter().map(|p| { let tasks = by_project.remove(&p.id()).unwrap_or_default(); with_progress(p, tasks) }).collect())
}

pub fn get(db: &Db, id: i64) -> Res<Row> {
    let project = db.get(&format!("{SELECT} WHERE p.id = ?"), args![id])?.ok_or("Project not found")?;
    let mut project = with_progress(project, tasks::of_project(db, id)?);
    let payments = db.all("SELECT * FROM payments WHERE project_id = ?", args![id])?;
    project.insert("payments".into(), payments.into_iter().map(Value::Object).collect());
    Ok(project)
}

pub fn of_client(db: &Db, client: i64) -> Res<Vec<Row>> {
    Ok(db.all("SELECT * FROM projects WHERE client_id = ?", args![client])?)
}

pub fn create(db: &Db, data: &Row) -> Res<Row> {
    let client = data.i("client_id");
    one(db, "clients", "Client", client)?;
    if blank(data.v("title")) {
        return Err(Fail::from("title is required"));
    }
    let mut values = only(data, FIELDS);
    values.insert("price".into(), or(data.v("price"), 0));
    values.insert("status".into(), or(data.v("status"), "Inactive"));
    values.insert("priority".into(), or(data.v("priority"), "Medium"));
    let id = insert(db, "projects", &values)?;
    clients::refresh_status(db, client)?;
    one(db, "projects", "Project", id)
}

/// Statuses other than Postponed and Canceled must agree with the project's tasks.
fn check_status(db: &Db, id: i64, status: &str) -> Res<()> {
    let (total, open) = tasks::counts(db, id)?;
    match status {
        "Inactive" if total > 0 => {
            Err("Cannot set status to Inactive for projects with tasks. Projects automatically become Inactive when all tasks are deleted.".into())
        }
        "Active" if open == 0 => Err("Cannot mark project as Active without incomplete tasks. Please ensure the project has active tasks.".into()),
        "Completed" if open > 0 => Err("Cannot mark project as Completed with unfinished tasks".into()),
        "Completed" if total == 0 => Err("Cannot mark project as Completed without any tasks".into()),
        _ => Ok(()),
    }
}

pub fn edit(db: &Db, id: i64, data: &Row) -> Res<Row> {
    let current = one(db, "projects", "Project", id)?;
    let status = pick(data, &current, "status");
    check_status(db, id, status.as_str().unwrap_or(""))?;
    if data.get("title").is_some_and(blank) {
        return Err(Fail::from("title is required"));
    }
    let mut values = only(data, FIELDS);
    if let Some(v) = values.get_mut("priority") {
        *v = or(v, "Medium");
    }
    if let Some(v) = values.get_mut("folder_path") {
        *v = or_null(v);
    }
    update(db, "projects", id, &values)?;
    let project = one(db, "projects", "Project", id)?;
    let (before, after) = (current.i("client_id"), project.i("client_id"));
    if before != after {
        clients::refresh_status(db, before)?;
    }
    if before != after || current.v("status") != project.v("status") {
        clients::refresh_status(db, after)?;
    }
    Ok(project)
}

pub fn set_status(db: &Db, id: i64, status: &str) -> Res<Row> {
    edit(db, id, &crate::row! { "status": status })
}

/// Set the status its tasks call for (after a pause, or when a task was removed elsewhere).
/// Postponed and Canceled projects stay as they are unless `resume` is set.
pub fn refresh_status(db: &Db, id: i64, resume: bool) -> Res<()> {
    let Some(p) = db.get("SELECT status, client_id FROM projects WHERE id = ?", args![id])? else { return Ok(()) };
    if !resume && is_paused(p.s("status")) {
        return Ok(());
    }
    let status = match tasks::counts(db, id)? {
        (0, _) => "Inactive",
        (_, 0) => "Completed",
        _ => "Active",
    };
    if status != p.s("status") {
        db.run("UPDATE projects SET status = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?", args![status, id])?;
        clients::refresh_status(db, p.i("client_id"))?;
    }
    Ok(())
}

pub fn is_paused(status: &str) -> bool {
    matches!(status, "Postponed" | "Canceled")
}

pub fn delete(db: &Db, id: i64) -> Res<()> {
    let p = one(db, "projects", "Project", id)?;
    db.run("DELETE FROM tasks WHERE project_id = ?", args![id])?;
    db.run("DELETE FROM projects WHERE id = ?", args![id])?;
    clients::refresh_status(db, p.i("client_id"))
}

/* Links */

pub fn links(db: &Db, project: i64) -> Res<Vec<Row>> {
    Ok(db.all("SELECT * FROM project_links WHERE project_id = ? ORDER BY created_at DESC, id DESC", args![project])?)
}
pub fn save_link(db: &Db, project: i64, id: Option<i64>, name: &str, url: &str) -> Res<()> {
    if url.trim().is_empty() {
        return Err("url is required".into());
    }
    let name = if name.trim().is_empty() { url } else { name };
    match id {
        Some(id) => db.run("UPDATE project_links SET name = ?, url = ? WHERE id = ?", args![name.trim(), url.trim(), id])?,
        None => db.run("INSERT INTO project_links (project_id, name, url) VALUES (?, ?, ?)", args![project, name.trim(), url.trim()])?,
    };
    Ok(())
}
pub fn delete_link(db: &Db, id: i64) -> Res<()> {
    db.run("DELETE FROM project_links WHERE id = ?", args![id])?;
    Ok(())
}
