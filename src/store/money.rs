//! Payments, their statistics, and the summary shown on the dashboard.
use serde_json::{json, Value};

use super::{insert, one, only, update};
use crate::args;
use crate::db::Db;
use crate::fail::Res;
use crate::value::{number, or, percent, Get, Row};

pub fn all(db: &Db) -> Res<Vec<Row>> {
    Ok(db.all(
        "SELECT pay.*, p.title AS project_title, p.price AS project_price, p.client_id, c.full_name AS client_name, c.company_name
         FROM payments pay LEFT JOIN projects p ON pay.project_id = p.id LEFT JOIN clients c ON p.client_id = c.id ORDER BY pay.created_at DESC, pay.id DESC",
        &[],
    )?)
}

pub fn create(db: &Db, data: &Row) -> Res<Row> {
    one(db, "projects", "Project", data.i("project_id"))?;
    let mut values = only(data, &["project_id", "amount", "payment_date", "notes"]);
    values.insert("status".into(), or(data.v("status"), "Pending"));
    one(db, "payments", "Payment", insert(db, "payments", &values)?)
}

pub fn edit(db: &Db, id: i64, data: &Row) -> Res<()> {
    one(db, "payments", "Payment", id)?;
    update(db, "payments", id, &only(data, &["project_id", "amount", "status", "payment_date", "notes"]))
}

pub fn delete(db: &Db, id: i64) -> Res<()> {
    db.run("DELETE FROM payments WHERE id = ?", args![id])?;
    Ok(())
}

pub fn stats(db: &Db) -> Res<Row> {
    let payments = db.all("SELECT amount, status FROM payments", &[])?;
    let sum = |status: &str| number(payments.iter().filter(|p| p.s("status") == status).map(|p| p.n("amount")).sum());
    let monthly = db.all(
        "SELECT strftime('%Y-%m', payment_date) AS month, SUM(amount) AS total FROM payments
         WHERE status = 'Received' AND payment_date >= date('now', '-12 months') GROUP BY month ORDER BY month",
        &[],
    )?;
    let clients = db.all(
        "SELECT c.id, c.full_name, c.company_name, SUM(pay.amount) AS total_revenue, COUNT(pay.id) AS payment_count
         FROM payments pay JOIN projects p ON pay.project_id = p.id JOIN clients c ON p.client_id = c.id
         WHERE pay.status = 'Received' GROUP BY c.id ORDER BY total_revenue DESC LIMIT 10",
        &[],
    )?;
    Ok(crate::row! {
        "totalIncome": sum("Received"), "pendingPayments": sum("Pending"), "overduePayments": sum("Overdue"),
        "monthlyIncome": monthly, "revenueByClient": clients, "totalPayments": payments.len(),
    })
}

/// Active projects and clients, the tasks of the next 7 days, counts and money.
pub fn overview(db: &Db) -> Res<Row> {
    let mut projects = db.all(
        "SELECT p.*, c.full_name AS client_name, c.company_name, c.photo_url AS client_photo_url, c.avatar_icon AS client_avatar_icon,
           COUNT(DISTINCT t.id) AS total_tasks, SUM(CASE WHEN t.completed = 1 THEN 1 ELSE 0 END) AS completed_tasks
         FROM projects p LEFT JOIN clients c ON p.client_id = c.id LEFT JOIN tasks t ON p.id = t.project_id
         WHERE p.status = 'Active' GROUP BY p.id ORDER BY p.deadline",
        &[],
    )?;
    for p in &mut projects {
        p.insert("progress".into(), percent(p.i("completed_tasks") as usize, p.i("total_tasks") as usize).into());
    }
    let clients = db.all(
        "SELECT c.*, COUNT(DISTINCT p.id) AS active_projects FROM clients c LEFT JOIN projects p ON c.id = p.client_id AND p.status = 'Active'
         WHERE c.status = 'Active' GROUP BY c.id ORDER BY active_projects DESC LIMIT 10",
        &[],
    )?;
    let upcoming = db.all(
        "SELECT t.*, p.title AS project_title, c.full_name AS client_name FROM tasks t LEFT JOIN projects p ON t.project_id = p.id LEFT JOIN clients c ON p.client_id = c.id
         WHERE t.completed = 0 AND t.due_date BETWEEN date('now') AND date('now', '+7 days') ORDER BY t.due_date LIMIT 10",
        &[],
    )?;
    let financial = db.get(
        "SELECT SUM(CASE WHEN status = 'Received' THEN amount ELSE 0 END) AS total_income, SUM(CASE WHEN status = 'Pending' THEN amount ELSE 0 END) AS pending_payments FROM payments",
        &[],
    )?;
    let count = |sql: &str| db.count(sql, &[]);
    Ok(crate::row! {
        "activeProjects": projects, "activeClients": clients, "upcomingTasks": upcoming,
        "stats": {
            "totalClients": count("SELECT COUNT(*) FROM clients").map_err(crate::fail::Fail::from)?,
            "activeClients": count("SELECT COUNT(*) FROM clients WHERE status = 'Active'").map_err(crate::fail::Fail::from)?,
            "totalProjects": count("SELECT COUNT(*) FROM projects").map_err(crate::fail::Fail::from)?,
            "activeProjects": count("SELECT COUNT(*) FROM projects WHERE status = 'Active'").map_err(crate::fail::Fail::from)?,
        },
        "financial": financial.map_or_else(|| json!({ "total_income": 0, "pending_payments": 0 }), Value::Object),
    })
}
