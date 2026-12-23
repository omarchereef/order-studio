//! What each tool of `tools.json` does.
use std::path::Path;

use serde_json::{Value, json};

use crate::fail::{Fail, Res};
use crate::session::Session;
use crate::store::modules::{self, Module};
use crate::store::{boards, clients, files, invoices, money, notes, projects, tasks};
use crate::value::{Get, Row, or, round, today};
use crate::{row, workspaces};

fn project_summary(p: &Row) -> Value {
    let count = |a: &str, b: &str| if p.contains_key(a) { p.i(a) } else { p.i(b) };
    let mut out = json!({
        "id": p.v("id"), "title": p.v("title"), "client_id": p.v("client_id"), "client": p.v("client_name"), "type": p.v("type"), "status": p.v("status"),
        "priority": p.v("priority"), "price": p.v("price"), "start_date": p.v("start_date"), "deadline": p.v("deadline"),
    });
    if p.contains_key("progress") {
        out["progress"] = p.v("progress").clone();
        out["tasks"] = format!("{}/{}", count("completed_tasks", "completedTasks"), count("total_tasks", "totalTasks")).into();
    }
    out
}

fn rows(v: &Value) -> impl Iterator<Item = &Row> {
    v.as_array().into_iter().flatten().filter_map(Value::as_object)
}

fn matches(search: &str, texts: &[&str]) -> bool {
    let search = search.to_lowercase();
    texts.iter().any(|t| t.to_lowercase().contains(&search))
}

/// `filter` is empty or equal to `value`
fn is(filter: &str, value: &str) -> bool {
    filter.is_empty() || filter == value
}

/// Replace a `*_path` argument (a picture on this computer) by the address of its copy in the data folder.
fn picture(s: &Session, a: &mut Row, from: &str, to: &str, kind: &str) -> Res<()> {
    if let Some(Value::String(file)) = a.remove(from).filter(|v| v != "") {
        let url = files::add_image(&s.paths, Path::new(file.trim().trim_matches('"')), kind)?;
        a.insert(to.into(), url.into());
    }
    Ok(())
}

fn tags(a: &Row) -> Value {
    let kinds = [("client", "client_ids"), ("project", "project_ids"), ("task", "task_ids")];
    kinds.iter().flat_map(|(kind, key)| a.v(key).as_array().into_iter().flatten().map(move |id| json!({ "kind": kind, "id": id }))).collect()
}

fn list_folder(dir: &Path, levels: i64) -> Res<Value> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    entries
        .iter()
        .take(400)
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let path = e.path();
            Ok(if e.file_type()?.is_dir() {
                let mut out = json!({ "name": name, "type": "folder", "path": path.to_string_lossy() });
                if levels > 1 {
                    out["children"] = list_folder(&path, levels - 1).unwrap_or_else(|_| json!([])); // a folder that cannot be read
                }
                out
            } else {
                json!({ "name": name, "type": "file", "size": e.metadata().map(|m| m.len()).unwrap_or(0) })
            })
        })
        .collect()
}

pub fn call(s: &mut Session, name: &str, mut a: Row) -> Res<Value> {
    let id = a.id();
    let db = &s.db;
    let list = |rows: Vec<Row>| Value::from(rows);
    Ok(match name {
        "get_overview" => {
            let (o, f) = (money::overview(db)?, money::stats(db)?);
            json!({
                "stats": o["stats"], "financial": o["financial"],
                "finance": { "totalIncome": f["totalIncome"], "pending": f["pendingPayments"], "overdue": f["overduePayments"] },
                "activeProjects": rows(&o["activeProjects"]).map(project_summary).collect::<Vec<_>>(),
            })
        }

        "list_clients" => clients::all(db)?
            .iter()
            .filter(|c| is(a.s("status"), c.s("status")) && matches(a.s("search"), &[c.s("full_name"), c.s("company_name"), c.s("email")]))
            .map(|c| {
                json!({
                    "id": c.v("id"), "name": c.v("full_name"), "company": c.v("company_name"), "status": c.v("status"), "email": c.v("email"),
                    "phone": c.v("phone"), "projects": c.v("project_count"), "folder": c.v("folder_path"),
                })
            })
            .collect(),
        "get_client" => {
            let mut c = clients::get(db, id)?;
            let projects: Vec<Value> = rows(c.v("projects")).map(project_summary).collect();
            c.insert("projects".into(), projects.into());
            c.insert("stats".into(), clients::stats(db, id)?.into());
            c.into()
        }
        "create_client" | "update_client" => {
            picture(s, &mut a, "photo_path", "photo_url", "client")?;
            if a.b("remove_photo") {
                a.insert("photo_url".into(), Value::Null);
            }
            s.write(|db| if name == "create_client" { clients::create(db, &a) } else { clients::edit(db, id, &a) })?.into()
        }
        "delete_client" => json!({ "message": "Client and all related projects and tasks deleted successfully", "deletedProjects": s.write(|db| { clients::get(db, id)?; clients::delete(db, id) })? }),

        "list_projects" => projects::all(db)?
            .iter()
            .filter(|p| {
                a.link("client_id").is_none_or(|c| c == p.i("client_id"))
                    && is(a.s("status"), p.s("status"))
                    && is(a.s("type"), p.s("type"))
                    && matches(a.s("search"), &[p.s("title"), p.s("description"), p.s("client_name")])
            })
            .map(project_summary)
            .collect(),
        "get_project" => {
            let mut p = projects::get(db, id)?;
            p.insert("links".into(), projects::links(db, id)?.into());
            p.insert("files".into(), files::of_project(db, id)?.iter().map(|f| json!({ "id": f.v("id"), "name": f.v("name"), "size": f.v("file_size") })).collect());
            p.into()
        }
        "create_project" => {
            picture(s, &mut a, "cover_path", "image_url", "project")?;
            a.insert("type".into(), or(a.v("type"), "Other"));
            s.write(|db| projects::create(db, &a))?.into()
        }
        "update_project" => {
            picture(s, &mut a, "cover_path", "image_url", "project")?;
            project_summary(&s.write(|db| projects::edit(db, id, &a))?)
        }
        "update_projects_bulk" => bulk(s, &a)?,
        "delete_project" => {
            s.write(|db| projects::delete(db, id))?;
            json!({ "message": "Project and all associated tasks deleted successfully" })
        }

        "list_tasks" => {
            let all = if let Some(p) = a.link("project_id") { tasks::of_project(db, p)? } else { tasks::all(db)? };
            all.iter()
                .filter(|t| !a.b("open_only") || !t.b("completed"))
                .map(|t| {
                    json!({
                        "id": t.v("id"), "title": t.v("title"), "project_id": t.v("project_id"), "project": t.v("project_title"),
                        "due_date": t.v("due_date"), "priority": t.v("priority"), "completed": t.b("completed"),
                    })
                })
                .collect()
        }
        "create_task" => s.write(|db| tasks::create(db, &a))?.into(),
        "update_task" => s.write(|db| tasks::edit(db, id, &a))?.into(),
        "delete_task" => {
            s.write(|db| tasks::delete(db, id))?;
            json!({ "message": "Task deleted successfully" })
        }

        "list_notes" => notes::all(db)?
            .iter()
            .filter(|n| {
                let client = a.v("client_id");
                let tagged = || rows(n.v("tags")).any(|t| t.v("client_id") == client || (t.s("kind") == "client" && t.v("id") == client));
                (!a.b("important_only") || n.b("important")) && (client.is_null() || tagged())
            })
            .map(|n| {
                let tags: Vec<String> = rows(n.v("tags")).map(|t| format!("{}:{} {}", t.s("kind"), t.id(), t.s("label"))).collect();
                json!({ "id": n.v("id"), "content": n.v("content"), "important": n.v("important"), "pinned": n.v("pinned"), "tags": tags, "updated_at": n.v("updated_at") })
            })
            .collect(),
        "create_note" => {
            a.insert("tags".into(), tags(&a));
            s.write(|db| notes::create(db, &a))?.into()
        }
        "update_note" => {
            if ["client_ids", "project_ids", "task_ids"].iter().any(|k| a.contains_key(*k)) {
                a.insert("tags".into(), tags(&a));
            }
            s.write(|db| notes::edit(db, id, &a))?.into()
        }
        "delete_note" => {
            s.write(|db| notes::delete(db, id))?;
            json!({ "ok": true })
        }

        "list_payments" => money::all(db)?
            .iter()
            .map(|p| {
                json!({
                    "id": p.v("id"), "project_id": p.v("project_id"), "project": p.v("project_title"), "client": p.v("client_name"),
                    "amount": p.v("amount"), "status": p.v("status"), "date": p.v("payment_date"), "notes": p.v("notes"),
                })
            })
            .collect(),
        "record_payment" => {
            a.insert("status".into(), or(a.v("status"), "Received"));
            a.insert("payment_date".into(), or(a.v("date"), today()));
            s.write(|db| money::create(db, &a))?.into()
        }
        "list_invoices" => invoices::all(db)?
            .iter()
            .map(|i| {
                json!({
                    "id": i.v("id"), "number": i.v("number"), "client": i.v("client_name"), "project": i.v("project_title"),
                    "date": i.v("date"), "status": i.v("status"), "total": i.v("total"), "currency": i.v("currency"),
                })
            })
            .collect(),
        "create_invoice" => {
            for item in a["items"].as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
                item.entry("unit").or_insert_with(|| "pcs".into());
                item.entry("tva").or_insert_with(|| 0.into());
            }
            let i = s.write(|db| invoices::create(db, &a))?;
            json!({ "id": i.v("id"), "number": i.v("number"), "total": i.v("total"), "currency": i.v("currency") })
        }

        "list_boards" => list(boards::all(db)?),
        "get_board" => s.write(|db| boards::get(db, id))?.into(),
        "create_board" => {
            let lists: Vec<String> = match a.v("lists").as_array() {
                Some(l) => l.iter().filter_map(|t| t.as_str().map(str::to_owned)).collect(),
                None => ["To do", "Doing", "Done"].map(str::to_owned).into(),
            };
            s.write(|db| boards::create(db, &a, &lists))?.into()
        }
        "add_board_card" => s.write(|db| boards::add_card(db, a.i("list_id"), a.s("title"), false))?.into(),

        "list_folder" => {
            let dir = Path::new(a.s("path"));
            if !dir.exists() {
                return Err(Fail(format!("Folder not found: {}", dir.display())));
            }
            list_folder(dir, a.i("depth").max(1))?
        }

        "list_workspaces" => s.registry.clone(),
        "switch_workspace" => {
            let wanted = a.s("workspace");
            let found = rows(&s.registry["list"]).find(|w| w.s("id") == wanted || w.s("name").to_lowercase() == wanted.to_lowercase());
            let id = found.map(|w| w.s("id").to_owned()).ok_or_else(|| Fail(format!("Workspace not found: {wanted}")))?;
            s.switch(&id)?;
            workspaces::read(&s.paths)
        }

        "list_content" => modules::all(db, Module::Content)?.into_iter().filter(|c| is(a.s("stage"), c.s("stage"))).collect(),
        "create_content" => s.write(|db| modules::create(db, Module::Content, &a))?.into(),
        "update_content" => s.write(|db| modules::edit(db, Module::Content, id, &a))?.into(),

        "list_products" => list(modules::all(db, Module::Products)?),
        "create_product" => {
            picture(s, &mut a, "image_path", "image_url", "asset")?;
            s.write(|db| modules::create(db, Module::Products, &a))?.into()
        }
        "update_product" => {
            picture(s, &mut a, "image_path", "image_url", "asset")?;
            s.write(|db| modules::edit(db, Module::Products, id, &a))?.into()
        }
        "list_orders" => modules::all(db, Module::Orders)?.into_iter().filter(|o| is(a.s("status"), o.s("status"))).collect(),
        "create_order" => s.write(|db| modules::create(db, Module::Orders, &a))?.into(),
        "update_order" => s.write(|db| modules::edit(db, Module::Orders, id, &a))?.into(),
        "record_expense" => s.write(|db| modules::create(db, Module::Expenses, &a))?.into(),
        "business_stats" => modules::stats(db)?.into(),
        _ => return Err(Fail(format!("Unknown tool: {name}"))),
    })
}

/// Change many projects at once, all or none.
fn bulk(s: &Session, a: &Row) -> Res<Value> {
    let ids = a.v("ids").as_array();
    if ids.is_none() && ["client_id", "status", "type"].iter().all(|k| !a.b(k)) {
        return Err("Select projects with ids or a filter (client_id, status, type)".into());
    }
    s.write(|db| {
        let mut out = vec![];
        for p in projects::all(db)? {
            let selected = ids.is_none_or(|ids| ids.contains(p.v("id"))) && a.link("client_id").is_none_or(|c| c == p.i("client_id"));
            if !selected || !is(a.s("status"), p.s("status")) || !is(a.s("type"), p.s("type")) {
                continue;
            }
            let mut change = Row::new();
            if let Some(price) = a.v("price").as_object() {
                let (now, value) = (p.n("price"), price.n("value"));
                let next = match price.s("mode") {
                    "set" => value,
                    "add" => now + value,
                    _ => now * (1.0 + value / 100.0),
                };
                change.insert("price".into(), crate::value::number(round(next, 3)));
            }
            for (from, to) in [("priority", "priority"), ("deadline", "deadline"), ("new_type", "type")] {
                if a.b(from) {
                    change.insert(to.into(), a.v(from).clone());
                }
            }
            let r = projects::edit(db, p.id(), &change)?;
            let brief = |p: &Row| row! { "price": p.v("price"), "priority": p.v("priority") };
            out.push(json!({ "id": p.v("id"), "title": p.v("title"), "before": brief(&p), "after": brief(&r) }));
        }
        Ok(json!({ "updated": out.len(), "projects": out }))
    })
}
