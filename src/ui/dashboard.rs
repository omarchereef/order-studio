//! The first screen: what matters today, in widgets that can be moved and resized.
use dioxus_native::prelude::*;
use serde_json::{Value, json};

use super::ctx::*;
use super::kit::*;
use super::lists::has;
use super::projects::{ProjectDrawer, delete_project};
use super::tasks::{delete_task, toggle_task};
use super::{clients, fmt, notes};
use crate::store;
use crate::value::Get;
use crate::{row, tr};

/* ── The grid ───────────────────────────────────────── */

const COLS: i64 = 12;
const ROW: f64 = 40.0;
const GAP: f64 = 24.0;

#[derive(Clone, PartialEq)]
struct Widget {
    id: &'static str,
    title: String,
    node: Element,
    w: i64,
    h: i64,
}
#[derive(Clone, Copy, PartialEq, Debug)]
struct Place {
    id: &'static str,
    x: i64,
    y: i64,
    w: i64,
    h: i64,
}
impl Place {
    fn hits(&self, o: &Self) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
}

/// Everything goes up as far as it can. The one being moved keeps its place, the others make room.
fn compact(places: &[Place], moved: Option<&str>) -> Vec<Place> {
    let mut order: Vec<&Place> = places.iter().collect();
    order.sort_by_key(|p| (p.y * 2 + if moved.is_some() && Some(p.id) != moved { 3 } else { 0 }, p.x));
    let mut done: Vec<Place> = vec![];
    for p in order {
        let mut p = *p;
        while done.iter().any(|d| d.hits(&p)) { p.y += 1 }
        while p.y > 0 && !done.iter().any(|d| d.hits(&Place { y: p.y - 1, ..p })) { p.y -= 1 }
        done.push(p);
    }
    done
}
/// Where the widgets go: their saved places, or one after the other.
fn places(widgets: &[Widget], saved: &Value) -> Vec<Place> {
    let (mut x, mut y, mut row) = (0, 0, 0);
    let hidden = |id: &str| saved["hidden"].as_array().is_some_and(|h| h.iter().any(|v| v == id));
    let known = saved["layout"].as_array().is_some_and(|l| !l.is_empty());
    let all: Vec<Place> = widgets.iter().filter(|w| !hidden(w.id)).map(|w| {
        if let Some(l) = saved["layout"].as_array().into_iter().flatten().find(|l| l["i"] == w.id) {
            let n = |k: &str| l[k].as_i64().unwrap_or(0);
            let width = n("w").clamp(3, COLS);
            return Place { id: w.id, x: n("x").clamp(0, COLS - width), y: n("y").clamp(0, 9999), w: width, h: n("h").max(3) };
        }
        if x + w.w > COLS { x = 0; y += row; row = 0; }
        let p = Place { id: w.id, x, y: if known { 10_000 + y } else { y }, w: w.w, h: w.h };
        x += w.w;
        row = row.max(w.h);
        p
    }).collect();
    compact(&all, None)
}
fn to_json(places: &[Place]) -> Value {
    places.iter().map(|p| json!({ "i": p.id, "x": p.x, "y": p.y, "w": p.w, "h": p.h })).collect()
}

/// A widget being moved or resized: where the pointer started, and what it changes.
#[derive(Clone, Copy, PartialEq)]
struct Drag {
    id: &'static str,
    from: (f64, f64),
    size: Option<(bool, bool)>,
}

#[component]
fn Grid(widgets: Vec<Widget>, saved: Kept, editing: Signal<bool>) -> Element {
    let mut width = use_signal(|| 0.0);
    let mut drag = use_signal(|| None::<Drag>);
    let mut by = use_signal(|| (0.0, 0.0));
    let mut adding = use_signal(|| false);
    let mut editing = editing;
    let now = saved.get();
    let base = places(&widgets, &now);
    let step = (width() + GAP) / COLS as f64;
    let placed = match drag() {
        None => base,
        Some(d) => {
            let (dx, dy) = ((by().0 / step).round() as i64 * if rtl() { -1 } else { 1 }, (by().1 / (ROW + GAP)).round() as i64);
            let mut next = base;
            if let Some(p) = next.iter_mut().find(|p| p.id == d.id) {
                match d.size {
                    None => { p.x = (p.x + dx).clamp(0, COLS - p.w); p.y = (p.y + dy).max(0); }
                    Some((e, s)) => { if e { p.w = (p.w + dx).clamp(3, COLS - p.x) } if s { p.h = (p.h + dy).max(3) } }
                }
            }
            compact(&next, Some(d.id))
        }
    };
    let height = placed.iter().map(|p| p.y + p.h).max().unwrap_or(0) as f64 * (ROW + GAP);
    let hidden: Vec<Value> = now["hidden"].as_array().cloned().unwrap_or_default();
    let layout = to_json(&placed);
    let keep = { let hidden = hidden.clone(); move |layout: Value| saved.set(json!({ "layout": layout, "hidden": hidden })) };
    let hide = { let (layout, hidden) = (layout.clone(), hidden.clone()); use_callback(move |(id, on): (&'static str, bool)| { let mut h = hidden.clone(); h.retain(|v| v != id); if on { h.push(id.into()) } saved.set(json!({ "layout": layout, "hidden": h })); }) };
    let away: Vec<Widget> = widgets.iter().filter(|w| hidden.iter().any(|h| h == w.id)).cloned().collect();
    let shown: Vec<(Place, Widget)> = widgets.into_iter().filter_map(|w| Some((*placed.iter().find(|p| p.id == w.id)?, w))).collect();
    let mut grab = move |e: PointerEvent, id, size| { e.stop_propagation(); let p = e.client_coordinates(); by.set((0.0, 0.0)); drag.set(Some(Drag { id, from: (p.x, p.y), size })); };
    rsx! {
        div { class: "relative",
            if editing() {
                div { class: "relative z-30 mb-3 flex items-center gap-2 p-2 ps-4 rounded-2xl bg-card shadow-pop ring-1 ring-brand/30 fade-in",
                    span { class: "text-sm font-semibold text-ink me-auto", {t("dashEditHint")} }
                    Popover { open: adding, width: 250.0, end: true, trigger: rsx! { button { class: "btn btn-soft btn-sm", Icon { n: "plus", s: 14.0 } {t("addWidget")} } },
                        MenuLabel { {t("hiddenWidgets")} }
                        if away.is_empty() { p { class: "text-xs text-ink-3 px-2.5 py-2", {t("allWidgetsShown")} } }
                        for w in away { MenuItem { key: "{w.id}", icon: "plus", onclick: move |_| { hide.call((w.id, false)); adding.set(false); }, "{w.title}" } }
                    }
                    button { class: "btn btn-ghost btn-sm", onclick: move |_| saved.set(Value::Null), Icon { n: "rotate-ccw", s: 14.0 } {t("reset")} }
                    button { class: "btn btn-primary btn-sm", onclick: move |_| editing.set(false), Icon { n: "check", s: 14.0 } {t("done")} }
                }
            }
            div { class: "relative", style: "height:{height}px", onpointerup: move |_| drag.set(None), onresize: move |e| if let Ok(s) = e.get_border_box_size() && s.width != width() { width.set(s.width) },
                if width() > 0.0 {
                    for (p, w) in shown {
                        {
                            let held = drag().is_some_and(|d| d.id == p.id);
                            let side = if rtl() { "right" } else { "left" };
                            let place = format!("{side}:{}px;top:{}px;width:{}px;height:{}px", p.x as f64 * step, p.y as f64 * (ROW + GAP), p.w as f64 * step - GAP, p.h as f64 * (ROW + GAP) - GAP);
                            rsx! {
                                div { key: "{w.id}", class: "absolute min-w-0", class: if editing() { "rounded-[28px] bg-brand-soft/20 transition-all duration-200" }, class: if held { "z-20 shadow-pop opacity-90" }, style: place,
                                    if editing() {
                                        div { class: "absolute inset-x-0 top-0 z-20 h-9 flex items-center gap-2 px-3 rounded-t-[26px] bg-brand/90 text-brand-on cursor-grab", onpointerdown: move |e| grab(e, p.id, None),
                                            Icon { n: "grip-vertical", s: 15.0 } span { class: "text-xs font-bold flex-1 truncate", "{w.title}" }
                                            button { title: t("hide"), class: "w-6 h-6 rounded-md grid place-items-center hover:bg-white/20", onpointerdown: move |e| e.stop_propagation(), onclick: move |_| hide.call((p.id, true)), Icon { n: "x", s: 14.0 } }
                                        }
                                        div { class: "absolute z-20 inset-y-9 end-0 w-2 cursor-ew-resize", onpointerdown: move |e| grab(e, p.id, Some((true, false))) }
                                        div { class: "absolute z-20 inset-x-0 bottom-0 h-2 cursor-ns-resize", onpointerdown: move |e| grab(e, p.id, Some((false, true))) }
                                        div { class: "absolute z-20 bottom-1 end-1 w-5 h-5 cursor-nwse-resize border-b-2 border-e-2 border-brand rounded-ee-2xl", onpointerdown: move |e| grab(e, p.id, Some((true, true))) }
                                    }
                                    div { class: "h-full overflow-y-auto overflow-x-hidden no-scrollbar", class: if editing() { "pt-10 pointer-events-none select-none" }, {w.node} }
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some(d) = drag() {
            Layer {
                div { class: "fixed inset-0 z-[90] cursor-grabbing",
                    onpointermove: move |e| { let p = e.client_coordinates(); by.set((p.x - d.from.0, p.y - d.from.1)); },
                    onpointerup: move |_| { keep(layout.clone()); drag.set(None); },
                }
            }
        }
    }
}

/* ── Widgets ────────────────────────────────────────── */

fn title(text: String, right: Element) -> Element {
    rsx! { div { class: "flex items-center justify-between mb-4", h2 { class: "font-display text-xl font-extrabold tracking-tight text-ink", "{text}" } {right} } }
}
fn see_all(to: &'static str) -> Element {
    rsx! { Link { to, class: "text-sm font-bold text-brand-ink hover:underline", {t("viewAll")} } }
}
fn add_button(kind: &'static str, text: String) -> Element {
    rsx! { button { class: "btn btn-soft btn-sm", onclick: move |_| create(kind), Icon { n: "plus", s: 14.0 } "{text}" } }
}
#[component]
fn Tile(#[props(into)] url: String, icon: &'static str) -> Element {
    rsx! { span { class: "w-10 h-10 rounded-xl bg-soft overflow-hidden grid place-items-center text-ink-3 shrink-0", if url.is_empty() { Icon { n: icon } } else { Picture { url, width: 96, class: "w-full h-full object-cover" } } } }
}
const PANEL: &str = "h-full rounded-[28px] bg-soft/70 dark:bg-card/60 p-5";

fn content_widgets() -> [Element; 3] {
    let all = content();
    let count = |f: &dyn Fn(&R) -> bool| all.iter().filter(|c| f(c)).count();
    let of = |stage: &'static str| count(&|c| c.s("stage") == stage);
    let week = count(&|c| c.s("stage") != "Published" && fmt::days_until(c.s("publish_date")).is_some_and(|d| (0..=7).contains(&d)));
    let going = count(&|c| !matches!(c.s("stage"), "Idea" | "Published"));
    let (ideas, published) = (of("Idea"), of("Published"));
    let deals: f64 = all.iter().map(|c| c.n("deal_amount")).sum();
    let stages: Vec<(&str, usize)> = store::modules::STAGES.iter().map(|s| (*s, all.iter().filter(|c| c.s("stage") == *s).count())).collect();
    let mut next: Vec<R> = all.iter().filter(|c| c.s("stage") != "Published").cloned().collect();
    next.sort_by_key(|c| fmt::date_key(c.s("publish_date")));
    let none = all.is_empty();
    [
        rsx! { div { class: "grid grid-cols-[repeat(auto-fit,minmax(220px,1fr))] gap-5",
            Stat { icon: "clapperboard", tone: "violet", label: t("inProgress"), value: going.to_string(), sub: tr!("nIdeas", n = ideas) }
            Stat { icon: "calendar-days", tone: "warn", label: t("thisWeek"), value: week.to_string(), sub: t("toPublish") }
            Stat { icon: "check-check", tone: "ok", label: t("published"), value: published.to_string() }
            Stat { icon: "wallet", hero: true, label: t("brandDeals"), value: fmt::money(deals.round()) }
        } },
        rsx! { section { class: PANEL, {title(t("pipeline"), see_all("/content"))}
            div { class: "grid grid-cols-[repeat(auto-fit,minmax(110px,1fr))] gap-2.5", for (s, n) in stages { Link { key: "{s}", to: "/content", class: "rounded-2xl bg-card p-3.5 hover:shadow-lift transition-shadow", p { class: "text-[11px] font-bold uppercase tracking-wider text-ink-3", {t(&format!("stage_{s}"))} } p { class: "font-display text-2xl font-extrabold text-ink mt-1", "{n}" } } } }
        } },
        rsx! { section { class: PANEL, {title(t("upcomingPosts"), add_button("content", t("add")))}
            div { class: "space-y-2",
                if none { p { class: "text-sm text-ink-3 py-6 text-center", {t("noContentYet")} } }
                for c in next.into_iter().take(8) {
                    button { key: "{c.id()}", onclick: { let c = c.clone(); move |_| edit("content", &c) }, class: "w-full flex items-center gap-3 p-2.5 rounded-2xl bg-card text-start hover:shadow-soft transition-shadow",
                        Tile { url: c.s("cover_url"), icon: "clapperboard" }
                        span { class: "flex-1 min-w-0", span { class: "block text-sm font-semibold text-ink truncate", {c.s("title").to_owned()} }
                            span { class: "flex items-center gap-1.5 text-[11px] text-ink-3", for p in c.v("platforms").as_array().into_iter().flatten().filter_map(Value::as_str) { Icon { key: "{p}", n: social_icon(p), s: 11.0 } } {t(&format!("stage_{}", c.s("stage")))} } }
                        span { class: "text-[11px] font-bold text-ink-2 whitespace-nowrap", if c.b("publish_date") { Due { date: c.s("publish_date") } } else { "—" } }
                    }
                }
            }
        } },
    ]
}

fn shop_widgets() -> [Element; 3] {
    let stats = read(store::modules::stats);
    let orders = orders();
    let low = children(&stats, "lowStock");
    [
        rsx! { div { class: "grid grid-cols-[repeat(auto-fit,minmax(220px,1fr))] gap-5",
            Stat { icon: "shopping-bag", tone: "info", label: t("openOrders"), value: stats.i("open").to_string(), sub: tr!("nTotal", n = stats.i("orders")) }
            Stat { icon: "wallet", tone: "ok", label: t("salesThisMonth"), value: fmt::money(stats.n("monthSales").round()) }
            Stat { icon: "shopping-cart", tone: "warn", label: t("expensesModule"), value: fmt::money(stats.n("expenses").round()) }
            Stat { icon: "wallet", hero: true, label: t("profit"), value: fmt::money(stats.n("profit").round()), sub: t("salesMinusExpenses") }
        } },
        rsx! { section { class: PANEL, {title(t("recentOrders"), add_button("order", t("newOrder")))}
            div { class: "space-y-2",
                if orders.is_empty() { p { class: "text-sm text-ink-3 py-6 text-center", {t("noOrdersYet")} } }
                for o in orders.iter().take(8) {
                    button { key: "{o.id()}", onclick: { let o = o.clone(); move |_| edit("order", &o) }, class: "w-full flex items-center gap-3 p-3 rounded-2xl bg-card text-start hover:shadow-soft transition-shadow",
                        span { class: "font-mono text-[12px] font-semibold text-ink-2", {o.s("number").to_owned()} }
                        span { class: "flex-1 min-w-0 text-sm font-semibold text-ink truncate", {[o.s("customer_name"), o.s("client_name"), "—"].into_iter().find(|x| !x.is_empty()).unwrap_or_default().to_owned()} }
                        span { class: "text-[11px] text-ink-3", {t(&format!("os_{}", o.s("status")))} }
                        span { class: "font-display font-extrabold text-ink", {fmt::money(o.n("total"))} }
                    }
                }
            }
        } },
        rsx! { section { class: PANEL, {title(t("lowStock"), see_all("/products"))}
            div { class: "space-y-2",
                if low.is_empty() { p { class: "text-sm text-ink-3 py-6 text-center", {t("allGood")} } }
                for p in low { div { key: "{p.id()}", class: "flex items-center gap-3 p-2.5 rounded-2xl bg-card", Tile { url: p.s("image_url"), icon: "package" } span { class: "flex-1 text-sm font-semibold text-ink truncate", {p.s("name").to_owned()} } span { class: "text-xs font-bold text-bad", {tr!("nInStock", n = p.i("stock"))} } } }
            }
        } },
    ]
}

/// What the task list is about: a client, a project, or everything.
#[derive(Clone, Copy, PartialEq)]
enum Focus {
    All,
    Client(i64),
    Project(i64),
}
fn flip(focus: Signal<Focus>, to: Focus) {
    let mut focus = focus;
    let on = *focus.peek() == to;
    focus.set(if on { Focus::All } else { to });
}

/// Clients as circles.
#[component]
fn Circles(list: Vec<R>, focus: Signal<Focus>, #[props(default)] faded: bool) -> Element {
    rsx! {
        div { class: "flex flex-wrap gap-x-4 gap-y-5",
            for c in list {
                {
                    let (id, m) = (c.id(), c.clone());
                    let on = focus() == Focus::Client(id);
                    rsx! {
                        button { key: "{id}", class: "group w-[84px] flex flex-col items-center text-center", onclick: move |_| if faded { go(format!("/clients/{id}")) } else { flip(focus, Focus::Client(id)) },
                            oncontextmenu: move |e| {
                                let (ed, n) = (m.clone(), m.clone());
                                let mut out = vec![Item::Header(m.s("full_name").into()), item("external-link", t("openClient"), move || go(format!("/clients/{id}")))];
                                if !faded { out.push(item("crosshair", t(if on { "clearFocus" } else { "focusTasks" }), move || flip(focus, Focus::Client(id)))) }
                                out.extend([item("pencil", t("editClient"), move || edit("client", &ed)), item("folder-plus", t("newProject"), move || create_with("project", row! { "client_id": id })), item("sticky-note", t("addNote"), move || clients::new_note(&n))]);
                                menu(&e, out);
                            },
                            span { class: "relative rounded-full p-[3px] transition-all duration-300 group-hover:-translate-y-1", class: if on { "bg-gradient-to-br from-brand-2 to-brand shadow-glow" } else { "bg-line/60 group-hover:bg-brand/40" },
                                span { class: "block rounded-full p-[2px] bg-canvas", ClientAvatar { row: c.clone(), size: 64.0, class: if faded { "opacity-80 group-hover:opacity-100 transition-opacity" } else { "" } } }
                                if !faded && c.i("active") > 0 { span { class: "absolute -bottom-0.5 -end-0.5 min-w-[22px] h-[22px] px-1 rounded-full bg-brand text-brand-on text-[11px] font-bold grid place-items-center ring-[3px] ring-canvas", "{c.i(\"active\")}" } }
                            }
                            span { class: "mt-2 text-[12.5px] font-semibold text-ink leading-tight line-clamp-2 group-hover:text-brand-ink transition-colors", {c.s("full_name").to_owned()} }
                            if c.b("company_name") { span { class: "text-[10.5px] text-ink-3 truncate max-w-full", {c.s("company_name").to_owned()} } }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ProjectLine(p: R, focus: Signal<Focus>, onopen: EventHandler<i64>) -> Element {
    let id = p.id();
    let on = focus() == Focus::Project(id);
    let late = fmt::days_until(p.s("deadline")).is_some_and(|d| d < 0);
    let (month, day) = fmt::month_day(p.s("deadline"));
    let m = p.clone();
    rsx! {
        div { onclick: move |_| onopen.call(id), class: "item-in group flex items-center gap-5 p-4 pe-5 rounded-3xl bg-card cursor-pointer transition-all duration-300 hover:shadow-lift hover:-translate-y-0.5 dark:hover:ring-1 dark:hover:ring-brand/30", class: if on { "ring-2 ring-brand" },
            oncontextmenu: move |e| { let (ed, d) = (m.clone(), m.clone()); menu(&e, vec![
                Item::Header(m.s("title").into()), item("external-link", t("viewDetails"), move || go(format!("/projects/{id}"))), item("list-todo", t("showTasks"), move || flip(focus, Focus::Project(id))),
                item("pencil", t("editProject"), move || edit("project", &ed)), item("plus", t("newTask"), move || create_with("task", row! { "project_id": id })), Item::Sep, item_danger("trash-2", t("delete"), move || delete_project(&d)),
            ]) },
            div { class: "w-16 h-16 rounded-2xl grid place-items-center shrink-0 transition-colors", class: if late { "bg-bad/10" } else { "bg-soft group-hover:bg-brand-soft" },
                div { class: "text-center leading-none", p { class: "text-[10px] font-bold tracking-wider", class: if late { "text-bad" } else { "text-ink-3" }, "{month}" } p { class: "font-display text-2xl font-extrabold mt-1", class: if late { "text-bad" } else { "text-brand-ink" }, "{day}" } }
            }
            div { class: "flex-1 min-w-0",
                div { class: "flex items-center gap-2", h3 { class: "font-display font-bold text-[1.05rem] text-ink truncate group-hover:text-brand-ink transition-colors", {p.s("title").to_owned()} } if p.s("priority") == "High" { Tag { tone: "bad", {t("urgent")} } } }
                div { class: "text-[13px] text-ink-3 flex items-center gap-1.5 mt-0.5", ClientAvatar { row: p.clone(), size: 16.0 } span { class: "truncate", {p.s("client_name").to_owned()} " · " Due { date: p.s("deadline") } } }
                div { class: "flex items-center gap-3 mt-2.5", Progress { value: p.n("progress"), height: "h-1", class: "flex-1" } span { class: "text-[11px] font-bold text-ink-2 w-9 text-end", "{p.n(\"progress\")}%" } }
            }
            button { title: t("showTasks"), onclick: move |e| { e.stop_propagation(); flip(focus, Focus::Project(id)) }, class: "shrink-0 w-10 h-10 rounded-xl grid place-items-center transition-all", class: if on { "bg-brand text-brand-on" } else { "text-ink-3 opacity-0 group-hover:opacity-100 hover:bg-brand-soft hover:text-brand-ink" }, Icon { n: "list-todo", s: 17.0 } }
        }
    }
}

#[component]
fn NextTask(x: R) -> Element {
    let (e, m, d, c, i) = (x.clone(), x.clone(), x.clone(), x.clone(), x.clone());
    rsx! {
        div { onclick: move |_| edit("task", &e), class: "group flex items-start gap-3 p-3.5 rounded-2xl bg-card cursor-pointer transition-all hover:shadow-soft dark:hover:bg-raised/60",
            oncontextmenu: move |ev| { let (a, b, d) = (m.clone(), m.clone(), m.clone()); let project = m.i("project_id"); menu(&ev, vec![
                Item::Header(m.s("title").into()), item("check", t("markDone"), move || toggle_task(&a)), item("pencil", t("edit"), move || edit("task", &b)), item("external-link", t("openProject"), move || go(format!("/projects/{project}"))), Item::Sep, item_danger("trash-2", t("delete"), move || delete_task(&d)),
            ]) },
            div { class: "pt-0.5", TaskCheck { checked: false, onchange: move |()| toggle_task(&c) } }
            div { class: "flex-1 min-w-0", p { class: "text-sm font-semibold text-ink leading-snug", {x.s("title").to_owned()} } p { class: "text-[11px] text-ink-3 mt-1 truncate", {x.s("project_title").to_owned()} " · " Due { date: x.s("due_date") } } }
            div { class: "relative flex flex-col items-end",
                PriorityTag { value: priority(&x), class: "transition-opacity group-hover:opacity-0" }
                div { class: "absolute top-0 end-0 flex opacity-0 group-hover:opacity-100 transition-opacity", Act { n: "pencil", onclick: move |()| edit("task", &i) } Act { n: "trash-2", danger: true, onclick: move |()| delete_task(&d) } }
            }
        }
    }
}

#[component]
pub fn Dashboard() -> Element {
    let mut focus = use_signal(|| Focus::All);
    let mut shown = use_signal(|| None::<i64>);
    let mut focus_open = use_signal(|| false);
    let mut editing = use_signal(|| false);
    let ws = workspace();
    let key = use_hook(|| &*format!("os-dash-{}", if ws.b("id") { ws.s("id") } else { "main" }).leak());
    let saved = use_kept(key, Value::Null);

    let projects = projects();
    let clients = clients::with_projects();
    let mut active: Vec<R> = projects.iter().filter(|p| p.s("status") == "Active").cloned().collect();
    active.sort_by_key(|p| fmt::date_key(p.s("deadline")));
    let mut open: Vec<R> = tasks().iter().filter(|x| !x.b("completed") && x.s("project_status") == "Active").cloned().collect();
    open.sort_by_key(|x| fmt::date_key(x.s("due_date")));
    let week = open.iter().filter(|x| fmt::days_until(x.s("due_date")).is_some_and(|d| d <= 7)).count();
    let stream: Vec<R> = open.iter().filter(|x| match focus() { Focus::All => true, Focus::Client(c) => x.i("client_id") == c, Focus::Project(p) => x.i("project_id") == p }).cloned().collect();
    let mut busy: Vec<R> = clients.iter().filter(|c| c.s("status") == "Active").cloned().collect();
    busy.sort_by_key(|c| std::cmp::Reverse(c.i("active")));
    let maybe: Vec<R> = clients.iter().filter(|c| c.s("status") == "Potential").cloned().collect();
    let about = match focus() { Focus::All => None, Focus::Client(c) => clients.iter().find(|x| x.id() == c).map(|x| x.s("full_name").to_owned()), Focus::Project(p) => find(&projects, p).map(|x| x.s("title").to_owned()) };
    let stars: Vec<R> = notes().iter().filter(|n| n.b("important")).cloned().collect();
    let payments = payments();
    let sum = |s: &str| payments.iter().filter(|p| p.s("status") == s).map(|p| p.n("amount")).sum::<f64>();
    let n_badge = |n: usize| rsx! { span { class: "text-[11px] font-bold text-ink-3 bg-raised rounded-md px-1.5 py-0.5", "{n}" } };
    let look = use_callback(move |id: i64| shown.set(Some(id)));

    let mut widgets: Vec<Widget> = vec![];
    let mut put = |id: &'static str, title: String, w: i64, h: i64, node: Element| widgets.push(Widget { id, title, node, w, h });
    let made = has("content").then(content_widgets);
    let shop = (has("orders") || has("products")).then(shop_widgets);
    if let Some([stats, ..]) = &made { put("contentStats", t("statsWidget"), 12, 4, stats.clone()) }
    if has("orders") && let Some([stats, ..]) = &shop { put("salesStats", t("statsWidget"), 12, 4, stats.clone()) }
    if has("projects") {
        put("stats", t("statsWidget"), 12, 4, rsx! { div { class: "grid grid-cols-[repeat(auto-fit,minmax(220px,1fr))] gap-5",
            Stat { icon: "briefcase", tone: "info", label: t("activeProjects"), value: active.len().to_string(), sub: tr!("ofTotal", n = projects.len()) }
            Stat { icon: "list-todo", tone: "warn", label: t("openTasks"), value: open.len().to_string(), sub: tr!("dueThisWeek", n = week) }
            Stat { icon: "users", tone: "violet", label: t("clients"), value: clients.len().to_string(), sub: tr!("nActive", n = busy.len()) }
            Stat { icon: "wallet", hero: true, label: t("totalIncome"), value: fmt::money(sum("Received").round()), sub: tr!("pendingAmount", v = fmt::money(sum("Pending"))) }
        } });
    }
    if !stars.is_empty() {
        put("notes", t("importantNotes"), 12, 7, rsx! { section { class: "rounded-[28px] p-6 bg-warn/[.07] ring-1 ring-inset ring-warn/25 fade-in",
            div { class: "flex items-center justify-between mb-4",
                h2 { class: "flex items-center gap-2.5 font-display text-lg font-extrabold tracking-tight text-ink", span { class: "w-8 h-8 rounded-xl bg-warn/15 text-warn grid place-items-center", Icon { n: "star", fill: true } } {t("importantNotes")} {n_badge(stars.len())} }
                Link { to: "/notes", class: "text-sm font-bold text-brand-ink hover:underline flex items-center gap-1", {t("allNotes")} Icon { n: "arrow-up-right", s: 15.0, class: "rtl:-scale-x-100" } }
            }
            div { class: notes::GRID, for n in stars.into_iter().take(8) { notes::NoteCard { key: "{n.id()}", n, compact: true } } }
        } });
    }
    if let Some([_, pipeline, next]) = made { put("contentPipeline", t("pipeline"), 6, 5, pipeline); put("upcomingContent", t("upcomingPosts"), 6, 9, next); }
    if let Some([_, recent, low]) = shop {
        if has("orders") { put("recentOrders", t("recentOrders"), 7, 9, recent) }
        if has("products") { put("lowStock", t("lowStock"), 5, 9, low) }
    }
    if has("projects") {
        let lines = active.clone();
        put("timeline", t("projectTimeline"), 7, 11, rsx! { section {
            div { class: "flex items-end justify-between mb-5",
                div { h2 { class: "font-display text-2xl font-extrabold tracking-tight text-ink", {t("projectTimeline")} } p { class: "text-sm text-ink-3 mt-0.5", {t("timelineSub")} } }
                Link { to: "/projects", class: "text-sm font-bold text-brand-ink hover:underline flex items-center gap-1", {t("viewAll")} Icon { n: "arrow-up-right", s: 15.0, class: "rtl:-scale-x-100" } }
            }
            if lines.is_empty() { Empty { icon: "sparkles", title: t("noActiveProjects"), text: t("noActiveProjectsText"), action: rsx! { button { class: "btn btn-primary", onclick: move |_| create("project"), Icon { n: "plus" } {t("newProject")} } } } }
            div { class: "space-y-3", for p in lines { ProjectLine { key: "{p.id()}", p, focus, onopen: look } } }
        } });
        let (people, works) = (busy.clone(), active.clone());
        put("upNext", t("upNext"), 5, 11, rsx! { section { class: "rounded-[28px] bg-soft/70 dark:bg-card/60 p-6",
            div { class: "flex items-center justify-between gap-3 mb-4",
                div { class: "flex items-center gap-2.5", h2 { class: "font-display text-xl font-extrabold tracking-tight text-ink", {t("upNext")} } {n_badge(stream.len())} }
                Popover { open: focus_open, width: 260.0, end: true, trigger: rsx! { button { class: "btn btn-sm", class: if focus() == Focus::All { "btn-soft" } else { "btn-primary" }, Icon { n: "crosshair", s: 14.0 } {t("focus")} } },
                    MenuItem { active: focus() == Focus::All, onclick: move |_| { focus.set(Focus::All); focus_open.set(false); }, {t("allActiveTasks")} }
                    if !people.is_empty() { MenuLabel { {t("byClient")} } }
                    for c in people { MenuItem { key: "c{c.id()}", active: focus() == Focus::Client(c.id()), onclick: { let id = c.id(); move |_| { focus.set(Focus::Client(id)); focus_open.set(false); } }, {c.s("full_name").to_owned()} } }
                    if !works.is_empty() { MenuLabel { {t("byProject")} } }
                    for p in works { MenuItem { key: "p{p.id()}", active: focus() == Focus::Project(p.id()), onclick: { let id = p.id(); move |_| { focus.set(Focus::Project(id)); focus_open.set(false); } }, {p.s("title").to_owned()} } }
                }
            }
            if let Some(name) = about {
                div { class: "flex items-center gap-2 mb-3 ps-3 pe-1.5 h-9 rounded-xl bg-brand-soft text-brand-ink text-xs font-semibold", Icon { n: "crosshair", s: 13.0 } span { class: "flex-1 truncate", "{name}" } button { onclick: move |_| focus.set(Focus::All), class: "w-6 h-6 rounded-md grid place-items-center hover:bg-card/60", Icon { n: "x", s: 13.0 } } }
            }
            div { class: "space-y-2 max-h-[620px] overflow-y-auto -mx-1 px-1",
                if stream.is_empty() {
                    div { class: "py-10 text-center flex flex-col items-center", div { class: "w-12 h-12 rounded-2xl bg-ok/10 text-ok grid place-items-center mb-3", Icon { n: "check-check", s: 22.0 } } p { class: "font-semibold text-ink text-sm", {t("allCaughtUp")} } p { class: "text-xs text-ink-3 mt-1", {t("allCaughtUpText")} } }
                }
                for x in stream { NextTask { key: "{x.id()}", x } }
            }
            Link { to: "/tasks", class: "mt-4 btn btn-soft w-full h-11 bg-card dark:bg-raised/60 text-[13px] uppercase tracking-[0.12em]", {t("viewAllTasks")} }
        } });
    }
    if has("clients") {
        put("activeClients", t("activeClients"), 6, 6, if busy.is_empty() { rsx! { p { class: "text-sm text-ink-3", {t("noActiveClients")} } } } else { rsx! { section {
            div { class: "flex items-end justify-between mb-5", div { h2 { class: "font-display text-xl font-extrabold tracking-tight text-ink", {t("activeClients")} } p { class: "text-sm text-ink-3 mt-0.5", {t("focusHint")} } } {see_all("/clients")} }
            Circles { list: busy, focus }
        } } });
        put("potentialClients", t("potentialClients"), 6, 6, rsx! { section {
            div { class: "flex items-end justify-between mb-5",
                div { h2 { class: "font-display text-xl font-extrabold tracking-tight text-ink flex items-center gap-2", {t("potentialClients")} {n_badge(maybe.len())} } p { class: "text-sm text-ink-3 mt-0.5", {t("potentialHint")} } }
                button { class: "btn btn-soft btn-sm", onclick: move |_| create("client"), Icon { n: "user-plus", s: 14.0 } {t("add")} }
            }
            if maybe.is_empty() { p { class: "text-sm text-ink-3 py-6", {t("noPotential")} } } else { Circles { list: maybe, focus, faded: true } }
        } });
    }

    let name = SETTINGS.read().s("name").split(' ').next().unwrap_or("").to_owned();
    let hello = if name.is_empty() { format!("{}.", fmt::greeting()) } else { format!("{}, {name}.", fmt::greeting()) };
    let main = |kind: &'static str, text: String| rsx! { button { class: "btn btn-primary h-11", onclick: move |_| create(kind), Icon { n: "plus", s: 17.0 } "{text}" } };
    rsx! {
        Page {
            PageHeader { eyebrow: fmt::date_long(fmt::today()), title: hello, subtitle: if has("projects") { tr!("dashSubtitle", tasks = week, projects = active.len()) } else { ws.s("name").to_owned() },
                actions: rsx! {
                    button { class: "btn h-11", class: if editing() { "btn-primary" } else { "btn-soft" }, title: t("customizeDashboard"), onclick: move |_| editing.toggle(), Icon { n: "sliders-horizontal", s: 17.0 } span { class: "hidden xl:inline", {t("customize")} } }
                    button { class: "btn btn-soft h-11", onclick: move |_| create("note"), Icon { n: "sticky-note", s: 17.0 } {t("quickNote")} }
                    if has("projects") { button { class: "btn btn-soft h-11", onclick: move |_| create("task"), Icon { n: "plus", s: 17.0 } {t("newTask")} } }
                    if has("content") { {main("content", t("newContent"))} }
                    if has("orders") { {main("order", t("newOrder"))} }
                    if has("projects") && !has("content") && !has("orders") { {main("project", t("newProject"))} }
                }
            }
            Grid { widgets, saved, editing }
        }
        if let Some(id) = shown() { ProjectDrawer { id, onclose: move |()| shown.set(None) } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(id: &'static str, x: i64, y: i64, w: i64, h: i64) -> Place {
        Place { id, x, y, w, h }
    }
    #[test]
    fn widgets_go_up_and_make_room() {
        let all = [at("a", 0, 0, 12, 4), at("b", 0, 9, 7, 5), at("c", 7, 9, 5, 5)];
        assert_eq!(compact(&all, None), [at("a", 0, 0, 12, 4), at("b", 0, 4, 7, 5), at("c", 7, 4, 5, 5)]);
        // b moved over a: a goes under it
        let moved = compact(&[at("a", 0, 0, 12, 4), at("b", 0, 1, 7, 5), at("c", 7, 4, 5, 5)], Some("b"));
        assert_eq!(moved.iter().find(|p| p.id == "b"), Some(&at("b", 0, 0, 7, 5)));
        assert_eq!(moved.iter().find(|p| p.id == "a").map(|p| p.y), Some(5));
        assert!(moved.iter().enumerate().all(|(i, p)| moved[i + 1..].iter().all(|o| !p.hits(o))));
    }
    #[test]
    fn a_new_widget_goes_to_the_end() {
        let w = |id, w, h| Widget { id, title: String::new(), node: VNode::empty(), w, h };
        let list = [w("stats", 12, 4), w("timeline", 7, 11), w("upNext", 5, 11)];
        assert_eq!(places(&list, &Value::Null), [at("stats", 0, 0, 12, 4), at("timeline", 0, 4, 7, 11), at("upNext", 7, 4, 5, 11)]);
        let saved = json!({ "layout": [{ "i": "timeline", "x": 0, "y": 0, "w": 12, "h": 5 }], "hidden": ["upNext"] });
        assert_eq!(places(&list, &saved), [at("timeline", 0, 0, 12, 5), at("stats", 0, 5, 12, 4)]);
        assert_eq!(to_json(&places(&list, &saved))[0]["i"], "timeline");
    }
}
