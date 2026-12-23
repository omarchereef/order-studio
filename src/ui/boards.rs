//! Boards: all of them, one with its lists and cards, a card in full, and the window to edit a board.
use std::collections::HashMap;

use dioxus_native::prelude::*;
use serde_json::{Value, json};

use super::collection::*;
use super::ctx::*;
use super::drag::{Marquee, Movable, moving, real_click};
use super::fmt;
use super::kit::*;
use super::projects::has_text;
use crate::store;
use crate::value::{Get, Row, percent};
use crate::{row, tr};

const COLORS: [(&str, &str); 7] = [
    ("indigo", "from-[#4f46e5] to-[#3525cd]"), ("violet", "from-[#a855f7] to-[#6d28d9]"), ("sky", "from-[#38bdf8] to-[#2563eb]"), ("emerald", "from-[#34d399] to-[#0f766e]"),
    ("amber", "from-[#fbbf24] to-[#ea580c]"), ("rose", "from-[#fb7185] to-[#be123c]"), ("slate", "from-[#64748b] to-[#1e293b]"),
];
pub fn gradient(color: &str) -> &'static str {
    COLORS.iter().find(|c| c.0 == color).unwrap_or(&COLORS[0]).1
}
const LABELS: [(&str, &str); 8] = [
    ("green", "bg-[#22a06b]"), ("yellow", "bg-[#d9a400]"), ("orange", "bg-[#e56910]"), ("red", "bg-[#e2483d]"),
    ("purple", "bg-[#8f7ee7]"), ("blue", "bg-[#4c7cf0]"), ("sky", "bg-[#2898bd]"), ("pink", "bg-[#d75ba8]"),
];
fn label_color(name: &str) -> &'static str {
    LABELS.iter().find(|l| l.0 == name).map_or("", |l| l.1)
}
const STARTS: [(&str, &[&str]); 3] = [("basic", &["toDo", "doing", "done"]), ("creative", &["ideas", "brief", "inProduction", "clientReview", "delivered"]), ("empty", &[])];

/// The cover of the project, when the board uses it
fn cover(b: &Row) -> Option<String> {
    (b.b("project_cover") && b.n("use_cover") != 0.0).then(|| b.s("project_cover").to_owned())
}
fn delete_board(b: &R) {
    let id = b.id();
    ask_delete(t("deleteBoard"), tr!("deleteBoardMsg", name = b.s("title")), move || if write(|db| store::boards::delete(db, id)).is_some() {
        toast(t("deleted"));
        if route() == format!("/boards/{id}") { go("/boards") }
    });
}
fn star(b: &Row) {
    let (id, on) = (b.id(), b.b("starred"));
    write(|db| store::boards::edit(db, id, &row! { "starred": !on }));
}

/* ── All boards ─────────────────────────────────────── */

#[component]
fn Tile(b: R, sel: Selection) -> Element {
    let (id, project) = (b.id(), b.link("project_id"));
    let done = percent(b.i("done_count") as usize, b.i("card_count") as usize);
    let starred = b.b("starred");
    let corner = "w-8 h-8 rounded-lg grid place-items-center text-white/80 hover:text-white hover:bg-white/20 opacity-0 group-hover:opacity-100 transition-opacity";
    let (e, d, s, m) = (b.clone(), b.clone(), b.clone(), b.clone());
    let show = move |e: &MouseEvent| {
        let (s, ed, d) = (m.clone(), m.clone(), m.clone());
        let mut out = vec![Item::Header(m.s("title").into()), item("external-link", t("open"), move || go(format!("/boards/{id}"))), item("star", t(if starred { "unstar" } else { "star" }), move || star(&s)), item("pencil", t("edit"), move || edit("board", &ed))];
        if let Some(p) = project { out.push(item("briefcase", t("openProject"), move || go(format!("/projects/{p}")))) }
        out.extend([Item::Sep, item_danger("trash-2", t("delete"), move || delete_board(&d))]);
        menu(e, out);
    };
    rsx! {
        Movable { kind: "board", id, fixed: true, class: "rise", oncontextmenu: move |e| show(&e),
            div { onclick: move |e| if !sel.clicked(id, &e) { go(format!("/boards/{id}")) },
                class: "group relative rounded-3xl overflow-hidden cursor-pointer bg-card shadow-soft dark:ring-1 dark:ring-line/60 transition-all duration-300 hover:-translate-y-1 hover:shadow-lift", class: if sel.pick(id) == Pick::Yes { "ring-2 ring-brand" },
                div { class: "relative h-28 bg-gradient-to-br p-4 flex flex-col justify-between {gradient(b.s(\"color\"))}",
                    if let Some(url) = cover(&b) { Picture { url, width: 640, class: "absolute inset-0 w-full h-full object-cover" } div { class: "absolute inset-0 bg-gradient-to-t from-black/60 via-black/10 to-transparent" } }
                    div { class: "absolute inset-0 opacity-30", style: "background-image:radial-gradient(circle at 80% -20%, white, transparent 55%)" }
                    div { class: "relative flex justify-end gap-1",
                        button { class: corner, onclick: move |ev| { ev.stop_propagation(); edit("board", &e) }, Icon { n: "pencil", s: 14.0 } }
                        button { class: corner, onclick: move |ev| { ev.stop_propagation(); delete_board(&d) }, Icon { n: "trash-2", s: 14.0 } }
                        button { class: if starred { "w-8 h-8 rounded-lg grid place-items-center hover:bg-white/20 transition-all text-amber-200" } else { corner }, onclick: move |ev| { ev.stop_propagation(); star(&s) }, Icon { n: "star", fill: starred } }
                    }
                    h3 { class: "relative font-display text-xl font-extrabold text-white tracking-tight truncate", {b.s("title").to_owned()} }
                }
                div { class: "p-4",
                    if project.is_some() { p { class: "text-xs text-ink-2 flex items-center gap-1.5 truncate", Icon { n: "briefcase", s: 13.0, class: "text-brand-ink shrink-0" } {b.s("project_title").to_owned()} } } else { p { class: "text-xs text-ink-3", {t("noProject")} } }
                    div { class: "flex items-center justify-between text-[11px] text-ink-3 mt-3 mb-1.5", span { {tr!("nLists", n = b.i("list_count"))} " · " {tr!("nCards", n = b.i("card_count"))} } span { class: "font-bold text-ink-2", "{done}%" } }
                    Progress { value: done as f64, height: "h-1" }
                    p { class: "text-[11px] text-ink-3 mt-3", {tr!("updatedOn", d = fmt::date(b.s("updated_at")))} }
                }
            }
        }
    }
}

#[component]
pub fn Boards() -> Element {
    let mut search = use_signal(String::new);
    let sel = use_selection();
    let all = boards();
    let q = search.read().to_lowercase();
    let visible: Vec<R> = all.iter().filter(|b| has_text(b, &["title", "project_title", "description"], &q)).cloned().collect();
    let ids: Vec<i64> = visible.iter().map(|b| b.id()).collect();
    let (starred, rest): (Vec<R>, Vec<R>) = visible.into_iter().partition(|b| b.b("starred"));
    let grid = "grid grid-cols-2 lg:grid-cols-3 2xl:grid-cols-4 gap-5";
    rsx! {
        Page {
            PageHeader { eyebrow: t("planning"), title: t("boards"), subtitle: t("boardsSub"),
                actions: rsx! { SelectButton { sel } button { class: "btn btn-primary h-11", onclick: move |_| create("board"), Icon { n: "plus", s: 18.0 } {t("newBoard")} } } }
            if all.len() > 3 { SearchInput { value: search(), onchange: move |v| search.set(v), placeholder: t("searchBoards"), class: "max-w-md mb-7" } }
            if all.is_empty() {
                Empty { icon: "kanban", title: t("noBoardsYet"), text: t("noBoardsText"), action: rsx! { button { class: "btn btn-primary", onclick: move |_| create("board"), Icon { n: "plus" } {t("newBoard")} } } }
            } else {
                Marquee { kind: "board", class: "min-h-[50vh]", onselect: move |x| sel.boxed(x),
                    if !starred.is_empty() {
                        p { class: "kicker mb-3 flex items-center gap-2", Icon { n: "star", s: 12.0 } {t("starred")} }
                        div { class: "mb-9 {grid}", for b in starred { Tile { key: "{b.id()}", b, sel } } }
                        p { class: "kicker mb-3", {t("allBoards")} }
                    }
                    div { class: grid,
                        for b in rest { Tile { key: "{b.id()}", b, sel } }
                        button { onclick: move |_| create("board"), class: "rise min-h-[230px] rounded-3xl flex flex-col items-center justify-center gap-3 text-ink-3 hover:text-brand-ink hover:bg-brand-soft/40 transition-all border-2 border-dashed border-line",
                            span { class: "w-12 h-12 rounded-2xl bg-card shadow-soft grid place-items-center", Icon { n: "plus", s: 22.0 } } span { class: "font-semibold text-sm", {t("newBoard")} } }
                    }
                }
            }
        }
        SelectionBar { sel, all: ids, ondelete: move |ids: Vec<i64>| ask_delete(tr!("deleteNBoards", n = ids.len()), t("cannotUndo"), move || if write(|db| ids.iter().try_for_each(|id| store::boards::delete(db, *id))).is_some() { sel.exit(); toast(t("deleted")); }) }
    }
}

/* ── One board ──────────────────────────────────────── */

/// The lists in order, each with its cards in order.
type Order = Vec<(i64, Vec<i64>)>;

/// Put a card where another one is, or at the end of a list.
fn put_card(order: &mut Order, card: i64, list: i64, before: Option<i64>) {
    let Some(to) = order.iter().position(|l| l.0 == list) else { return };
    let from = order[to].1.iter().position(|c| *c == card);
    if before.is_none() && from.is_some() { return; }
    let at = before.and_then(|b| order[to].1.iter().position(|c| *c == b));
    for l in order.iter_mut() { l.1.retain(|c| *c != card) }
    let cards = &mut order[to].1;
    cards.insert(at.unwrap_or(cards.len()).min(cards.len()), card);
}
fn put_list(order: &mut Order, list: i64, onto: i64) {
    if let (Some(from), Some(to)) = (order.iter().position(|l| l.0 == list), order.iter().position(|l| l.0 == onto)) {
        let l = order.remove(from);
        order.insert(to, l);
    }
}
/// Save what was moved. Tasks that entered or left the done list follow.
fn arrange(board: &R, was: &Order, now: &Order) {
    if was == now { return; }
    let id = board.id();
    if let Some(errors) = write(|db| store::boards::arrange(db, id, now)) {
        if let Some(e) = errors.first() { return toast_error(e.clone()); }
        let done: Vec<i64> = children(board, "lists").iter().filter(|l| l.b("is_done")).map(|l| l.id()).collect();
        let inside = |o: &Order| { let mut c: Vec<i64> = o.iter().filter(|l| done.contains(&l.0)).flat_map(|l| l.1.clone()).collect(); c.sort_unstable(); c };
        if board.link("project_id").is_some() && inside(was) != inside(now) { toast(t("tasksSynced")) }
    }
}
fn patch(card: i64, data: Row) {
    write(|db| store::boards::edit_card(db, card, &data));
}
fn delete_card(c: &R) {
    let id = c.id();
    let text = if c.b("task_id") { format!("{} — {}", c.s("title"), t("deleteCardTask")) } else { c.s("title").into() };
    ask_delete(t("deleteCard"), text, move || { write(|db| store::boards::delete_card(db, id)); });
}
fn due_tone(c: &Row) -> &'static str {
    match fmt::days_until(c.s("due_date")) { _ if c.b("done") => "bg-ok/15 text-ok", Some(d) if d < 0 => "bg-bad/15 text-bad", Some(0 | 1) => "bg-warn/15 text-warn", _ => "" }
}

#[component]
fn CardFace(c: R, onopen: EventHandler<()>) -> Element {
    let (id, done) = (c.id(), c.b("done"));
    let (labels, checks) = (children(&c, "labels"), children(&c, "checklist"));
    let ticked = checks.iter().filter(|x| x.b("done")).count();
    let task = c.b("task_id") && c.b("task_priority");
    rsx! {
        div { onclick: move |_| onopen.call(()), class: "group relative rounded-2xl bg-card cursor-pointer select-none overflow-hidden ring-1 ring-line/60 transition-[box-shadow,transform] duration-150 shadow-[0_1px_2px_rgb(var(--shadow)/.08)] hover:ring-brand/40 hover:shadow-soft",
            if c.b("cover") { div { class: "h-8 {label_color(c.s(\"cover\"))}" } }
            div { class: "p-3",
                if !labels.is_empty() { div { class: "flex flex-wrap gap-1 mb-2", for l in labels { span { key: "{l.s(\"color\")}", class: "h-[18px] min-w-[36px] px-2 rounded-full text-[10px] font-bold text-white flex items-center {label_color(l.s(\"color\"))}", {l.s("text").to_owned()} } } } }
                div { class: "flex items-start gap-2",
                    button { onpointerdown: move |e| e.stop_propagation(), onclick: move |e| { e.stop_propagation(); patch(id, row! { "done": !done }) },
                        class: "shrink-0 mt-[1px] w-[18px] h-[18px] rounded-full grid place-items-center transition-all", class: if done { "bg-ok text-white" } else { "ring-[1.5px] ring-ink-3/60 opacity-0 group-hover:opacity-100 -ms-[26px] group-hover:ms-0" }, if done { Icon { n: "check", s: 11.0, w: 3.0 } } }
                    p { dir: "auto", class: "text-sm font-medium leading-snug break-words min-w-0 flex-1", class: if done { "text-ink-3 line-through" } else { "text-ink" }, {c.s("title").to_owned()} }
                }
                if c.b("due_date") || c.b("description") || !checks.is_empty() || c.b("client_id") || task {
                    div { class: "flex items-center flex-wrap gap-x-2.5 gap-y-1.5 mt-2.5 text-[11px] text-ink-3",
                        if c.b("due_date") { span { class: "inline-flex items-center gap-1 h-5 px-1.5 rounded-md font-semibold {due_tone(&c)}", Icon { n: "calendar-days", s: 11.0 } {fmt::date_short(c.s("due_date"))} } }
                        if task { span { title: t("linkedTask"), class: "inline-flex items-center gap-1 h-5 px-1.5 rounded-md text-[10px] font-bold uppercase tracking-[0.06em] {pill(tone_of(c.s(\"task_priority\")))}", Icon { n: "list-todo", s: 11.0 } {t(&c.s("task_priority").to_lowercase())} } }
                        if c.b("description") { Icon { n: "align-left", s: 13.0 } }
                        if !checks.is_empty() { span { class: "inline-flex items-center gap-1 font-semibold", class: if ticked == checks.len() { "text-ok" }, Icon { n: "check-square", s: 12.0 } "{ticked}/{checks.len()}" } }
                        if c.b("client_id") { span { class: "ms-auto", ClientAvatar { row: c.clone(), size: 22.0 } } }
                    }
                }
            }
        }
    }
}

/// Type the title of a new card.
#[component]
fn NewCard(list: i64, onclose: EventHandler<()>) -> Element {
    let mut title = use_signal(String::new);
    let mut add = move || {
        let name = title.take();
        if !name.trim().is_empty() { write(|db| store::boards::add_card(db, list, &name, false)); }
    };
    rsx! {
        div { class: "fade-in",
            textarea { value: "{title}", placeholder: t("cardTitlePh"), class: "w-full rounded-2xl bg-card ring-1 ring-brand/40 p-3 text-sm text-ink outline-none resize-none placeholder:text-ink-3", style: "height:64px",
                onmounted: move |e| { let d = e.data(); spawn(async move { let _ = d.set_focus(true).await; }); },
                oninput: move |e| title.set(e.value()),
                onkeydown: move |e| match e.key() { Key::Named(NamedKey::Enter) if !e.modifiers().shift() => { e.prevent_default(); add(); } Key::Named(NamedKey::Escape) => onclose.call(()), _ => {} },
            }
            div { class: "flex items-center gap-1.5 mt-1.5", button { class: "btn btn-primary btn-sm", onclick: move |_| add(), {t("addCard")} } button { class: "btn btn-ghost btn-icon h-8 w-8", onclick: move |_| onclose.call(()), Icon { n: "x" } } }
        }
    }
}

#[component]
fn Column(list: R, cards: Vec<(i64, Element)>, onadded: EventHandler<i64>) -> Element {
    let (id, done, name) = (list.id(), list.b("is_done"), list.s("title").to_owned());
    let mut adding = use_signal(|| false);
    let mut editing = use_signal(|| false);
    let mut title = use_signal(String::new);
    let mut open = use_signal(|| false);
    let total = cards.len();
    let mut start = { let name = name.clone(); move || { title.set(name.clone()); editing.set(true); } };
    let mut start_menu = start.clone();
    let commit = { let name = name.clone(); use_callback(move |()| { if !editing.replace(false) { return; } let new = title.peek().trim().to_owned(); if !new.is_empty() && new != name { write(|db| store::boards::rename_list(db, id, &new)); } }) };
    let ask = move || { let name = name.clone(); ask_delete(t("deleteListQ"), tr!("deleteListMsg", name = name, n = total), move || { write(|db| store::boards::delete_list(db, id)); }) };
    rsx! {
        div { class: "w-[290px] max-h-full flex flex-col rounded-[22px] bg-soft/90 dark:bg-[#11161d] ring-1", class: if done { "ring-ok/35" } else { "ring-line/50" },
            div { class: "flex items-center gap-2 px-3.5 pt-3 pb-2 cursor-grab",
                if editing() { div { class: "flex-1 min-w-0", onpointerdown: move |e| e.stop_propagation(), TextBox { value: title(), focus: true, onchange: move |v| title.set(v), onenter: commit, onblur: commit, class: "w-full h-8 px-2 rounded-lg bg-card ring-2 ring-brand/40 text-sm font-bold text-ink outline-none" } } }
                else { h3 { onclick: move |_| if real_click() { start() }, class: "flex-1 min-w-0 font-display font-bold text-[15px] text-ink cursor-text flex items-center gap-1.5", if done { Icon { n: "check-circle-2", s: 15.0, class: "text-ok shrink-0" } } span { class: "truncate", {list.s("title").to_owned()} } } }
                span { class: "text-[11px] font-bold text-ink-3 bg-raised rounded-md px-1.5 py-0.5", "{total}" }
                span { onpointerdown: move |e| e.stop_propagation(),
                    Popover { open, width: 210.0, end: true, trigger: rsx! { button { class: "w-7 h-7 rounded-lg grid place-items-center text-ink-3 hover:text-ink hover:bg-raised", Icon { n: "more-horizontal" } } },
                        MenuItem { icon: "plus", onclick: move |_| { open.set(false); adding.set(true); }, {t("addCard")} }
                        MenuItem { icon: "arrow-up-to-line", onclick: move |_| { open.set(false); if let Some(c) = write(|db| store::boards::add_card(db, id, &t("newCard"), true)) { onadded.call(c.id()) } }, {t("addCardTop")} }
                        MenuItem { icon: "pencil", onclick: move |_| { open.set(false); start_menu(); }, {t("renameList")} }
                        MenuItem { icon: "check-circle-2", active: done, onclick: move |_| { open.set(false); write(|db| store::boards::set_done_list(db, id, !done)); }, {t("markDoneList")} }
                        MenuSep {}
                        MenuItem { icon: "trash-2", danger: true, onclick: move |_| { open.set(false); ask(); }, {t("deleteList")} }
                    }
                }
            }
            div { class: "flex-1 min-h-[12px] overflow-y-auto px-2.5 pb-1 space-y-2", onpointerdown: move |e| e.stop_propagation(), for (id, card) in cards { Fragment { key: "{id}", {card} } } }
            div { class: "p-2.5 pt-1.5", onpointerdown: move |e| e.stop_propagation(),
                if adding() { NewCard { list: id, onclose: move |()| adding.set(false) } } else {
                    button { onclick: move |_| adding.set(true), class: "w-full h-9 flex items-center gap-2 px-2.5 rounded-xl text-sm font-medium text-ink-2 hover:bg-raised hover:text-ink transition-colors", Icon { n: "plus" } {t("addCard")} }
                }
            }
        }
    }
}

#[component]
fn NewList(board: i64) -> Element {
    let mut open = use_signal(|| false);
    let mut title = use_signal(String::new);
    let add = use_callback(move |()| { let name = title.take(); if !name.trim().is_empty() { write(|db| store::boards::add_list(db, board, &name)); } });
    if !open() {
        return rsx! { button { onclick: move |_| open.set(true), class: "shrink-0 w-[290px] h-12 flex items-center gap-2 px-4 rounded-[22px] bg-card/60 dark:bg-card/40 ring-1 ring-line/50 text-sm font-semibold text-ink-2 hover:bg-card hover:text-ink transition-colors", Icon { n: "plus", s: 17.0 } {t("addList")} } };
    }
    rsx! {
        div { class: "shrink-0 w-[290px] p-2.5 rounded-[22px] bg-soft ring-1 ring-line/50 fade-in",
            OnEscape { then: move |()| open.set(false) }
            TextBox { value: title(), focus: true, onchange: move |v| title.set(v), onenter: add, placeholder: t("listTitlePh"), class: "w-full h-10 px-3 rounded-xl bg-card ring-1 ring-brand/40 text-sm font-semibold text-ink outline-none" }
            div { class: "flex items-center gap-1.5 mt-2", button { class: "btn btn-primary btn-sm", onclick: move |_| add.call(()), {t("addList")} } button { class: "btn btn-ghost btn-icon h-8 w-8", onclick: move |_| open.set(false), Icon { n: "x" } } }
        }
    }
}

#[component]
pub fn BoardPage(id: i64) -> Element {
    let mut search = use_signal(String::new);
    let mut opened = use_signal(|| None::<i64>);
    let mut live = use_signal(|| None::<Order>);
    let Some(board) = read(|db| store::boards::get(db, id).map(|b| Some(R::new(b)))) else { return rsx! { Page { Empty { icon: "kanban", title: t("boardNotFound"), action: rsx! { button { class: "btn btn-primary", onclick: move |_| go("/boards"), {t("boards")} } } } } } };
    let lists = children(&board, "lists");
    let cards: HashMap<i64, R> = lists.iter().flat_map(|l| children(l, "cards")).map(|c| (c.id(), c)).collect();
    let saved: Order = lists.iter().map(|l| (l.id(), children(l, "cards").iter().map(|c| c.id()).collect())).collect();
    let dragging = moving("card").is_some() || moving("list").is_some();
    let order = if dragging { live.read().clone() } else { None }.unwrap_or_else(|| saved.clone());
    let drop_it = { let (board, saved) = (board.clone(), saved.clone()); use_callback(move |()| if let Some(now) = live.take() { arrange(&board, &saved, &now) }) };
    let change = { let order = order.clone(); use_callback(move |f: std::rc::Rc<dyn Fn(&mut Order)>| { let mut o = order.clone(); f(&mut o); live.set(Some(o)); }) };
    let q = search.read().trim().to_lowercase();
    let found = |c: &R| has_text(c, &["title", "description"], &q) || children(c, "labels").iter().any(|l| l.s("text").to_lowercase().contains(&q));

    let card_menu = { let (lists, order, board) = (lists.clone(), order.clone(), board.clone()); std::rc::Rc::new(move |e: &MouseEvent, c: &R, list: i64| {
        let (id, done, d) = (c.id(), c.b("done"), c.clone());
        let mut out = vec![Item::Header(c.s("title").into()), item("maximize-2", t("open"), move || opened.clone().set(Some(id))), item("check", t(if done { "markNotDone" } else { "markDone" }), move || patch(id, row! { "done": !done }))];
        if let Some(task) = c.link("task_id") { out.push(item("list-todo", t("openTask"), move || go(format!("/tasks/{task}")))) }
        out.extend([Item::Sep, Item::Header(t("moveTo"))]);
        for l in lists.iter().filter(|l| l.id() != list) {
            let (to, order, board) = (l.id(), order.clone(), board.clone());
            out.push(item(if l.b("is_done") { "check-circle-2" } else { "arrow-right-left" }, l.s("title"), move || { let mut now = order.clone(); put_card(&mut now, id, to, None); arrange(&board, &order, &now); }));
        }
        out.extend([Item::Sep, item_danger("trash-2", t("delete"), move || delete_card(&d))]);
        menu(e, out);
    }) };
    let columns: Vec<(R, Vec<(i64, Element)>)> = order.iter().filter_map(|(id, ids)| Some((lists.iter().find(|l| l.id() == *id)?.clone(), ids))).map(|(l, ids)| {
        let list = l.id();
        let faces = ids.iter().filter_map(|i| cards.get(i)).filter(|c| found(c)).map(|c| {
            let (id, c, m, card_menu) = (c.id(), c.clone(), c.clone(), card_menu.clone());
            (id, rsx! {
                Movable { kind: "card", id, fixed: !q.is_empty(), ondrop: drop_it, onover: move |other| change.call(std::rc::Rc::new(move |o| put_card(o, other, list, Some(id)))), oncontextmenu: move |e| card_menu(&e, &m, list),
                    CardFace { c, onopen: move |()| if real_click() { opened.set(Some(id)) } }
                }
            })
        }).collect();
        (l, faces)
    }).collect();
    let picture = cover(&board);
    let color = gradient(board.s("color"));
    let (s, e, d) = (board.clone(), board.clone(), board.clone());
    let starred = board.b("starred");
    let card = opened().and_then(|i| cards.get(&i).cloned());
    let in_list = card.as_ref().and_then(|c| lists.iter().find(|l| l.id() == c.i("list_id"))).map(|l| l.s("title").to_owned()).unwrap_or_default();
    rsx! {
        div { class: "flex flex-col", style: "height:{WINDOW.read().1 - 112.0}px",
            div { class: "relative shrink-0 px-10 py-5",
                if let Some(url) = picture.clone() { Picture { url, width: 1600, class: "absolute left-0 right-0 top-0 h-44 w-full object-cover opacity-40 dark:opacity-30 pointer-events-none" } }
                else { div { class: "absolute inset-x-0 top-0 h-40 opacity-[.13] dark:opacity-25 bg-gradient-to-b pointer-events-none {color}" } }
                div { class: "absolute inset-x-0 top-0 h-44 bg-gradient-to-b from-transparent to-canvas pointer-events-none" }
                div { class: "relative flex items-center gap-3",
                    button { class: "btn btn-ghost btn-icon h-10 w-10", onclick: move |_| go("/boards"), Icon { n: "arrow-left", s: 18.0, class: "rtl:-scale-x-100" } }
                    if let Some(url) = picture { Picture { url, width: 96, class: "w-10 h-10 rounded-xl object-cover shadow-soft" } } else { div { class: "w-10 h-10 rounded-xl bg-gradient-to-br grid place-items-center text-white shadow-soft {color}", Icon { n: "kanban", s: 18.0 } } }
                    div { class: "min-w-0",
                        h1 { class: "font-display text-[1.7rem] font-extrabold tracking-[-0.03em] text-ink truncate leading-tight", {board.s("title").to_owned()} }
                        div { class: "text-xs text-ink-3 flex items-center gap-2",
                            span { {tr!("nLists", n = lists.len())} " · " {tr!("nCards", n = cards.len())} }
                            if let Some(p) = board.link("project_id") {
                                Link { to: format!("/projects/{p}"), class: "inline-flex items-center gap-1 text-brand-ink font-semibold hover:underline", Icon { n: "briefcase", s: 12.0 } {board.s("project_title").to_owned()} }
                                span { title: t("syncedHint"), class: "inline-flex items-center gap-1 h-5 px-2 rounded-full bg-ok/10 text-ok font-semibold", Icon { n: "refresh-cw", s: 10.0 } {t("syncedTasks")} }
                            }
                        }
                    }
                    button { onclick: move |_| star(&s), class: "btn btn-icon h-9 w-9", class: if starred { "text-warn" } else { "btn-ghost" }, Icon { n: "star", s: 17.0, fill: starred } }
                    div { class: "ms-auto flex items-center gap-2",
                        SearchInput { value: search(), onchange: move |v| search.set(v), placeholder: t("filterCards"), class: "w-56" }
                        button { class: "btn btn-soft h-10", onclick: move |_| edit("board", &e), Icon { n: "pencil", s: 15.0 } {t("edit")} }
                        button { class: "btn btn-danger btn-icon h-10 w-10", onclick: move |_| delete_board(&d), Icon { n: "trash-2" } }
                    }
                }
            }
            div { class: "relative flex-1 min-h-0 overflow-x-auto overflow-y-hidden px-10 pb-6",
                div { class: "h-full flex items-start gap-4",
                    for (l, cards) in columns {
                        {
                            let id = l.id();
                            rsx! {
                                div { key: "{id}", class: "shrink-0 max-h-full", onpointerenter: move |_| if let Some(card) = moving("card") { change.call(std::rc::Rc::new(move |o| put_card(o, card, id, None))) },
                                    Movable { kind: "list", id, fixed: !q.is_empty(), class: "max-h-full flex", ondrop: drop_it, onover: move |other| change.call(std::rc::Rc::new(move |o| put_list(o, other, id))),
                                        Column { list: l, cards, onadded: move |id| opened.set(Some(id)) }
                                    }
                                }
                            }
                        }
                    }
                    if q.is_empty() { NewList { board: id } }
                }
            }
        }
        if let Some(c) = card { CardModal { key: "{c.id()}", c, list: in_list, onclose: move |()| opened.set(None) } }
    }
}

/* ── A card in full ─────────────────────────────────── */

#[component]
fn Part(icon: &'static str, title: String, right: Option<Element>, children: Element) -> Element {
    rsx! { div { div { class: "flex items-center gap-2.5 mb-2.5", Icon { n: icon, s: 17.0, class: "text-ink-2" } h4 { class: "font-display font-bold text-ink flex-1", "{title}" } {right} } div { class: "ps-[27px]", {children} } } }
}

/// The name of a label; it is saved when the box is left.
#[component]
fn LabelName(text: String, color: &'static str, onsave: EventHandler<String>) -> Element {
    let mut v = use_signal(|| text.clone());
    let save = use_callback(move |()| if *v.peek() != text { onsave.call(v()) });
    rsx! { TextBox { value: v(), onchange: move |x| v.set(x), onenter: save, onblur: save, placeholder: t("labelName"), class: "flex-1 min-w-0 h-8 px-2.5 rounded-lg text-xs font-bold text-white outline-none {color}" } }
}

#[component]
fn CardModal(c: R, list: String, onclose: EventHandler<()>) -> Element {
    let (id, done) = (c.id(), c.b("done"));
    let form = use_form(|| row! { "title": c.s("title"), "description": c.s("description"), "item": "" });
    let (labels_open, mut cover_open) = (use_signal(|| false), use_signal(|| false));
    let (labels, checks) = (children(&c, "labels"), children(&c, "checklist"));
    let ticked = checks.iter().filter(|x| x.b("done")).count();
    let save_text = { let c = c.clone(); use_callback(move |()| {
        let (title, text) = (form.text("title").trim().to_owned(), form.text("description"));
        let mut data = Row::new();
        if !title.is_empty() && title != c.s("title") { data.insert("title".into(), title.into()); }
        if text != c.s("description") { data.insert("description".into(), text.into()); }
        if !data.is_empty() { patch(id, data) }
    }) };
    let close = move |()| { save_text.call(()); onclose.call(()); };
    let set_labels = move |l: Vec<Value>| patch(id, row! { "labels": l });
    let set_checks = move |l: Vec<Value>| patch(id, row! { "checklist": l });
    let as_json = |l: &[R]| l.iter().map(|x| Value::Object((**x).clone())).collect::<Vec<_>>();
    let (label_rows, check_rows) = (as_json(&labels), as_json(&checks));
    let add_item = { let rows = check_rows.clone(); move || {
        let text = form.text("item").trim().to_owned();
        if text.is_empty() { return; }
        let mut rows = rows.clone();
        rows.push(json!({ "id": crate::value::now_ms(), "text": text, "done": false }));
        set_checks(rows);
        form.set("item", "");
    } };
    let add_enter = add_item.clone();
    let side = "btn btn-soft w-full justify-start";
    let mut people = vec![choice("", t("noClient"))];
    people.extend(client_choices());
    let d = c.clone();
    let done_now = move |_: MouseEvent| patch(id, row! { "done": !done });
    rsx! {
        Modal { size: "lg", onclose: close,
            button { onclick: move |_| close(()), class: "absolute top-4 end-4 z-10 w-9 h-9 rounded-xl grid place-items-center bg-card/80 text-ink-2 hover:text-ink hover:bg-raised", Icon { n: "x", s: 18.0 } }
            if c.b("cover") { div { class: "h-24 -mx-8 rounded-t-3xl {label_color(c.s(\"cover\"))}" } }
            div { class: "pt-6 grid grid-cols-[minmax(0,1fr)_200px] gap-7",
                div { class: "space-y-7 min-w-0",
                    div { class: "flex items-start gap-3",
                        button { onclick: done_now, class: "mt-1.5 w-6 h-6 rounded-full grid place-items-center shrink-0 transition-all", class: if done { "bg-ok text-white" } else { "ring-2 ring-ink-3/50 hover:ring-ok" }, if done { Icon { n: "check", s: 14.0, w: 3.0 } } }
                        div { class: "flex-1 min-w-0 pe-8",
                            TextBox { value: form.text("title"), onchange: move |v: String| form.set("title", v), onenter: save_text, onblur: save_text, class: if done { "w-full bg-transparent font-display text-2xl font-extrabold tracking-tight outline-none text-ink-3 line-through" } else { "w-full bg-transparent font-display text-2xl font-extrabold tracking-tight outline-none text-ink" } }
                            p { class: "text-sm text-ink-3 mt-0.5", {t("inList")} " " b { class: "text-ink-2", "{list}" } }
                        }
                    }
                    if !labels.is_empty() || c.b("due_date") || c.b("client_id") {
                        div { class: "flex flex-wrap gap-6",
                            if !labels.is_empty() { div { p { class: "kicker mb-1.5", {t("labels")} } div { class: "flex flex-wrap gap-1.5", for l in &labels { span { key: "{l.s(\"color\")}", class: "h-8 min-w-[48px] px-3 rounded-lg text-xs font-bold text-white flex items-center {label_color(l.s(\"color\"))}", {l.s("text").to_owned()} } } } } }
                            if c.b("due_date") { div { p { class: "kicker mb-1.5", {t("dueDate")} } span { class: "h-8 px-3 rounded-lg text-sm font-semibold inline-flex items-center gap-2", class: if due_tone(&c).is_empty() { "bg-soft text-ink" } else { "{due_tone(&c)}" }, Icon { n: "calendar-days", s: 14.0 } {fmt::date(c.s("due_date"))} if done { " · " {t("done")} } else if fmt::days_until(c.s("due_date")).is_some_and(|d| d < 0) { " · " {t("overdue")} } } } }
                            if c.b("client_id") { div { p { class: "kicker mb-1.5", {t("client")} } span { class: "h-8 ps-1 pe-3 rounded-lg bg-soft text-sm font-semibold text-ink inline-flex items-center gap-2", ClientAvatar { row: c.clone(), size: 24.0 } {c.s("client_name").to_owned()} } } }
                        }
                    }
                    Part { icon: "align-left", title: t("description"), textarea { class: "field w-full", style: "height:140px", value: form.text("description"), placeholder: t("cardDescPh"), oninput: move |e| form.set("description", e.value()), onblur: move |_| save_text.call(()) } }
                    Part { icon: "check-square", title: t("checklist"), right: (!checks.is_empty()).then(|| rsx! { span { class: "text-xs font-bold text-ink-3", "{percent(ticked, checks.len())}%" } }),
                        if !checks.is_empty() { Progress { value: percent(ticked, checks.len()) as f64, bar: if ticked == checks.len() { "bg-ok" } else { "" }, class: "mb-3" } }
                        div { class: "space-y-1",
                            for (i, it) in checks.iter().enumerate() {
                                {
                                    let on = it.b("done");
                                    let (mut flipped, mut without) = (check_rows.clone(), check_rows.clone());
                                    flipped[i]["done"] = (!on).into();
                                    without.remove(i);
                                    rsx! {
                                        div { key: "{it.v(\"id\")}", class: "group flex items-center gap-3 px-2 py-1.5 -mx-2 rounded-xl hover:bg-soft",
                                            button { onclick: move |_| set_checks(flipped.clone()), class: "w-5 h-5 rounded-md grid place-items-center shrink-0", class: if on { "bg-ok text-white" } else { "ring-2 ring-ink-3/40" }, if on { Icon { n: "check", s: 12.0, w: 3.0 } } }
                                            span { dir: "auto", class: "flex-1 text-sm", class: if on { "line-through text-ink-3" } else { "text-ink" }, {it.s("text").to_owned()} }
                                            button { onclick: move |_| set_checks(without.clone()), class: "opacity-0 group-hover:opacity-100 text-ink-3 hover:text-bad", Icon { n: "x", s: 15.0 } }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "flex gap-2 mt-2", Input { form, name: "item", placeholder: t("addItemPh"), class: "h-10", onenter: move |()| add_enter() } button { class: "btn btn-soft h-10", onclick: move |_| add_item(), Icon { n: "plus", s: 15.0 } {t("add")} } }
                    }
                }
                div { class: "space-y-2",
                    p { class: "kicker mb-2", {t("addToCard")} }
                    Popover { open: labels_open, width: 250.0, end: true, wrap: "flex w-full", trigger: rsx! { button { class: side, Icon { n: "tag", s: 15.0 } {t("labels")} } },
                        div { class: "p-1.5 space-y-1.5",
                            for (name, color) in LABELS {
                                {
                                    let at = labels.iter().position(|l| l.s("color") == name);
                                    let (mut toggled, rows) = (label_rows.clone(), label_rows.clone());
                                    match at { Some(i) => { toggled.remove(i); } None => toggled.push(json!({ "color": name, "text": "" })) }
                                    let other = toggled.clone();
                                    rsx! {
                                        div { key: "{name}", class: "flex items-center gap-2",
                                            button { onclick: move |_| set_labels(toggled.clone()), class: "w-5 h-5 rounded-md grid place-items-center shrink-0", class: if at.is_some() { "bg-brand text-brand-on" } else { "ring-2 ring-ink-3/40" }, if at.is_some() { Icon { n: "check", s: 12.0, w: 3.0 } } }
                                            if let Some(i) = at { LabelName { text: labels[i].s("text"), color, onsave: move |v: String| { let mut rows = rows.clone(); rows[i]["text"] = v.into(); set_labels(rows); } } } else { button { onclick: move |_| set_labels(other.clone()), class: "flex-1 h-8 rounded-lg {color}" } }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    DateBox { value: fmt::parse_date(c.s("due_date")).map(fmt::iso).unwrap_or_default(), onchange: move |v: String| patch(id, row! { "due_date": v }), class: "!h-10 text-sm" }
                    Select { value: c.link("client_id").map(|i| i.to_string()).unwrap_or_default(), choices: people, onchange: move |v: String| patch(id, row! { "client_id": v.parse::<i64>().ok() }), class: "!h-10 text-sm" }
                    Popover { open: cover_open, width: 210.0, end: true, wrap: "flex w-full", trigger: rsx! { button { class: side, Icon { n: "paint-bucket", s: 15.0 } {t("cover")} } },
                        div { class: "p-1.5",
                            div { class: "grid grid-cols-4 gap-1.5", for (name, color) in LABELS { button { key: "{name}", onclick: move |_| { patch(id, row! { "cover": name }); cover_open.set(false); }, class: "h-9 rounded-lg {color}", class: if c.s("cover") == name { "ring-2 ring-brand" } } } }
                            if c.b("cover") { button { class: "btn btn-ghost btn-sm w-full mt-2", onclick: move |_| { patch(id, row! { "cover": null }); cover_open.set(false); }, {t("removeCover")} } }
                        }
                    }
                    div { class: "h-px bg-line/70 my-3" }
                    button { onclick: done_now, class: "btn w-full justify-start", class: if done { "bg-ok/15 text-ok" } else { "btn-soft" }, Icon { n: "check", s: 15.0 } {t(if done { "markIncomplete" } else { "markComplete" })} }
                    button { onclick: move |_| delete_card(&d), class: "btn btn-danger w-full justify-start", Icon { n: "trash-2", s: 15.0 } {t("delete")} }
                }
            }
        }
    }
}

/* ── The window to add or edit a board ──────────────── */

#[component]
pub fn BoardEditor(item: Option<R>, preset: Row) -> Element {
    let id = item.as_ref().map(|b| b.id());
    let mut start = use_signal(|| "basic");
    let form = use_form(|| {
        let mut f = row! { "title": "", "description": "", "color": "indigo", "project_id": "", "use_cover": true };
        f.extend(preset.clone());
        if let Some(b) = &item {
            for k in ["title", "description", "color", "project_id"] { if b.b(k) { f.insert(k.into(), b.v(k).clone()); } }
            f.insert("use_cover".into(), (b.n("use_cover") != 0.0).into());
        }
        f
    });
    let (title, color, uses) = (form.text("title"), form.text("color"), form.on("use_cover"));
    let picture = find(&projects(), form.text("project_id").parse().unwrap_or(0)).map(|p| p.s("image_url").to_owned()).filter(|x| !x.is_empty());
    let close = |()| close_editor();
    let save = move |()| {
        let mut data = form.all();
        if form.text("title").trim().is_empty() { return; }
        data.insert("project_id".into(), form.text("project_id").parse::<i64>().ok().into());
        match id {
            Some(id) => if write(|db| store::boards::edit(db, id, &data)).is_some() { toast(t("boardUpdated")); close_editor(); },
            None => {
                let lists: Vec<String> = STARTS.iter().find(|s| s.0 == start()).map(|s| s.1.iter().map(|k| t(k)).collect()).unwrap_or_default();
                if let Some(b) = write(|db| store::boards::create(db, &data, &lists)) { toast(t("boardCreated")); close_editor(); go(format!("/boards/{}", b.id())); }
            }
        }
    };
    let mut linked = vec![choice("", t("noProject"))];
    linked.extend(projects().iter().map(|p| Choice { sub: format!("{} · {}", p.s("client_name"), t(p.s("status"))), ..choice(p.id(), p.s("title")) }));
    rsx! {
        Modal { icon: "kanban", title: t(if id.is_some() { "editBoard" } else { "newBoard" }), subtitle: t("boardSub"), onclose: close, footer: rsx! { SaveButtons { label: t(if id.is_some() { "save" } else { "createBoard" }), oncancel: close, onsave: save } },
            div { class: "space-y-5 pt-2",
                div { class: "relative h-28 rounded-2xl bg-gradient-to-br p-4 flex items-end overflow-hidden {gradient(&color)}",
                    if let Some(url) = picture.clone().filter(|_| uses) { Picture { url, width: 900, class: "absolute inset-0 w-full h-full object-cover" } div { class: "absolute inset-0 bg-gradient-to-t from-black/60 to-transparent" } }
                    p { class: "relative font-display text-xl font-extrabold text-white truncate", if title.is_empty() { {t("boardTitlePh")} } else { "{title}" } }
                }
                if picture.is_some() {
                    button { r#type: "button", onclick: move |_| form.set("use_cover", !uses), class: "flex items-center gap-2.5 text-sm font-medium text-ink-2", span { class: "w-4 h-4 rounded grid place-items-center", class: if uses { "bg-brand text-brand-on" } else { "ring-2 ring-ink-3/40" }, if uses { Icon { n: "check", s: 11.0, w: 3.0 } } } {t("useProjectCover")} }
                }
                Field { label: format!("{} *", t("boardTitle")), Input { form, name: "title", focus: true, class: "text-base font-semibold", placeholder: t("boardTitlePh"), onenter: save } }
                Field { label: t(if picture.is_some() && uses { "colorOptional" } else { "color" }),
                    div { class: "flex flex-wrap gap-2.5", for (name, g) in COLORS { button { key: "{name}", r#type: "button", onclick: move |_| form.set("color", name), class: "w-12 h-9 rounded-xl bg-gradient-to-br grid place-items-center transition-transform hover:scale-105 {g}", class: if color == name { "ring-2 ring-brand ring-offset-2 ring-offset-card" }, if color == name { Icon { n: "check", class: "text-white" } } } } }
                }
                Field { label: t("linkedProject"), hint: t("linkedProjectHint"),
                    Select { value: form.text("project_id"), choices: linked, onchange: move |v: String| { if form.text("title").trim().is_empty() && let Some(p) = find(&projects(), v.parse().unwrap_or(0)) { form.set("title", p.s("title")) } form.set("project_id", v); } } }
                Field { label: t("description"), TextArea { form, name: "description", rows: 2 } }
                if id.is_none() {
                    Field { label: t("startWith"),
                        div { class: "grid grid-cols-3 gap-2",
                            for (name, lists) in STARTS {
                                button { key: "{name}", r#type: "button", onclick: move |_| start.set(name), class: "p-3 rounded-2xl text-start transition-all", class: if start() == name { "bg-brand-soft ring-2 ring-brand/50" } else { "bg-soft hover:bg-raised" },
                                    p { class: "text-sm font-bold text-ink", {t(&format!("tpl_{name}"))} }
                                    p { class: "text-[11px] text-ink-3 mt-0.5 line-clamp-2", if lists.is_empty() { {t("tplEmptyHint")} } else { {lists.iter().map(|k| t(k)).collect::<Vec<_>>().join(" · ")} } }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_and_lists_move() {
        let mut o: Order = vec![(1, vec![10, 11, 12]), (2, vec![20])];
        put_card(&mut o, 10, 1, Some(12));
        assert_eq!(o[0].1, [11, 12, 10], "down inside its list");
        put_card(&mut o, 10, 1, Some(11));
        assert_eq!(o[0].1, [10, 11, 12], "and up");
        put_card(&mut o, 10, 1, None);
        assert_eq!(o[0].1, [10, 11, 12], "over its own list: nothing changes");
        put_card(&mut o, 11, 2, None);
        assert_eq!(o, [(1, vec![10, 12]), (2, vec![20, 11])]);
        put_card(&mut o, 12, 2, Some(20));
        assert_eq!(o[1].1, [12, 20, 11]);
        put_list(&mut o, 1, 2);
        assert_eq!(o.iter().map(|l| l.0).collect::<Vec<_>>(), [2, 1]);
    }
}
