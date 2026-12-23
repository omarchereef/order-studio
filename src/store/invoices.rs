use chrono::Datelike;
use serde_json::{json, Value};

use super::{insert, one, only, pick, settings, update};
use crate::db::Db;
use crate::fail::Res;
use crate::value::{flag, num, number, or, or_null, parse_list, round, today, truthy, Get, Row};
use crate::{args, row};

const SELECT: &str = "SELECT i.*, c.full_name AS client_name, c.company_name AS client_company, c.address AS client_address,
  c.tax_id AS client_tax_id, c.phone AS client_phone, c.email AS client_email, c.photo_url AS client_photo_url, c.avatar_icon AS client_avatar_icon,
  p.title AS project_title
  FROM invoices i LEFT JOIN clients c ON c.id = i.client_id LEFT JOIN projects p ON p.id = i.project_id";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Totals {
    /// Before tax
    pub ht: f64,
    /// The part that is taxed
    pub base: f64,
    pub tva: f64,
    /// To pay
    pub ttc: f64,
}

pub fn totals(items: &[Value], decimals: i32) -> Totals {
    let mut t = Totals::default();
    for it in items {
        let line = num(&it["qty"]) * num(&it["price"]);
        t.ht += line;
        let rate = num(&it["tva"]);
        if rate != 0.0 {
            t.base += line;
            t.tva += line * rate / 100.0;
        }
    }
    Totals { ht: round(t.ht, decimals), base: round(t.base, decimals), tva: round(t.tva, decimals), ttc: round(t.ht + t.tva, decimals) }
}

fn out(mut inv: Row) -> Row {
    let items = parse_list(inv.v("items"));
    let t = totals(&items, if inv.v("decimals").is_null() { 3 } else { inv.i("decimals") as i32 });
    inv.extend(row! {
        "items": items, "stamp": inv.b("stamp"), "signature": inv.b("signature"),
        "total_ht": number(t.ht), "base_tva": number(t.base), "total_tva": number(t.tva), "total": number(t.ttc),
    });
    inv
}

pub fn all(db: &Db) -> Res<Vec<Row>> {
    Ok(db.all(&format!("{SELECT} ORDER BY i.date DESC, i.id DESC"), &[])?.into_iter().map(out).collect())
}

pub fn get(db: &Db, id: i64) -> Res<Row> {
    Ok(out(db.get(&format!("{SELECT} WHERE i.id = ?"), args![id])?.ok_or("Invoice not found")?))
}

/// The number the next invoice gets: prefix (with the year) + padded counter.
pub fn next_number(settings: &Row) -> String {
    let year = chrono::Local::now().year().to_string();
    let prefix = settings.s("prefix").replacen("{YYYY}", &year, 1).replacen("{YY}", &year[2..], 1);
    format!("{prefix}{:0>width$}", settings.i("next_number").max(1), width = settings.i("pad").clamp(0, 20) as usize)
}

pub fn create(db: &Db, data: &Row) -> Res<Row> {
    let s = settings::read(db, "invoice")?;
    let default = next_number(&s);
    let number = Some(data.s("number").trim()).filter(|n| !n.is_empty()).unwrap_or(&default).to_owned();
    let on = |key: &str| i64::from(data.v(key) != &Value::Bool(false));
    let id = insert(
        db,
        "invoices",
        &row! {
            "number": number, "client_id": or_null(data.v("client_id")), "project_id": or_null(data.v("project_id")),
            "date": or(data.v("date"), today()), "due_date": or_null(data.v("due_date")), "status": or(data.v("status"), "Draft"),
            "currency": or(data.v("currency"), s.v("currency").clone()),
            "decimals": if data.v("decimals").is_null() { s.v("decimals") } else { data.v("decimals") },
            "items": or(data.v("items"), json!([])).to_string(), "notes": or(data.v("notes"), ""),
            "stamp": on("stamp"), "signature": on("signature"), "language": or(data.v("language"), s.v("language").clone()),
        },
    )?;
    if number == default {
        settings::save(db, "invoice", &row! { "next_number": s.i("next_number").max(1) + 1 })?;
    }
    get(db, id)
}

/// Marking an invoice of a project as Paid records its payment, once (unless `record_payment` is false).
pub fn edit(db: &Db, id: i64, data: &Row) -> Res<Row> {
    let current = one(db, "invoices", "Invoice", id)?;
    let mut values = only(data, &["number", "client_id", "project_id", "date", "due_date", "status", "currency", "decimals", "items", "notes", "stamp", "signature", "language", "payment_id"]);
    for (k, v) in &mut values {
        *v = match k.as_str() {
            "client_id" | "project_id" | "due_date" | "payment_id" => or_null(v),
            "items" if v.is_array() => v.to_string().into(),
            "items" => current.v("items").clone(),
            "stamp" | "signature" => flag(v),
            "notes" => or(v, ""),
            _ => continue,
        };
    }
    update(db, "invoices", id, &values)?;
    let inv = get(db, id)?;
    let becomes_paid = pick(data, &current, "status") == "Paid" && current.s("status") != "Paid";
    let record = data.get("record_payment").is_none_or(truthy);
    if let (true, true, Some(project), None) = (becomes_paid, record, inv.link("project_id"), inv.link("payment_id")) {
        let payment = super::money::create(
            db,
            &row! { "project_id": project, "amount": inv.v("total"), "status": "Received", "payment_date": today(), "notes": format!("Invoice {}", inv.s("number")) },
        )?;
        db.run("UPDATE invoices SET payment_id = ? WHERE id = ?", args![payment.id(), id])?;
        return get(db, id);
    }
    Ok(inv)
}

pub fn delete(db: &Db, id: i64) -> Res<()> {
    db.run("DELETE FROM invoices WHERE id = ?", args![id])?;
    Ok(())
}
