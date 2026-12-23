//! Boards → lists → cards.
//!
//! A board that is linked to a project shows that project's tasks: one card per task, and the cards of completed
//! tasks live in the board's "done" list. Moving, editing or deleting such a card changes its task.
use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::{insert, one, only, projects, tasks, update};
use crate::db::Db;
use crate::fail::Res;
use crate::value::{flag, now_ms, or_null, parse_list, text, truthy, Get, Row};
use crate::{args, row};

const DONE_TITLES: &[&str] = &["done", "terminé", "termine", "fini", "منجز", "مكتمل", "delivered", "livré", "completed"];
const CARDS: &str = "SELECT c.*, cl.full_name AS client_name, cl.photo_url AS client_photo_url, cl.avatar_icon AS client_avatar_icon, t.priority AS task_priority
  FROM board_cards c JOIN board_lists l ON l.id = c.list_id LEFT JOIN clients cl ON cl.id = c.client_id LEFT JOIN tasks t ON t.id = c.task_id";

fn lists_of(db: &Db, board: i64) -> Res<Vec<Row>> {
    Ok(db.all("SELECT * FROM board_lists WHERE board_id = ? ORDER BY position, id", args![board])?)
}

fn next_position(db: &Db, list: i64) -> Res<i64> {
    Ok(db.count("SELECT COALESCE(MAX(position), -1) + 1 AS p FROM board_cards WHERE list_id = ?", args![list])?)
}

/// Bring a linked board up to date with its project's tasks. Writes only what changed.
pub fn sync(db: &Db, board: i64) -> Res<()> {
    let Some(project) = db.get("SELECT project_id FROM boards WHERE id = ?", args![board])?.and_then(|b| b.link("project_id")) else { return Ok(()) };
    let mut lists = lists_of(db, board)?;
    if lists.is_empty() {
        for (i, title) in ["To do", "Doing", "Done"].iter().enumerate() {
            db.run("INSERT INTO board_lists (board_id, title, position, is_done) VALUES (?, ?, ?, ?)", args![board, *title, i, i64::from(i == 2)])?;
        }
        lists = lists_of(db, board)?;
    }
    let is_done_title = |l: &&Row| DONE_TITLES.contains(&l.s("title").trim().to_lowercase().as_str());
    let done = lists.iter().find(|l| l.b("is_done")).or_else(|| lists.iter().find(is_done_title)).or_else(|| lists.last().filter(|_| lists.len() > 1)).map(Get::id);
    if let Some(id) = done.filter(|id| !lists.iter().any(|l| l.id() == *id && l.b("is_done"))) {
        db.run("UPDATE board_lists SET is_done = 1 WHERE id = ?", args![id])?;
    }
    let Some(open) = lists.iter().map(Get::id).find(|id| Some(*id) != done).or(done) else { return Ok(()) };

    let tasks = db.all("SELECT * FROM tasks WHERE project_id = ?", args![project])?;
    let ids: HashSet<i64> = tasks.iter().map(Get::id).collect();
    let cards = db.all("SELECT c.* FROM board_cards c JOIN board_lists l ON l.id = c.list_id WHERE l.board_id = ? AND c.task_id IS NOT NULL", args![board])?;
    let mut linked: HashMap<i64, &Row> = HashMap::new();
    for c in &cards {
        if ids.contains(&c.i("task_id")) {
            linked.insert(c.i("task_id"), c);
        } else {
            db.run("DELETE FROM board_cards WHERE id = ?", args![c.id()])?;
        }
    }
    for t in &tasks {
        let completed = t.b("completed");
        let home = done.filter(|_| completed).unwrap_or(open);
        let mut card = row! { "title": t.v("title"), "description": t.s("description"), "due_date": or_null(t.v("due_date")), "done": i64::from(completed) };
        let Some(current) = linked.get(&t.id()) else {
            card.insert("list_id".into(), home.into());
            card.insert("position".into(), next_position(db, home)?.into());
            card.insert("task_id".into(), t.id().into());
            insert(db, "board_cards", &card)?;
            continue;
        };
        let in_done = Some(current.i("list_id")) == done;
        if completed && done.is_some() && !in_done {
            card.insert("list_id".into(), home.into());
            card.insert("position".into(), next_position(db, home)?.into());
        } else if !completed && in_done && home != current.i("list_id") {
            card.insert("list_id".into(), home.into());
            card.insert("position".into(), (-1 - now_ms() as i64 % 100_000).into()); // on top
        }
        card.retain(|k, v| current.v(k) != v && !(k == "description" && text(v).is_empty() && current.s(k).is_empty()));
        update(db, "board_cards", current.id(), &card)?;
    }
    Ok(())
}

/// Sync every board of a project (after its tasks changed outside the board).
pub fn sync_project(db: &Db, project: i64) -> Res<()> {
    for b in db.all("SELECT id FROM boards WHERE project_id = ?", args![project])? {
        sync(db, b.id())?;
    }
    Ok(())
}

pub fn all(db: &Db) -> Res<Vec<Row>> {
    let mut boards = db.all(
        "SELECT b.*, p.title AS project_title, p.image_url AS project_cover,
           (SELECT COUNT(*) FROM board_lists l WHERE l.board_id = b.id) AS list_count,
           (SELECT COUNT(*) FROM board_cards c JOIN board_lists l ON l.id = c.list_id WHERE l.board_id = b.id) AS card_count,
           (SELECT COUNT(*) FROM board_cards c JOIN board_lists l ON l.id = c.list_id WHERE l.board_id = b.id AND c.done = 1) AS done_count
         FROM boards b LEFT JOIN projects p ON p.id = b.project_id ORDER BY b.starred DESC, b.position, b.updated_at DESC, b.id",
        &[],
    )?;
    for b in &mut boards {
        b.insert("starred".into(), b.b("starred").into());
    }
    Ok(boards)
}

fn card_out(mut c: Row) -> Row {
    c.insert("labels".into(), parse_list(c.v("labels")).into());
    c.insert("checklist".into(), parse_list(c.v("checklist")).into());
    c.insert("done".into(), c.b("done").into());
    c
}

/// A board with its lists and their cards.
pub fn get(db: &Db, id: i64) -> Res<Row> {
    sync(db, id)?;
    let mut board = db
        .get("SELECT b.*, p.title AS project_title, p.status AS project_status, p.image_url AS project_cover FROM boards b LEFT JOIN projects p ON p.id = b.project_id WHERE b.id = ?", args![id])?
        .ok_or("Board not found")?;
    let mut cards: HashMap<i64, Vec<Value>> = HashMap::new();
    for c in db.all(&format!("{CARDS} WHERE l.board_id = ? ORDER BY c.position, c.id"), args![id])? {
        cards.entry(c.i("list_id")).or_default().push(Value::Object(card_out(c)));
    }
    let lists: Vec<Value> = lists_of(db, id)?
        .into_iter()
        .map(|mut l| {
            l.insert("is_done".into(), l.b("is_done").into());
            l.insert("cards".into(), cards.remove(&l.id()).unwrap_or_default().into());
            Value::Object(l)
        })
        .collect();
    board.insert("starred".into(), board.b("starred").into());
    board.insert("lists".into(), lists.into());
    Ok(board)
}

pub fn create(db: &Db, data: &Row, lists: &[String]) -> Res<Row> {
    let title = data.s("title").trim();
    if title.is_empty() {
        return Err("Title is required".into());
    }
    let id = insert(
        db,
        "boards",
        &row! {
            "title": title, "description": data.s("description"), "color": crate::value::or(data.v("color"), "indigo"),
            "project_id": or_null(data.v("project_id")), "use_cover": i64::from(data.get("use_cover").is_none_or(truthy)),
        },
    )?;
    for (i, title) in lists.iter().enumerate() {
        db.run("INSERT INTO board_lists (board_id, title, position) VALUES (?, ?, ?)", args![id, title.as_str(), i])?;
    }
    one(db, "boards", "Board", id)
}

pub fn edit(db: &Db, id: i64, data: &Row) -> Res<()> {
    one(db, "boards", "Board", id)?;
    let mut values = only(data, &["title", "description", "color", "project_id", "starred", "use_cover"]);
    for (k, v) in &mut values {
        match k.as_str() {
            "project_id" => *v = or_null(v),
            "starred" | "use_cover" => *v = flag(v),
            _ => {}
        }
    }
    update(db, "boards", id, &values)
}

pub fn delete(db: &Db, id: i64) -> Res<()> {
    db.run("DELETE FROM boards WHERE id = ?", args![id])?;
    Ok(())
}

/// Save a whole arrangement after a drag. Linked cards that entered or left the done list complete or reopen
/// their task; when a task refuses, its card goes back and the reason is returned.
pub fn arrange(db: &Db, board: i64, lists: &[(i64, Vec<i64>)]) -> Res<Vec<String>> {
    let before: HashMap<i64, Row> = db
        .all("SELECT c.id, c.task_id, c.list_id FROM board_cards c JOIN board_lists l ON l.id = c.list_id WHERE l.board_id = ?", args![board])?
        .into_iter()
        .map(|c| (c.id(), c))
        .collect();
    let own: HashMap<i64, bool> = lists_of(db, board)?.iter().map(|l| (l.id(), l.b("is_done"))).collect();
    let mut errors = vec![];
    let lists = || lists.iter().filter(|(id, _)| own.contains_key(id));
    for (i, (list, cards)) in lists().enumerate() {
        db.run("UPDATE board_lists SET position = ? WHERE id = ?", args![i, *list])?;
        for (j, card) in cards.iter().enumerate().filter(|(_, c)| before.contains_key(c)) {
            db.run("UPDATE board_cards SET list_id = ?, position = ? WHERE id = ?", args![*list, j, *card])?;
        }
    }
    db.run("UPDATE boards SET updated_at = CURRENT_TIMESTAMP WHERE id = ?", args![board])?;
    for (list, cards) in lists() {
        for card in cards.iter().filter_map(|c| before.get(c)) {
            let (Some(task), was, now) = (card.link("task_id"), own.get(&card.i("list_id")), own[list]) else { continue };
            if was == Some(&now) {
                continue;
            }
            match tasks::set_completed(db, task, now) {
                Ok(_) => { db.run("UPDATE board_cards SET done = ? WHERE id = ?", args![i64::from(now), card.id()])?; }
                Err(e) => errors.push(e.0),
            }
        }
    }
    if !errors.is_empty() {
        sync(db, board)?;
    }
    Ok(errors)
}

/* Lists */

pub fn add_list(db: &Db, board: i64, title: &str) -> Res<i64> {
    let position = db.count("SELECT COALESCE(MAX(position), -1) + 1 AS p FROM board_lists WHERE board_id = ?", args![board])?;
    let title = if title.trim().is_empty() { "List" } else { title.trim() };
    Ok(db.run("INSERT INTO board_lists (board_id, title, position) VALUES (?, ?, ?)", args![board, title, position])?)
}

pub fn rename_list(db: &Db, id: i64, title: &str) -> Res<()> {
    db.run("UPDATE board_lists SET title = ? WHERE id = ?", args![title, id])?;
    Ok(())
}

/// Make a list the board's "done" list; the tasks of its cards become completed, the others are reopened.
pub fn set_done_list(db: &Db, id: i64, is_done: bool) -> Res<()> {
    let board = one(db, "board_lists", "List", id)?.i("board_id");
    if is_done {
        db.run("UPDATE board_lists SET is_done = 0 WHERE board_id = ?", args![board])?;
    }
    db.run("UPDATE board_lists SET is_done = ? WHERE id = ?", args![i64::from(is_done), id])?;
    if one(db, "boards", "Board", board)?.link("project_id").is_some() {
        let cards = db.all("SELECT c.task_id, l.is_done FROM board_cards c JOIN board_lists l ON l.id = c.list_id WHERE l.board_id = ? AND c.task_id IS NOT NULL", args![board])?;
        for c in cards {
            let _ = tasks::set_completed(db, c.i("task_id"), c.b("is_done")); // tasks of a paused project stay as they are
        }
    }
    Ok(())
}

pub fn delete_list(db: &Db, id: i64) -> Res<()> {
    db.run("DELETE FROM board_lists WHERE id = ?", args![id])?;
    Ok(())
}

/* Cards */

/// Add a card at the end of a list, or on top. On a linked board this also creates the task.
pub fn add_card(db: &Db, list: i64, title: &str, top: bool) -> Res<Row> {
    let info = db
        .get("SELECT l.is_done, b.project_id, p.status AS project_status FROM board_lists l JOIN boards b ON b.id = l.board_id LEFT JOIN projects p ON p.id = b.project_id WHERE l.id = ?", args![list])?
        .ok_or("List not found")?;
    let title = if title.trim().is_empty() { "Card" } else { title.trim() };
    let position = if top { db.count("SELECT COALESCE(MIN(position), 1) - 1 AS p FROM board_cards WHERE list_id = ?", args![list])? } else { next_position(db, list)? };
    let mut card = row! { "list_id": list, "title": title, "position": position };
    if let Some(project) = info.link("project_id") {
        let done = i64::from(info.b("is_done"));
        let task = tasks::create(db, &row! { "project_id": project, "title": title, "completed": done })?;
        card.insert("task_id".into(), task.id().into());
        card.insert("done".into(), done.into());
    }
    get_card(db, insert(db, "board_cards", &card)?)
}

pub fn get_card(db: &Db, id: i64) -> Res<Row> {
    Ok(card_out(db.get(&format!("{CARDS} WHERE c.id = ?"), args![id])?.ok_or("Card not found")?))
}

pub fn edit_card(db: &Db, id: i64, data: &Row) -> Res<Row> {
    let current = one(db, "board_cards", "Card", id)?;
    let mut values = only(data, &["title", "description", "labels", "checklist", "due_date", "cover", "client_id", "done"]);
    values.retain(|k, v| !v.is_null() || matches!(k.as_str(), "due_date" | "cover" | "client_id"));
    for (k, v) in &mut values {
        *v = match k.as_str() {
            "labels" | "checklist" => v.to_string().into(),
            "due_date" | "cover" | "client_id" => or_null(v),
            "done" => flag(v),
            _ => continue,
        };
    }
    update(db, "board_cards", id, &values)?;
    if let Some(task) = current.link("task_id") {
        update(db, "tasks", task, &only(&values, &["title", "description", "due_date"]))?;
        if let Some(done) = values.get("done").map(truthy).filter(|d| *d != current.b("done")) {
            tasks::set_completed(db, task, done)?;
            sync(db, one(db, "board_lists", "List", current.i("list_id"))?.i("board_id"))?;
        }
    }
    get_card(db, id)
}

pub fn delete_card(db: &Db, id: i64) -> Res<()> {
    let card = one(db, "board_cards", "Card", id)?;
    db.run("DELETE FROM board_cards WHERE id = ?", args![id])?;
    if let Some(t) = card.link("task_id").map(|t| one(db, "tasks", "Task", t)).and_then(Result::ok) {
        db.run("DELETE FROM tasks WHERE id = ?", args![t.id()])?;
        projects::refresh_status(db, t.i("project_id"), false)?;
    }
    Ok(())
}

