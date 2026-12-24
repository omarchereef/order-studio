//! What the Projects and Clients screens share: a toolbar to customise, sorting with saved orders, choosing several.
use std::cell::RefCell;
use std::rc::Rc;

use dioxus_native::prelude::*;
use serde_json::{Value, json};

use super::ctx::*;
use super::drag::{FloatingBar, Sortable};
use super::kit::*;
use crate::store::orders::{self, Kind, Saved};
use crate::tr;
use crate::value::Get;

/* ── Choosing several ───────────────────────────────── */

#[derive(Clone, Copy, PartialEq)]
pub struct Selection {
    on: Signal<bool>,
    ids: Signal<Vec<i64>>,
}
/// How a card looks while several are being chosen
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Pick {
    #[default]
    Off,
    No,
    Yes,
}
pub fn use_selection() -> Selection {
    let s = Selection { on: use_signal(|| false), ids: use_signal(Vec::new) };
    use_keys(move |k| { let hit = k.key == "Escape" && *s.on.peek(); if hit { s.exit() } hit });
    s
}
impl Selection {
    pub fn on(&self) -> bool {
        (self.on)()
    }
    pub fn ids(&self) -> Vec<i64> {
        self.ids.read().clone()
    }
    pub fn set(mut self, ids: Vec<i64>) {
        self.ids.set(ids);
    }
    pub fn begin(mut self, id: Option<i64>) {
        self.on.set(true);
        if let Some(id) = id && !self.ids.peek().contains(&id) { self.ids.write().push(id) }
    }
    pub fn exit(mut self) {
        self.on.set(false);
        self.ids.write().clear();
    }
    pub fn toggle(mut self, id: i64) {
        let had = self.ids.peek().contains(&id);
        let mut ids = self.ids.write();
        if had { ids.retain(|i| *i != id) } else { ids.push(id) }
    }
    pub fn pick(&self, id: i64) -> Pick {
        if !self.on() { Pick::Off } else if self.ids.read().contains(&id) { Pick::Yes } else { Pick::No }
    }
    /// What the selection box touched
    pub fn boxed(self, (ids, add): (Vec<i64>, bool)) {
        if ids.is_empty() && !add { return self.exit(); }
        self.begin(None);
        let mut all = if add { self.ids() } else { vec![] };
        all.extend(ids.into_iter().filter(|i| !all.contains(i)).collect::<Vec<_>>());
        self.set(all);
    }
    /// A click on a thing: true when it only changed the selection.
    pub fn clicked(self, id: i64, e: &MouseEvent) -> bool {
        if *self.on.peek() { self.toggle(id); return true; }
        let ctrl = e.modifiers().ctrl() || e.modifiers().meta();
        if ctrl { self.begin(Some(id)) }
        ctrl
    }
}
#[component]
pub fn SelectButton(sel: Selection) -> Element {
    rsx! {
        button { class: "btn h-11", class: if sel.on() { "btn-primary" } else { "btn-soft" }, onclick: move |_| if sel.on() { sel.exit() } else { sel.begin(None) },
            Icon { n: "mouse-pointer-click", s: 17.0 } {t("select")}
        }
    }
}
#[component]
pub fn SelectionBar(sel: Selection, all: Vec<i64>, ondelete: EventHandler<Vec<i64>>, extra: Option<Element>) -> Element {
    if !sel.on() { return VNode::empty(); }
    let ids = sel.ids();
    let full = !all.is_empty() && ids.len() == all.len();
    rsx! {
        FloatingBar {
            span { class: "grid place-items-center min-w-7 h-7 px-2 rounded-lg bg-brand text-brand-on text-xs font-bold", "{ids.len()}" }
            span { class: "text-sm font-semibold text-ink me-1", {t("selected")} }
            button { class: "btn btn-ghost btn-sm", onclick: move |_| sel.set(if full { vec![] } else { all.clone() }), Icon { n: "check-square", s: 14.0 } {t(if full { "deselectAll" } else { "selectAll" })} }
            {extra}
            button { class: "btn btn-danger btn-sm", disabled: ids.is_empty(), onclick: move |_| ondelete.call(sel.ids()), Icon { n: "trash-2", s: 14.0 } {t("delete")} }
            button { class: "btn btn-ghost btn-icon h-8 w-8", onclick: move |_| sel.exit(), Icon { n: "x" } }
        }
    }
}

/* ── Long lists ─────────────────────────────────────── */

/// Goes up when the page is scrolled near its end and something is still hidden
static NEAR_END: GlobalSignal<u32> = Signal::global(|| 0);
thread_local!(static HIDDEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

pub fn near_end() {
    if HIDDEN.take() { *NEAR_END.write() += 1; }
}
/// How many of `total` rows to draw: `step`, then more as the page is scrolled. Starts again when `key` changes.
pub fn use_more(total: usize, step: usize, key: String) -> usize {
    let near = *NEAR_END.read();
    let state = use_hook(|| Rc::new(RefCell::new((key.clone(), step, near))));
    let mut s = state.borrow_mut();
    if s.0 != key { *s = (key, step, near) } else if s.2 != near { s.1 += step; s.2 = near }
    if s.1 < total { HIDDEN.set(true) }
    s.1.min(total)
}

/* ── Manual orders ──────────────────────────────────── */

/// The order made by hand, and the saved ones.
#[derive(Clone, Copy, PartialEq)]
pub struct Manual {
    kind: Kind,
    /// Id of the saved order in use
    active: Kept,
    order: Signal<Vec<i64>>,
    dirty: Signal<bool>,
}
pub fn use_manual(kind: Kind, key: &'static str) -> Manual {
    let active = use_kept(key, Value::Null);
    let order = use_signal(|| with_session(|s| orders::all(&s.db, kind)).unwrap_or_default().into_iter().find(|o| active.get() == o.id).map(|o| o.ids).unwrap_or_default());
    Manual { kind, active, order, dirty: use_signal(|| false) }
}
impl Manual {
    pub fn saved(&self) -> Vec<Saved> {
        read(|db| orders::all(db, self.kind))
    }
    fn active(&self) -> Option<i64> {
        self.active.get().as_i64()
    }
    fn apply(mut self, o: &Saved) {
        self.active.set(o.id);
        self.order.set(o.ids.clone());
        self.dirty.set(false);
    }
    pub fn arrange(mut self, ids: Vec<i64>) {
        self.order.set(ids);
        self.dirty.set(true);
    }
    /// Put rows in this order; the ones it does not know come last.
    pub fn sort(&self, rows: &mut [R]) {
        let order = self.order.read();
        rows.sort_by_key(|r| order.iter().position(|i| *i == r.id()).map_or(i64::MAX, |i| i as i64));
    }
    fn reset(mut self) {
        let ids = self.saved().into_iter().find(|o| Some(o.id) == self.active()).map(|o| o.ids).unwrap_or_default();
        self.order.set(ids);
        self.dirty.set(false);
    }
    fn delete(mut self, ids: &[i64]) {
        if self.active().is_some_and(|a| ids.contains(&a)) {
            self.active.set(Value::Null);
            self.order.set(vec![]);
        }
        write(|db| orders::delete(db, self.kind, ids));
        toast(t("deleted"));
    }
}
/// The whole order after a part of it (the rows shown) was arranged.
pub fn merge_order(all: &[i64], part: &[i64]) -> Vec<i64> {
    let mut next = part.iter();
    all.iter().map(|id| if part.contains(id) { *next.next().unwrap_or(id) } else { *id }).collect()
}

/// Sort by: (key, label, icon)
pub type SortOption = (&'static str, String, &'static str);

#[component]
pub fn SortMenu(options: Vec<SortOption>, sort: Kept, dir: Kept, manual: Manual) -> Element {
    let mut open = use_signal(|| false);
    let mut picking = use_signal(|| false);
    let mut picked = use_signal(Vec::<i64>::new);
    let (by, asc) = (sort.text(), dir.text() != "desc");
    let saved = manual.saved();
    let current = if by == "custom" { saved.iter().find(|o| Some(o.id) == manual.active()).map_or_else(|| t("customOrder"), |o| o.name.clone()) } else { options.iter().find(|o| o.0 == by).map(|o| o.1.clone()).unwrap_or_default() };
    let delete = move |ids: Vec<i64>, label: String| ask_delete(t("deleteSavedOrders"), label, move || {
        if sort.text() == "custom" && manual.active().is_some_and(|a| ids.contains(&a)) { sort.set("alphabet") }
        manual.delete(&ids);
        picked.clone().set(vec![]);
        picking.clone().set(false);
    });
    let every: Vec<i64> = saved.iter().map(|o| o.id).collect();
    let n = picked.read().len();
    rsx! {
        Popover { open, width: 300.0, end: true,
            trigger: rsx! {
                button { class: "btn btn-soft h-10", class: if open() { "bg-raised" },
                    Icon { n: "arrow-down-up" }
                    span { class: "max-w-[140px] truncate", "{current}" }
                    if by != "custom" { Icon { n: if asc { "arrow-up" } else { "arrow-down" }, s: 14.0, class: "text-ink-3" } }
                }
            },
            MenuLabel { {t("sortBy")} }
            for (key, label, icon) in options {
                MenuItem { key: "{key}", icon, active: by == key,
                    onclick: { let on = by == key; move |_| if on { dir.set(if asc { "desc" } else { "asc" }) } else { sort.set(key) } },
                    right: (by == key).then(|| rsx! { span { class: "flex items-center gap-1 text-[11px] font-bold uppercase", Icon { n: if asc { "arrow-up" } else { "arrow-down" }, s: 13.0 } {t(if asc { "asc" } else { "desc" })} } }),
                    "{label}"
                }
            }
            MenuSep {}
            div { class: "flex items-center justify-between pe-1",
                MenuLabel { {t("savedOrders")} }
                if !saved.is_empty() { button { class: "text-[11px] font-semibold text-brand-ink hover:underline px-2", onclick: move |_| { picking.toggle(); picked.set(vec![]); }, {t(if picking() { "cancel" } else { "select" })} } }
            }
            if saved.is_empty() { p { class: "px-2.5 pb-2 text-xs text-ink-3 leading-relaxed flex gap-2", Icon { n: "hand", s: 14.0, class: "shrink-0 mt-0.5" } {t("dragHint")} } }
            for o in saved {
                div { key: "{o.id}", class: "group",
                    MenuItem { icon: if picking() { "" } else { "bookmark" }, active: !picking() && by == "custom" && manual.active() == Some(o.id),
                        onclick: { let o = o.clone(); move |_| if picking() {
                            let had = picked.peek().contains(&o.id);
                            if had { picked.write().retain(|i| *i != o.id) } else { picked.write().push(o.id) }
                        } else { manual.apply(&o); sort.set("custom"); open.set(false); } },
                        right: { let right: Element = if picking() {
                            let on = picked.read().contains(&o.id);
                            rsx! { span { class: "w-4 h-4 rounded grid place-items-center", class: if on { "bg-brand text-brand-on" } else { "ring-2 ring-ink-3/40" }, if on { Icon { n: "check", s: 11.0, w: 3.0 } } } }
                        } else {
                            let (id, name) = (o.id, o.name.clone());
                            rsx! { span { class: "opacity-0 group-hover:opacity-100 hover:text-bad p-1 -m-1", onclick: move |e| { e.stop_propagation(); delete(vec![id], name.clone()); }, Icon { n: "trash-2", s: 13.0 } } }
                        }; right },
                        "{o.name}"
                    }
                }
            }
            if picking() {
                div { class: "flex gap-2 p-1.5 pt-2",
                    button { class: "btn btn-danger btn-sm flex-1", disabled: n == 0, onclick: move |_| delete(picked(), n.to_string()), Icon { n: "trash-2", s: 13.0 } "{t(\"deleteSelected\")} ({n})" }
                    button { class: "btn btn-ghost btn-sm", onclick: move |_| delete(every.clone(), t("all")), {t("deleteAll")} }
                }
            }
        }
    }
}

/// Appears when things were arranged by hand and the order is not saved yet.
#[component]
pub fn SaveOrderBar(manual: Manual) -> Element {
    let mut open = use_signal(|| false);
    let mut name = use_signal(String::new);
    let mut into = use_signal(|| None::<i64>);
    let saved = manual.saved();
    let save = use_callback(move |()| {
        let ids = manual.order.peek().clone();
        let id = match into() {
            Some(id) => write(|db| orders::save(db, manual.kind, id, &ids)).map(|()| id),
            None if name.peek().trim().is_empty() => return,
            None => write(|db| orders::create(db, manual.kind, name.peek().trim(), &ids)),
        };
        if let Some(id) = id {
            manual.apply(&Saved { id, name: String::new(), ids });
            open.set(false);
            toast(t("orderSaved"));
        }
    });
    rsx! {
        if (manual.dirty)() {
            FloatingBar {
                span { class: "w-2 h-2 rounded-full bg-warn animate-pulse-dot" }
                span { class: "text-sm font-semibold text-ink", {t("unsavedOrder")} }
                div { class: "flex items-center gap-1.5 ms-2",
                    button { class: "btn btn-ghost btn-sm", onclick: move |_| manual.reset(), Icon { n: "rotate-ccw", s: 14.0 } {t("reset")} }
                    button { class: "btn btn-primary btn-sm", onclick: move |_| {
                        let now = chrono::Local::now();
                        name.set(format!("{} {} {}", t("order"), super::fmt::date_short(&super::fmt::iso(now.date_naive())), now.format("%H:%M")));
                        into.set(manual.active());
                        open.set(true);
                    }, Icon { n: "save", s: 14.0 } {t("saveOrder")} }
                }
            }
        }
        if open() {
            Modal { title: t("saveOrder"), subtitle: t("saveOrderSub"), icon: "bookmark", size: "sm", onclose: move |()| open.set(false),
                footer: rsx! {
                    button { class: "btn btn-soft", onclick: move |_| open.set(false), {t("cancel")} }
                    button { class: "btn btn-primary", onclick: move |_| save.call(()), Icon { n: "save", s: 15.0 } {t("save")} }
                },
                div { class: "space-y-4",
                    if let Some(first) = saved.first().map(|o| o.id) {
                        Segmented { grow: true, class: "w-full", value: if into().is_some() { "update" } else { "new" }, options: vec![opt("new", t("saveAsNew")), opt("update", t("updateExisting"))],
                            onchange: move |v: String| into.set((v == "update").then(|| manual.active().unwrap_or(first))) }
                    }
                    if into().is_none() {
                        Field { label: t("name"), TextBox { class: "field", focus: true, value: name(), onchange: move |v| name.set(v), onenter: move |()| save.call(()) } }
                    } else {
                        div { class: "space-y-1.5",
                            for o in saved {
                                button { key: "{o.id}", onclick: move |_| into.set(Some(o.id)),
                                    class: "w-full flex items-center gap-3 px-3.5 h-11 rounded-xl text-sm font-medium transition-all text-start",
                                    class: if into() == Some(o.id) { "bg-brand-soft text-brand-ink ring-2 ring-brand/40" } else { "bg-soft text-ink hover:bg-raised" },
                                    Icon { n: "bookmark", s: 15.0 } span { class: "flex-1 truncate", "{o.name}" }
                                    if into() == Some(o.id) { Icon { n: "check", s: 15.0 } }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/* ── A toolbar to customise ─────────────────────────── */

#[derive(Clone, PartialEq)]
pub struct Tool {
    pub id: &'static str,
    pub label: String,
    pub icon: &'static str,
    pub node: Element,
}
pub fn tool(id: &'static str, label: String, icon: &'static str, node: Element) -> Tool {
    Tool { id, label, icon, node }
}

/// The tools in the order of `layout` ([{id, visible}]), then the ones it does not know.
fn arranged(layout: &Value, tools: &[Tool]) -> Vec<(usize, bool)> {
    let mut out: Vec<(usize, bool)> = vec![];
    for l in layout.as_array().into_iter().flatten() {
        if let Some(i) = tools.iter().position(|x| l["id"] == x.id) && !out.iter().any(|(j, _)| *j == i) { out.push((i, l["visible"] != false)) }
    }
    for i in 0..tools.len() {
        if !out.iter().any(|(j, _)| *j == i) { out.push((i, true)) }
    }
    out
}

/// `scope`: which screen it belongs to. The layout is remembered, and layouts can be saved under a name.
#[component]
pub fn Toolbar(scope: &'static str, layout: Kept, config: Kept, tools: Vec<Tool>) -> Element {
    let open = use_signal(|| false);
    let mut name = use_signal(String::new);
    let items = arranged(&layout.get(), &tools);
    let to_json = { let ids: Vec<&'static str> = tools.iter().map(|x| x.id).collect(); move |items: &[(usize, bool)]| Value::from(items.iter().map(|(i, on)| json!({ "id": ids[*i], "visible": on })).collect::<Vec<_>>()) };
    let now = to_json(&items);
    let saved = if open() { read(|db| orders::layouts(db, scope)) } else { vec![] };
    let save_new = use_callback({ let now = now.clone(); move |()| {
        let n = name.peek().trim().to_owned();
        if n.is_empty() { return; }
        if let Some(id) = write(|db| orders::save_layout(db, None, &n, scope, &now)) { config.set(id); name.set(String::new()); toast(t("layoutSaved")); }
    } });
    let rows: Vec<(i64, Element)> = items.iter().map(|&(i, on)| {
        let tool = &tools[i];
        let flipped = to_json(&items.iter().map(|&(j, v)| (j, if j == i { !v } else { v })).collect::<Vec<_>>());
        (i as i64, rsx! {
            div { class: "flex items-center gap-2.5 h-11 px-2 rounded-xl bg-card ring-1 ring-line/60 cursor-grab",
                span { class: "text-ink-3 p-1", Icon { n: "grip-vertical" } }
                Icon { n: tool.icon, class: if on { "text-brand-ink" } else { "text-ink-3" } }
                span { class: "flex-1 text-sm font-medium", class: if !on { "text-ink-3 line-through" }, "{tool.label}" }
                button { class: "btn btn-icon h-8 w-8", class: if on { "btn-ghost" } else { "text-ink-3 hover:bg-raised" }, onpointerdown: move |e| e.stop_propagation(),
                    onclick: move |_| { layout.set(flipped.clone()); config.set(Value::Null); }, Icon { n: if on { "eye" } else { "eye-off" } } }
            }
        })
    }).collect();
    rsx! {
        div { class: "flex flex-wrap items-center gap-3",
            for &(i, on) in &items { if on { div { key: "{tools[i].id}", class: if tools[i].id == "search" { "flex-1 min-w-[220px]" }, {tools[i].node.clone()} } } }
            div { class: "flex items-center gap-2 ms-auto",
                Popover { open, width: 330.0, end: true,
                    trigger: rsx! { button { title: t("customizeToolbar"), class: "btn btn-soft btn-icon h-10 w-10", class: if open() { "bg-raised text-brand-ink" }, Icon { n: "sliders-horizontal", s: 17.0 } } },
                    div { class: "p-1.5",
                        div { class: "flex items-center justify-between mb-2",
                            p { class: "font-display font-bold text-ink", {t("customizeToolbar")} }
                            button { class: "btn btn-ghost btn-sm", onclick: move |_| { layout.set(Value::Null); config.set(Value::Null); }, Icon { n: "rotate-ccw", s: 13.0 } {t("reset")} }
                        }
                        p { class: "text-xs text-ink-3 mb-3", {t("customizeHint")} }
                        Sortable { kind: "tool", items: rows, class: "space-y-1.5",
                            onorder: { let items = items.clone(); move |ids: Vec<i64>| {
                                let next: Vec<(usize, bool)> = ids.iter().filter_map(|id| items.iter().find(|x| x.0 as i64 == *id).copied()).collect();
                                layout.set(to_json(&next));
                                config.set(Value::Null);
                            } } }
                        MenuSep {}
                        MenuLabel { {t("savedLayouts")} }
                        if saved.is_empty() { p { class: "text-xs text-ink-3 px-2.5 pb-2", {t("noSavedLayouts")} } }
                        for c in saved {
                            div { key: "{c.id()}", class: "group",
                                MenuItem { icon: "layout-template", active: config.get() == c.id(),
                                    onclick: { let c = c.clone(); move |_| { layout.set(c.v("items").clone()); config.set(c.id()); toast(tr!("layoutApplied", name = c.s("name"))); } },
                                    right: {
                                        let (id, name, now) = (c.id(), c.s("name").to_owned(), now.clone());
                                        let label = name.clone();
                                        rsx! {
                                            span { class: "flex items-center gap-0.5",
                                                span { title: t("overwrite"), class: "p-1 rounded-md opacity-0 group-hover:opacity-100 hover:bg-raised",
                                                    onclick: move |e| { e.stop_propagation(); if write(|db| orders::save_layout(db, Some(id), &name, scope, &now)).is_some() { toast(t("layoutSaved")) } }, Icon { n: "save", s: 13.0 } }
                                                span { class: "p-1 rounded-md opacity-0 group-hover:opacity-100 hover:text-bad hover:bg-bad/10",
                                                    onclick: move |e| { e.stop_propagation(); ask_delete(t("deleteLayout"), label.clone(), move || { write(|db| orders::delete_layout(db, id)); if config.get() == id { config.set(Value::Null) } }); }, Icon { n: "trash-2", s: 13.0 } }
                                            }
                                        }
                                    },
                                    {c.s("name").to_owned()}
                                }
                            }
                        }
                        div { class: "flex gap-2 mt-2",
                            TextBox { value: name(), onchange: move |v| name.set(v), onenter: move |()| save_new.call(()), placeholder: t("layoutName"), class: "field h-9 text-[13px]" }
                            button { class: "btn btn-primary btn-sm h-9", disabled: name.read().trim().is_empty(), onclick: move |_| save_new.call(()), Icon { n: "save", s: 14.0 } }
                        }
                    }
                }
            }
        }
    }
}

/* ── Filters with counts ────────────────────────────── */

/// A row of filters; choosing the current one again removes it. No filter is "".
#[component]
pub fn FilterChips(all: String, total: Option<usize>, value: String, options: Vec<Opt>, onchange: EventHandler<String>) -> Element {
    let mut options = options;
    options.insert(0, Opt { count: total, ..opt("", all) });
    let mut slider = use_slider(&value);
    rsx! {
        div { class: "relative flex items-center gap-1.5 p-1 rounded-2xl bg-raised/50 overflow-x-auto no-scrollbar max-w-full", onmounted: move |e| slider.frame.set(Some(e.data())),
            Light { slider, class: "rounded-full" }
            for o in options {
                button { key: "{o.value}", class: "chip relative", class: if o.value != value { "bg-transparent" } else if (slider.at)().is_some() { "text-brand-ink bg-transparent" } else { "text-brand-ink !bg-card shadow-soft" },
                    onmounted: { let v = o.value.clone(); move |e| { slider.buttons.write().insert(v.clone(), e.data()); } }, onresize: move |_| slider.measure.call(()),
                    onclick: { let (v, on) = (o.value.clone(), o.value == value); move |_| onchange.call(if on { String::new() } else { v.clone() }) },
                    if !o.dot.is_empty() { span { class: "w-1.5 h-1.5 rounded-full {o.dot}" } }
                    span { "{o.label}" }
                    if let Some(n) = o.count { span { class: "text-[10px] opacity-60", "{n}" } }
                }
            }
        }
    }
}
/// A remembered filter: null in the preferences when there is none.
pub fn set_filter(kept: Kept, v: String) {
    kept.set(if v.is_empty() { Value::Null } else { Value::String(v) });
}
