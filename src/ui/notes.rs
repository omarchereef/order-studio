//! Notes: the screen, the box to write one, and the sticky cards shown on several screens.
use dioxus_native::prelude::*;
use serde_json::{Value, json};

use super::collection::*;
use super::ctx::*;
use super::drag::Marquee;
use super::fmt;
use super::kit::*;
use crate::store;
use crate::value::{Get, Row};
use crate::{row, tr};

/// (name, card, dot)
const COLORS: [(&str, &str, &str); 6] = [
    ("default", "bg-card", "bg-card ring-2 ring-line"),
    ("yellow", "bg-amber-50 dark:bg-amber-300/[.08]", "bg-amber-300"),
    ("rose", "bg-rose-50 dark:bg-rose-400/[.09]", "bg-rose-300"),
    ("sky", "bg-sky-100/60 dark:bg-sky-400/[.09]", "bg-sky-300"),
    ("mint", "bg-emerald-50 dark:bg-emerald-400/[.08]", "bg-emerald-300"),
    ("violet", "bg-purple-100/70 dark:bg-purple-400/[.10]", "bg-purple-300"),
];
fn paper(color: &str) -> &'static str {
    COLORS.iter().find(|c| c.0 == color).map_or("bg-card", |c| c.1)
}
pub const GRID: &str = "grid grid-cols-[repeat(auto-fill,minmax(210px,1fr))] gap-5";

/* ── What can be done with a note ───────────────────── */

fn patch(id: i64, data: Row) {
    write(|db| store::notes::edit(db, id, &data));
}
fn first_words(n: &Row, len: usize) -> String {
    n.s("content").chars().take(len).collect()
}
fn delete_note(n: &R) {
    let id = n.id();
    ask_delete(t("deleteNote"), first_words(n, 80), move || if write(|db| store::notes::delete(db, id)).is_some() { toast(t("deleted")) });
}
fn note_menu(n: &R) -> Vec<Item> {
    let id = n.id();
    let (important, pinned) = (n.b("important"), n.b("pinned"));
    let (a, b, c, d) = (n.clone(), n.clone(), n.clone(), n.clone());
    let title = first_words(n, 40);
    let mut out = vec![
        Item::Header(if title.is_empty() { t("note") } else { title }),
        item("maximize-2", t("open"), move || edit("noteView", &a)),
        item("pencil", t("edit"), move || edit("note", &b)),
        item("star", t(if important { "unmarkImportant" } else { "markImportant" }), move || patch(id, row! { "important": !important })),
        item(if pinned { "pin-off" } else { "pin" }, t(if pinned { "unpin" } else { "pin" }), move || patch(id, row! { "pinned": !pinned })),
        item("copy", t("copyText"), move || copy_text(c.s("content"))),
        Item::Sep,
    ];
    out.extend(COLORS.iter().map(|(name, _, dot)| item(dot, t(&format!("color_{name}")), move || patch(id, row! { "color": *name }))));
    out.extend([Item::Sep, item_danger("trash-2", t("delete"), move || delete_note(&d))]);
    out
}

/* ── Tags ───────────────────────────────────────────── */

pub fn client_tag(c: &Row) -> Value {
    json!({ "kind": "client", "id": c.id(), "label": c.v("full_name"), "sub": c.v("company_name"), "photo": c.v("photo_url"), "icon": c.v("avatar_icon") })
}
/// Everything a note can be about.
fn taggable() -> Vec<R> {
    let row = |v: Value| if let Value::Object(o) = v { R::new(o) } else { R::default() };
    let mut out: Vec<R> = clients().iter().map(|c| row(client_tag(c))).collect();
    out.extend(projects().iter().map(|p| row(json!({ "kind": "project", "id": p.id(), "label": p.v("title"), "sub": p.v("client_name"), "photo": p.v("client_photo_url"), "icon": p.v("client_avatar_icon"), "client_id": p.v("client_id") }))));
    out.extend(tasks().iter().filter(|x| !x.b("completed")).map(|x| row(json!({ "kind": "task", "id": x.id(), "label": x.v("title"), "sub": x.v("project_title") }))));
    out
}
fn same(a: &Row, b: &Row) -> bool {
    a.s("kind") == b.s("kind") && a.id() == b.id()
}
fn open_tag(tag: &Row) {
    go(format!("/{}s/{}", tag.s("kind"), tag.id()));
}
fn kind_icon(kind: &str) -> &'static str {
    match kind { "project" => "briefcase", "task" => "list-todo", _ => "at-sign" }
}
#[component]
fn TagFace(tag: R, size: f64) -> Element {
    rsx! {
        if tag.s("kind") == "client" { Avatar { src: tag.s("photo"), icon: if tag.b("icon") { tag.s("icon") } else { "user" }, name: tag.s("label"), size } }
        else { span { style: "width:{size}px;height:{size}px", class: "rounded-lg bg-soft grid place-items-center text-brand-ink shrink-0", Icon { n: kind_icon(tag.s("kind")), s: size / 2.0 } } }
    }
}
#[component]
fn Chip(tag: R, #[props(default)] sm: bool, onclick: Option<EventHandler<()>>, onremove: Option<EventHandler<()>>) -> Element {
    let kind = tag.s("kind");
    let icon = kind_icon(kind);
    rsx! {
        span { onclick: move |e| if let Some(f) = onclick { e.stop_propagation(); f.call(()) }, class: "inline-flex items-center gap-1.5 rounded-full bg-raised/80 dark:bg-raised text-ink font-semibold max-w-full transition-colors",
            class: if sm { "h-6 ps-0.5 pe-2 text-[11px]" } else { "h-7 ps-1 pe-2.5 text-xs" }, class: if onclick.is_some() { "cursor-pointer hover:bg-brand-soft hover:text-brand-ink" },
            if kind == "client" || (kind == "project" && tag.b("photo")) {
                Avatar { src: tag.s("photo"), icon: if kind != "client" { "initials" } else if tag.b("icon") { tag.s("icon") } else { "user" }, name: if kind == "client" { tag.s("label") } else { tag.s("sub") }, size: if sm { 20.0 } else { 22.0 } }
            } else { span { class: "rounded-full bg-card grid place-items-center text-brand-ink", class: if sm { "w-5 h-5" } else { "w-[22px] h-[22px]" }, Icon { n: icon, s: 11.0 } } }
            if kind != "client" { span { class: "text-ink-3 -me-0.5", Icon { n: icon, s: 10.0 } } }
            span { class: "truncate", class: if tag.b("done") { "line-through text-ink-3" }, {tag.s("label").to_owned()} }
            if let Some(f) = onremove { button { r#type: "button", onclick: move |e| { e.stop_propagation(); f.call(()) }, class: "-me-1 w-4 h-4 rounded-full grid place-items-center text-ink-3 hover:text-bad hover:bg-bad/10", Icon { n: "x", s: 11.0 } } }
        }
    }
}

/* ── The box to write a note ────────────────────────── */

/// Where the "@name" being typed starts and ends, in bytes; found by comparing the text with what it was.
fn mention(old: &str, new: &str) -> Option<(usize, usize)> {
    let same_end = old.chars().rev().zip(new.chars().rev()).take_while(|(a, b)| a == b).map(|(c, _)| c.len_utf8()).sum::<usize>();
    let caret = new.len() - same_end.min(new.len());
    let at = new[..caret].rfind('@')?;
    let typed = &new[at + 1..caret];
    let starts = new[..at].chars().next_back().is_none_or(char::is_whitespace);
    (starts && typed.chars().count() <= 40 && !typed.contains(char::is_whitespace)).then_some((at, caret))
}

#[component]
pub fn Composer(note: Option<R>, #[props(default)] start: Vec<R>, #[props(default)] focus: bool, #[props(default)] ondone: EventHandler<()>) -> Element {
    let edited = note.as_ref().map(|n| n.id());
    let modal = edited.is_some() || focus;
    let first = { let start = start.clone(); move || note.as_ref().map_or_else(|| (row! { "content": "", "color": "default", "important": false, "pinned": false }, start.clone()), |n| ((**n).clone(), children(n, "tags"))) };
    let form = use_form(|| first().0);
    let mut tags = use_signal(|| first().1);
    let mut writing = use_signal(|| modal);
    let mut at = use_signal(|| None::<(usize, usize)>);
    let mut row_on = use_signal(|| 0usize);
    let (mut tags_open, mut colors_open, mut q) = (use_signal(|| false), use_signal(|| false), use_signal(String::new));

    let text = form.text("content");
    let free: Vec<R> = if at().is_some() || tags_open() { taggable().into_iter().filter(|x| !tags.read().iter().any(|y| same(x, y))).collect() } else { vec![] };
    let typed = at().and_then(|(a, b)| text.get(a + 1..b)).unwrap_or("").to_lowercase();
    let matches: Vec<R> = if at().is_some() { free.iter().filter(|x| has(x, &typed, true)).take(8).cloned().collect() } else { vec![] };
    let mut add = move |tag: R| {
        let label = tag.s("label").to_owned();
        tags.write().push(tag);
        if let Some((a, b)) = at.take() {
            let now = form.text("content");
            form.set("content", format!("{}{label} {}", &now[..a], now[b..].strip_prefix(' ').unwrap_or(&now[b..])));
        }
    };
    let mut reset = { let start = start.clone(); move || { form.set("content", ""); form.set("color", "default"); form.set("important", false); form.set("pinned", false); tags.set(start.clone()); writing.set(modal); } };
    let save = { let mut reset = reset.clone(); move || {
        let content = form.text("content").trim().to_owned();
        if content.is_empty() && tags.read().is_empty() { return; }
        let list: Vec<Value> = tags.read().iter().map(|x| json!({ "kind": x.s("kind"), "id": x.id() })).collect();
        let data = row! { "content": content, "tags": list, "color": form.get("color"), "important": form.on("important"), "pinned": form.on("pinned") };
        if write(|db| match edited { Some(id) => store::notes::edit(db, id, &data), None => store::notes::create(db, &data) }).is_some() {
            toast(t(if edited.is_some() { "noteUpdated" } else { "noteSaved" }));
            if edited.is_none() { reset() }
            ondone.call(());
        }
    } };
    let mut save_click = save.clone();
    let empty = text.trim().is_empty() && tags.read().is_empty();
    let open = writing() || !text.is_empty() || !empty;
    let (important, pinned, color) = (form.on("important"), form.on("pinned"), form.text("color"));
    let height = if open { (text.lines().map(|l| 1 + l.chars().count() / 85).sum::<usize>().max(3) * 25 + 4).min(420) } else { 28 };
    let picks: Vec<(&str, Vec<R>)> = ["client", "project", "task"].into_iter().map(|k| (k, free.iter().filter(|x| x.s("kind") == k && has(x, &q.read().to_lowercase(), false)).take(20).cloned().collect::<Vec<_>>())).filter(|g| !g.1.is_empty()).collect();
    let keys = matches.clone();
    rsx! {
        div { class: "relative rounded-3xl transition-all duration-300 {paper(&color)}", class: if edited.is_none() { "shadow-soft dark:ring-1 dark:ring-line/60" }, class: if important { "ring-2 ring-warn/60" },
            div { class: "px-5 pt-4",
                textarea { value: "{text}", placeholder: t("notePlaceholder"), class: "w-full bg-transparent outline-none resize-none text-ink placeholder:text-ink-3 leading-relaxed text-[15px]", style: "height:{height}px",
                    onmounted: move |e| if modal { let d = e.data(); spawn(async move { let _ = d.set_focus(true).await; }); },
                    onfocus: move |_| writing.set(true),
                    oninput: move |e| { let v = e.value(); at.set(mention(&form.text("content"), &v)); row_on.set(0); form.set("content", v); },
                    onkeydown: { let mut save = save.clone(); move |e: KeyboardEvent| {
                        let Key::Named(key) = e.key() else { return };
                        let ctrl = e.modifiers().ctrl() || e.modifiers().meta();
                        match key {
                            NamedKey::ArrowDown | NamedKey::ArrowUp if !keys.is_empty() => { e.prevent_default(); let n = keys.len(); row_on.set((row_on() + if key == NamedKey::ArrowDown { 1 } else { n - 1 }) % n); }
                            NamedKey::Enter | NamedKey::Tab if !keys.is_empty() => { e.prevent_default(); add(keys[row_on().min(keys.len() - 1)].clone()); }
                            NamedKey::Enter if ctrl => { e.prevent_default(); save(); }
                            NamedKey::Escape if at().is_some() => { e.stop_propagation(); at.set(None); }
                            _ => {}
                        }
                    } },
                }
                if !matches.is_empty() {
                    div { class: "absolute z-30 start-4 end-4 mt-1 glass rounded-2xl shadow-pop ring-1 ring-line/60 p-1.5 max-h-72 overflow-y-auto",
                        p { class: "kicker px-2.5 pt-1.5 pb-1", {t("tagSomething")} }
                        for (i, m) in matches.into_iter().enumerate() {
                            button { key: "{m.s(\"kind\")}{m.id()}", r#type: "button", onmouseenter: move |_| row_on.set(i), onclick: { let m = m.clone(); move |_| add(m.clone()) }, class: "w-full flex items-center gap-2.5 px-2.5 h-11 rounded-xl text-start", class: if i == row_on() { "bg-brand-soft" },
                                TagFace { tag: m.clone(), size: 28.0 }
                                span { class: "flex-1 min-w-0", span { class: "block text-sm font-semibold text-ink truncate", {m.s("label").to_owned()} } if m.b("sub") { span { class: "block text-[11px] text-ink-3 truncate", {m.s("sub").to_owned()} } } }
                                span { class: "text-[10px] font-bold uppercase tracking-wider text-ink-3", {t(m.s("kind"))} }
                            }
                        }
                    }
                }
            }
            if !tags.read().is_empty() {
                div { class: "flex flex-wrap gap-1.5 px-5 pb-1 pt-2",
                    for tag in tags() { Chip { key: "{tag.s(\"kind\")}{tag.id()}", tag: tag.clone(), onremove: move |()| tags.write().retain(|x| !same(x, &tag)) } }
                }
            }
            if open {
                div { class: "flex items-center gap-1 px-3 py-2.5 mt-1",
                    Popover { open: tags_open, width: 300.0, onopen: move |()| q.set(String::new()), trigger: rsx! { button { r#type: "button", title: t("tag"), class: "btn btn-ghost btn-icon h-9 w-9", Icon { n: "at-sign", s: 17.0 } } },
                        TextBox { value: q(), focus: true, onchange: move |v| q.set(v), placeholder: t("searchToTag"), class: "w-full h-9 px-3 mb-1.5 rounded-xl bg-soft text-sm outline-none text-ink placeholder:text-ink-3" }
                        if picks.is_empty() { p { class: "text-xs text-ink-3 text-center py-4", {t("noResults")} } }
                        for (kind, list) in picks {
                            div { key: "{kind}", MenuLabel { {t(&format!("{kind}s"))} }
                                for m in list {
                                    button { key: "{m.id()}", r#type: "button", onclick: { let m = m.clone(); move |_| { add(m.clone()); tags_open.set(false); } }, class: "w-full flex items-center gap-2.5 px-2.5 h-10 rounded-xl hover:bg-raised/70 text-start",
                                        TagFace { tag: m.clone(), size: 24.0 } span { class: "flex-1 min-w-0 text-[13px] font-medium text-ink truncate", {m.s("label").to_owned()} } }
                                }
                            }
                        }
                    }
                    button { r#type: "button", title: t("markImportant"), onclick: move |_| form.set("important", !important), class: "btn btn-icon h-9 w-9", class: if important { "bg-warn/15 text-warn" } else { "btn-ghost" }, Icon { n: "star", s: 17.0, fill: important } }
                    button { r#type: "button", title: t(if pinned { "unpin" } else { "pin" }), onclick: move |_| form.set("pinned", !pinned), class: "btn btn-icon h-9 w-9", class: if pinned { "bg-brand-soft text-brand-ink" } else { "btn-ghost" }, Icon { n: "pin", fill: pinned } }
                    Popover { open: colors_open, width: 250.0, trigger: rsx! { button { r#type: "button", title: t("color"), class: "btn btn-ghost btn-icon h-9 w-9", Icon { n: "palette", s: 17.0 } } },
                        div { class: "flex gap-2 p-1.5", for (name, _, dot) in COLORS { button { key: "{name}", r#type: "button", onclick: move |_| { form.set("color", name); colors_open.set(false); }, class: "w-7 h-7 rounded-full grid place-items-center transition-transform hover:scale-110 {dot}", class: if color == name { "ring-2 ring-brand" }, if color == name { Icon { n: "check", s: 13.0, class: "text-ink" } } } } }
                    }
                    span { class: "text-[11px] text-ink-3 ms-2", {t("noteHint")} }
                    div { class: "ms-auto flex items-center gap-2",
                        if modal || !empty { button { r#type: "button", onclick: move |_| { reset(); ondone.call(()); }, class: "btn btn-ghost btn-sm", {t("cancel")} } }
                        button { r#type: "button", disabled: empty, onclick: move |_| save_click(), class: "btn btn-primary btn-sm h-9 px-4", Icon { n: "check", s: 15.0 } {t(if edited.is_some() { "save" } else { "addNote" })} }
                    }
                }
            } else { div { class: "h-3" } }
        }
    }
}
fn has(tag: &Row, q: &str, sub: bool) -> bool {
    q.is_empty() || tag.s("label").to_lowercase().contains(q) || (sub && tag.s("sub").to_lowercase().contains(q))
}

/* ── A note ─────────────────────────────────────────── */

/// "5 minutes ago"
fn ago(date: &str) -> String {
    let Some(at) = fmt::moment(date) else { return String::new() };
    match (chrono::Local::now() - at).num_seconds() {
        s if s < 60 => t("justNow"),
        s if s < 3600 => tr!("minutesAgo", n = s / 60),
        s if s < 86400 => tr!("hoursAgo", n = s / 3600),
        s if s < 86400 * 7 => tr!("daysAgo", n = s / 86400),
        _ => fmt::date_short(date),
    }
}

/// A text whose web addresses can be clicked.
#[component]
fn Linked(text: String, class: String) -> Element {
    let mut parts: Vec<(bool, &str)> = vec![];
    let mut rest = text.as_str();
    while let Some(i) = [rest.find("https://"), rest.find("http://")].into_iter().flatten().min() {
        let end = rest[i..].find(char::is_whitespace).map_or(rest.len(), |e| i + e);
        parts.extend([(false, &rest[..i]), (true, &rest[i..end])]);
        rest = &rest[end..];
    }
    parts.push((false, rest));
    rsx! {
        p { class, dir: "auto",
            for (i, (link, s)) in parts.into_iter().enumerate() {
                if link { span { key: "{i}", class: "text-brand-ink underline underline-offset-2 break-all cursor-pointer", onclick: { let url = s.to_owned(); move |e: MouseEvent| { e.stop_propagation(); open_url(&url) } }, "{s}" } } else { span { key: "{i}", "{s}" } }
            }
        }
    }
}

#[component]
pub fn NoteCard(n: R, #[props(default)] compact: bool, onclick: Option<EventHandler<MouseEvent>>) -> Element {
    let id = n.id();
    let tags = children(&n, "tags");
    let (important, pinned, color) = (n.b("important"), n.b("pinned"), n.s("color"));
    let (view, e, d, m) = (n.clone(), n.clone(), n.clone(), n.clone());
    let more = tags.len().saturating_sub(4);
    rsx! {
        div { onclick: move |e| if let Some(f) = onclick { f.call(e) } else { edit("noteView", &view) }, oncontextmenu: move |e| menu(&e, note_menu(&m)),
            class: "sticky-note group relative aspect-square flex flex-col rounded-md p-4 pt-5 cursor-pointer transition-all duration-200 hover:-translate-y-1 {paper(color)}", class: if important { "ring-2 ring-warn/60" } else if color == "default" { "dark:ring-1 dark:ring-line/60" },
            span { class: "absolute -top-2 w-14 h-4 rounded-[2px] bg-white/60 dark:bg-white/10 rotate-[-2deg] shadow-sm pointer-events-none", style: "left:50%;margin-left:-28px" }
            if important || pinned {
                div { class: "absolute top-2.5 end-2.5 flex items-center gap-1.5", if pinned { Icon { n: "pin", s: 13.0, class: "text-brand-ink", fill: true } } if important { Icon { n: "star", s: 13.0, class: "text-warn", fill: true } } }
            }
            div { class: "flex-1 min-h-0 overflow-hidden relative", if n.b("content") { Linked { text: n.s("content"), class: if compact { "text-ink whitespace-pre-wrap break-words leading-relaxed text-[13px]" } else { "text-ink whitespace-pre-wrap break-words leading-relaxed text-[14px]" } } } }
            if !tags.is_empty() {
                div { class: "flex flex-wrap gap-1 mt-2 max-h-[52px] overflow-hidden",
                    for tag in tags.into_iter().take(4) { Chip { key: "{tag.s(\"kind\")}{tag.id()}", tag: tag.clone(), sm: true, onclick: move |()| open_tag(&tag) } }
                    if more > 0 { span { class: "h-6 px-1.5 text-[11px] font-bold text-ink-3 grid place-items-center", "+{more}" } }
                }
            }
            div { class: "flex items-center justify-between mt-2 h-7",
                span { class: "text-[11px] text-ink-3", {ago(n.s("updated_at"))} }
                div { class: "flex items-center opacity-0 group-hover:opacity-100 transition-opacity",
                    button { title: t("markImportant"), onclick: move |e| { e.stop_propagation(); patch(id, row! { "important": !important }) }, class: "w-7 h-7 rounded-md grid place-items-center hover:bg-black/5 dark:hover:bg-white/10", class: if important { "text-warn" } else { "text-ink-3" }, Icon { n: "star", s: 14.0, fill: important } }
                    Act { n: "pencil", title: t("edit"), onclick: move |()| edit("note", &e) }
                    Act { n: "trash-2", title: t("delete"), danger: true, onclick: move |()| delete_note(&d) }
                }
            }
        }
    }
}

/// A note in full.
#[component]
pub fn NoteView(id: i64) -> Element {
    let Some(n) = find(&notes(), id) else { return VNode::empty() };
    let tags = children(&n, "tags");
    let (important, pinned, color) = (n.b("important"), n.b("pinned"), n.s("color").to_owned());
    let when = |k: &str| fmt::moment(n.s(k)).map_or(String::new(), |d| format!("{} {}", fmt::date(n.s(k)), d.format("%H:%M")));
    let badge = "inline-flex items-center gap-1 h-6 px-2.5 rounded-full text-[10px] font-bold uppercase tracking-[0.1em]";
    let button = |on: bool| if on { "btn btn-sm btn-primary" } else { "btn btn-sm btn-soft" };
    let (e, d, c) = (n.clone(), n.clone(), n.clone());
    rsx! {
        Modal { onclose: move |()| close_editor(), class: "overflow-hidden",
            div { class: "absolute inset-0 pointer-events-none {paper(&color)}" }
            div { class: "pt-6 relative",
                div { class: "flex items-center gap-2 mb-4 flex-wrap",
                    if important { span { class: "{badge} bg-warn/15 text-warn", Icon { n: "star", s: 11.0, fill: true } {t("important")} } }
                    if pinned { span { class: "{badge} bg-brand-soft text-brand-ink", Icon { n: "pin", s: 11.0, fill: true } {t("pinned")} } }
                    span { class: "text-[12px] text-ink-3 ms-auto", {tr!("createdOn", d = when("created_at"))} if n.s("created_at") != n.s("updated_at") { " · " {tr!("updatedOn", d = when("updated_at"))} } }
                }
                div { class: "max-h-[52vh] overflow-y-auto", Linked { text: n.s("content"), class: "text-ink text-[16px] whitespace-pre-wrap break-words leading-relaxed" } }
                if !tags.is_empty() {
                    div { class: "mt-6", p { class: "kicker mb-2", {t("tagged")} } div { class: "flex flex-wrap gap-1.5", for tag in tags { Chip { key: "{tag.s(\"kind\")}{tag.id()}", tag: tag.clone(), onclick: move |()| { close_editor(); open_tag(&tag); } } } } }
                }
                div { class: "flex flex-wrap items-center gap-2 mt-7 pt-5 border-t border-line/50",
                    div { class: "flex items-center gap-1.5 me-2", for (name, _, dot) in COLORS { button { key: "{name}", title: t(&format!("color_{name}")), onclick: move |_| patch(id, row! { "color": name }), class: "w-6 h-6 rounded-full transition-transform hover:scale-110 {dot}", class: if color == name { "ring-2 ring-brand" } } } }
                    button { class: button(important), onclick: move |_| patch(id, row! { "important": !important }), Icon { n: "star", s: 13.0, fill: important } {t("important")} }
                    button { class: button(pinned), onclick: move |_| patch(id, row! { "pinned": !pinned }), Icon { n: "pin", s: 13.0 } {t(if pinned { "unpin" } else { "pin" })} }
                    button { class: button(false), onclick: move |_| copy_text(c.s("content")), Icon { n: "copy", s: 13.0 } {t("copyText")} }
                    span { class: "flex-1" }
                    button { class: "btn btn-ghost btn-sm text-bad", onclick: move |_| { close_editor(); delete_note(&d); }, Icon { n: "trash-2", s: 13.0 } {t("delete")} }
                    button { class: "btn btn-primary btn-sm", onclick: move |_| edit("note", &e), Icon { n: "pencil", s: 13.0 } {t("edit")} }
                }
            }
        }
    }
}

/// The window to add or edit a note.
#[component]
pub fn NoteEditor(item: Option<R>, preset: Row) -> Element {
    rsx! {
        Modal { icon: "sticky-note", title: t(if item.is_some() { "editNote" } else { "newNote" }), subtitle: t("noteModalSub"), onclose: move |()| close_editor(),
            div { class: "pt-2", Composer { note: item, start: children(&preset, "tags"), focus: true, ondone: move |()| close_editor() } }
        }
    }
}

/* ── The screen ─────────────────────────────────────── */

fn about_client(n: &Row, id: i64) -> bool {
    children(n, "tags").iter().any(|x| (x.s("kind") == "client" && x.id() == id) || (x.s("kind") == "project" && x.i("client_id") == id))
}

#[component]
fn Grid(list: Vec<R>, sel: Selection) -> Element {
    rsx! {
        div { class: GRID,
            for (i, n) in list.into_iter().enumerate() {
                {
                    let id = n.id();
                    let view = n.clone();
                    rsx! {
                        super::drag::Movable { key: "{id}", kind: "note", id, fixed: true, class: if sel.pick(id) == Pick::Yes { "rise rounded-md ring-2 ring-brand ring-offset-2 ring-offset-canvas" } else { "rise rounded-md" }, style: "animation-delay:{i.min(10) * 25}ms",
                            NoteCard { n, onclick: move |e| if !sel.clicked(id, &e) { edit("noteView", &view) } }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn Notes() -> Element {
    let sel = use_selection();
    let mut search = use_signal(String::new);
    let filter = use_kept("os-notes-filter", "");
    let mut client = use_signal(|| None::<i64>);
    let mut open = use_signal(|| false);
    let all = notes();
    let mut people: Vec<R> = vec![];
    for tag in all.iter().flat_map(|n| children(n, "tags")).filter(|x| x.s("kind") == "client") {
        if !people.iter().any(|p| p.id() == tag.id()) { people.push(tag) }
    }
    let (f, q) = (filter.text(), search.read().trim().to_lowercase());
    let visible: Vec<R> = all.iter().filter(|n| (f.is_empty() || n.b(&f)) && client().is_none_or(|c| about_client(n, c)) && (n.s("content").to_lowercase().contains(&q) || children(n, "tags").iter().any(|x| has(x, &q, false)))).cloned().collect();
    let ids: Vec<i64> = visible.iter().map(|n| n.id()).collect();
    let (pinned, others): (Vec<R>, Vec<R>) = visible.into_iter().partition(|n| f.is_empty() && n.b("pinned"));
    let shown = use_more(others.len(), 36, format!("{q}|{f}|{:?}", client()));
    let focused = people.iter().find(|p| Some(p.id()) == client()).cloned();
    let count = |k: &str| Some(all.iter().filter(|n| n.b(k)).count());
    let face = |p: &R| rsx! { Avatar { src: p.s("photo"), icon: if p.b("icon") { p.s("icon") } else { "user" }, name: p.s("label"), size: 20.0 } };
    rsx! {
        Page {
            PageHeader { eyebrow: t("capture"), title: t("quickNotes"), subtitle: t("notesSub") }
            div { class: "max-w-3xl mb-10", Composer {} }
            div { class: "flex flex-wrap items-center gap-3 mb-7",
                SelectButton { sel }
                SearchInput { value: search(), onchange: move |v| search.set(v), placeholder: t("searchNotes"), class: "flex-1 min-w-[220px] max-w-md" }
                FilterChips { all: t("all"), total: all.len(), value: f, onchange: move |v| set_filter(filter, v), options: vec![Opt { count: count("important"), dot: "bg-warn", ..opt("important", t("important")) }, Opt { count: count("pinned"), dot: "bg-brand", ..opt("pinned", t("pinned")) }] }
                if !people.is_empty() {
                    Popover { open, width: 260.0, end: true,
                        trigger: rsx! { button { class: "btn h-10", class: if focused.is_some() { "btn-primary" } else { "btn-soft" },
                            if let Some(p) = &focused { {face(p)} } else { Icon { n: "users" } }
                            span { class: "max-w-[140px] truncate", {focused.as_ref().map_or_else(|| t("allClients"), |p| p.s("label").into())} }
                            if focused.is_some() { span { onclick: move |e| { e.stop_propagation(); client.set(None) }, class: "-me-1", Icon { n: "x", s: 14.0 } } }
                        } },
                        MenuItem { active: client().is_none(), onclick: move |_| { client.set(None); open.set(false); }, {t("allClients")} }
                        for p in people {
                            {
                                let id = p.id();
                                let n = all.iter().filter(|x| about_client(x, id)).count();
                                rsx! { MenuItem { key: "{id}", active: client() == Some(id), onclick: move |_| { client.set(Some(id)); open.set(false); }, right: rsx! { span { class: "text-[11px] text-ink-3", "{n}" } }, span { class: "flex items-center gap-2", {face(&p)} {p.s("label").to_owned()} } } }
                            }
                        }
                    }
                }
            }
            Marquee { kind: "note", class: "min-h-[50vh]", onselect: move |x| sel.boxed(x),
                if ids.is_empty() {
                    if all.is_empty() { Empty { icon: "sticky-note", title: t("noNotesYet"), text: t("noNotesText") } } else { Empty { icon: "sticky-note", title: t("noMatches"), text: t("noMatchesText") } }
                }
                if !pinned.is_empty() {
                    p { class: "kicker mb-3 flex items-center gap-2", Icon { n: "pin", s: 12.0 } {t("pinned")} }
                    Grid { list: pinned.clone(), sel }
                    if !others.is_empty() { p { class: "kicker mb-3 mt-8", {t("others")} } }
                }
                Grid { list: others[..shown].to_vec(), sel }
            }
        }
        SelectionBar { sel, all: ids, ondelete: move |ids: Vec<i64>| ask_delete(tr!("deleteNNotes", n = ids.len()), t("cannotUndo"), move || if write(|db| ids.iter().try_for_each(|id| store::notes::delete(db, *id))).is_some() { sel.exit(); toast(t("deleted")); }),
            extra: rsx! { button { class: "btn btn-ghost btn-sm", disabled: sel.ids().is_empty(), onclick: move |_| { write(|db| sel.ids().iter().try_for_each(|id| store::notes::edit(db, *id, &row! { "important": true }).map(|_| ()))); }, Icon { n: "star", s: 14.0 } {t("important")} } } }
    }
}
