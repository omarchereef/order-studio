//! The frame around the screens: title bar, side bar, top bar, messages, and the layers above them.
use dioxus_native::prelude::*;
use serde_json::{Value, json};

use super::ctx::*;
use super::drag::{DragLayer, pointer_moved, pointer_released, scroll_to_top, set_scroller};
use super::kit::*;
use super::lists::{has, label, section_of, sections_of};
use super::{boards, clients, dashboard, finance, fmt, invoices, map, modules, notes, palette, projects, settings, spaces, tasks, updates, window};
use crate::value::Get;

const SUPPORT_URL: &str = "https://ba9chich.com/en/omarcherifx33";
pub const REPO_URL: &str = "https://github.com/omarchereef/order-studio";

static PALETTE: GlobalSignal<bool> = Signal::global(|| false);
static SETTINGS_OPEN: GlobalSignal<bool> = Signal::global(|| false);

#[component]
pub fn App() -> Element {
    use_future(watch_changes);
    use_future(updates::watch);
    use_keys(|k| {
        let hit = k.ctrl && k.key == "k";
        if hit { let on = *PALETTE.peek(); *PALETTE.write() = !on; }
        hit
    });
    let desktop = use_hook(|| window::window().is_some());
    rsx! {
        div { class: "app fixed inset-0 overflow-hidden bg-canvas text-ink font-sans antialiased text-[16px]", class: if dark() { "dark" }, dir: if rtl() { "rtl" } else { "ltr" }, lang: lang(),
            onresize: move |e| if let Ok(s) = e.get_border_box_size() { *WINDOW.write() = (s.width, s.height) },
            onpointermove: move |e| pointer_moved(&e),
            onpointerup: move |_| pointer_released(),
            div { class: "h-full flex flex-col",
                TitleBar {}
                div { class: "flex-1 min-h-0 flex", SideBar {} div { class: "flex-1 min-w-0 flex flex-col h-full", TopBar {} Screen {} } }
            }
            Editors {}
            if PALETTE() { palette::Palette { onclose: move |()| *PALETTE.write() = false } }
            if SETTINGS_OPEN() { settings::Settings { onclose: move |()| *SETTINGS_OPEN.write() = false } }
            updates::UpdateWindow {}
            Layers {}
            MenuHost {}
            DragLayer {}
            QuestionBox {}
            Toasts {}
            updates::UpdateToast {}
            if desktop { window::WindowEvents {} window::ResizeEdges {} }
        }
    }
}

#[component]
fn Layers() -> Element {
    let layers = LAYERS.read().clone();
    rsx! { for (id, node) in layers { Fragment { key: "{id}", {node} } } }
}

/// The screen of the current address.
#[component]
fn Screen() -> Element {
    let address = route();
    let path = address.split('?').next().unwrap_or("").to_owned();
    use_effect(use_reactive!(|path| { let _ = path; scroll_to_top(); }));
    let mut parts = path.trim_matches('/').split('/');
    let (section, rest) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let id: i64 = rest.parse().unwrap_or(0);
    rsx! {
        main { class: "flex-1 min-h-0 overflow-y-auto overflow-x-hidden", onmounted: move |e| set_scroller(e.data()),
            onscroll: move |e| if e.scroll_top() + f64::from(e.client_height()) > f64::from(e.scroll_height()) - 900.0 { super::collection::near_end() },
            // a list of one, so that another address is another screen and starts afresh
            for path in [path.clone()] { div { key: "{path}",
                match (section, rest) {
                    ("projects", "") => rsx! { projects::Projects {} },
                    ("projects", _) => rsx! { projects::ProjectPage { id } },
                    ("clients", "") => rsx! { clients::Clients {} },
                    ("clients", _) => rsx! { clients::ClientPage { id } },
                    ("tasks", "") => rsx! { tasks::Tasks {} },
                    ("tasks", _) => rsx! { tasks::TaskPage { id } },
                    ("boards", "") => rsx! { boards::Boards {} },
                    ("boards", _) => rsx! { boards::BoardPage { id } },
                    ("notes", _) => rsx! { notes::Notes {} },
                    ("finance", _) => rsx! { finance::Finance {} },
                    ("invoices", "") => rsx! { invoices::Invoices {} },
                    ("invoices", _) => rsx! { invoices::InvoicePage { id } },
                    ("map", _) => rsx! { map::WorkMap {} },
                    ("content", _) => rsx! { modules::Content {} },
                    ("orders", _) => rsx! { modules::Orders {} },
                    ("products", _) => rsx! { modules::Products {} },
                    ("expenses", _) => rsx! { modules::Expenses {} },
                    _ => rsx! { dashboard::Dashboard {} },
                }
            } }
        }
    }
}

/// The windows that any screen can open to add or change something.
#[component]
fn Editors() -> Element {
    use_context_provider(|| InEditor);
    let Some(Editor { id, kind, item, preset }) = EDITOR.read().clone() else { return VNode::empty() };
    // a list of one, so that another editor starts afresh
    rsx! { for id in [id] { Fragment { key: "{id}", {editor(kind, item.clone(), preset.clone())} } } }
}
fn editor(kind: &str, item: Option<R>, preset: crate::value::Row) -> Element {
    match kind {
        "project" => rsx! { projects::ProjectEditor { item, preset } },
        "client" => rsx! { clients::ClientEditor { item } },
        "task" => rsx! { tasks::TaskEditor { item, preset } },
        "board" => rsx! { boards::BoardEditor { item, preset } },
        "payment" => rsx! { finance::PaymentEditor { item, preset } },
        "note" => rsx! { notes::NoteEditor { item, preset } },
        "noteView" => rsx! { notes::NoteView { id: item.map_or(0, |n| n.id()) } },
        "content" => rsx! { modules::ContentEditor { item, preset } },
        "order" => rsx! { modules::OrderEditor { item, preset } },
        "product" => rsx! { modules::ProductEditor { item, preset } },
        "expense" => rsx! { modules::ExpenseEditor { item, preset } },
        _ => VNode::empty(),
    }
}

/* ── Title bar ──────────────────────────────────────── */

#[component]
fn Logo(#[props(default = 18.0)] size: f64) -> Element {
    let part = |at: f64, alpha: &str| format!("position:absolute;width:{0}px;height:{0}px;border-radius:{1}px;top:{2}px;left:{2}px;background:rgb(255 255 255 / {alpha})", size * 0.39, size * 0.11, size * at);
    rsx! {
        span { class: "relative shrink-0", style: "width:{size}px;height:{size}px;border-radius:{size / 3.0}px;background-image:linear-gradient(135deg, rgb(var(--brand-2)), rgb(var(--brand)))",
            span { style: part(0.22, ".55") }
            span { style: part(0.39, "1") }
        }
    }
}

#[component]
fn TitleBar() -> Element {
    let r = route();
    let section = super::lists::SECTIONS.iter().find(|s| s.key != "dashboard" && r.starts_with(s.path)).map_or("dashboard", |s| s.key);
    let page = label(section);
    let maximized = window::maximized();
    let button = "h-full w-[46px] grid place-items-center text-ink-2 transition-colors duration-100";
    let glyph = |shape: &str| rsx! { svg { width: "10", height: "10", view_box: "0 0 10 10", fill: "none", stroke: "currentColor", stroke_width: "1", dangerous_inner_html: "{shape}" } };
    rsx! {
        div { dir: "ltr", class: "shrink-0 h-9 flex items-stretch bg-side select-none relative z-[80]", class: if !window::focused() { "opacity-80" },
            div { class: "flex-1 flex items-center gap-2.5 ps-3.5 min-w-0", onmousedown: move |_| window::drag(), ondoubleclick: move |_| window::toggle_maximize(),
                Logo {}
                span { class: "font-display text-[12.5px] font-extrabold tracking-[-0.02em] text-ink", "Order Studio" }
                span { class: "text-[12px] text-ink-3 truncate", "· {page}" }
            }
            button { class: "{button} hover:bg-raised hover:text-ink", title: t("minimize"), onclick: move |_| window::minimize(), {glyph(r#"<path d="M0 5.5h10"/>"#)} }
            button { class: "{button} hover:bg-raised hover:text-ink", title: t(if maximized { "restore" } else { "maximize" }), onclick: move |_| window::toggle_maximize(),
                {glyph(if maximized { r#"<path d="M2.5 2.5V0.5h7v7h-2"/><rect x="0.5" y="2.5" width="7" height="7"/>"# } else { r#"<rect x="0.5" y="0.5" width="9" height="9"/>"# })} }
            button { class: "{button} hover:bg-[#e81123] hover:text-white", title: t("closeWindow"), onclick: move |_| window::close(), {glyph(r#"<path d="M0.5 0.5l9 9M9.5 0.5l-9 9"/>"#)} }
        }
    }
}

/* ── Side bar ───────────────────────────────────────── */

#[component]
fn SideBar() -> Element {
    let collapsed = use_kept("os-sidebar-collapsed", false);
    let small = collapsed.on();
    let ws = workspace();
    let path = route();
    let sections: Vec<_> = sections_of(&ws).iter().filter_map(|k| section_of(k)).collect();
    let current = |at: &str| if at == "/" { path == "/" } else { path.starts_with(at) };
    let mut open = use_signal(|| false);
    let foot = "w-full flex items-center gap-3.5 h-11 px-4 rounded-2xl text-[14px] font-semibold hover:text-ink hover:bg-card/60 dark:hover:bg-raised/40 transition-colors";
    let new: Vec<(&str, &str, String)> = [
        ("content", "content", "clapperboard", t("contentItem")), ("orders", "order", "shopping-bag", t("order")), ("products", "product", "package", t("product")),
        ("expenses", "expense", "shopping-cart", t("expense")), ("projects", "project", "folder-plus", label("projects")), ("clients", "client", "user-plus", label("clients")),
        ("projects", "task", "list-plus", t("task")), ("finance", "payment", "hand-coins", t("payment")), ("", "note", "sticky-note", t("note")), ("boards", "board", "kanban", t("board")),
    ].into_iter().filter(|x| x.0.is_empty() || has(x.0)).map(|x| (x.1, x.2, x.3)).collect();
    rsx! {
        aside { class: "flex flex-col shrink-0 h-full bg-side px-4 py-5 relative z-30 transition-[width] duration-300", style: if small { "width:92px" } else { "width:272px" },
            spaces::Switcher { small }
            nav { class: "relative mt-4 flex flex-col gap-1 overflow-y-auto min-h-0 -mx-1 px-1 pb-2 no-scrollbar",
                // the light behind the current section slides from one to the next
                if let Some(at) = sections.iter().position(|s| current(s.path)) {
                    div { class: "absolute inset-x-1 top-0 h-11 rounded-2xl bg-card shadow-soft dark:bg-raised dark:shadow-none transition-transform duration-300 ease-[cubic-bezier(.22,1,.36,1)]", style: "transform:translateY({at * 48}px)" }
                }
                for s in sections {
                    {
                        let on = current(s.path);
                        rsx! {
                            div { key: "{s.key}", title: if small { label(s.key) }, onclick: move |_| go(s.path),
                                class: "relative shrink-0 flex items-center gap-3.5 h-11 px-4 rounded-2xl text-[15px] font-semibold transition-colors duration-200 group cursor-pointer",
                                class: if on { "text-brand-ink" } else { "text-ink-2 hover:text-ink hover:bg-card/60 dark:hover:bg-raised/40" },
                                Icon { n: s.icon, s: 20.0, class: "shrink-0 transition-transform duration-200 group-hover:scale-110" }
                                if !small { span { class: "truncate", {label(s.key)} } }
                            }
                        }
                    }
                }
            }
            div { class: "mt-auto space-y-3",
                Popover { open, width: 230.0, wrap: "flex w-full",
                    trigger: rsx! { button { class: "btn btn-primary w-full h-12 text-[15px] rounded-2xl hover:-translate-y-0.5", class: if small { "px-0" }, Icon { n: "plus", s: 19.0 } if !small { {t("createNew")} } } },
                    MenuLabel { {t("create")} }
                    for (kind, icon, text) in new { MenuItem { key: "{kind}", icon, onclick: move |_| { open.set(false); create(kind); }, "{text}" } }
                }
                div { class: "h-px bg-line/70 mx-2" }
                button { class: "{foot} text-ink-2", title: t("settings"), onclick: move |_| *SETTINGS_OPEN.write() = true, Icon { n: "settings", s: 19.0, class: "shrink-0" } if !small { {t("settings")} } }
                button { class: "{foot} text-ink-3", onclick: move |_| collapsed.set(!small), Icon { n: if small { "chevrons-right" } else { "chevrons-left" }, s: 19.0, class: "shrink-0 rtl:-scale-x-100" } if !small { {t("collapse")} } }
            }
        }
    }
}

/* ── Top bar ────────────────────────────────────────── */

#[component]
fn TopBar() -> Element {
    let mut langs = use_signal(|| false);
    let name = SETTINGS.read().s("name").to_owned();
    let code = lang();
    rsx! {
        header { class: "relative z-30 shrink-0 h-[76px] flex items-center gap-3 px-10 bg-canvas",
            button { onclick: move |_| *PALETTE.write() = true, class: "group flex-1 max-w-xl h-12 flex items-center gap-3 px-4 rounded-2xl bg-soft dark:bg-card text-ink-3 hover:ring-2 hover:ring-brand/20 transition-all text-start",
                Icon { n: "search", s: 18.0, class: "group-hover:text-brand-ink transition-colors" }
                span { class: "flex-1 text-[14px] truncate", {t("searchWorkspace")} }
                span { class: "text-[10px] font-bold bg-card dark:bg-raised rounded-md px-1.5 py-1", "Ctrl K" }
            }
            div { class: "flex items-center gap-1 ms-auto",
                updates::UpdateBadge {}
                Support {}
                Notifications {}
                button { class: "btn btn-ghost btn-icon h-10 w-10", title: t(if dark() { "lightMode" } else { "darkMode" }), onclick: move |_| set_dark(!dark()), for icon in [if dark() { "sun" } else { "moon" }] { span { key: "{icon}", class: "turn-in", Icon { n: icon, s: 19.0 } } } }
                Popover { open: langs, width: 190.0, end: true,
                    trigger: rsx! { button { class: "btn btn-ghost h-10 px-2.5 gap-1.5", Icon { n: "languages", s: 18.0 } span { class: "text-xs font-bold", {LANGUAGES.iter().find(|l| l.0 == code).map_or("", |l| l.2)} } } },
                    for (c, text, _) in LANGUAGES { MenuItem { key: "{c}", active: c == code, onclick: move |_| { langs.set(false); set_lang(c); }, "{text}" } }
                }
                div { class: "w-px h-8 bg-line mx-2" }
                button { class: "flex items-center gap-3 px-1 rounded-2xl hover:bg-raised/50 transition-colors py-1", onclick: move |_| *SETTINGS_OPEN.write() = true,
                    span { class: "block text-end leading-tight",
                        span { class: "block text-sm font-bold text-ink", if name.is_empty() { {t("you")} } else { "{name}" } }
                        span { class: "block text-[11px] text-ink-3", {t("localWorkspace")} }
                    }
                    Avatar { name: if name.is_empty() { "O S".to_owned() } else { name.clone() }, size: 40.0, rounded: "rounded-2xl" }
                }
            }
        }
    }
}

#[component]
fn Support() -> Element {
    let mut open = use_signal(|| false);
    rsx! {
        button { onclick: move |_| open.set(true), title: t("support"), class: "group h-10 px-3 rounded-xl flex items-center gap-1.5 text-[13px] font-bold text-[#e8557a] hover:bg-[#e8557a]/10 transition-colors",
            Icon { n: "heart", s: 17.0, fill: true, class: "transition-transform group-hover:scale-110" } {t("support")}
        }
        if open() {
            Modal { size: "sm", onclose: move |()| open.set(false),
                div { class: "pt-8 text-center",
                    div { class: "mx-auto w-16 h-16 rounded-3xl text-[#e8557a] grid place-items-center mb-5 bg-[#e8557a]/10", Icon { n: "heart", s: 28.0, fill: true } }
                    h3 { class: "font-display text-2xl font-extrabold tracking-tight text-ink", {t("supportTitle")} }
                    p { class: "text-sm text-ink-2 mt-3 leading-relaxed", {t("supportText")} }
                    button { onclick: move |_| open_url(SUPPORT_URL), class: "btn w-full h-12 mt-6 text-white bg-[#e8557a] hover:brightness-110", Icon { n: "heart", s: 17.0, fill: true } {t("supportOnBa9chich")} Icon { n: "external-link", s: 14.0, class: "opacity-70" } }
                    button { onclick: move |_| open_url(REPO_URL), class: "btn btn-soft w-full h-11 mt-2", Icon { n: "star" } {t("starOnGithub")} }
                    p { class: "text-[11px] text-ink-3 mt-4", {t("supportThanks")} }
                }
            }
        }
    }
}

struct Notice {
    id: String,
    kind: &'static str,
    title: String,
    sub: String,
    date: String,
    days: i64,
    link: String,
}
/// What is late or due in the next two days.
fn notices() -> Vec<Notice> {
    let mut out = vec![];
    for p in projects().iter().filter(|p| !["Completed", "Canceled"].contains(&p.s("status"))) {
        if let Some(days) = fmt::days_until(p.s("deadline")).filter(|d| *d <= 2) {
            out.push(Notice { id: format!("p{}-{}", p.id(), p.s("deadline")), kind: "project", title: p.s("title").into(), sub: p.s("client_name").into(), date: p.s("deadline").into(), days, link: format!("/projects/{}", p.id()) });
        }
    }
    for x in tasks().iter().filter(|x| !x.b("completed") && !["Canceled", "Postponed"].contains(&x.s("project_status"))) {
        if let Some(days) = fmt::days_until(x.s("due_date")).filter(|d| *d <= 2) {
            out.push(Notice { id: format!("t{}-{}", x.id(), x.s("due_date")), kind: "task", title: x.s("title").into(), sub: x.s("project_title").into(), date: x.s("due_date").into(), days, link: format!("/tasks/{}", x.id()) });
        }
    }
    out.sort_by_key(|n| n.days);
    out
}

#[component]
fn Notifications() -> Element {
    let mut open = use_signal(|| false);
    let seen = use_kept("os-notif-seen", json!([]));
    let items = notices();
    let known = seen.get();
    let update = updates::available();
    let ids: Vec<Value> = items.iter().map(|n| n.id.clone()).chain(update.iter().map(|u| format!("upd-{}", u.version))).map(Value::from).collect();
    let unread = ids.iter().filter(|id| !known.as_array().is_some_and(|a| a.contains(id))).count();
    rsx! {
        Popover { open, width: 360.0, end: true,
            onopen: move |()| { let ids = ids.clone(); spawn(async move { sleep(1200).await; seen.set(ids); }); },
            trigger: rsx! {
                button { class: "relative btn btn-ghost btn-icon h-10 w-10", class: if open() { "bg-raised text-ink" }, title: t("notifications"),
                    Icon { n: "bell", s: 19.0 }
                    if unread > 0 { span { class: "spring-in absolute top-1.5 end-1.5 min-w-[18px] h-[18px] px-1 rounded-full bg-bad text-white text-[10px] font-bold grid place-items-center ring-2 ring-canvas", if unread > 99 { "99+" } else { "{unread}" } } }
                }
            },
            div { class: "px-2.5 pt-1.5 pb-2 flex items-center justify-between", p { class: "font-display font-bold text-ink", {t("notifications")} } span { class: "text-[11px] text-ink-3", {t("next48h")} } }
            if let Some(u) = &update {
                button { onclick: move |_| { open.set(false); updates::open(); }, class: "w-full flex items-start gap-3 p-2.5 rounded-xl bg-brand-soft/60 hover:bg-brand-soft text-start transition-colors mb-1",
                    span { class: "w-9 h-9 rounded-xl grid place-items-center shrink-0 bg-brand text-brand-on", Icon { n: "download" } }
                    span { class: "flex-1 min-w-0", span { class: "block text-sm font-semibold text-ink", {t("updateAvailable")} } span { class: "block text-[11px] text-ink-3", "Order Studio {u.version}" } }
                }
            }
            if items.is_empty() && update.is_none() { div { class: "py-8 text-center text-sm text-ink-3", {t("allClear")} } }
            for n in items.into_iter().take(40) {
                button { key: "{n.id}", onclick: move |_| { open.set(false); go(n.link.clone()); }, class: "w-full flex items-start gap-3 p-2.5 rounded-xl hover:bg-raised/70 text-start transition-colors",
                    span { class: "w-9 h-9 rounded-xl grid place-items-center shrink-0", class: if n.days < 0 { "bg-bad/10 text-bad" } else { "bg-warn/15 text-warn" }, Icon { n: if n.days < 0 { "alert-triangle" } else { "clock" } } }
                    span { class: "flex-1 min-w-0",
                        span { class: "block text-sm font-semibold text-ink truncate", "{n.title}" }
                        span { class: "block text-[11px] text-ink-3 truncate", "{t(n.kind)} · {n.sub}" }
                    }
                    span { class: "text-[11px] font-bold whitespace-nowrap", class: if n.days < 0 { "text-bad" } else { "text-warn" }, if n.days < 0 { {t("overdue")} } else if n.days == 0 { {t("today")} } else { {fmt::date_short(&n.date)} } }
                }
            }
        }
    }
}

/* ── Messages and questions ─────────────────────────── */

#[component]
fn Toasts() -> Element {
    rsx! {
        div { class: "fixed bottom-5 inset-x-0 z-[92] flex flex-col items-center gap-2 pointer-events-none",
            for m in TOASTS() {
                div { key: "{m.id}", class: "rise pointer-events-auto glass shadow-pop rounded-2xl ps-3 pe-2 py-2 flex items-center gap-3 text-sm font-medium ring-1 ring-line/60 max-w-[90vw]",
                    Icon { n: if m.error { "alert-triangle" } else { "check-circle-2" }, s: 18.0, class: if m.error { "text-bad shrink-0" } else { "text-ok shrink-0" } }
                    span { class: "text-ink", "{m.text}" }
                    button { class: "btn-ghost btn btn-icon h-7 w-7", onclick: move |_| TOASTS.write().retain(|x| x.id != m.id), Icon { n: "x", s: 14.0 } }
                }
            }
        }
    }
}

#[component]
fn QuestionBox() -> Element {
    let Some(q) = QUESTION.read().clone() else { return VNode::empty() };
    let close = || *QUESTION.write() = None;
    let then = q.then.clone();
    let answer = use_callback(move |()| { close(); then(); });
    use_keys(move |k| match k.key.as_str() {
        "Escape" => { close(); true }
        "Enter" => { answer.call(()); true }
        _ => false,
    });
    rsx! {
        div { class: "fixed inset-0 z-[91] flex items-center justify-center p-4",
            div { class: "fade-in absolute inset-0 bg-[#0b0a1f]/55", onclick: move |_| close() }
            div { class: "pop-in relative w-full max-w-sm rounded-3xl bg-card shadow-pop p-7 text-center ring-1 ring-line/50",
                div { class: "mx-auto mb-4 w-14 h-14 rounded-2xl grid place-items-center", class: if q.danger { "bg-bad/10 text-bad" } else { "bg-brand-soft text-brand-ink" }, Icon { n: if q.danger { "trash-2" } else { "alert-triangle" }, s: 24.0 } }
                h3 { class: "font-display text-lg font-extrabold text-ink", "{q.title}" }
                if !q.message.is_empty() { p { class: "text-sm text-ink-2 mt-2 leading-relaxed", "{q.message}" } }
                div { class: "grid grid-cols-2 gap-3 mt-6",
                    button { class: "btn btn-soft h-11", onclick: move |_| close(), {t("cancel")} }
                    button { class: "btn h-11", class: if q.danger { "bg-bad text-white hover:brightness-110" } else { "btn-primary" }, onclick: move |_| answer.call(()), "{q.yes}" }
                }
            }
        }
    }
}
