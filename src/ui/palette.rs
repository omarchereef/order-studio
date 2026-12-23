//! Ctrl K: find anything, or do anything.
use std::rc::Rc;

use dioxus_native::prelude::*;

use super::ctx::*;
use super::kit::*;
use super::lists::{SECTIONS, label};
use crate::value::Get;

#[derive(Clone)]
struct Hit {
    group: String,
    icon: &'static str,
    avatar: Option<R>,
    label: String,
    sub: String,
    done: bool,
    run: Rc<dyn Fn()>,
}
fn hit(group: String, icon: &'static str, label: String, run: impl Fn() + 'static) -> Hit {
    Hit { group, icon, avatar: None, label, sub: String::new(), done: false, run: Rc::new(run) }
}

fn commands() -> Vec<Hit> {
    let new = |icon, text, kind| hit(t("actions"), icon, t(text), move || create(kind));
    let mut out = vec![
        new("plus", "newProject", "project"), new("plus", "newClient", "client"), new("plus", "newTask", "task"),
        new("hand-coins", "recordPayment", "payment"), new("sticky-note", "newNote", "note"), new("kanban", "newBoard", "board"),
    ];
    out.extend(super::lists::sections_of(&workspace()).iter().filter_map(|k| SECTIONS.iter().find(|s| s.key == k)).map(|s| hit(t("goTo"), s.icon, label(s.key), move || go(s.path))));
    let on = dark();
    out.push(hit(t("actions"), if on { "sun" } else { "moon" }, t(if on { "lightMode" } else { "darkMode" }), move || set_dark(!on)));
    out
}

fn search(q: &str) -> Vec<Hit> {
    let q = q.trim().to_lowercase();
    if q.is_empty() { return commands(); }
    let has = |r: &R, keys: &[&str]| keys.iter().any(|k| r.s(k).to_lowercase().contains(&q));
    let mut out = vec![];
    for p in projects().iter().filter(|p| has(p, &["title", "client_name", "description", "type"])).take(6) {
        let id = p.id();
        out.push(Hit { sub: p.s("client_name").into(), ..hit(t("projects"), "briefcase", p.s("title").into(), move || go(format!("/projects/{id}"))) });
    }
    for c in clients().iter().filter(|c| has(c, &["full_name", "company_name", "email"])).take(6) {
        let id = c.id();
        let sub = if c.b("company_name") { c.s("company_name") } else { c.s("email") };
        out.push(Hit { sub: sub.into(), avatar: Some(c.clone()), ..hit(t("clients"), "", c.s("full_name").into(), move || go(format!("/clients/{id}"))) });
    }
    for x in tasks().iter().filter(|x| has(x, &["title", "description", "project_title"])).take(6) {
        let id = x.id();
        out.push(Hit { sub: x.s("project_title").into(), done: x.b("completed"), ..hit(t("tasks"), "list-todo", x.s("title").into(), move || go(format!("/tasks/{id}"))) });
    }
    out.extend(commands().into_iter().filter(|a| a.label.to_lowercase().contains(&q)));
    out
}

#[component]
pub fn Palette(onclose: EventHandler<()>) -> Element {
    let mut q = use_signal(String::new);
    let mut at = use_signal(|| 0usize);
    let items = search(&q.read());
    let last = items.len().saturating_sub(1);
    let runs: Vec<Rc<dyn Fn()>> = items.iter().map(|i| i.run.clone()).collect();
    let run = use_callback(move |i: usize| if let Some(f) = runs.get(i) { onclose.call(()); f(); });
    use_keys(move |k| {
        match k.key.as_str() {
            "ArrowDown" => at.set((at() + 1).min(last)),
            "ArrowUp" => at.set(at().saturating_sub(1)),
            "Enter" => run.call(at()),
            "Escape" => onclose.call(()),
            _ => return false,
        }
        true
    });
    let headers: Vec<bool> = items.iter().enumerate().map(|(i, x)| i == 0 || items[i - 1].group != x.group).collect();
    rsx! {
        Layer {
            div { class: "fixed inset-0 z-[85] flex items-start justify-center px-4", style: "padding-top:12vh",
                div { class: "absolute inset-0 bg-[#0b0a1f]/40 fade-in", onclick: move |_| onclose.call(()) }
                div { class: "relative w-full max-w-2xl bg-card rounded-3xl shadow-pop ring-1 ring-line/60 overflow-hidden pop-in",
                    div { class: "flex items-center gap-3 px-5 h-16",
                        Icon { n: "search", s: 20.0, class: "text-brand-ink" }
                        TextBox { value: q(), focus: true, onchange: move |v| { q.set(v); at.set(0); }, placeholder: t("searchEverything"), class: "flex-1 h-10 bg-transparent outline-none text-[17px] text-ink placeholder:text-ink-3" }
                        span { class: "text-[10px] font-bold text-ink-3 bg-raised rounded-md px-1.5 py-1", "ESC" }
                    }
                    div { class: "max-h-[52vh] overflow-y-auto px-2 pb-2 border-t border-line/60",
                        if items.is_empty() { p { class: "text-center text-sm text-ink-3 py-10", {t("noResults")} } }
                        for (i, x) in items.into_iter().enumerate() {
                            Fragment { key: "{i}",
                                if headers[i] { p { class: "kicker px-3 pt-3 pb-1.5", "{x.group}" } }
                                button { onmouseenter: move |_| at.set(i), onclick: move |_| run.call(i), class: "w-full flex items-center gap-3 px-3 h-12 rounded-xl text-start transition-colors", class: if at() == i { "bg-brand-soft" },
                                    if let Some(row) = x.avatar { ClientAvatar { row, size: 28.0 } } else { span { class: "w-8 h-8 rounded-lg grid place-items-center", class: if at() == i { "bg-card text-brand-ink" } else { "bg-soft text-ink-2" }, Icon { n: x.icon } } }
                                    span { class: "flex-1 min-w-0",
                                        span { class: "block text-sm font-semibold truncate", class: if x.done { "line-through text-ink-3" } else { "text-ink" }, "{x.label}" }
                                        if !x.sub.is_empty() { span { class: "block text-[11px] text-ink-3 truncate", "{x.sub}" } }
                                    }
                                    if at() == i { Icon { n: "corner-down-left", s: 15.0, class: "text-brand-ink" } }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
