//! Tasks: the board, list and timeline, one task, and the window to edit one.
use dioxus_native::prelude::*;

use super::collection::*;
use super::ctx::*;
use super::drag::{Marquee, Movable, moving, real_click};
use super::kit::*;
use super::projects::{has_text, priority_options};
use super::fmt;
use crate::store::{self, projects::is_paused};
use crate::value::{Get, Row, percent};
use crate::{row, tr};

fn locked(x: &Row) -> bool {
    is_paused(x.s("project_status"))
}
pub fn toggle_task(x: &R) {
    let (id, done) = (x.id(), x.b("completed"));
    if locked(x) { return toast_error(t("lockedTask")); }
    if write(|db| store::tasks::toggle(db, id)).is_some() { toast(t(if done { "taskReopened" } else { "taskDone" })) }
}
pub fn delete_task(x: &R) {
    let id = x.id();
    ask_delete(t("deleteTask"), x.s("title"), move || if write(|db| store::tasks::delete(db, id)).is_some() {
        toast(t("deleted"));
        if route() == format!("/tasks/{id}") { back() }
    });
}
fn task_menu(x: &R, sel: Selection) -> Vec<Item> {
    let (id, project) = (x.id(), x.i("project_id"));
    let (a, b, c) = (x.clone(), x.clone(), x.clone());
    let mut out = vec![Item::Header(x.s("title").into())];
    if !locked(x) { out.push(item("check", t(if x.b("completed") { "reopen" } else { "markDone" }), move || toggle_task(&a))) }
    out.extend([
        item("external-link", t("open"), move || go(format!("/tasks/{id}"))),
        item("pencil", t("edit"), move || edit("task", &b)),
        item("briefcase", t("openProject"), move || go(format!("/projects/{project}"))),
        item("check-square", t("select"), move || sel.begin(Some(id))),
        Item::Sep,
        item_danger("trash-2", t("delete"), move || delete_task(&c)),
    ]);
    out
}

#[component]
fn Buttons(x: R, #[props(into)] class: String, #[props(default = 28.0)] size: f64) -> Element {
    let e = x.clone();
    rsx! {
        div { class: "flex opacity-0 group-hover:opacity-100 transition-opacity {class}",
            Act { n: "pencil", size, onclick: move |()| edit("task", &e) }
            Act { n: "trash-2", size, danger: true, onclick: move |()| delete_task(&x) }
        }
    }
}
/// The tick to finish a task, or to choose it.
#[component]
fn Tick(x: R, pick: Pick) -> Element {
    rsx! { if pick == Pick::Off { TaskCheck { checked: x.b("completed"), disabled: locked(&x), onchange: move |()| toggle_task(&x) } } else { SelectTick { on: pick == Pick::Yes } } }
}
fn picked(pick: Pick) -> &'static str {
    match pick { Pick::Yes => "ring-2 ring-brand", Pick::No => "opacity-50", Pick::Off => "" }
}

#[component]
fn TaskCard(x: R, pick: Pick) -> Element {
    let done = x.b("completed");
    rsx! {
        div { class: "group relative p-5 rounded-3xl bg-card cursor-pointer select-none transition-all duration-200 hover:shadow-lift hover:-translate-y-0.5 dark:ring-1 dark:ring-line/60 dark:hover:ring-brand/40 {picked(pick)}", class: if done { "opacity-70 hover:opacity-100" },
            div { class: "flex items-start justify-between gap-3 mb-3",
                Tag { tone: if done { "mute" } else { tone_of(priority(&x)) }, {t(&format!("{}Priority", priority(&x).to_lowercase()))} }
                Tick { x: x.clone(), pick }
            }
            p { class: "font-display font-bold text-[1.05rem] leading-snug", class: if done { "line-through text-ink-3" } else { "text-ink" }, {x.s("title").to_owned()} }
            if x.b("description") && !done { p { class: "text-[13px] text-ink-2 mt-1.5 line-clamp-2", {x.s("description").to_owned()} } }
            div { class: "flex items-center justify-between gap-3 mt-4 pt-3.5 border-t border-line/60",
                span { class: "flex items-center gap-1.5 text-[12px] text-ink-2 min-w-0", Icon { n: "calendar-days", s: 14.0, class: "shrink-0" } Due { date: x.s("due_date"), done } }
                span { class: "text-[11px] text-ink-3 truncate max-w-[50%]", {x.s("project_title").to_owned()} }
            }
            if pick == Pick::Off { Buttons { x: x.clone(), class: "absolute top-4 end-14" } }
        }
    }
}
#[component]
fn TaskRow(x: R, pick: Pick) -> Element {
    let done = x.b("completed");
    rsx! {
        div { class: "group grid grid-cols-[auto_minmax(0,2fr)_minmax(0,1fr)_110px_120px_auto] items-center gap-4 px-4 py-3.5 rounded-2xl bg-card cursor-pointer select-none transition-all hover:shadow-lift dark:hover:ring-1 dark:hover:ring-brand/30 {picked(pick)}",
            Tick { x: x.clone(), pick }
            div { class: "min-w-0", p { class: "font-semibold truncate", class: if done { "line-through text-ink-3" } else { "text-ink" }, {x.s("title").to_owned()} } if x.b("description") { p { class: "text-xs text-ink-3 truncate", {x.s("description").to_owned()} } } }
            div { class: "min-w-0", p { class: "text-[13px] text-ink-2 truncate", {x.s("project_title").to_owned()} } p { class: "text-[11px] text-ink-3 truncate", {x.s("client_name").to_owned()} } }
            span { PriorityTag { value: priority(&x) } }
            span { class: "text-xs", Due { date: x.s("due_date"), done } }
            Buttons { x: x.clone(), class: "", size: 32.0 }
        }
    }
}

/// A task that opens with a click, and can be chosen or moved.
#[component]
fn Task(x: R, sel: Selection, #[props(default)] card: bool, #[props(default)] ondrop: EventHandler<()>) -> Element {
    let id = x.id();
    let pick = sel.pick(id);
    let m = x.clone();
    rsx! {
        Movable { kind: "task", id, class: "rise", fixed: !card || sel.on(), ondrop, onhold: move |()| sel.begin(Some(id)), oncontextmenu: move |e| menu(&e, task_menu(&m, sel)),
            div { onclick: move |e| if real_click() && !sel.clicked(id, &e) { go(format!("/tasks/{id}")) }, if card { TaskCard { x, pick } } else { TaskRow { x, pick } } }
        }
    }
}

fn count_badge(n: usize) -> Element {
    rsx! { span { class: "text-[11px] font-bold text-ink-3 bg-raised rounded-md px-1.5 py-0.5", "{n}" } }
}

#[component]
pub fn Tasks() -> Element {
    let mut search = use_signal(String::new);
    let filter = use_kept("os-tasks-filter", "");
    let project = use_kept("os-tasks-project", serde_json::Value::Null);
    let view = use_kept("os-tasks-view", "board");
    let sel = use_selection();
    let mut open = use_signal(|| false);
    let mut over = use_signal(|| None::<bool>);

    let (tasks, projects) = (tasks(), projects());
    let chosen = project.get().as_i64().and_then(|id| find(&projects, id));
    let pid = chosen.as_ref().map(|p| p.id());
    let late = |x: &R| !x.b("completed") && fmt::days_until(x.s("due_date")).is_some_and(|d| d < 0);
    let of_kind = |x: &R, k: &str| match k { "Active" => !x.b("completed"), "Completed" => x.b("completed"), "Overdue" => late(x), _ => true };
    let count = |k: &str| Some(tasks.iter().filter(|x| of_kind(x, k)).count());
    let (f, vw, q) = (filter.text(), view.text(), search.read().to_lowercase());
    let mut visible: Vec<R> = tasks.iter().filter(|x| of_kind(x, &f) && pid.is_none_or(|p| x.i("project_id") == p) && has_text(x, &["title", "description", "project_title", "client_name"], &q)).cloned().collect();
    visible.sort_by_key(|x| (x.b("completed"), fmt::date_key(x.s("due_date"))));
    let n = use_more(visible.len(), 60, format!("{q}|{f}|{pid:?}|{vw}"));
    let ids: Vec<i64> = visible.iter().map(|x| x.id()).collect();
    let new_task = move |_: MouseEvent| create_with("task", row! { "project_id": pid });

    // the week
    let near = |x: &&R| fmt::days_until(x.s("due_date")).is_some_and(|d| (-7..=7).contains(&d));
    let week: Vec<&R> = tasks.iter().filter(near).collect();
    let pulse = percent(week.iter().filter(|x| x.b("completed")).count(), week.len());
    let high = tasks.iter().filter(|x| !x.b("completed") && x.s("priority") == "High").count();
    let mut upcoming: Vec<R> = tasks.iter().filter(|x| !x.b("completed") && fmt::days_until(x.s("due_date")).is_some_and(|d| d >= 0)).cloned().collect();
    upcoming.sort_by_key(|x| fmt::date_key(x.s("due_date")));
    upcoming.truncate(3);

    let held = moving("task").and_then(|id| find(&tasks, id));
    let columns: Vec<(bool, String, &str, Vec<R>)> = vec![
        (false, t("toDo"), "bg-cyan", visible.iter().filter(|x| !x.b("completed")).cloned().collect()),
        (true, t("done"), "bg-ok", visible.iter().filter(|x| x.b("completed")).cloned().collect()),
    ];
    let groups: Vec<(&str, String, &str, &str, Vec<R>)> = [
        ("overdue", t("overdue"), "alert-triangle", "text-bad"), ("today", t("today"), "sun", "text-warn"), ("week", t("thisWeek"), "clock", "text-brand-ink"),
        ("later", t("later"), "calendar-days", "text-ink-2"), ("noDate", t("noDueDate"), "circle-slash", "text-ink-3"), ("done", t("completed"), "check-circle-2", "text-ok"),
    ].into_iter().map(|(k, label, icon, color)| {
        let kind = |x: &R| if x.b("completed") { "done" } else { match fmt::days_until(x.s("due_date")) { None => "noDate", Some(d) if d < 0 => "overdue", Some(0) => "today", Some(1..=7) => "week", Some(_) => "later" } };
        (k, label, icon, color, visible.iter().take(n).filter(|x| kind(x) == k).cloned().collect::<Vec<_>>())
    }).filter(|g| !g.4.is_empty()).collect();
    rsx! {
        Page {
            PageHeader { eyebrow: t("workflowManagement"), title: t("currentTasks"), subtitle: t("tasksSub"),
                actions: rsx! { SelectButton { sel } button { class: "btn btn-primary h-11", onclick: new_task, Icon { n: "plus", s: 18.0 } {t("newTask")} } }
            }
            div { class: "flex flex-wrap items-center gap-3 mb-7",
                SearchInput { value: search(), onchange: move |v| search.set(v), placeholder: t("searchTasks"), class: "flex-1 min-w-[220px]" }
                FilterChips { all: t("all"), total: tasks.len(), value: f, onchange: move |v| set_filter(filter, v), options: vec![
                    Opt { count: count("Active"), dot: "bg-info", ..opt("Active", t("active")) }, Opt { count: count("Completed"), dot: "bg-ok", ..opt("Completed", t("completed")) }, Opt { count: count("Overdue"), dot: "bg-bad", ..opt("Overdue", t("overdue")) },
                ] }
                Popover { open, width: 280.0, end: true,
                    trigger: rsx! { button { class: "btn h-10", class: if pid.is_some() { "btn-primary" } else { "btn-soft" }, Icon { n: "briefcase" } span { class: "max-w-[140px] truncate", {chosen.as_ref().map_or_else(|| t("allProjects"), |p| p.s("title").into())} } } },
                    MenuItem { active: pid.is_none(), onclick: move |_| { project.set(serde_json::Value::Null); open.set(false); }, {t("allProjects")} }
                    for p in projects.iter().filter(|p| tasks.iter().any(|x| x.i("project_id") == p.id())) {
                        {
                            let id = p.id();
                            let left = tasks.iter().filter(|x| x.i("project_id") == id && !x.b("completed")).count();
                            rsx! { MenuItem { key: "{id}", active: pid == Some(id), onclick: move |_| { project.set(id); open.set(false); }, right: rsx! { span { class: "text-[11px] text-ink-3", "{left}" } }, {p.s("title").to_owned()} } }
                        }
                    }
                }
                Segmented { value: vw.clone(), onchange: move |v: String| view.set(v), options: vec![opt_icon("board", t("board"), "columns-3"), opt_icon("list", t("list"), "rows-3"), opt_icon("timeline", t("timelineView"), "gantt-chart")] }
            }
            Marquee { kind: "task", class: "min-h-[40vh]", onselect: move |x| sel.boxed(x),
                if tasks.is_empty() {
                    Empty { icon: "list-todo", title: t("noTasksYet"), text: t("noTasksText"), action: rsx! { button { class: "btn btn-primary", onclick: new_task, Icon { n: "plus" } {t("newTask")} } } }
                } else if vw == "board" {
                    div { class: "grid grid-cols-2 gap-6",
                        for (done, label, dot, list) in columns {
                            div { key: "{done}", onpointerenter: move |_| if moving("task").is_some() { over.set(Some(done)) }, class: "rounded-[28px] p-2 -m-2 transition-all", class: if held.is_some() && over() == Some(done) { "bg-brand-soft/60 ring-2 ring-brand/40" },
                                div { class: "flex items-center gap-2.5 px-2 mb-4", span { class: "w-2 h-2 rounded-full {dot}" } h3 { class: "font-display text-lg font-bold text-ink", "{label}" } {count_badge(list.len())} }
                                div { class: "space-y-3.5",
                                    if done && list.is_empty() { p { class: "text-sm text-ink-3 text-center py-10 rounded-3xl bg-soft/60", {t("dropToComplete")} } }
                                    for x in list.into_iter().take(n) {
                                        Task { key: "{x.id()}", x: x.clone(), sel, card: true, ondrop: move |()| if over.take().is_some_and(|to| to != x.b("completed")) { toggle_task(&x) } }
                                    }
                                    if !done {
                                        button { onclick: new_task, class: "w-full h-16 rounded-3xl flex items-center justify-center gap-2.5 text-sm font-semibold text-ink-2 hover:text-brand-ink hover:bg-brand-soft/50 transition-all border-2 border-dashed border-line",
                                            span { class: "w-7 h-7 rounded-full bg-ink-2 text-card grid place-items-center", Icon { n: "plus", s: 15.0 } } {tr!("addTaskTo", c = label)} }
                                    }
                                }
                            }
                        }
                    }
                } else if visible.is_empty() {
                    Empty { icon: "list-todo", title: t("noMatches") }
                } else if vw == "list" {
                    div { class: "flex flex-col gap-2", for x in visible.iter().take(n).cloned() { Task { key: "{x.id()}", x, sel } } }
                } else {
                    div { class: "space-y-9",
                        for (k, label, icon, color, list) in groups {
                            section { key: "{k}",
                                h3 { class: "flex items-center gap-2 font-display font-bold text-lg mb-3 {color}", Icon { n: icon, s: 18.0 } "{label}" {count_badge(list.len())} }
                                div { class: "flex flex-col gap-2 border-s-2 border-line/70 ps-4 ms-2", for x in list { Task { key: "{x.id()}", x, sel } } }
                            }
                        }
                    }
                }
            }
            if !tasks.is_empty() {
                div { class: "grid grid-cols-[minmax(0,1.8fr)_minmax(0,1fr)] gap-6 mt-14",
                    div { class: "relative overflow-hidden rounded-[32px] hero-gradient text-white p-10 shadow-glow",
                        p { class: "text-[11px] font-bold uppercase tracking-[0.2em] text-white/70", {t("productivityPulse")} }
                        h3 { class: "font-display text-[2.6rem] font-extrabold tracking-[-0.035em] leading-[1.08] mt-4 max-w-lg", {tr!("pulseTitle", n = pulse)} }
                        p { class: "text-white/75 mt-3 text-[15px]", if high > 0 { {tr!("pulseHigh", n = high)} } else { {t("pulseClear")} } }
                        button { onclick: move |_| { filter.set("Overdue"); view.set("list"); }, class: "btn mt-7 bg-white text-[#2a1fb0] hover:bg-white/90 h-11", {t("reviewOverdue")} }
                    }
                    div { class: "rounded-[32px] bg-raised/50 p-7",
                        h3 { class: "font-display text-2xl font-extrabold tracking-tight text-brand-ink", {t("upcomingDeadlines")} }
                        div { class: "space-y-3 mt-5",
                            if upcoming.is_empty() { p { class: "text-sm text-ink-3", {t("nothingUpcoming")} } }
                            for x in upcoming {
                                button { key: "{x.id()}", onclick: { let id = x.id(); move |_| go(format!("/tasks/{id}")) }, class: "w-full flex items-center gap-3.5 text-start group",
                                    span { class: "w-12 h-12 rounded-2xl bg-card shadow-soft grid place-items-center text-brand-ink transition-transform group-hover:scale-105", Icon { n: "calendar-days", s: 18.0 } }
                                    span { class: "min-w-0", span { class: "block font-semibold text-sm text-ink truncate group-hover:text-brand-ink", {x.s("title").to_owned()} }
                                        span { class: "block text-xs text-ink-3", {match fmt::days_until(x.s("due_date")) { Some(0) => t("today"), Some(1) => t("tomorrow"), _ => fmt::date_short(x.s("due_date")) }} " · " {x.s("project_title").to_owned()} } }
                                }
                            }
                        }
                    }
                }
            }
        }
        SelectionBar { sel, all: ids, ondelete: move |ids: Vec<i64>| ask_delete(tr!("deleteNTasks", n = ids.len()), t("cannotUndo"), move || {
            let failed = ids.iter().filter(|id| with_session(|s| s.write(|db| store::tasks::delete(db, **id))).is_err()).count();
            bump();
            if failed > 0 { toast_error(tr!("someFailed", n = failed)) } else { toast(t("deleted")) }
            sel.exit();
        }) }
    }
}

/* ── One task ───────────────────────────────────────── */

#[component]
pub fn TaskPage(id: i64) -> Element {
    let Some(x) = find(&tasks(), id) else { return rsx! { Page { Empty { icon: "list-todo", title: t("taskNotFound"), action: rsx! { button { class: "btn btn-primary", onclick: move |_| go("/tasks"), {t("backToTasks")} } } } } } };
    let project = find(&projects(), x.i("project_id"));
    let (done, locked) = (x.b("completed"), locked(&x));
    let others: Vec<R> = tasks().iter().filter(|y| y.i("project_id") == x.i("project_id") && y.id() != id).take(6).cloned().collect();
    let (a, b, c) = (x.clone(), x.clone(), x.clone());
    let due = if x.b("due_date") { fmt::date(x.s("due_date")) } else { "—".into() };
    let facts = [("calendar-days", t("dueDate"), rsx! { "{due}" }), ("clock", t("status"), rsx! { Due { date: x.s("due_date"), done } }), ("flag", t("priority"), rsx! { {t(&priority(&x).to_lowercase())} })];
    rsx! {
        Page { class: "max-w-[1100px]",
            BackLink { label: t("back") }
            div { class: "flex items-end justify-between gap-6 mb-10",
                div { class: "min-w-0",
                    div { class: "flex items-center gap-3 mb-3",
                        Tag { tone: tone_of(priority(&x)), {t(&format!("{}Priority", priority(&x).to_lowercase()))} }
                        span { class: "text-[11px] font-bold uppercase tracking-[0.14em]", class: if done { "text-ok" } else { "text-ink-3" }, {t(if done { "completed" } else { "inProgress" })} }
                    }
                    h1 { class: "font-display text-5xl font-extrabold tracking-[-0.04em] leading-[1.05] text-balance", class: if done { "text-ink-3 line-through" } else { "text-ink" }, {x.s("title").to_owned()} }
                }
                div { class: "flex gap-2 shrink-0",
                    button { class: "btn btn-danger btn-icon h-11 w-11", disabled: locked, onclick: move |_| delete_task(&a), Icon { n: "trash-2", s: 17.0 } }
                    button { class: "btn btn-soft h-11", onclick: move |_| edit("task", &b), Icon { n: "pencil" } {t("edit")} }
                    button { class: "btn h-11", class: if done { "btn-soft" } else { "btn-primary" }, disabled: locked, onclick: move |_| toggle_task(&c), Icon { n: if done { "circle" } else { "check-circle-2" }, s: 17.0 } {t(if done { "markIncomplete" } else { "markComplete" })} }
                }
            }
            if locked { div { class: "mb-6 flex items-center gap-2 p-3.5 rounded-2xl bg-warn/10 text-warn text-sm font-medium", Icon { n: "lock" } {t("lockedTask")} } }
            div { class: "grid grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)] gap-6 items-start",
                div { class: "space-y-6",
                    div { class: "item-in surface p-7", p { class: "kicker mb-3", {t("description")} } if x.b("description") { p { class: "text-[15px] leading-relaxed text-ink-2 whitespace-pre-wrap", {x.s("description").to_owned()} } } else { p { class: "text-sm text-ink-3 italic", {t("noDescription")} } } }
                    div { class: "grid grid-cols-3 gap-4",
                        for (icon, name, value) in facts { div { key: "{icon}", class: "item-in surface p-5", div { class: "w-10 h-10 rounded-xl bg-brand-soft text-brand-ink grid place-items-center mb-3", Icon { n: icon, s: 17.0 } } p { class: "kicker", "{name}" } div { class: "font-display font-bold text-ink mt-1", {value} } } }
                    }
                    div { class: "text-xs text-ink-3 flex gap-4 px-1", span { {tr!("createdOn", d = fmt::date(x.s("created_at")))} } span { {tr!("updatedOn", d = fmt::date(x.s("updated_at")))} } }
                }
                if let Some(p) = project {
                    div { class: "item-in surface overflow-hidden",
                        div { class: "relative h-32 overflow-hidden cursor-pointer group", onclick: { let id = p.id(); move |_| go(format!("/projects/{id}")) },
                            if p.b("image_url") { Picture { url: p.s("image_url"), width: 640, class: "w-full h-full object-cover transition-transform duration-700 group-hover:scale-105" } } else { div { class: "w-full h-full hero-gradient" } }
                            div { class: "absolute inset-0 bg-gradient-to-t from-black/60 to-transparent" }
                            div { class: "absolute bottom-3 start-4 end-4 flex items-end justify-between text-white",
                                div { class: "min-w-0", p { class: "text-[10px] font-bold uppercase tracking-[0.16em] text-white/70", {t("project")} } p { class: "font-display font-extrabold text-lg truncate", {p.s("title").to_owned()} } }
                                Icon { n: "arrow-up-right", s: 18.0, class: "shrink-0 rtl:-scale-x-100" }
                            }
                        }
                        div { class: "p-5 space-y-4",
                            div { class: "flex items-center justify-between", Link { to: format!("/clients/{}", p.i("client_id")), class: "flex items-center gap-2 text-sm text-ink-2 hover:text-brand-ink", ClientAvatar { row: p.clone(), size: 24.0 } {p.s("client_name").to_owned()} } StatusBadge { value: p.s("status") } }
                            div { div { class: "flex justify-between text-xs mb-1.5", span { class: "text-ink-3", {t("progress")} } span { class: "font-bold text-ink", "{p.n(\"progress\")}%" } } Progress { value: p.n("progress") } }
                            if !others.is_empty() {
                                div { p { class: "kicker mb-2", {t("otherTasks")} }
                                    div { class: "space-y-1",
                                        for y in others { Link { key: "{y.id()}", to: format!("/tasks/{}", y.id()), class: "flex items-center gap-2.5 p-2 rounded-xl hover:bg-soft transition-colors",
                                            if y.b("completed") { Icon { n: "check-circle-2", s: 15.0, class: "text-ok shrink-0" } } else { Icon { n: "circle", s: 15.0, class: "text-ink-3 shrink-0" } }
                                            span { class: "text-[13px] truncate", class: if y.b("completed") { "text-ink-3 line-through" } else { "text-ink" }, {y.s("title").to_owned()} } } }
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

/* ── The window to add or edit a task ───────────────── */

/// The projects to choose from.
pub fn project_choices(paused: bool) -> Vec<Choice> {
    projects().iter().filter(|p| paused || !is_paused(p.s("status"))).map(|p| Choice { sub: p.s("client_name").into(), ..choice(p.id(), p.s("title")) }).collect()
}

#[component]
pub fn TaskEditor(item: Option<R>, preset: Row) -> Element {
    let id = item.as_ref().map(|x| x.id());
    let mut problem = use_signal(String::new);
    let form = use_form(|| {
        let mut f = row! { "project_id": "", "title": "", "description": "", "due_date": "", "priority": "Medium" };
        f.extend(preset.clone());
        if let Some(x) = &item { for (k, v) in f.iter_mut() { if !x.v(k).is_null() { *v = x.v(k).clone() } } }
        let d = fmt::parse_date(f.s("due_date")).map(fmt::iso).unwrap_or_default();
        f.insert("due_date".into(), d.into());
        f
    });
    let close = |()| close_editor();
    let save = move |()| {
        let mut data = form.all();
        let Ok(project) = form.text("project_id").parse::<i64>() else { return problem.set(t("pickProject")) };
        let title = form.text("title").trim().to_owned();
        if title.is_empty() { return problem.set(t("titleRequired")); }
        data.insert("project_id".into(), project.into());
        data.insert("title".into(), title.into());
        if !data.b("due_date") { data.insert("due_date".into(), serde_json::Value::Null); }
        match with_session(|s| s.write(|db| match id { Some(id) => store::tasks::edit(db, id, &data), None => store::tasks::create(db, &data) })) {
            Ok(_) => { bump(); toast(t(if id.is_some() { "taskUpdated" } else { "taskCreated" })); close_editor(); }
            Err(e) => problem.set(e.0),
        }
    };
    let project = find(&projects(), form.text("project_id").parse().unwrap_or(0)).map_or_else(|| "—".to_owned(), |p| p.s("title").into());
    rsx! {
        Modal { icon: "list-todo", title: t(if id.is_some() { "editTask" } else { "newTask" }), subtitle: item.as_ref().map_or_else(|| t("newTaskSub"), |x| x.s("title").into()), onclose: close,
            footer: rsx! { SaveButtons { label: t("saveTask"), oncancel: close, onsave: save } },
            div { class: "space-y-5 pt-2",
                Field { label: format!("{} *", t("project")), if id.is_some() { div { class: "field flex items-center text-ink-2", "{project}" } } else { Select { value: form.text("project_id"), choices: project_choices(false), placeholder: t("selectProject"), onchange: move |v: String| form.set("project_id", v) } } }
                Field { label: format!("{} *", t("taskTitle")), Input { form, name: "title", focus: true, class: "text-base font-semibold", placeholder: t("taskTitlePh"), onenter: save } }
                Field { label: t("description"), TextArea { form, name: "description", rows: 4, placeholder: t("descriptionPh") } }
                div { class: "grid grid-cols-2 gap-4",
                    Field { label: t("dueDate"), DateInput { form, name: "due_date" } }
                    Field { label: t("priority"), Segmented { grow: true, class: "w-full", value: form.text("priority"), onchange: move |v: String| form.set("priority", v), options: priority_options() } }
                }
                Problem { text: problem() }
            }
        }
    }
}
