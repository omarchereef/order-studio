//! Projects: the collection, one project, and the window to edit one.
use std::path::PathBuf;

use dioxus_native::prelude::*;

use super::collection::*;
use super::ctx::*;
use super::drag::{FileDrop, Marquee, Movable, Sortable, moving, real_click};
use super::kit::*;
use super::lists::*;
use super::settings::BrowseButton;
use super::tasks::toggle_task;
use super::fmt;
use crate::store::{self, files};
use crate::value::{Get, Row, percent};
use crate::{row, tr};

/* ── What can be done with a project ────────────────── */

pub fn delete_project(p: &R) {
    let id = p.id();
    ask_delete(t("deleteProject"), tr!("deleteProjectMsg", name = p.s("title")), move || {
        if write(|db| store::projects::delete(db, id)).is_some() {
            toast(t("deleted"));
            if route() == format!("/projects/{id}") { go("/projects") }
        }
    });
}
pub fn set_status(id: i64, status: &str) {
    let done = write(|db| if store::projects::is_paused(status) { store::projects::set_status(db, id, status).map(|_| ()) } else { store::projects::refresh_status(db, id, true) });
    if done.is_some() { toast(tr!("statusChanged", s = t(status))) }
}
fn project_menu(p: &R, look: EventHandler<i64>, sel: Selection) -> Vec<Item> {
    let id = p.id();
    let (e, d) = (p.clone(), p.clone());
    let mut out = vec![
        Item::Header(p.s("title").into()),
        item("external-link", t("viewDetails"), move || go(format!("/projects/{id}"))),
        item("eye", t("quickView"), move || look.call(id)),
        item("pencil", t("editProject"), move || edit("project", &e)),
        Item::Sep,
        item("list-plus", t("newTask"), move || create_with("task", row! { "project_id": id })),
        item("kanban", t("newBoard"), move || create_with("board", row! { "project_id": id })),
        item("receipt-text", t("createInvoice"), move || go(format!("/invoices/new?project={id}"))),
        Item::Sep,
    ];
    if store::projects::is_paused(p.s("status")) {
        out.push(item("play-circle", t("resume"), move || set_status(id, "Active")));
    } else {
        out.push(item("pause-circle", t("postpone"), move || set_status(id, "Postponed")));
        out.push(item("x-circle", t("cancelProject"), move || set_status(id, "Canceled")));
    }
    out.extend([item("check-square", t("select"), move || sel.begin(Some(id))), Item::Sep, item_danger("trash-2", t("delete"), move || delete_project(&d))]);
    out
}

/* ── Cards ──────────────────────────────────────────── */

fn bar(p: &Row) -> &'static str {
    match p.s("status") { "Completed" => "bg-ok", "Canceled" => "bg-bad/60", "Postponed" => "bg-warn", _ => "" }
}
#[component]
fn TypeTile(kind: String, #[props(default = 44.0)] size: f64) -> Element {
    rsx! { div { style: "width:{size}px;height:{size}px", class: "rounded-2xl bg-brand-soft text-brand-ink grid place-items-center shrink-0 transition-transform duration-300 group-hover:scale-105 group-hover:-rotate-3", Icon { n: type_icon(&kind).unwrap_or("briefcase"), s: (size * 0.45).round() } } }
}
#[component]
fn Thumb(p: R) -> Element {
    rsx! { if p.b("image_url") { Picture { url: p.s("image_url"), width: 96, class: "w-11 h-11 rounded-xl object-cover shrink-0" } } else { TypeTile { kind: p.s("type") } } }
}
#[component]
fn EditDelete(p: R, #[props(default, into)] class: String) -> Element {
    let q = p.clone();
    rsx! {
        div { class: "flex items-center gap-1 {class}",
            Act { n: "pencil", size: 32.0, title: t("edit"), onclick: move |()| edit("project", &p) }
            Act { n: "trash-2", size: 32.0, danger: true, title: t("delete"), onclick: move |()| delete_project(&q) }
        }
    }
}
fn picked(pick: Pick, row: bool) -> &'static str {
    match (pick, row) {
        (Pick::Off, _) => "",
        (Pick::No, true) => "opacity-60",
        (Pick::No, false) => "opacity-60 scale-[.98]",
        (Pick::Yes, true) => "ring-2 ring-brand",
        (Pick::Yes, false) => "ring-2 ring-brand ring-offset-2 ring-offset-canvas",
    }
}

/// `view`: grid, compact or list
#[component]
pub fn ProjectCard(p: R, #[props(default = "grid".to_owned(), into)] view: String, #[props(default)] pick: Pick, onopen: EventHandler<MouseEvent>) -> Element {
    let progress = p.n("progress");
    let done = p.s("status") == "Completed";
    let price = fmt::money(p.n("price"));
    let base = "group relative cursor-pointer select-none";
    match view.as_str() {
        "compact" => rsx! {
            div { class: "{base} surface surface-hover p-4 h-full flex flex-col {picked(pick, false)}", onclick: move |e| onopen.call(e),
                div { class: "flex items-center gap-3",
                    Thumb { p: p.clone() }
                    div { class: "min-w-0 flex-1",
                        h3 { class: "font-display font-bold text-[15px] text-ink truncate group-hover:text-brand-ink transition-colors", {p.s("title").to_owned()} }
                        p { class: "text-xs text-ink-3 truncate", {p.s("client_name").to_owned()} }
                    }
                    if pick == Pick::Off { span { class: "w-2.5 h-2.5 rounded-full {dot(tone_of(p.s(\"status\")))}", title: t(p.s("status")) } } else { SelectTick { on: pick == Pick::Yes } }
                }
                Progress { value: progress, class: "mt-4", bar: bar(&p), height: "h-1" }
                div { class: "flex items-center justify-between mt-2.5 text-[11px]",
                    span { class: "text-ink-3", "{progress}% · " Due { date: p.s("deadline"), done } }
                    span { class: "font-bold text-ink", "{price}" }
                }
                if pick == Pick::Off { EditDelete { p, class: "absolute top-2 end-2 opacity-0 group-hover:opacity-100 transition-opacity glass rounded-xl" } }
            }
        },
        "list" => rsx! {
            div { class: "{base} grid grid-cols-[auto_minmax(0,2.2fr)_minmax(0,1.3fr)_minmax(0,1.2fr)_110px_100px_auto] items-center gap-4 px-4 py-3 rounded-2xl bg-card transition-all duration-200 hover:shadow-lift hover:-translate-y-px dark:hover:ring-1 dark:hover:ring-brand/30 {picked(pick, true)}",
                onclick: move |e| onopen.call(e),
                if pick == Pick::Off { Thumb { p: p.clone() } } else { SelectTick { on: pick == Pick::Yes } }
                div { class: "min-w-0",
                    p { class: "font-display font-bold text-ink truncate group-hover:text-brand-ink transition-colors", {p.s("title").to_owned()} }
                    p { class: "text-xs text-ink-3 truncate", if p.b("type") { {p.s("type").to_owned()} } else { "—" } }
                }
                div { class: "flex items-center gap-2 min-w-0", ClientAvatar { row: p.clone(), size: 24.0 } span { class: "text-[13px] text-ink-2 truncate", {p.s("client_name").to_owned()} } }
                div { class: "min-w-0",
                    div { class: "flex justify-between text-[11px] mb-1", span { class: "text-ink-3", "{p.i(\"completedTasks\")}/{p.i(\"totalTasks\")}" } span { class: "font-bold text-ink", "{progress}%" } }
                    Progress { value: progress, height: "h-1", bar: bar(&p) }
                }
                span { class: "text-xs", Due { date: p.s("deadline"), done } }
                span { class: "font-display font-bold text-sm text-ink text-end", "{price}" }
                div { class: "flex items-center gap-2 justify-end",
                    StatusBadge { value: p.s("status") }
                    if pick == Pick::Off { EditDelete { p: p.clone(), class: "opacity-0 group-hover:opacity-100 transition-opacity" } }
                }
            }
        },
        _ => rsx! {
            div { class: "{base} h-full flex flex-col surface surface-hover overflow-hidden {picked(pick, false)}", onclick: move |e| onopen.call(e),
                if p.b("image_url") {
                    div { class: "relative h-44 overflow-hidden",
                        Picture { url: p.s("image_url"), width: 640, class: "w-full h-full object-cover transition-transform duration-700 ease-out group-hover:scale-[1.06]" }
                        div { class: "absolute inset-0 bg-gradient-to-t from-black/50 via-black/0 to-black/10" }
                        div { class: "absolute top-3 start-3", StatusBadge { value: p.s("status"), class: "glass !text-ink" } }
                    }
                } else {
                    div { class: "flex items-start justify-between px-6 pt-6", TypeTile { kind: p.s("type") } if pick == Pick::Off { StatusBadge { value: p.s("status") } } }
                }
                div { class: "flex-1 flex flex-col px-6 pt-5 pb-5",
                    div { class: "flex items-center gap-2 mb-2.5", PriorityTag { value: priority(&p) } if p.b("type") { span { class: "text-[11px] text-ink-3 font-medium truncate", {p.s("type").to_owned()} } } }
                    h3 { class: "font-display text-[1.2rem] font-extrabold tracking-tight leading-snug text-ink group-hover:text-brand-ink transition-colors line-clamp-2", {p.s("title").to_owned()} }
                    if p.b("description") { p { class: "text-[13px] text-ink-2 mt-1.5 leading-relaxed line-clamp-2", {p.s("description").to_owned()} } }
                    div { class: "mt-auto pt-5",
                        div { class: "flex items-center justify-between mb-2", span { class: "kicker", {t("progress")} } span { class: "text-xs font-bold text-ink", "{progress}%" } }
                        Progress { value: progress, bar: bar(&p) }
                        div { class: "flex items-center justify-between mt-2 text-[11px] text-ink-3",
                            span { {tr!("tasksOf", a = p.i("completedTasks"), b = p.i("totalTasks"))} }
                            span { class: "flex items-center gap-1", Icon { n: "clock", s: 12.0 } Due { date: p.s("deadline"), done } }
                        }
                    }
                }
                div { class: "flex items-center gap-3 px-6 py-3.5 bg-soft/60",
                    ClientAvatar { row: p.clone(), size: 28.0 }
                    span { class: "text-[13px] font-medium text-ink-2 truncate flex-1", {p.s("client_name").to_owned()} }
                    span { class: "relative",
                        span { class: "font-display font-bold text-ink text-sm transition-all duration-200", class: if pick == Pick::Off { "group-hover:opacity-0" }, "{price}" }
                        if pick == Pick::Off { EditDelete { p: p.clone(), class: "absolute -end-1.5 -top-1.5 opacity-0 group-hover:opacity-100 transition-all duration-200" } }
                    }
                }
                if pick != Pick::Off { div { class: "absolute top-3 end-3", SelectTick { on: pick == Pick::Yes } } }
            }
        },
    }
}

/// The active project that matters most now.
#[component]
fn Spotlight(p: R, onopen: EventHandler<i64>) -> Element {
    let id = p.id();
    let progress = p.n("progress");
    let when = match fmt::days_until(p.s("deadline")) { None => t("noDeadline"), Some(0) => t("dueToday"), Some(d) if d < 0 => tr!("overdueBy", n = -d), Some(d) => tr!("dueIn", n = d) };
    rsx! {
        div { onclick: move |_| onopen.call(id), class: "transition-transform duration-300 hover:-translate-y-[3px] relative overflow-hidden rounded-3xl hero-gradient text-white p-8 cursor-pointer shadow-glow group min-h-[260px] flex flex-col transition-transform duration-300 hover:-translate-y-0.5",
            if p.b("image_url") { Picture { url: p.s("image_url"), width: 900, class: "absolute inset-0 w-full h-full object-cover opacity-25" } }
            div { class: "relative flex items-center gap-2",
                span { class: "h-6 px-2.5 rounded-full bg-white/15 text-[10px] font-bold uppercase tracking-[0.14em] flex items-center", {t("spotlight")} }
                if p.s("priority") == "High" { span { class: "h-6 px-2.5 rounded-full bg-white text-[#2a1fb0] text-[10px] font-bold uppercase tracking-[0.14em] flex items-center", {t("highPriority")} } }
            }
            h3 { class: "relative font-display text-[2.2rem] font-extrabold tracking-[-0.03em] leading-tight mt-5 max-w-xl", {p.s("title").to_owned()} }
            if p.b("description") { p { class: "relative text-white/75 mt-2 max-w-lg line-clamp-2 text-[15px]", {p.s("description").to_owned()} } }
            div { class: "relative mt-auto pt-7",
                div { class: "flex justify-between text-sm mb-2", span { class: "text-white/80", {t("projectProgress")} } span { class: "font-bold", "{progress}%" } }
                div { class: "h-2 rounded-full bg-white/15 overflow-hidden", div { class: "fill-in h-full rounded-full bg-white transition-[width] duration-500", style: "width:{progress}%" } }
                div { class: "flex items-center justify-between mt-5",
                    div { class: "flex items-center gap-2.5", ClientAvatar { row: p.clone(), size: 30.0, ring: true } span { class: "text-sm font-medium text-white/90", {p.s("client_name").to_owned()} } }
                    span { class: "flex items-center gap-1.5 text-sm text-white/85", Icon { n: "calendar-days", s: 15.0 } "{when}" Icon { n: "arrow-up-right", class: "ms-2 rtl:-scale-x-100" } }
                }
            }
        }
    }
}

/* ── The board by status ────────────────────────────── */

#[component]
fn StatusBoard(list: Vec<R>, columns: Vec<String>, onopen: EventHandler<i64>) -> Element {
    let mut over = use_signal(String::new);
    let held = moving("project");
    rsx! {
        div { class: "flex gap-5 overflow-x-auto pb-4 -mx-1 px-1",
            for status in columns {
                {
                    let cards: Vec<R> = list.iter().filter(|p| p.s("status") == status).cloned().collect();
                    let hover = held.is_some() && over() == status;
                    let s = status.clone();
                    rsx! {
                        div { key: "{status}", onpointerenter: move |_| if moving("project").is_some() { over.set(s.clone()) },
                            class: "flex-1 min-w-[270px] rounded-3xl p-3 transition-all duration-200 min-h-[300px]", class: if hover { "bg-brand-soft/70 ring-2 ring-brand/40" } else { "bg-soft/60" },
                            div { class: "flex items-center gap-2 px-2 pt-1 pb-3",
                                span { class: "w-2 h-2 rounded-full {dot(tone_of(&status))}" }
                                span { class: "font-display font-bold text-ink", {t(&status)} }
                                span { class: "text-[11px] font-bold text-ink-3 bg-raised rounded-md px-1.5 py-0.5", "{cards.len()}" }
                            }
                            div { class: "space-y-3",
                                if cards.is_empty() { div { class: "h-24 rounded-2xl grid place-items-center text-xs text-ink-3 border-2 border-dashed border-line", {t("dropHere")} } }
                                for p in cards {
                                    {
                                        let (id, was) = (p.id(), status.clone());
                                        rsx! {
                                            Movable { key: "{id}", kind: "project", id, ondrop: move |()| { let to = over.take(); if !to.is_empty() && to != was { set_status(id, &to) } },
                                                div { onclick: move |_| if real_click() { onopen.call(id) }, class: "card-in group bg-card rounded-2xl p-4 shadow-soft cursor-grab transition-shadow hover:shadow-lift dark:ring-1 dark:ring-line/60",
                                                    div { class: "flex items-center justify-between mb-2.5", PriorityTag { value: priority(&p) } if status == "Completed" { Icon { n: "check-circle-2", class: "text-ok" } } }
                                                    p { class: "font-display font-bold text-ink leading-snug", class: if status == "Completed" { "line-through" }, {p.s("title").to_owned()} }
                                                    p { class: "text-xs text-ink-3 mt-0.5 truncate", {p.s("client_name").to_owned()} }
                                                    Progress { value: p.n("progress"), class: "mt-3", height: "h-1", bar: bar(&p) }
                                                    div { class: "flex items-center justify-between mt-3 pt-3 border-t border-line/60 text-[11px]",
                                                        span { class: "flex items-center gap-1 text-ink-3", Icon { n: "clock", s: 12.0 } Due { date: p.s("deadline"), done: status == "Completed" } }
                                                        span { class: "font-bold text-ink", {fmt::money(p.n("price"))} }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/* ── The collection ─────────────────────────────────── */

/// Sort rows by one of the ways of the sort menu.
fn sort_projects(rows: &mut [R], by: &str) {
    match by {
        "alphabet" => rows.sort_by_cached_key(|p| p.s("title").to_lowercase()),
        "date" => rows.sort_by(|a, b| a.s("created_at").cmp(b.s("created_at"))),
        "deadline" => rows.sort_by_key(|p| fmt::date_key(p.s("deadline"))),
        "tasks" => rows.sort_by_key(|p| p.i("totalTasks")),
        "price" => rows.sort_by(|a, b| a.n("price").total_cmp(&b.n("price"))),
        "progress" => rows.sort_by(|a, b| a.n("progress").total_cmp(&b.n("progress"))),
        _ => {}
    }
}
pub fn grid_class(view: &str) -> &'static str {
    match view {
        "list" => "flex flex-col gap-2.5",
        "compact" => "grid grid-cols-2 lg:grid-cols-3 2xl:grid-cols-4 gap-4",
        "circle" => "grid grid-cols-4 lg:grid-cols-6 xl:grid-cols-7 gap-5",
        _ => "grid grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4 gap-5",
    }
}
pub fn has_text(r: &Row, keys: &[&str], q: &str) -> bool {
    q.is_empty() || keys.iter().any(|k| r.s(k).to_lowercase().contains(q))
}

#[component]
pub fn Projects() -> Element {
    let mut search = use_signal(String::new);
    let status = use_kept("os-projects-status", "");
    let prio = use_kept("os-projects-priority", "");
    let kind = use_kept("os-projects-type", "");
    let view = use_kept("os-projects-view", "grid");
    let sort = use_kept("os-projects-sort", "alphabet");
    let dir = use_kept("os-projects-dir", "asc");
    let layout = use_kept("os-toolbar-projects", serde_json::Value::Null);
    let config = use_kept("os-toolbar-projects-config", serde_json::Value::Null);
    let manual = use_manual(store::orders::Kind::Projects, "os-projects-custom-id");
    let sel = use_selection();
    let mut shown = use_signal(|| None::<i64>);
    let mut types_open = use_signal(|| false);
    let look = use_callback(move |id: i64| shown.set(Some(id)));

    let all = projects();
    let mut types: Vec<String> = all.iter().map(|p| p.s("type").to_owned()).filter(|x| !x.is_empty()).collect();
    types.sort();
    types.dedup();
    let (st, pr, vw) = (status.text(), prio.text(), view.text());
    let ty = Some(kind.text()).filter(|k| types.contains(k)).unwrap_or_default();

    let mut sorted: Vec<R> = all.to_vec();
    if sort.text() == "custom" { manual.sort(&mut sorted) } else {
        sort_projects(&mut sorted, &sort.text());
        if dir.text() == "desc" { sorted.reverse() }
    }
    let q = search.read().trim().to_lowercase();
    let visible: Vec<R> = sorted.iter().filter(|p| (st.is_empty() || p.s("status") == st) && (ty.is_empty() || p.s("type") == ty) && (pr.is_empty() || priority(p) == pr) && has_text(p, &["title", "client_name", "description", "type"], &q)).cloned().collect();
    let n = use_more(visible.len(), 48, format!("{q}|{st}|{ty}|{pr}|{vw}|{}|{}", sort.text(), dir.text()));
    let filtering = !(q.is_empty() && st.is_empty() && ty.is_empty() && pr.is_empty());
    let count = |s: &str| all.iter().filter(|p| p.s("status") == s).count();
    let mut active: Vec<&R> = all.iter().filter(|p| p.s("status") == "Active").collect();
    active.sort_by_key(|p| (p.s("priority") != "High", fmt::date_key(p.s("deadline"))));
    let featured = active.first().map(|p| (*p).clone());

    let tools = vec![
        tool("search", t("search"), "search", rsx! { SearchInput { value: search(), onchange: move |v| search.set(v), placeholder: t("searchProjects") } }),
        tool("status", t("statusFilter"), "list-checks", rsx! { FilterChips { all: t("all"), total: all.len(), value: st.clone(), onchange: move |v| set_filter(status, v), options: PROJECT_STATUSES.iter().map(|s| Opt { count: Some(count(s)), dot: dot(tone_of(s)), ..opt(*s, t(s)) }).collect::<Vec<_>>() } }),
        tool("priority", t("priorityFilter"), "flag", rsx! { FilterChips { all: t("anyPriority"), value: pr.clone(), onchange: move |v| set_filter(prio, v), options: PRIORITIES.iter().map(|p| Opt { dot: dot(tone_of(p)), ..opt(*p, t(&p.to_lowercase())) }).collect::<Vec<_>>() } }),
        tool("type", t("typeFilter"), "shapes", rsx! {
            Popover { open: types_open, width: 280.0,
                trigger: rsx! { button { class: "btn h-10", class: if ty.is_empty() { "btn-soft" } else { "btn-primary" }, Icon { n: type_icon(&ty).unwrap_or("shapes") } span { class: "max-w-[150px] truncate", if ty.is_empty() { {t("allTypes")} } else { "{ty}" } } } },
                MenuItem { active: ty.is_empty(), onclick: move |_| { set_filter(kind, String::new()); types_open.set(false); }, {t("allTypes")} }
                MenuLabel { {t("typesInUse")} }
                for x in types {
                    MenuItem { key: "{x}", icon: type_icon(&x).unwrap_or("shapes"), active: x == ty, right: rsx! { span { class: "text-[11px] text-ink-3", {all.iter().filter(|p| p.s("type") == x).count().to_string()} } },
                        onclick: { let x = x.clone(); move |_| { set_filter(kind, x.clone()); types_open.set(false); } }, "{x}" }
                }
            }
        }),
        tool("sort", t("sortOptions"), "arrow-down-up", rsx! {
            SortMenu { sort, dir, manual, options: vec![
                ("alphabet", t("sortAlphabet"), "arrow-down-az"), ("date", t("sortCreated"), "calendar-clock"), ("deadline", t("sortDeadline"), "flag"),
                ("tasks", t("sortTasks"), "list-checks"), ("progress", t("sortProgress"), "zap"), ("price", t("sortPrice"), "circle-dollar-sign"),
            ] }
        }),
        tool("view", t("viewMode"), "layout-grid", rsx! {
            Segmented { value: vw.clone(), onchange: move |v: String| view.set(v), options: vec![opt_icon("grid", "", "layout-grid"), opt_icon("compact", "", "grid-2x2"), opt_icon("list", "", "rows-3"), opt_icon("board", "", "columns-3")] }
        }),
    ];
    let status_line = [
        ("zap", "info", count("Active").to_string(), t("activeProjects")),
        ("check-circle-2", "ok", all.iter().map(|p| p.i("completedTasks")).sum::<i64>().to_string(), t("completedTasks")),
        ("wallet", "violet", fmt::money(all.iter().map(|p| p.n("price")).sum()), t("portfolioValue")),
    ];
    let order: Vec<i64> = sorted.iter().map(|p| p.id()).collect();
    let ids: Vec<i64> = visible.iter().map(|p| p.id()).collect();
    let cards: Vec<(i64, Element)> = visible.iter().take(n).map(|p| {
        let id = p.id();
        (id, rsx! { ProjectCard { p: p.clone(), view: vw.clone(), pick: sel.pick(id), onopen: move |e: MouseEvent| if real_click() && !sel.clicked(id, &e) { look.call(id) } } })
    }).collect();
    let menus = visible.clone();
    rsx! {
        Page {
            PageHeader { eyebrow: t("workspaceManagement"), title: label("projects"), subtitle: t("projectsSub"),
                actions: rsx! {
                    SelectButton { sel }
                    button { class: "btn btn-primary h-11", onclick: move |_| create("project"), Icon { n: "plus", s: 18.0 } {t("newProject")} }
                }
            }
            if let Some(p) = featured.filter(|_| !filtering && vw != "board") {
                div { class: "grid grid-cols-[minmax(0,2fr)_minmax(0,1fr)] gap-5 mb-8",
                    Spotlight { p, onopen: look }
                    div { class: "surface p-7 flex flex-col",
                        p { class: "kicker", {t("globalStatus")} }
                        div { class: "space-y-5 mt-5",
                            for (icon, tone, value, text) in status_line {
                                div { key: "{icon}", class: "flex items-center gap-4",
                                    div { class: "w-12 h-12 rounded-2xl grid place-items-center {pill(tone)}", Icon { n: icon, s: 21.0 } }
                                    div { p { class: "font-display text-2xl font-extrabold text-ink leading-none", Count { text: value } } p { class: "text-[13px] text-ink-2 mt-1", "{text}" } }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "mb-6", Toolbar { scope: "projects", layout, config, tools } }
            if visible.is_empty() {
                if all.is_empty() {
                    Empty { icon: "folder-kanban", title: t("noProjectsYet"), text: t("noProjectsText"), action: rsx! { button { class: "btn btn-primary", onclick: move |_| create("project"), Icon { n: "plus" } {t("newProject")} } } }
                } else {
                    Empty { icon: "folder-kanban", title: t("noMatches"), text: t("noMatchesText"), action: rsx! { button { class: "btn btn-soft", onclick: move |_| { search.set(String::new()); for k in [status, prio, kind] { set_filter(k, String::new()) } }, {t("clearFilters")} } } }
                }
            } else if vw == "board" {
                StatusBoard { list: visible, onopen: look, columns: if st.is_empty() { PROJECT_STATUSES.map(String::from).to_vec() } else { vec![st] } }
            } else {
                Marquee { kind: "project", class: "min-h-[50vh]", onselect: move |x| sel.boxed(x),
                    Sortable { kind: "project", items: cards, fixed: sel.on(), class: grid_class(&vw), onhold: move |id| sel.begin(Some(id)),
                        onorder: move |part: Vec<i64>| { manual.arrange(merge_order(&order, &part)); sort.set("custom"); },
                        onmenu: move |(e, id): (MouseEvent, i64)| if let Some(p) = menus.iter().find(|p| p.id() == id) { menu(&e, project_menu(p, look, sel)) } }
                }
                p { class: "text-center text-xs text-ink-3 mt-8", {tr!("showingN", a = ids.len(), b = all.len())} " · " {t("dragTip")} }
            }
        }
        SaveOrderBar { manual }
        SelectionBar { sel, all: ids, ondelete: move |ids: Vec<i64>| ask_delete(tr!("deleteNProjects", n = ids.len()), t("cannotUndo"), move || {
            if write(|db| ids.iter().try_for_each(|id| store::projects::delete(db, *id))).is_some() { toast(t("deleted")); sel.exit(); }
        }) }
        if let Some(id) = shown() { ProjectDrawer { id, onclose: move |()| shown.set(None) } }
    }
}

/* ── A quick look at a project ──────────────────────── */

#[component]
fn Info(#[props(into)] icon: String, label: String, children: Element) -> Element {
    rsx! {
        div { class: "flex items-start gap-3 p-3.5 rounded-2xl bg-card",
            div { class: "w-9 h-9 rounded-xl bg-brand-soft text-brand-ink grid place-items-center shrink-0", Icon { n: icon } }
            div { class: "min-w-0", p { class: "kicker", "{label}" } div { class: "text-sm font-semibold text-ink mt-0.5 truncate", {children} } }
        }
    }
}
fn or_dash(s: &str) -> String {
    if s.is_empty() { "—".into() } else { s.into() }
}

#[component]
pub fn ProjectDrawer(id: i64, onclose: EventHandler<()>) -> Element {
    let Some(p) = find(&projects(), id) else { return VNode::empty() };
    let mut list: Vec<R> = tasks().iter().filter(|x| x.i("project_id") == id).cloned().collect();
    list.sort_by_key(|x| (x.b("completed"), fmt::date_key(x.s("due_date"))));
    let done = list.iter().filter(|x| x.b("completed")).count();
    let progress = percent(done, list.len());
    let locked = store::projects::is_paused(p.s("status"));
    let (e, d) = (p.clone(), p.clone());
    rsx! {
        Drawer { onclose,
            div { class: "relative shrink-0 h-56 overflow-hidden",
                if p.b("image_url") { Picture { url: p.s("image_url"), width: 900, class: "w-full h-full object-cover" } } else { div { class: "w-full h-full hero-gradient" } }
                div { class: "absolute inset-0 bg-gradient-to-t from-black/75 via-black/20 to-black/10" }
                button { onclick: move |_| onclose.call(()), class: "absolute top-4 end-4 w-9 h-9 rounded-xl glass grid place-items-center text-ink", Icon { n: "x", s: 18.0 } }
                div { class: "absolute bottom-0 inset-x-0 p-6",
                    div { class: "flex gap-2 mb-2", StatusBadge { value: p.s("status"), class: "glass !text-ink" } PriorityTag { value: priority(&p), class: "glass" } }
                    h2 { class: "font-display text-[1.7rem] font-extrabold tracking-tight text-white leading-tight", {p.s("title").to_owned()} }
                    p { class: "text-white/80 text-sm mt-1 flex items-center gap-2", ClientAvatar { row: p.clone(), size: 20.0 } {p.s("client_name").to_owned()} }
                }
            }
            div { class: "flex-1 min-h-0 overflow-y-auto p-6 space-y-6",
                div { class: "surface p-5",
                    div { class: "flex items-end justify-between mb-3",
                        div { p { class: "kicker", {t("progress")} } p { class: "text-sm text-ink-2 mt-1", {tr!("tasksOf", a = done, b = list.len())} } }
                        p { class: "font-display text-4xl font-extrabold text-brand-ink", Count { text: "{progress}%" } }
                    }
                    Progress { value: progress as f64, height: "h-2.5" }
                }
                if p.b("description") { p { class: "text-[15px] leading-relaxed text-ink-2", {p.s("description").to_owned()} } }
                div { class: "grid grid-cols-2 gap-3",
                    Info { icon: "wallet", label: t("price"), {fmt::money(p.n("price"))} }
                    Info { icon: type_icon(p.s("type")).unwrap_or("tag"), label: t("type"), {or_dash(p.s("type"))} }
                    Info { icon: "calendar-days", label: t("startDate"), {fmt::date(p.s("start_date"))} }
                    Info { icon: "flag", label: t("deadline"), Due { date: p.s("deadline"), done: p.s("status") == "Completed" } }
                }
                div {
                    div { class: "flex items-center justify-between mb-3", p { class: "font-display font-bold text-ink", {t("tasks")} } span { class: "text-xs text-ink-3", "{list.len()}" } }
                    div { class: "space-y-2",
                        if list.is_empty() { p { class: "text-sm text-ink-3 p-4 rounded-2xl bg-soft text-center", {t("noTasksYet")} } }
                        for x in list.into_iter().take(8) {
                            div { key: "{x.id()}", class: "item-in flex items-center gap-3 p-3 rounded-2xl bg-card",
                                TaskCheck { checked: x.b("completed"), disabled: locked, onchange: { let x = x.clone(); move |()| toggle_task(&x) } }
                                span { class: "flex-1 text-sm font-medium truncate", class: if x.b("completed") { "line-through text-ink-3" } else { "text-ink" }, {x.s("title").to_owned()} }
                                span { class: "text-[11px]", Due { date: x.s("due_date"), done: x.b("completed") } }
                            }
                        }
                    }
                }
            }
            div { class: "shrink-0 p-4 bg-card/80 flex items-center gap-2 border-t border-line/60",
                button { class: "btn btn-danger btn-icon", onclick: move |_| { onclose.call(()); delete_project(&d); }, Icon { n: "trash-2", s: 17.0 } }
                button { class: "btn btn-soft", onclick: move |_| { onclose.call(()); edit("project", &e); }, Icon { n: "pencil" } {t("edit")} }
                button { class: "btn btn-primary flex-1", onclick: move |_| { onclose.call(()); go(format!("/projects/{id}")); }, {t("openProject")} Icon { n: "arrow-up-right", class: "rtl:-scale-x-100" } }
            }
        }
    }
}

/* ── One project ────────────────────────────────────── */

#[component]
fn Card(#[props(default, into)] title: String, #[props(default, into)] icon: String, action: Option<Element>, #[props(default, into)] class: String, children: Element) -> Element {
    rsx! {
        section { class: "item-in surface p-6 {class}",
            if !title.is_empty() {
                div { class: "flex items-center justify-between mb-5",
                    h3 { class: "font-display font-extrabold text-lg tracking-tight text-ink flex items-center gap-2.5", Icon { n: icon, s: 18.0, class: "text-brand-ink" } "{title}" }
                    {action}
                }
            }
            {children}
        }
    }
}
#[component]
fn AddButton(onclick: EventHandler<()>) -> Element {
    rsx! { button { class: "btn btn-soft btn-sm", onclick: move |_| onclick.call(()), Icon { n: "plus", s: 14.0 } {t("add")} } }
}

#[component]
fn TaskCard(x: R, locked: bool) -> Element {
    let id = x.id();
    let done = x.b("completed");
    let (e, d) = (x.clone(), x.clone());
    rsx! {
        div { onclick: move |_| go(format!("/tasks/{id}")), class: "group relative p-4 rounded-2xl cursor-pointer transition-all duration-200 ring-1 hover:shadow-lift hover:-translate-y-0.5", class: if done { "bg-soft/80 ring-transparent" } else { "bg-card ring-line/50" },
            div { class: "flex items-start gap-3",
                div { class: "pt-0.5", TaskCheck { checked: done, disabled: locked, onchange: { let x = x.clone(); move |()| toggle_task(&x) } } }
                div { class: "flex-1 min-w-0",
                    if !done { PriorityTag { value: priority(&x), class: "mb-2" } }
                    p { class: "font-semibold leading-snug", class: if done { "line-through text-ink-3" } else { "text-ink" }, {x.s("title").to_owned()} }
                    if x.b("description") && !done { p { class: "text-[13px] text-ink-2 mt-1 line-clamp-2", {x.s("description").to_owned()} } }
                    p { class: "text-[11px] mt-2.5 text-ink-3", if done { {t("completed")} } else { Due { date: x.s("due_date") } } }
                }
            }
            if !locked {
                div { class: "absolute top-3 end-3 flex opacity-0 group-hover:opacity-100 transition-opacity glass rounded-lg",
                    Act { n: "pencil", onclick: move |()| edit("task", &e) }
                    Act { n: "trash-2", danger: true, onclick: move |()| super::tasks::delete_task(&d) }
                }
            }
        }
    }
}

#[component]
pub fn ProjectPage(id: i64) -> Element {
    let p = read(|db| store::projects::get(db, id).map(|p| Some(R::new(p)))) ;
    let Some(p) = p else { return rsx! { Page { Empty { icon: "shapes", title: t("projectNotFound"), action: rsx! { button { class: "btn btn-primary", onclick: move |_| go("/projects"), {t("backToProjects")} } } } } } };
    let client = find(&clients(), p.i("client_id"));
    let mut list = children(&p, "tasks");
    list.sort_by_key(|x| fmt::date_key(x.s("due_date")));
    let (done, todo): (Vec<R>, Vec<R>) = list.into_iter().partition(|x| x.b("completed"));
    let status = p.s("status").to_owned();
    let locked = store::projects::is_paused(&status);
    let progress = p.n("progress");
    let pays = children(&p, "payments");
    let sum = |received: bool| pays.iter().filter(|x| (x.s("status") == "Received") == received).map(|x| x.n("amount")).sum::<f64>();
    let (received, pending, price) = (sum(true), sum(false), p.n("price"));
    let links = read(|db| store::projects::links(db, id)).into_iter().map(R::new).collect::<Vec<_>>();
    let boards: Vec<R> = boards().iter().filter(|b| b.i("project_id") == id).cloned().collect();
    let folder = if p.b("folder_path") { p.s("folder_path").to_owned() } else { client.as_ref().map(|c| c.s("folder_path").to_owned()).unwrap_or_default() };
    let mut link = use_signal(|| None::<R>);
    let new_task = move |_| create_with("task", row! { "project_id": id });
    let (e, d) = (p.clone(), p.clone());
    let info = [
        ("wallet", t("totalBudget"), fmt::money(price)), ("calendar-range", t("timeline"), format!("{} → {}", fmt::date_short(p.s("start_date")), fmt::date(p.s("deadline")))),
        (type_icon(p.s("type")).unwrap_or("shapes"), t("type"), or_dash(p.s("type"))),
    ];
    rsx! {
        Page {
            BackLink { label: label("projects"), to: "/projects" }
            div { class: "relative mb-10",
                if p.b("image_url") {
                    div { class: "relative h-72 rounded-[32px] overflow-hidden mb-8 shadow-lift", Picture { url: p.s("image_url"), width: 1600, class: "w-full h-full object-cover" } div { class: "absolute inset-0 bg-gradient-to-t from-black/40 to-transparent" } }
                }
                div { class: "flex items-end justify-between gap-6",
                    div { class: "min-w-0",
                        div { class: "flex flex-wrap items-center gap-3 mb-3",
                            StatusBadge { value: status.clone(), big: true }
                            PriorityTag { value: priority(&p) }
                            span { class: "text-[11px] font-semibold uppercase tracking-[0.14em] text-ink-3", {tr!("createdOn", d = fmt::date(p.s("created_at")))} }
                        }
                        h1 { class: "font-display text-[3.4rem] font-extrabold tracking-[-0.045em] leading-[1.02] text-ink text-balance", {p.s("title").to_owned()} }
                        div { class: "flex mt-4",
                            Link { to: format!("/clients/{}", p.i("client_id")), class: "inline-flex items-center gap-2.5 text-ink-2 hover:text-brand-ink transition-colors",
                                ClientAvatar { row: p.clone(), size: 28.0 }
                                span { class: "text-[15px]", {t("forClient")} " " b { class: "text-ink", {p.s("client_name").to_owned()} } if p.b("company_name") { " · " {p.s("company_name").to_owned()} } }
                            }
                        }
                    }
                    div { class: "flex gap-2 shrink-0",
                        button { class: "btn btn-danger btn-icon h-11 w-11", onclick: move |_| delete_project(&d), Icon { n: "trash-2", s: 17.0 } }
                        button { class: "btn btn-soft h-11", onclick: move |_| edit("project", &e), Icon { n: "pencil" } {t("edit")} }
                        button { class: "btn btn-primary h-11", disabled: locked, onclick: new_task, Icon { n: "plus", s: 17.0 } {t("addTask")} }
                    }
                }
                if locked { div { class: "mt-5 flex items-center gap-2 p-3.5 rounded-2xl bg-warn/10 text-warn text-sm font-medium", Icon { n: "lock" } {tr!("lockedHint", s = t(&status))} } }
            }

            div { class: "grid grid-cols-[minmax(0,1.75fr)_minmax(300px,1fr)] gap-6 items-start",
                div { class: "space-y-6 min-w-0",
                    Card {
                        div { class: "flex items-end justify-between gap-4",
                            div {
                                p { class: "kicker", {t("overallProgress")} }
                                p { class: "font-display text-xl font-bold text-ink mt-1.5", if let Some(x) = todo.first() { {x.s("title").to_owned()} } else { {t(if done.is_empty() { "noTasksYet" } else { "allTasksDone" })} } }
                                if !todo.is_empty() { p { class: "text-xs text-ink-3 mt-0.5", {t("nextMilestone")} } }
                            }
                            p { class: "font-display text-5xl font-extrabold text-brand-ink tracking-tight", Count { text: "{progress}%" } }
                        }
                        Progress { value: progress, height: "h-3", class: "mt-5", bar: if status == "Completed" { "bg-ok" } else { "" } }
                        div { class: "flex justify-between text-xs text-ink-3 mt-3", span { {tr!("nCompleted", n = done.len())} } span { {tr!("nRemaining", n = todo.len())} } }
                    }
                    if p.b("description") { Card { title: t("brief"), icon: "file-text", p { class: "text-[15px] leading-relaxed text-ink-2 whitespace-pre-wrap", {p.s("description").to_owned()} } } }
                    section {
                        div { class: "mb-5 mt-2", h2 { class: "font-display text-2xl font-extrabold tracking-tight text-ink", {t("taskBreakdown")} } p { class: "text-sm text-ink-3 mt-0.5", {t("taskBreakdownSub")} } }
                        div { class: "grid grid-cols-2 gap-5",
                            for (name, list, dot) in [("toDo", todo, "bg-brand"), ("done", done, "bg-ok")] {
                                div { key: "{name}",
                                    p { class: "flex items-center gap-2 mb-3 px-1 text-[12px] font-bold uppercase tracking-[0.16em] text-ink-2", span { class: "w-2 h-2 rounded-full {dot}" } "{t(name)} ({list.len()})" }
                                    div { class: "space-y-3",
                                        if name == "done" && list.is_empty() { p { class: "text-xs text-ink-3 text-center py-6 rounded-2xl bg-soft/60", {t("nothingDoneYet")} } }
                                        for x in list { TaskCard { key: "{x.id()}", x, locked } }
                                        if name == "toDo" && !locked { button { onclick: new_task, class: "w-full h-14 rounded-2xl flex items-center justify-center gap-2 text-sm font-semibold text-ink-3 hover:text-brand-ink hover:bg-brand-soft/50 transition-all border-2 border-dashed border-line", Icon { n: "plus" } {t("addTask")} } }
                                    }
                                }
                            }
                        }
                    }
                    Files { project: id }
                }

                div { class: "space-y-6 min-w-0",
                    Card { class: "bg-soft/80 dark:bg-card",
                        p { class: "kicker mb-5", {t("quickInfo")} }
                        div { class: "space-y-5",
                            for (icon, name, value) in info {
                                div { key: "{name}", class: "flex items-center gap-4",
                                    div { class: "w-11 h-11 rounded-2xl bg-card dark:bg-raised text-brand-ink grid place-items-center shrink-0 shadow-soft dark:shadow-none", Icon { n: icon, s: 18.0 } }
                                    div { class: "min-w-0", p { class: "kicker", "{name}" } div { class: "font-display font-bold text-ink truncate", "{value}" } }
                                }
                            }
                            div { class: "flex items-center gap-4",
                                div { class: "w-11 h-11 rounded-2xl bg-card dark:bg-raised text-brand-ink grid place-items-center shrink-0 shadow-soft dark:shadow-none", Icon { n: "flag", s: 18.0 } }
                                div { class: "min-w-0", p { class: "kicker", {t("deadline")} } div { class: "font-display font-bold text-ink truncate", Due { date: p.s("deadline"), done: status == "Completed" } } }
                            }
                        }
                    }
                    if !folder.is_empty() {
                        section { class: "rounded-3xl p-6 bg-[#15132b] dark:bg-[#0d1117] dark:ring-1 dark:ring-line/60 text-white overflow-hidden",
                            div { class: "flex items-start justify-between",
                                div { h3 { class: "font-display font-extrabold text-lg", {t("localWorkspace")} } p { class: "text-sm text-white/50", {t(if p.b("folder_path") { "projectFolder" } else { "clientFolder" })} } }
                                div { class: "w-11 h-11 rounded-2xl bg-white/10 grid place-items-center", Icon { n: "folder-open", s: 19.0, class: "text-[#a5b4fc]" } }
                            }
                            div { class: "mt-5 flex items-center gap-2 p-2 ps-3 rounded-2xl bg-white/5 ring-1 ring-white/10",
                                Icon { n: "hard-drive", class: "text-white/50 shrink-0" }
                                span { class: "flex-1 min-w-0 font-mono text-[12px] text-white/75 truncate", dir: "ltr", "{folder}" }
                                button { class: "btn btn-sm bg-white text-[#15132b] hover:bg-white/90", onclick: move |_| open_folder(&folder), {t("open")} }
                            }
                        }
                    }
                    Card { title: t("boards"), icon: "kanban", action: rsx! { AddButton { onclick: move |()| create_with("board", row! { "project_id": id }) } },
                        if boards.is_empty() { p { class: "text-sm text-ink-3", {t("noProjectBoards")} } }
                        div { class: "space-y-2",
                            for b in boards {
                                Link { key: "{b.id()}", to: format!("/boards/{}", b.id()), class: "flex items-center gap-3 p-2.5 rounded-xl bg-soft hover:bg-brand-soft/60 transition-colors",
                                    span { class: "w-9 h-9 rounded-lg bg-gradient-to-br grid place-items-center text-white {super::boards::gradient(b.s(\"color\"))}", Icon { n: "kanban", s: 15.0 } }
                                    span { class: "flex-1 min-w-0", span { class: "block text-sm font-semibold text-ink truncate", {b.s("title").to_owned()} }
                                        span { class: "block text-[11px] text-ink-3", {tr!("nCards", n = b.i("card_count"))} " · {percent(b.i(\"done_count\") as usize, b.i(\"card_count\") as usize)}%" } }
                                }
                            }
                        }
                    }
                    Card { title: t("financials"), icon: "hand-coins", action: rsx! { AddButton { onclick: move |()| create_with("payment", row! { "project_id": id }) } },
                        div { class: "grid grid-cols-2 gap-3 mb-4",
                            div { class: "p-3.5 rounded-2xl bg-ok/10", p { class: "kicker !text-ok", {t("received")} } p { class: "font-display text-xl font-extrabold text-ink mt-1", {fmt::money(received)} } }
                            div { class: "p-3.5 rounded-2xl bg-warn/10", p { class: "kicker !text-warn", {t("outstanding")} } p { class: "font-display text-xl font-extrabold text-ink mt-1", {fmt::money(pending)} } }
                        }
                        Progress { value: if price > 0.0 { received / price * 100.0 } else { 0.0 }, bar: "bg-ok" }
                        p { class: "text-[11px] text-ink-3 mt-2", {tr!("paidOfBudget", a = fmt::money(received), b = fmt::money(price))} }
                        div { class: "space-y-2 mt-4",
                            for x in pays {
                                div { key: "{x.id()}", class: "group flex items-center gap-3 p-2.5 rounded-xl hover:bg-soft transition-colors",
                                    StatusBadge { value: x.s("status") }
                                    span { class: "flex-1 min-w-0 text-[12px] text-ink-3 truncate", {fmt::date(x.s("payment_date"))} if x.b("notes") { " · " {x.s("notes").to_owned()} } }
                                    span { class: "font-bold text-sm text-ink", {fmt::money(x.n("amount"))} }
                                    div { class: "flex opacity-0 group-hover:opacity-100 transition-opacity",
                                        Act { n: "pencil", onclick: { let mut x = (*x).clone(); x.insert("project_title".into(), p.s("title").into()); let x = R::new(x); move |()| edit("payment", &x) } }
                                        Act { n: "trash-2", danger: true, onclick: { let x = x.clone(); move |()| super::finance::delete_payment(&x) } }
                                    }
                                }
                            }
                        }
                    }
                    Card { title: t("links"), icon: "link-2", action: rsx! { AddButton { onclick: move |()| link.set(Some(R::default())) } },
                        if links.is_empty() { p { class: "text-sm text-ink-3", {t("noLinks")} } }
                        div { class: "space-y-2",
                            for l in links {
                                div { key: "{l.id()}", class: "group flex items-center gap-3 p-2.5 rounded-xl bg-soft hover:bg-brand-soft/60 transition-colors",
                                    span { class: "w-8 h-8 rounded-lg bg-card text-brand-ink grid place-items-center shrink-0", Icon { n: "globe", s: 15.0 } }
                                    div { class: "flex-1 min-w-0 cursor-pointer", onclick: { let l = l.clone(); move |_| open_url(l.s("url")) },
                                        span { class: "block text-sm font-semibold text-ink truncate hover:text-brand-ink", {l.s("name").to_owned()} }
                                        span { class: "block text-[11px] text-ink-3 truncate", dir: "ltr", {l.s("url").trim_start_matches("https://").trim_start_matches("http://").to_owned()} }
                                    }
                                    div { class: "flex opacity-0 group-hover:opacity-100 transition-opacity",
                                        Act { n: "pencil", onclick: { let l = l.clone(); move |()| link.set(Some(l.clone())) } }
                                        Act { n: "trash-2", danger: true, onclick: { let l = l.clone(); move |()| { let id = l.id(); ask_delete(t("deleteLink"), l.s("name"), move || { write(|db| store::projects::delete_link(db, id)); }) } } }
                                    }
                                }
                            }
                        }
                    }
                    Notes { project: id, saved: p.s("notes") }
                }
            }
        }
        if let Some(l) = link() { LinkEditor { project: id, link: l, onclose: move |()| link.set(None) } }
    }
}

#[component]
fn Notes(project: i64, saved: String) -> Element {
    let form = use_form(|| row! { "notes": saved.clone() });
    let changed = form.text("notes") != saved;
    let save = use_callback(move |()| if write(|db| store::projects::edit(db, project, &row! { "notes": form.text("notes") })).is_some() { toast(t("notesSaved")) });
    use_keys(move |k| { let hit = k.ctrl && k.key == "s"; if hit { save.call(()) } hit });
    rsx! {
        Card { title: t("notes"), icon: "sticky-note", action: changed.then(|| rsx! { button { class: "btn btn-primary btn-sm", onclick: move |_| save.call(()), Icon { n: "save", s: 14.0 } {t("save")} } }),
            TextArea { form, name: "notes", rows: 6, placeholder: t("notesPh") }
            p { class: "text-[11px] text-ink-3 mt-2", "Ctrl + S" }
        }
    }
}

#[component]
fn LinkEditor(project: i64, link: R, onclose: EventHandler<()>) -> Element {
    let id = link.v("id").as_i64();
    let form = use_form(|| (*link).clone());
    let save = use_callback(move |()| {
        let (name, url) = (form.text("name"), form.text("url"));
        if name.trim().is_empty() || url.trim().is_empty() { return; }
        let url = if url.starts_with("http://") || url.starts_with("https://") { url } else { format!("https://{url}") };
        if write(|db| store::projects::save_link(db, project, id, &name, &url)).is_some() { onclose.call(()) }
    });
    rsx! {
        Modal { size: "sm", icon: "link-2", title: t(if id.is_some() { "editLink" } else { "addLink" }), onclose, footer: rsx! { SaveButtons { label: t("save"), oncancel: onclose, onsave: save } },
            div { class: "space-y-4 pt-2",
                Field { label: t("name"), Input { form, name: "name", focus: true, placeholder: "Figma, Drive, Brief…" } }
                Field { label: "URL", Input { form, name: "url", dir: "ltr", placeholder: "https://", onenter: save } }
            }
        }
    }
}

/* ── Files of a project ─────────────────────────────── */

fn file_icon(name: &str) -> &'static str {
    match fmt::file_kind(name) { "image" => "image", "video" => "film", "audio" => "music", "text" | "pdf" => "file-text", _ => "file" }
}
fn add_files(project: i64, files: Vec<PathBuf>) {
    if files.is_empty() { return; }
    let paths = with_session(|s| s.paths.clone());
    if write(|db| files.iter().try_for_each(|f| files::add(db, &paths, project, f).map(|_| ()))).is_some() { toast(tr!("filesUploaded", n = files.len())) }
}

#[component]
fn Files(project: i64) -> Element {
    let list: Vec<R> = read(|db| files::of_project(db, project)).into_iter().map(R::new).collect();
    let mut open = use_signal(|| None::<R>);
    let pick = move |_| { spawn(async move { if let Some(l) = rfd::AsyncFileDialog::new().pick_files().await { add_files(project, l.iter().map(|f| f.path().to_owned()).collect()) } }); };
    rsx! {
        Card { title: t("files"), icon: "file", action: rsx! { button { class: "btn btn-soft btn-sm", onclick: pick, Icon { n: "upload-cloud", s: 14.0 } {t("upload")} } },
            FileDrop { ondrop: move |f| add_files(project, f),
                if list.is_empty() {
                    button { onclick: pick, class: "w-full py-10 rounded-2xl flex flex-col items-center gap-2 text-ink-3 hover:text-brand-ink hover:bg-brand-soft/40 transition-colors border-2 border-dashed border-line",
                        Icon { n: "upload-cloud", s: 26.0 } span { class: "text-sm font-semibold", {t("dropFiles")} } span { class: "text-[11px]", {t("maxFile")} }
                    }
                }
                div { class: "grid grid-cols-2 gap-2.5",
                    for f in list {
                        button { key: "{f.id()}", onclick: { let f = f.clone(); move |_| open.set(Some(f.clone())) }, class: "group flex items-center gap-3 p-2.5 rounded-2xl bg-soft hover:bg-brand-soft/60 transition-colors text-start",
                            if fmt::file_kind(f.s("name")) == "image" { Picture { url: f.s("file_path"), width: 96, class: "w-11 h-11 rounded-xl object-cover shrink-0" } } else { span { class: "w-11 h-11 rounded-xl bg-card grid place-items-center text-brand-ink shrink-0", Icon { n: file_icon(f.s("name")), s: 18.0 } } }
                            span { class: "flex-1 min-w-0", span { class: "block text-sm font-semibold text-ink truncate", {f.s("name").to_owned()} } span { class: "block text-[11px] text-ink-3", {fmt::file_size(f.n("file_size"))} " · " {fmt::date(f.s("created_at"))} } }
                            Icon { n: "eye", s: 15.0, class: "text-ink-3 opacity-0 group-hover:opacity-100 transition-opacity me-1" }
                        }
                    }
                }
            }
        }
        if let Some(f) = open() { FileView { f, onclose: move |()| open.set(None) } }
    }
}

/// Pictures and texts are shown here; other files open with the program of the computer.
#[component]
fn FileView(f: R, onclose: EventHandler<()>) -> Element {
    let path = with_session(|s| s.paths.upload_path(f.s("file_path"))).unwrap_or_default();
    let kind = fmt::file_kind(f.s("name"));
    let id = f.id();
    let form = use_form(|| row! { "text": if kind == "text" { std::fs::read(&path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default() } else { String::new() } });
    let mut before = use_signal(|| form.text("text"));
    let save = move |_| {
        let paths = with_session(|s| s.paths.clone());
        if write(|db| files::write_text(db, &paths, id, &form.text("text"))).is_some() { before.set(form.text("text")); toast(t("fileSaved")); }
    };
    let name = f.s("name").to_owned();
    let copy = { let (path, name) = (path.clone(), name.clone()); move |_| { let (path, name) = (path.clone(), name.clone()); spawn(async move {
        if let Some(to) = rfd::AsyncFileDialog::new().set_file_name(name).save_file().await && shown(std::fs::copy(&path, to.path()).map_err(Into::into)).is_some() { toast(t("saved")) }
    }); } };
    let delete = { let name = name.clone(); move |_| ask_delete(t("deleteFile"), name.clone(), move || { let paths = with_session(|s| s.paths.clone()); if write(|db| files::delete(db, &paths, id)).is_some() { onclose.call(()) } }) };
    rsx! {
        Modal { size: "lg", title: name.clone(), subtitle: format!("{} · {}", fmt::file_size(f.n("file_size")), fmt::date(f.s("created_at"))), onclose,
            footer: rsx! {
                button { class: "btn btn-danger me-auto", onclick: delete, Icon { n: "trash-2", s: 15.0 } {t("delete")} }
                button { class: "btn btn-soft", onclick: copy, Icon { n: "download", s: 15.0 } {t("download")} }
                button { class: "btn btn-soft", onclick: move |_| open_path(&path), Icon { n: "external-link", s: 15.0 } {t("open")} }
                if kind == "text" { button { class: "btn btn-primary", disabled: form.text("text") == before(), onclick: save, Icon { n: "save", s: 15.0 } {t("save")} } }
            },
            div { class: "rounded-2xl overflow-hidden bg-soft",
                match kind {
                    "image" => rsx! { Picture { url: f.s("file_path"), width: 1600, class: "w-full max-h-[65vh] object-contain" } },
                    "text" => rsx! { TextBox { value: form.text("text"), onchange: move |v: String| form.set("text", v), height: WINDOW.read().1 * 0.55, dir: fmt::direction(&form.text("text")), class: "w-full p-5 font-mono text-[13px] leading-relaxed text-ink" } },
                    _ => rsx! { div { class: "py-16 flex flex-col items-center", Icon { n: file_icon(&name), s: 36.0, class: "text-ink-3" } p { class: "text-sm text-ink-2 mt-3", {t("noPreview")} } } },
                }
            }
        }
    }
}

/* ── The window to add or edit a project ────────────── */

/// Choose a picture; its path on this computer is put in the form and copied when the form is saved.
pub async fn pick_image(form: Form, name: &'static str) {
    if let Some(f) = rfd::AsyncFileDialog::new().add_filter("Images", &files::IMAGES).pick_file().await { take_image(form, name, f.path()) }
}
pub fn take_image(form: Form, name: &str, file: &std::path::Path) {
    if !files::IMAGES.contains(&files::extension(file).as_str()) { return; }
    if std::fs::metadata(file).is_ok_and(|m| m.len() > 5 << 20) { return toast_error(t("imageTooLarge")); }
    form.set(name, file.display().to_string());
}
/// Copy the picture of the form into the data folder, when it is a new one.
pub fn keep_image(data: &mut Row, name: &str, kind: &str) -> crate::fail::Res<()> {
    let path = data.s(name).to_owned();
    if !path.is_empty() && !path.starts_with("/uploads") && !path.contains("://") {
        let url = with_session(|s| files::add_image(&s.paths, path.as_ref(), kind))?;
        data.insert(name.into(), url.into());
    }
    Ok(())
}
/// Empty texts are saved as nothing.
pub fn blank_to_null(data: &mut Row) {
    for v in data.values_mut() {
        if v.as_str().is_some_and(str::is_empty) { *v = serde_json::Value::Null }
    }
}

#[component]
pub fn CoverBox(form: Form, name: &'static str, #[props(default = "aspect-[4/3]".to_owned(), into)] class: String) -> Element {
    let pick = move |_: MouseEvent| { spawn(pick_image(form, name)); };
    let url = form.text(name);
    rsx! {
        FileDrop { ondrop: move |f: Vec<PathBuf>| if let Some(f) = f.first() { take_image(form, name, f) },
            if url.is_empty() {
                div { onclick: pick, class: "relative w-full rounded-2xl cursor-pointer bg-soft border-2 border-dashed border-line hover:bg-brand-soft/40 transition-all group flex flex-col items-center justify-center gap-2 text-ink-3 p-4 text-center {class}",
                    Icon { n: "upload-cloud", s: 28.0, class: "transition-transform group-hover:-translate-y-1" }
                    p { class: "text-xs font-semibold", {t("dropCover")} }
                    p { class: "text-[10px]", "PNG, JPG, WEBP · 5MB" }
                }
            } else {
                div { class: "relative w-full rounded-2xl overflow-hidden bg-raised group {class}",
                    Picture { url, width: 640, class: "absolute inset-0 w-full h-full object-cover" }
                    div { class: "absolute inset-0 bg-black/45 opacity-0 group-hover:opacity-100 transition-opacity flex items-center justify-center gap-2",
                        button { r#type: "button", onclick: pick, class: "btn btn-sm bg-white/90 text-[#1a1530] hover:bg-white", Icon { n: "image-plus", s: 14.0 } {t("change")} }
                        button { r#type: "button", onclick: move |_| form.set(name, ""), class: "btn btn-sm bg-bad text-white", Icon { n: "trash-2", s: 14.0 } }
                    }
                }
            }
        }
    }
}

/// Every kind of project, the ones already used first.
fn type_choices() -> Vec<Choice> {
    let used = |v: &str| projects().iter().filter(|p| p.s("type") == v).count();
    let mut out: Vec<(usize, Choice)> = PROJECT_TYPES.iter().map(|x| {
        let n = used(x.0);
        (n, Choice { icon: x.2, group: if n > 0 { t("mostUsed") } else { x.3.into() }, sub: if n > 0 { format!("{n}×") } else { String::new() }, ..choice(x.0, x.1) })
    }).collect();
    out.sort_by_key(|x| std::cmp::Reverse(x.0));
    out.into_iter().map(|x| x.1).collect()
}

#[component]
pub fn FolderField(form: Form, #[props(into)] hint: String, #[props(into)] placeholder: String, #[props(default)] open: bool, #[props(default, into)] class: String) -> Element {
    rsx! {
        Field { label: t("localFolder"), hint, class,
            div { class: "flex gap-2",
                Input { form, name: "folder_path", dir: "ltr", class: "font-mono text-[13px]", placeholder }
                BrowseButton { onpick: move |f: String| form.set("folder_path", f) }
                if open { button { r#type: "button", class: "btn btn-soft h-11 shrink-0", disabled: form.text("folder_path").is_empty(), onclick: move |_| open_folder(&form.text("folder_path")), Icon { n: "folder-open" } {t("open")} } }
            }
        }
    }
}
pub fn priority_options() -> Vec<Opt> {
    PRIORITIES.iter().map(|p| opt(*p, t(&p.to_lowercase()))).collect()
}

#[component]
pub fn ProjectEditor(item: Option<R>, preset: Row) -> Element {
    let id = item.as_ref().map(|p| p.id());
    let was = item.as_ref().map(|p| p.s("status").to_owned()).unwrap_or_default();
    let mut problem = use_signal(String::new);
    let form = use_form(|| {
        let mut f = row! { "client_id": "", "title": "", "description": "", "type": "", "price": 0, "start_date": "", "deadline": "", "status": "Inactive", "image_url": "", "priority": "Medium", "notes": "", "folder_path": "" };
        f.extend(preset.clone());
        if let Some(p) = &item { for (k, v) in f.iter_mut() { if !p.v(k).is_null() { *v = p.v(k).clone() } } }
        for k in ["start_date", "deadline"] { let d = fmt::parse_date(f.s(k)).map(fmt::iso).unwrap_or_default(); f.insert(k.into(), d.into()); }
        f
    });
    let close = |()| close_editor();
    let save = { let was = was.clone(); move |()| {
        let mut data = form.all();
        for (key, missing) in [("client_id", "pickClient"), ("title", "titleRequired"), ("type", "pickType")] {
            if form.text(key).trim().is_empty() { return problem.set(t(missing)); }
        }
        if let Err(e) = keep_image(&mut data, "image_url", "project") { return problem.set(e.0); }
        blank_to_null(&mut data);
        data.insert("client_id".into(), form.text("client_id").parse::<i64>().unwrap_or(0).into());
        data.insert("price".into(), crate::value::number(data.n("price")));
        let resumed = store::projects::is_paused(&was) && !store::projects::is_paused(data.s("status"));
        if resumed { data.shift_remove("status"); }
        let done = with_session(|s| s.write(|db| match id {
            Some(id) => { store::projects::edit(db, id, &data)?; if resumed { store::projects::refresh_status(db, id, true)? } Ok(()) }
            None => store::projects::create(db, &data).map(|_| ()),
        }));
        match done {
            Ok(()) => { bump(); toast(t(if id.is_some() { "projectUpdated" } else { "projectCreated" })); close_editor(); }
            Err(e) => problem.set(e.0),
        }
    } };
    let auto = if store::projects::is_paused(&was) { "Active".to_owned() } else { was.clone() };
    rsx! {
        Modal { size: "lg", icon: "briefcase", title: t(if id.is_some() { "editProject" } else { "newProject" }), subtitle: item.as_ref().map_or_else(|| t("newProjectSub"), |p| p.s("title").into()), onclose: close,
            footer: rsx! { SaveButtons { label: t("saveProject"), oncancel: close, onsave: save } },
            div { class: "grid grid-cols-[1fr_300px] gap-6 pt-2",
                div { class: "space-y-5 min-w-0",
                    Field { label: format!("{} *", t("client")), Select { value: form.text("client_id"), choices: client_choices(), placeholder: t("selectClient"), onchange: move |v: String| form.set("client_id", v) } }
                    Field { label: format!("{} *", t("projectTitle")), Input { form, name: "title", class: "text-base font-semibold", placeholder: t("projectTitlePh"), focus: id.is_none() } }
                    Field { label: t("description"), TextArea { form, name: "description", rows: 4, placeholder: t("descriptionPh") } }
                    FolderField { form, hint: t("projectFolderHint"), placeholder: "D:\\Projects\\…" }
                    Field { label: format!("{} *", t("type")), Select { value: form.text("type"), choices: type_choices(), placeholder: t("selectType"), onchange: move |v: String| form.set("type", v) } }
                    div { class: "grid grid-cols-2 gap-4",
                        Field { label: t("startDate"), DateInput { form, name: "start_date" } }
                        Field { label: t("deadline"), DateInput { form, name: "deadline" } }
                    }
                }
                div { class: "space-y-5",
                    Field { label: t("cover"), CoverBox { form, name: "image_url" } }
                    Field { label: t("price"), Input { form, name: "price", number: true, class: "text-lg font-display font-bold" } }
                    Field { label: t("priority"), Segmented { grow: true, class: "w-full", value: form.text("priority"), onchange: move |v: String| form.set("priority", v), options: priority_options() } }
                    Field { label: t("status"), hint: t(if id.is_none() { "statusNewHint" } else if store::projects::is_paused(&was) { "statusRevertHint" } else { "statusAutoHint" }),
                        if id.is_none() { div { class: "field flex items-center", StatusBadge { value: "Inactive" } } } else {
                            div { class: "flex flex-wrap gap-2",
                                for s in [auto, "Postponed".into(), "Canceled".into()] {
                                    button { key: "{s}", r#type: "button", onclick: { let s = s.clone(); move |_| form.set("status", s.clone()) }, class: "rounded-full transition-all", class: if form.text("status") == s { "ring-2 ring-brand ring-offset-2 ring-offset-card" } else { "opacity-60 hover:opacity-100" },
                                        StatusBadge { value: s.clone(), big: true, label: if s == was && !store::projects::is_paused(&s) { format!("{} · {}", t(&s), t("auto")) } else { t(&s) } }
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "col-span-2", Problem { text: problem() } }
            }
        }
    }
}
