//! Modules for other kinds of workspaces: content (creators), products, orders and expenses (small business).
use serde_json::{json, Value};

use super::{blank, insert, one, only, update};
use crate::args;
use crate::db::Db;
use crate::fail::{Fail, Res};
use crate::value::{flag, num, number, or, or_null, parse_list, round, today, Get, Row};

pub const STAGES: &[&str] = &["Idea", "Script", "Production", "Editing", "Scheduled", "Published"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Module {
    Content,
    Products,
    Orders,
    Expenses,
}
use Module::*;

impl Module {
    fn table(self) -> &'static str {
        match self {
            Content => "content_items",
            Products => "products",
            Orders => "orders",
            Expenses => "expenses",
        }
    }
    fn fields(self) -> &'static [&'static str] {
        match self {
            Content => &["title", "description", "platforms", "format", "stage", "publish_date", "url", "folder_path", "cover_url", "client_id", "deal_amount", "views", "likes", "comments", "notes", "position"],
            Products => &["name", "sku", "category", "price", "cost", "stock", "low_stock", "image_url", "folder_path", "description", "active"],
            Orders => &["number", "client_id", "customer_name", "phone", "address", "channel", "items", "shipping", "discount", "status", "date", "notes"],
            Expenses => &["title", "supplier", "category", "amount", "date", "product_id", "qty", "notes"],
        }
    }
    fn select(self) -> (&'static str, &'static str) {
        match self {
            Content => (
                "SELECT x.*, c.full_name AS client_name, c.photo_url AS client_photo_url, c.avatar_icon AS client_avatar_icon FROM content_items x LEFT JOIN clients c ON c.id = x.client_id",
                "x.position, x.publish_date IS NULL, x.publish_date, x.id DESC",
            ),
            Products => ("SELECT x.* FROM products x", "x.active DESC, x.name COLLATE NOCASE"),
            Orders => (
                "SELECT x.*, c.full_name AS client_name, c.photo_url AS client_photo_url, c.avatar_icon AS client_avatar_icon FROM orders x LEFT JOIN clients c ON c.id = x.client_id",
                "x.date DESC, x.id DESC",
            ),
            Expenses => ("SELECT x.*, p.name AS product_name FROM expenses x LEFT JOIN products p ON p.id = x.product_id", "x.date DESC, x.id DESC"),
        }
    }
    fn out(self, mut r: Row) -> Row {
        match self {
            Content => { r.insert("platforms".into(), parse_list(r.v("platforms")).into()); }
            Products => { r.insert("active".into(), r.b("active").into()); }
            Orders => {
                let items = parse_list(r.v("items"));
                r.insert("total".into(), number(round(order_total(&items, r.n("shipping"), r.n("discount")), 3)));
                r.insert("items".into(), items.into());
            }
            Expenses => {}
        }
        r
    }
    fn clean(self, data: &Row) -> Row {
        let mut values = only(data, self.fields());
        for (k, v) in &mut values {
            *v = match k.as_str() {
                "client_id" | "product_id" | "publish_date" => or_null(v),
                "active" => flag(v),
                _ if v.is_array() || v.is_object() => v.to_string().into(),
                _ => continue,
            };
        }
        values
    }
    fn required(self) -> Option<&'static str> {
        match self {
            Content | Expenses => Some("title"),
            Products => Some("name"),
            Orders => None,
        }
    }
}

pub fn all(db: &Db, m: Module) -> Res<Vec<Row>> {
    let (select, order) = m.select();
    Ok(db.all(&format!("{select} ORDER BY {order}"), &[])?.into_iter().map(|r| m.out(r)).collect())
}

pub fn get(db: &Db, m: Module, id: i64) -> Res<Row> {
    Ok(m.out(db.get(&format!("{} WHERE x.id = ?", m.select().0), args![id])?.ok_or("Not found")?))
}

pub fn order_total(items: &[Value], shipping: f64, discount: f64) -> f64 {
    items.iter().map(|it| num(&it["qty"]) * num(&it["price"])).sum::<f64>() + shipping - discount
}

/// Canceled and returned orders do not count and do not hold stock.
pub fn is_off(status: &str) -> bool {
    matches!(status, "Canceled" | "Returned")
}

/// Stock follows orders (removed while the order is live) and purchases of a product (added).
fn move_stock(db: &Db, m: Module, row: &Row, sign: f64) -> Res<()> {
    let moves: Vec<(i64, f64)> = match m {
        Orders if !is_off(row.s("status")) => parse_list(row.v("items")).iter().map(|it| (num(&it["product_id"]) as i64, -num(&it["qty"]))).collect(),
        Expenses => vec![(row.i("product_id"), row.n("qty"))],
        _ => vec![],
    };
    for (product, qty) in moves.into_iter().filter(|(p, q)| *p != 0 && *q != 0.0) {
        db.run("UPDATE products SET stock = stock + ? WHERE id = ?", args![number(sign * qty), product])?;
    }
    Ok(())
}

pub fn create(db: &Db, m: Module, data: &Row) -> Res<Row> {
    if let Some(key) = m.required().filter(|k| blank(data.v(k))) {
        return Err(Fail(format!("{key} is required")));
    }
    let mut values = m.clean(data);
    if matches!(m, Orders | Expenses) {
        values.insert("date".into(), or(data.v("date"), today()));
    }
    if m == Orders {
        let next = db.count("SELECT COUNT(*) FROM orders", &[])? + 1;
        values.insert("number".into(), or(data.v("number"), format!("CMD-{next:04}")));
        values.insert("status".into(), or(data.v("status"), "New"));
    }
    let id = insert(db, m.table(), &values)?;
    move_stock(db, m, &one(db, m.table(), "Row", id)?, 1.0)?;
    get(db, m, id)
}

pub fn edit(db: &Db, m: Module, id: i64, data: &Row) -> Res<Row> {
    if let Some(key) = m.required().filter(|k| data.get(*k).is_some_and(blank)) {
        return Err(Fail(format!("{key} is required")));
    }
    move_stock(db, m, &one(db, m.table(), "Row", id).map_err(|_| "Not found")?, -1.0)?;
    update(db, m.table(), id, &m.clean(data))?;
    move_stock(db, m, &one(db, m.table(), "Row", id)?, 1.0)?;
    get(db, m, id)
}

pub fn delete(db: &Db, m: Module, id: i64) -> Res<()> {
    if let Ok(row) = one(db, m.table(), "Row", id) {
        move_stock(db, m, &row, -1.0)?;
        db.run(&format!("DELETE FROM {} WHERE id = ?", m.table()), args![id])?;
    }
    Ok(())
}

/// Save the content board after a drag: the items of each stage, in order.
pub fn arrange_content(db: &Db, stage: &str, ids: &[i64]) -> Res<()> {
    let stage = STAGES.iter().find(|s| **s == stage).unwrap_or(&"Idea");
    for (i, id) in ids.iter().enumerate() {
        db.run("UPDATE content_items SET stage = ?, position = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?", args![*stage, i, *id])?;
    }
    Ok(())
}

/// The numbers of a small business.
pub fn stats(db: &Db) -> Res<Row> {
    let orders = all(db, Orders)?;
    let products = all(db, Products)?;
    let live: Vec<&Row> = orders.iter().filter(|o| !is_off(o.s("status"))).collect();
    let cost = |id: f64| products.iter().find(|p| p.n("id") == id).map_or(0.0, |p| p.n("cost"));
    let sales: f64 = live.iter().map(|o| o.n("total")).sum();
    let goods: f64 = live.iter().flat_map(|o| parse_list(o.v("items"))).map(|it| cost(num(&it["product_id"])) * num(&it["qty"])).sum();
    let expenses = db.get("SELECT COALESCE(SUM(amount), 0) AS s FROM expenses", &[])?.map_or(0.0, |r| r.n("s"));
    let month = &today()[..7];
    let month_sales: f64 = live.iter().filter(|o| o.s("date").starts_with(month)).map(|o| o.n("total")).sum();
    let low: Vec<Value> = products
        .iter()
        .filter(|p| p.b("active") && p.n("stock") <= if p.v("low_stock").is_null() { 3.0 } else { p.n("low_stock") })
        .map(|p| json!({ "id": p.id(), "name": p.v("name"), "stock": p.v("stock"), "image_url": p.v("image_url") }))
        .collect();
    Ok(crate::row! {
        "orders": orders.len(), "open": orders.iter().filter(|o| matches!(o.s("status"), "New" | "Confirmed" | "Shipped")).count(),
        "sales": number(sales), "expenses": number(expenses), "profit": number(sales - expenses), "gross": number(sales - goods),
        "monthSales": number(month_sales), "lowStock": low,
    })
}
