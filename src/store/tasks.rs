use super::{blank, clients, insert, one, only, projects, update};
use crate::args;
use crate::db::Db;
use crate::fail::{Fail, Res};
use crate::value::{or, or_null, truthy, Get, Row};

/// All tasks with their project and client.
pub fn all(db: &Db) -> Res<Vec<Row>> {
    Ok(db.all(
        "SELECT t.*, p.title AS project_title, p.status AS project_status, p.client_id, c.full_name AS client_name, c.company_name
         FROM tasks t LEFT JOIN projects p ON t.project_id = p.id LEFT JOIN clients c ON p.client_id = c.id ORDER BY t.due_date, t.completed",
        &[],
    )?)
}

pub fn of_project(db: &Db, project: i64) -> Res<Vec<Row>> {
    Ok(db.all("SELECT * FROM tasks WHERE project_id = ? ORDER BY due_date", args![project])?)
}

/// (all tasks, open tasks) of a project
pub fn counts(db: &Db, project: i64) -> Res<(i64, i64)> {
    let r = db.get("SELECT COUNT(*) AS total, COALESCE(SUM(completed = 0), 0) AS open FROM tasks WHERE project_id = ?", args![project])?.unwrap_or_default();
    Ok((r.i("total"), r.i("open")))
}

/// Tasks of a postponed or canceled project are frozen.
fn check_not_paused(project: &Row, what: &str) -> Res<()> {
    let status = project.s("status");
    if projects::is_paused(status) {
        return Err(Fail(format!("Cannot {what} a {} project", status.to_lowercase())));
    }
    Ok(())
}

/// Add a task; an inactive or completed project becomes active.
pub fn create(db: &Db, data: &Row) -> Res<Row> {
    let project = one(db, "projects", "Project", data.i("project_id"))?;
    check_not_paused(&project, "add tasks to")?;
    if blank(data.v("title")) {
        return Err("title is required".into());
    }
    let mut values = only(data, &["project_id", "title", "description", "completed"]);
    values.insert("due_date".into(), or_null(data.v("due_date")));
    values.insert("priority".into(), or(data.v("priority"), "Medium"));
    let id = insert(db, "tasks", &values)?;
    projects::refresh_status(db, project.id(), false)?;
    clients::refresh_status(db, project.i("client_id"))?;
    one(db, "tasks", "Task", id)
}

pub fn edit(db: &Db, id: i64, data: &Row) -> Res<Row> {
    let current = one(db, "tasks", "Task", id)?;
    if data.get("title").is_some_and(blank) {
        return Err("title is required".into());
    }
    let mut values = only(data, &["title", "description", "due_date", "priority"]);
    if let Some(v) = values.get_mut("due_date") {
        *v = or_null(v);
    }
    if let Some(v) = values.get_mut("priority") {
        *v = or(v, "Medium");
    }
    update(db, "tasks", id, &values)?;
    if let Some(done) = data.get("completed").map(truthy).filter(|d| *d != current.b("completed")) {
        return set_completed(db, id, done);
    }
    one(db, "tasks", "Task", id)
}

/// Mark a task done or reopen it, and keep the project and client statuses right.
pub fn set_completed(db: &Db, id: i64, done: bool) -> Res<Row> {
    let task = one(db, "tasks", "Task", id)?;
    let project = one(db, "projects", "Project", task.i("project_id"))?;
    check_not_paused(&project, "modify tasks in")?;
    if task.b("completed") != done {
        update(db, "tasks", id, &crate::row! { "completed": i64::from(done) })?;
    }
    projects::refresh_status(db, project.id(), false)?;
    one(db, "tasks", "Task", id)
}

pub fn toggle(db: &Db, id: i64) -> Res<Row> {
    let done = one(db, "tasks", "Task", id)?.b("completed");
    set_completed(db, id, !done)
}

pub fn delete(db: &Db, id: i64) -> Res<()> {
    let task = one(db, "tasks", "Task", id)?;
    let project = one(db, "projects", "Project", task.i("project_id"))?;
    check_not_paused(&project, "delete tasks from")?;
    db.run("DELETE FROM tasks WHERE id = ?", args![id])?;
    projects::refresh_status(db, project.id(), false)
}
