//! Clients: the collection, one client, and the window to edit one.
use std::path::PathBuf;

use dioxus_native::prelude::*;

use super::collection::*;
use super::ctx::*;
use super::drag::{FileDrop, Marquee, Sortable, real_click};
use super::kit::*;
use super::lists::*;
use super::projects::{FolderField, ProjectCard, ProjectDrawer, blank_to_null, has_text, keep_image, pick_image, take_image};
use super::{fmt, notes};
use crate::store;
use crate::value::{Get, Row, percent};
use crate::{row, tr};

pub fn delete_client(c: &R) {
    let id = c.id();
    ask_delete(t("deleteClient"), tr!("deleteClientMsg", name = c.s("full_name")), move || {
        if write(|db| store::clients::delete(db, id)).is_some() {
            toast(t("deleted"));
            if route() == format!("/clients/{id}") { go("/clients") }
        }
    });
}
pub fn new_note(c: &Row) {
    create_with("note", row! { "tags": [notes::client_tag(c)] });
}
fn client_menu(c: &R, look: EventHandler<i64>, sel: Selection) -> Vec<Item> {
    let id = c.id();
    let (e, n, d, folder) = (c.clone(), c.clone(), c.clone(), c.s("folder_path").to_owned());
    let mut out = vec![
        Item::Header(c.s("full_name").into()),
        item("external-link", t("openClient"), move || go(format!("/clients/{id}"))),
        item("eye", t("quickView"), move || look.call(id)),
        item("pencil", t("editClient"), move || edit("client", &e)),
        Item::Sep,
        item("folder-plus", t("newProject"), move || create_with("project", row! { "client_id": id })),
        item("sticky-note", t("addNote"), move || new_note(&n)),
        item("receipt-text", t("createInvoice"), move || go(format!("/invoices/new?client={id}"))),
    ];
    if !folder.is_empty() { out.push(item("folder-open", t("openFolder"), move || open_folder(&folder))) }
    out.extend([item("check-square", t("select"), move || sel.begin(Some(id))), Item::Sep, item_danger("trash-2", t("delete"), move || delete_client(&d))]);
    out
}

/// The clients with what their projects say: `active`, `lifetime` and `next` (the first deadline to come).
pub fn with_projects() -> Vec<R> {
    let projects = projects();
    clients().iter().map(|c| {
        let own = || projects.iter().filter(|p| p.i("client_id") == c.id());
        let next = own().filter(|p| !matches!(p.s("status"), "Completed" | "Canceled") && fmt::parse_date(p.s("deadline")).is_some()).min_by_key(|p| fmt::date_key(p.s("deadline")));
        let mut c = (**c).clone();
        c.insert("active".into(), own().filter(|p| p.s("status") == "Active").count().into());
        c.insert("lifetime".into(), own().map(|p| p.n("price")).sum::<f64>().into());
        c.insert("next".into(), next.map_or("", |p| p.s("deadline")).into());
        R::new(c)
    }).collect()
}

/* ── Cards ──────────────────────────────────────────── */

#[component]
fn Actions(c: R, #[props(into)] class: String) -> Element {
    let (e, folder) = (c.clone(), c.s("folder_path").to_owned());
    rsx! {
        div { class: "flex items-center gap-1 {class}",
            if !folder.is_empty() { Act { n: "folder-open", size: 32.0, title: t("openFolder"), onclick: move |()| open_folder(&folder) } }
            Act { n: "pencil", size: 32.0, title: t("edit"), onclick: move |()| edit("client", &e) }
            Act { n: "trash-2", size: 32.0, danger: true, title: t("delete"), onclick: move |()| delete_client(&c) }
        }
    }
}

/// `view`: grid, circle or list
#[component]
fn ClientCard(c: R, view: String, pick: Pick, onopen: EventHandler<MouseEvent>) -> Element {
    let (name, status, company, email) = (c.s("full_name").to_owned(), c.s("status").to_owned(), c.s("company_name").to_owned(), c.s("email").to_owned());
    let (active, total) = (c.i("active"), c.i("project_count"));
    let choosing = pick != Pick::Off;
    let on = pick == Pick::Yes;
    let worth = fmt::money(c.n("lifetime"));
    let bullet = dot(tone_of(&status));
    let halo = match status.as_str() { _ if on => "ring-brand", "Active" => "ring-ok/50", "Potential" => "ring-violet/50", _ => "ring-ink-3/40" };
    let picked = match pick { Pick::Yes => "ring-2 ring-brand", Pick::No => "opacity-60", Pick::Off => "" };
    match view.as_str() {
        "circle" => rsx! {
            div { onclick: move |e| onopen.call(e), class: "group flex flex-col items-center text-center cursor-pointer select-none py-2", class: if pick == Pick::No { "opacity-50" },
                div { class: "relative p-1 rounded-full ring-2 transition-all duration-300 group-hover:scale-105 group-hover:shadow-glow",
                    class: "{halo}",
                    ClientAvatar { row: c.clone(), size: 92.0 }
                    if choosing { div { class: "absolute top-0 end-0", SelectTick { on } } }
                    span { class: "absolute bottom-1 end-1 min-w-6 h-6 px-1.5 rounded-full bg-card shadow-soft text-[10px] font-bold text-ink grid place-items-center", "{total}" }
                }
                p { class: "font-display font-bold text-sm text-ink mt-3 truncate max-w-full group-hover:text-brand-ink transition-colors", "{name}" }
                p { class: "text-[11px] text-ink-3 truncate max-w-full", if company.is_empty() { {t(&status)} } else { "{company}" } }
            }
        },
        "list" => rsx! {
            div { onclick: move |e| onopen.call(e), class: "group grid grid-cols-[auto_minmax(0,2fr)_120px_130px_110px_auto] items-center gap-5 px-5 py-4 rounded-3xl bg-card cursor-pointer select-none transition-all duration-200 hover:shadow-lift hover:-translate-y-px dark:hover:ring-1 dark:hover:ring-brand/30",
                class: "{picked}",
                div { class: "relative", ClientAvatar { row: c.clone(), size: 56.0, rounded: "rounded-2xl" } if choosing { div { class: "absolute -top-2 -start-2", SelectTick { on } } } }
                div { class: "min-w-0",
                    p { class: "font-display text-lg font-extrabold tracking-tight text-ink truncate group-hover:text-brand-ink transition-colors", "{name}" }
                    p { class: "text-[13px] text-ink-2 truncate", if !email.is_empty() { "{email}" } else if !company.is_empty() { "{company}" } else { "—" } }
                }
                div { p { class: "kicker mb-1", {t("status")} } StatusBadge { value: status } }
                div { p { class: "kicker mb-1", {t("revenue")} } p { class: "font-display font-bold text-ink", "{worth}" } }
                div { p { class: "kicker mb-1", {t("projects")} } p { class: "font-bold text-ink text-sm", "{active}" span { class: "text-ink-3 font-medium", " / {total}" } } }
                div { class: "flex items-center gap-2 justify-end",
                    if !email.is_empty() && !choosing {
                        button { title: "{email}", onpointerdown: move |e| e.stop_propagation(), onclick: move |e| { e.stop_propagation(); open_url(&format!("mailto:{email}")) }, class: "grid w-10 h-10 rounded-xl bg-soft place-items-center text-ink-2 hover:text-brand-ink hover:bg-brand-soft transition-colors", Icon { n: "mail", s: 17.0 } }
                    }
                    if !choosing { Actions { c, class: "opacity-0 group-hover:opacity-100 transition-opacity" } }
                    span { class: "inline-flex btn btn-soft h-10 group-hover:bg-brand group-hover:text-brand-on", {t("viewDetails")} Icon { n: "arrow-up-right", s: 15.0, class: "rtl:-scale-x-100" } }
                }
            }
        },
        _ => {
            let about = [company.as_str(), email.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" • ");
            let next = c.s("next");
            let late = fmt::days_until(next).is_some_and(|d| d < 0);
            rsx! {
                div { onclick: move |e| onopen.call(e), class: "group relative surface surface-hover p-6 h-full flex flex-col cursor-pointer select-none",
                    class: "{picked}",
                    div { class: "flex items-start gap-4",
                        div { class: "relative",
                            ClientAvatar { row: c.clone(), size: 52.0, rounded: "rounded-2xl", class: "transition-transform duration-300 group-hover:scale-105" }
                            span { class: "absolute -bottom-1 -end-1 w-4 h-4 rounded-full ring-[3px] ring-card {bullet}" }
                        }
                        div { class: "min-w-0 flex-1 pt-0.5",
                            h3 { class: "font-display text-[1.08rem] font-extrabold tracking-tight text-ink truncate group-hover:text-brand-ink transition-colors", "{name}" }
                            p { class: "text-[13px] text-ink-2 truncate", if about.is_empty() { "—" } else { "{about}" } }
                        }
                    }
                    div { class: "mt-6",
                        div { class: "flex items-center justify-between text-[13px] mb-2", span { class: "text-ink-2", {t("currentProjects")} } span { class: "font-bold text-ink", {tr!("nActive", n = active)} } }
                        Progress { value: percent(active as usize, total as usize) as f64 }
                        div { class: "flex items-center justify-between text-[13px] mt-4",
                            span { class: "text-ink-2", {t("nextDeadline")} }
                            span { class: "font-semibold", class: if late { "text-bad" } else if next.is_empty() { "text-ink-3" } else { "text-brand-ink" }, if late { {t("overdue")} } else if next.is_empty() { "—" } else { {fmt::date_short(next)} } }
                        }
                    }
                    div { class: "mt-auto pt-5",
                        div { class: "h-px bg-line/70 mb-4" }
                        div { class: "flex items-end justify-between",
                            div { p { class: "kicker", {t("lifetimeValue")} } p { class: "font-display text-xl font-extrabold text-ink mt-1", "{worth}" } }
                            StatusBadge { value: status }
                        }
                    }
                    if choosing { div { class: "absolute top-4 end-4", SelectTick { on } } } else { Actions { c: c.clone(), class: "absolute top-4 end-4 opacity-0 group-hover:opacity-100 transition-all glass rounded-xl" } }
                }
            }
        }
    }
}

/* ── The collection ─────────────────────────────────── */

#[component]
pub fn Clients() -> Element {
    let mut search = use_signal(String::new);
    let status = use_kept("os-clients-status", "");
    let view = use_kept("os-clients-view", "grid");
    let sort = use_kept("os-clients-sort", "alphabet");
    let dir = use_kept("os-clients-dir", "asc");
    let layout = use_kept("os-toolbar-clients", serde_json::Value::Null);
    let config = use_kept("os-toolbar-clients-config", serde_json::Value::Null);
    let manual = use_manual(store::orders::Kind::Clients, "os-clients-custom-id");
    let sel = use_selection();
    let mut shown = use_signal(|| None::<i64>);
    let look = use_callback(move |id: i64| shown.set(Some(id)));

    let all = with_projects();
    let (st, vw, by) = (status.text(), view.text(), sort.text());
    let mut sorted = all.clone();
    match by.as_str() {
        "custom" => manual.sort(&mut sorted),
        "alphabet" => sorted.sort_by_cached_key(|c| c.s("full_name").to_lowercase()),
        "date" => sorted.sort_by(|a, b| a.s("created_at").cmp(b.s("created_at"))),
        "projects" => sorted.sort_by_key(|c| c.i("project_count")),
        "value" => sorted.sort_by(|a, b| a.n("lifetime").total_cmp(&b.n("lifetime"))),
        _ => {}
    }
    if by != "custom" && dir.text() == "desc" { sorted.reverse() }
    let q = search.read().trim().to_lowercase();
    let visible: Vec<R> = sorted.iter().filter(|c| (st.is_empty() || c.s("status") == st) && has_text(c, &["full_name", "company_name", "email", "phone"], &q)).cloned().collect();
    let n = use_more(visible.len(), 48, format!("{q}|{st}|{vw}|{by}|{}", dir.text()));
    let worth: f64 = all.iter().filter(|c| c.s("status") == "Active").map(|c| c.n("lifetime")).sum();
    let tools = vec![
        tool("search", t("search"), "search", rsx! { SearchInput { value: search(), onchange: move |v| search.set(v), placeholder: t("searchClients") } }),
        tool("status", t("statusFilter"), "list-checks", rsx! { FilterChips { all: t("allClients"), total: all.len(), value: st.clone(), onchange: move |v| set_filter(status, v), options: CLIENT_STATUSES.iter().map(|s| Opt { count: Some(all.iter().filter(|c| c.s("status") == *s).count()), dot: dot(tone_of(s)), ..opt(*s, t(s)) }).collect::<Vec<_>>() } }),
        tool("sort", t("sortOptions"), "arrow-down-up", rsx! {
            SortMenu { sort, dir, manual, options: vec![("alphabet", t("sortAlphabet"), "arrow-down-az"), ("date", t("sortCreated"), "calendar-clock"), ("projects", t("sortProjects"), "briefcase"), ("value", t("sortValue"), "circle-dollar-sign")] }
        }),
        tool("view", t("viewMode"), "layout-grid", rsx! { Segmented { value: vw.clone(), onchange: move |v: String| view.set(v), options: vec![opt_icon("grid", "", "layout-grid"), opt_icon("circle", "", "circle-user-round"), opt_icon("list", "", "rows-3")] } }),
    ];
    let order: Vec<i64> = sorted.iter().map(|c| c.id()).collect();
    let ids: Vec<i64> = visible.iter().map(|c| c.id()).collect();
    let cards: Vec<(i64, Element)> = visible.iter().take(n).map(|c| {
        let id = c.id();
        (id, rsx! { ClientCard { c: c.clone(), view: vw.clone(), pick: sel.pick(id), onopen: move |e: MouseEvent| if real_click() && !sel.clicked(id, &e) { look.call(id) } } })
    }).collect();
    let grid = match vw.as_str() { "circle" => "grid grid-cols-4 lg:grid-cols-6 2xl:grid-cols-8 gap-x-4 gap-y-6", "list" => "flex flex-col gap-3", _ => "grid grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4 gap-5" };
    let (title, accent) = if label("clients") == t("clients") { (t("clientsTitle"), t("clientsAccent")) } else { (label("clients"), String::new()) };
    let menus = visible.clone();
    rsx! {
        Page {
            PageHeader { eyebrow: t("directory"), title, accent, subtitle: t("clientsSub"),
                actions: rsx! {
                    div { class: "flex flex-col items-end gap-4",
                        div { class: "flex gap-3",
                            div { class: "surface px-5 py-3.5 min-w-[150px]", p { class: "kicker", {t("totalPartners")} } p { class: "font-display text-[1.7rem] font-extrabold text-ink leading-tight", Count { text: all.len().to_string() } } }
                            div { class: "surface px-5 py-3.5 min-w-[150px]", p { class: "kicker !text-brand-ink", {t("activeValue")} } p { class: "font-display text-[1.7rem] font-extrabold text-ink leading-tight", {fmt::money_short(worth)} } }
                        }
                        div { class: "flex gap-3",
                            SelectButton { sel }
                            button { class: "btn btn-primary h-11", onclick: move |_| create("client"), Icon { n: "user-plus", s: 18.0 } {t("addClient")} }
                        }
                    }
                }
            }
            div { class: "mb-6", Toolbar { scope: "clients", layout, config, tools } }
            if visible.is_empty() {
                if all.is_empty() {
                    Empty { icon: "users", title: t("noClientsYet"), text: t("noClientsText"), action: rsx! { button { class: "btn btn-primary", onclick: move |_| create("client"), Icon { n: "user-plus" } {t("addClient")} } } }
                } else {
                    Empty { icon: "users", title: t("noMatches"), text: t("noMatchesText"), action: rsx! { button { class: "btn btn-soft", onclick: move |_| { search.set(String::new()); set_filter(status, String::new()); }, {t("clearFilters")} } } }
                }
            } else {
                Marquee { kind: "client", class: "min-h-[50vh]", onselect: move |x| sel.boxed(x),
                    Sortable { kind: "client", items: cards, fixed: sel.on(), class: grid, onhold: move |id| sel.begin(Some(id)),
                        onorder: move |part: Vec<i64>| { manual.arrange(merge_order(&order, &part)); sort.set("custom"); },
                        onmenu: move |(e, id): (MouseEvent, i64)| if let Some(c) = menus.iter().find(|c| c.id() == id) { menu(&e, client_menu(c, look, sel)) } }
                }
                p { class: "text-center text-xs text-ink-3 mt-8", {tr!("showingN", a = ids.len(), b = all.len())} " · " {t("dragTip")} }
            }
        }
        SaveOrderBar { manual }
        SelectionBar { sel, all: ids, ondelete: move |ids: Vec<i64>| ask_delete(tr!("deleteNClients", n = ids.len()), t("deleteClientsMsg"), move || {
            if write(|db| ids.iter().try_for_each(|id| store::clients::delete(db, *id).map(|_| ()))).is_some() { toast(t("deleted")); sel.exit(); }
        }) }
        if let Some(id) = shown() { ClientDrawer { id, onclose: move |()| shown.set(None) } }
    }
}

/* ── A quick look at a client ───────────────────────── */

#[component]
fn Contact(icon: &'static str, text: String, #[props(default, into)] url: String) -> Element {
    let link = !url.is_empty();
    rsx! {
        div { class: "flex items-center gap-3 p-3 rounded-2xl bg-card transition-colors", class: if link { "hover:bg-brand-soft cursor-pointer" }, onclick: move |_| if link { open_url(&url) },
            Icon { n: icon, s: 17.0, class: "text-brand-ink" } span { class: "text-sm font-medium text-ink truncate", "{text}" }
        }
    }
}

#[component]
pub fn ClientDrawer(id: i64, onclose: EventHandler<()>) -> Element {
    let Some(c) = find(&clients(), id) else { return VNode::empty() };
    let stats = read(|db| store::clients::stats(db, id));
    let list: Vec<R> = projects().iter().filter(|p| p.i("client_id") == id).cloned().collect();
    let numbers = [(t("projects"), stats.i("totalProjects").to_string()), (t("active"), stats.i("activeProjects").to_string()), (t("value"), fmt::money(stats.n("totalRevenue")))];
    let folder = c.s("folder_path").to_owned();
    let (e, d) = (c.clone(), c.clone());
    rsx! {
        Drawer { onclose,
            div { class: "relative shrink-0 px-6 pt-6 pb-7 hero-gradient text-white overflow-hidden",
                button { onclick: move |_| onclose.call(()), class: "absolute top-4 end-4 w-9 h-9 rounded-xl bg-white/15 grid place-items-center hover:bg-white/25 transition-colors", Icon { n: "x", s: 18.0 } }
                div { class: "relative flex items-center gap-5 pt-4",
                    ClientAvatar { row: c.clone(), size: 84.0, rounded: "rounded-3xl", class: "ring-4 ring-white/20" }
                    div { class: "min-w-0",
                        span { class: "h-6 px-2.5 rounded-full bg-white/15 text-[10px] font-bold uppercase tracking-[0.14em] inline-flex items-center gap-1.5", span { class: "w-1.5 h-1.5 rounded-full {dot(tone_of(c.s(\"status\")))}" } {t(c.s("status"))} }
                        h2 { class: "font-display text-[1.7rem] font-extrabold tracking-tight leading-tight mt-2 truncate", {c.s("full_name").to_owned()} }
                        if c.b("company_name") { p { class: "text-white/75 text-sm truncate", {c.s("company_name").to_owned()} } }
                    }
                }
                div { class: "relative grid grid-cols-3 gap-3 mt-6",
                    for (name, value) in numbers { div { key: "{name}", class: "rounded-2xl bg-white/10 px-3 py-2.5", p { class: "text-[10px] uppercase tracking-[0.14em] text-white/65 font-bold", "{name}" } p { class: "font-display font-extrabold text-lg truncate", "{value}" } } }
                }
            }
            div { class: "flex-1 min-h-0 overflow-y-auto p-6 space-y-6",
                div { class: "space-y-2",
                    if c.b("email") { Contact { icon: "mail", text: c.s("email"), url: format!("mailto:{}", c.s("email")) } }
                    if c.b("phone") { Contact { icon: "phone", text: c.s("phone"), url: format!("tel:{}", c.s("phone")) } }
                    if c.b("address") { Contact { icon: "map-pin", text: c.s("address") } }
                    if !folder.is_empty() {
                        button { onclick: { let folder = folder.clone(); move |_| open_folder(&folder) }, class: "w-full flex items-center gap-3 p-3 rounded-2xl bg-[#14122b] dark:bg-black/40 text-white hover:brightness-125 transition-all text-start",
                            Icon { n: "folder-open", s: 17.0, class: "text-[#a5b4fc]" } span { class: "text-[13px] font-mono truncate flex-1 text-white/80", dir: "ltr", "{folder}" } span { class: "text-xs font-bold px-2.5 py-1 rounded-lg bg-white text-[#14122b]", {t("open")} }
                        }
                    }
                }
                SocialLinks { client: c.clone() }
                div {
                    div { class: "flex items-center justify-between mb-3",
                        p { class: "font-display font-bold text-ink", {t("projects")} }
                        button { class: "btn btn-ghost btn-sm", onclick: move |_| { onclose.call(()); create_with("project", row! { "client_id": id }); }, Icon { n: "plus", s: 14.0 } {t("add")} }
                    }
                    div { class: "space-y-2",
                        if list.is_empty() { p { class: "text-sm text-ink-3 p-4 rounded-2xl bg-soft text-center", {t("noProjectsYet")} } }
                        for p in list {
                            button { key: "{p.id()}", onclick: { let id = p.id(); move |_| go(format!("/projects/{id}")) }, class: "item-in w-full flex items-center gap-3 p-3 rounded-2xl bg-card hover:shadow-soft hover:-translate-y-px transition-all text-start group",
                                span { class: "w-2 h-2 rounded-full shrink-0 {dot(tone_of(p.s(\"status\")))}" }
                                span { class: "flex-1 min-w-0", span { class: "block text-sm font-semibold text-ink truncate group-hover:text-brand-ink", {p.s("title").to_owned()} } span { class: "block text-[11px] text-ink-3", {t(p.s("status"))} " · " Due { date: p.s("deadline"), done: p.s("status") == "Completed" } } }
                                span { class: "text-sm font-bold text-ink", {fmt::money(p.n("price"))} }
                            }
                        }
                    }
                }
                if c.b("notes") { div { p { class: "font-display font-bold text-ink mb-2", {t("notes")} } p { class: "text-sm text-ink-2 leading-relaxed whitespace-pre-wrap p-4 rounded-2xl bg-card", {c.s("notes").to_owned()} } } }
            }
            div { class: "shrink-0 p-4 bg-card/80 flex items-center gap-2 border-t border-line/60",
                button { class: "btn btn-danger btn-icon", onclick: move |_| { onclose.call(()); delete_client(&d); }, Icon { n: "trash-2", s: 17.0 } }
                button { class: "btn btn-soft", onclick: move |_| { onclose.call(()); edit("client", &e); }, Icon { n: "pencil" } {t("edit")} }
                button { class: "btn btn-primary flex-1", onclick: move |_| { onclose.call(()); go(format!("/clients/{id}")); }, {t("openProfile")} Icon { n: "arrow-up-right", class: "rtl:-scale-x-100" } }
            }
        }
    }
}

/* ── One client ─────────────────────────────────────── */

#[component]
pub fn ClientPage(id: i64) -> Element {
    let mut search = use_signal(String::new);
    let mut status = use_signal(String::new);
    let view = use_kept("os-client-detail-view", "grid");
    let sort = use_kept("os-client-detail-sort", "date");
    let mut sort_open = use_signal(|| false);
    let mut shown = use_signal(|| None::<i64>);
    let Some(c) = find(&clients(), id) else { return rsx! { Page { Empty { icon: "users", title: t("clientNotFound"), action: rsx! { button { class: "btn btn-primary", onclick: move |_| go("/clients"), {t("backToClients")} } } } } } };
    let stats = read(|db| store::clients::stats(db, id));
    let projects: Vec<R> = projects().iter().filter(|p| p.i("client_id") == id).cloned().collect();
    let about = |x: &serde_json::Value| (x["kind"] == "client" && x["id"] == id) || (x["kind"] == "project" && x["client_id"] == id);
    let notes: Vec<R> = notes().iter().filter(|n| n.v("tags").as_array().is_some_and(|l| l.iter().any(about))).cloned().collect();
    let (st, by, vw, q) = (status(), sort.text(), view.text(), search.read().to_lowercase());
    let mut visible: Vec<R> = projects.iter().filter(|p| (st.is_empty() || p.s("status") == st) && has_text(p, &["title", "description"], &q)).cloned().collect();
    match by.as_str() {
        "alphabet" => visible.sort_by_cached_key(|p| p.s("title").to_lowercase()),
        "deadline" => visible.sort_by_key(|p| fmt::date_key(p.s("deadline"))),
        "price" => visible.sort_by(|a, b| b.n("price").total_cmp(&a.n("price"))),
        _ => visible.sort_by(|a, b| b.s("created_at").cmp(a.s("created_at"))),
    }
    let sorts = [("alphabet", "arrow-down-az", t("sortAlphabet")), ("date", "calendar-clock", t("sortNewest")), ("deadline", "flag", t("sortDeadline")), ("price", "circle-dollar-sign", t("sortPriceHigh"))];
    let sorted_by = sorts.iter().find(|s| s.0 == by).map(|s| s.2.clone()).unwrap_or_default();
    let filters: Vec<Opt> = PROJECT_STATUSES.iter().map(|s| Opt { count: Some(projects.iter().filter(|p| p.s("status") == *s).count()), dot: dot(tone_of(s)), ..opt(*s, t(s)) }).filter(|o| o.count != Some(0)).collect();
    let (email, phone, folder) = (c.s("email").to_owned(), c.s("phone").to_owned(), c.s("folder_path").to_owned());
    let mail = { let to = format!("mailto:{email}"); move |_: MouseEvent| open_url(&to) };
    let (e, d, n) = (c.clone(), c.clone(), c.clone());
    let new_project = move |_: MouseEvent| create_with("project", row! { "client_id": id });
    rsx! {
        Page {
            BackLink { label: label("clients"), to: "/clients" }
            div { class: "grid grid-cols-[minmax(0,1.7fr)_minmax(0,1fr)] gap-6 mb-8",
                div { class: "surface p-8 flex gap-7",
                    div { class: "relative shrink-0",
                        ClientAvatar { row: c.clone(), size: 168.0, rounded: "rounded-[28px]", class: "shadow-lift" }
                        span { class: "absolute bottom-3 start-3", StatusBadge { value: c.s("status"), class: "glass !text-ink" } }
                    }
                    div { class: "flex-1 min-w-0 flex flex-col",
                        div { class: "flex items-start justify-between gap-3",
                            div { class: "min-w-0",
                                h1 { class: "font-display text-[2.6rem] font-extrabold tracking-[-0.04em] leading-[1.05] text-ink", {c.s("full_name").to_owned()} }
                                if c.b("company_name") { p { class: "text-brand-ink font-semibold mt-1", {c.s("company_name").to_owned()} } }
                            }
                            div { class: "flex gap-1.5 shrink-0",
                                button { class: "btn btn-danger btn-icon", onclick: move |_| delete_client(&d), Icon { n: "trash-2" } }
                                button { class: "btn btn-soft btn-icon", onclick: move |_| edit("client", &e), Icon { n: "pencil" } }
                            }
                        }
                        div { class: "flex flex-wrap gap-x-5 gap-y-2 mt-5 text-sm text-ink-2",
                            if !email.is_empty() { button { onclick: mail.clone(), class: "flex items-center gap-2 hover:text-brand-ink", Icon { n: "mail", s: 15.0 } "{email}" } }
                            if !phone.is_empty() { button { onclick: { let to = format!("tel:{phone}"); move |_| open_url(&to) }, class: "flex items-center gap-2 hover:text-brand-ink", dir: "ltr", Icon { n: "phone", s: 15.0 } "{phone}" } }
                            if c.b("address") { span { class: "flex items-center gap-2", Icon { n: "map-pin", s: 15.0 } {c.s("address").to_owned()} } }
                        }
                        SocialLinks { client: c.clone(), class: "mt-5" }
                        div { class: "flex flex-wrap gap-3 mt-auto pt-6",
                            if !folder.is_empty() { button { class: "btn h-11 bg-[#15132b] text-white hover:brightness-125 dark:bg-raised", onclick: move |_| open_folder(&folder), Icon { n: "folder-open" } {t("openFolder")} } }
                            if !email.is_empty() { button { class: "btn btn-soft h-11", onclick: mail, Icon { n: "mail" } {t("sendEmail")} } }
                            button { class: "btn btn-primary h-11", onclick: new_project, Icon { n: "plus", s: 17.0 } {t("newProject")} }
                        }
                    }
                }
                div { class: "relative overflow-hidden rounded-3xl hero-gradient text-white p-7 flex flex-col shadow-glow",
                    p { class: "text-[11px] font-bold uppercase tracking-[0.18em] text-white/65", {t("overview")} }
                    p { class: "font-display text-2xl font-extrabold mt-2", {t("totalPortfolioValue")} }
                    p { class: "font-display text-5xl font-extrabold tracking-tight mt-4", {fmt::money(projects.iter().map(|p| p.n("price")).sum())} }
                    p { class: "text-white/70 text-sm mt-2", {tr!("clientSince", d = fmt::date(c.s("created_at")))} }
                    if c.b("notes") {
                        div { class: "mt-auto pt-6",
                            p { class: "flex items-center gap-2 text-[11px] font-bold uppercase tracking-[0.16em] text-white/60 mb-2", Icon { n: "sticky-note", s: 13.0 } {t("notes")} }
                            p { class: "text-sm text-white/85 line-clamp-4 whitespace-pre-wrap", {c.s("notes").to_owned()} }
                        }
                    }
                }
            }
            div { class: "grid grid-cols-2 xl:grid-cols-4 gap-5 mb-12",
                Stat { icon: "briefcase", tone: "info", label: t("totalProjects"), value: stats.i("totalProjects").to_string() }
                Stat { icon: "flag", tone: "ok", label: t("active"), value: stats.i("activeProjects").to_string() }
                Stat { icon: "wallet", tone: "violet", label: t("received"), value: fmt::money(stats.n("totalRevenue")) }
                Stat { icon: "hourglass", tone: "warn", label: t("pending"), value: fmt::money(stats.n("pendingPayments")) }
            }
            div { class: "mb-12",
                div { class: "flex items-end justify-between gap-4 mb-4",
                    div { h2 { class: "font-display text-2xl font-extrabold tracking-tight text-ink", {t("quickNotes")} } p { class: "text-sm text-ink-3 mt-0.5", {t("clientNotesSub")} } }
                    button { class: "btn btn-soft h-10", onclick: move |_| new_note(&n), Icon { n: "plus" } {t("addNote")} }
                }
                if notes.is_empty() { p { class: "text-sm text-ink-3 p-5 rounded-2xl bg-soft/60", {t("noClientNotes")} } } else {
                    div { class: notes::GRID, for n in notes { notes::NoteCard { key: "{n.id()}", n, compact: true } } }
                }
            }
            div { class: "mb-5", h2 { class: "font-display text-2xl font-extrabold tracking-tight text-ink", {t("projects")} } p { class: "text-sm text-ink-3 mt-0.5", {tr!("nOfClient", n = projects.len())} } }
            div { class: "flex flex-wrap items-center gap-3 mb-6",
                SearchInput { value: search(), onchange: move |v| search.set(v), placeholder: t("searchProjects"), class: "flex-1 min-w-[220px]" }
                FilterChips { all: t("all"), total: projects.len(), value: st, onchange: move |v| status.set(v), options: filters }
                Popover { open: sort_open, width: 220.0, end: true, trigger: rsx! { button { class: "btn btn-soft h-10", Icon { n: "arrow-down-az" } "{sorted_by}" } },
                    for (key, icon, label) in sorts { MenuItem { key: "{key}", icon, active: by == key, onclick: move |_| { sort.set(key); sort_open.set(false); }, "{label}" } }
                }
                Segmented { value: vw.clone(), onchange: move |v: String| view.set(v), options: vec![opt_icon("grid", "", "layout-grid"), opt_icon("list", "", "rows-3")] }
            }
            if visible.is_empty() {
                Empty { icon: "briefcase", title: t(if projects.is_empty() { "noProjectsYet" } else { "noMatches" }), action: rsx! { button { class: "btn btn-primary", onclick: new_project, Icon { n: "plus" } {t("newProject")} } } }
            } else {
                div { class: if vw == "list" { "flex flex-col gap-2.5" } else { "grid grid-cols-2 xl:grid-cols-3 gap-5" },
                    for p in visible { div { key: "{p.id()}", class: "item-in", ProjectCard { view: vw.clone(), p: p.clone(), onopen: move |_| shown.set(Some(p.id())) } } }
                }
            }
        }
        if let Some(id) = shown() { ProjectDrawer { id, onclose: move |()| shown.set(None) } }
    }
}

/* ── The window to add or edit a client ─────────────── */

const FIELDS: [&str; 17] = ["full_name", "company_name", "email", "phone", "address", "photo_url", "folder_path", "facebook", "instagram", "linkedin", "twitter", "tiktok", "youtube", "website", "notes", "tax_id", "avatar_icon"];

#[component]
fn Part(title: String, children: Element) -> Element {
    rsx! { div { p { class: "kicker mb-3 flex items-center gap-3", "{title}" span { class: "flex-1 h-px bg-line/70" } } {children} } }
}

#[component]
pub fn ClientEditor(item: Option<R>) -> Element {
    let id = item.as_ref().map(|c| c.id());
    let mut problem = use_signal(String::new);
    let form = use_form(|| FIELDS.iter().map(|k| ((*k).to_owned(), item.as_ref().map_or("", |c| c.s(k)).into())).collect());
    let close = |()| close_editor();
    let save = move |()| {
        let mut data = form.all();
        let name = form.text("full_name").trim().to_owned();
        if name.is_empty() { return problem.set(t("nameRequired")); }
        if let Err(e) = keep_image(&mut data, "photo_url", "client") { return problem.set(e.0); }
        blank_to_null(&mut data);
        if !data.b("avatar_icon") { data.insert("avatar_icon".into(), "user".into()); }
        data.insert("full_name".into(), name.into());
        if id.is_none() { data.insert("status".into(), "Potential".into()); }
        match with_session(|s| s.write(|db| match id { Some(id) => store::clients::edit(db, id, &data), None => store::clients::create(db, &data) })) {
            Ok(_) => { bump(); toast(t(if id.is_some() { "clientUpdated" } else { "clientCreated" })); close_editor(); }
            Err(e) => problem.set(e.0),
        }
    };
    let pick = move |_| { spawn(pick_image(form, "photo_url")); };
    let photo = form.text("photo_url");
    let icon = Some(form.text("avatar_icon")).filter(|x| !x.is_empty()).unwrap_or_else(|| "user".into());
    let status = item.as_ref().map_or("Potential", |c| c.s("status")).to_owned();
    let name = Some(form.text("full_name")).filter(|x| !x.is_empty()).unwrap_or_else(|| "?".into());
    rsx! {
        Modal { size: "lg", icon: "user-round", title: t(if id.is_some() { "editClient" } else { "newClient" }), subtitle: item.as_ref().map_or_else(|| t("newClientSub"), |c| c.s("full_name").into()), onclose: close,
            footer: rsx! { SaveButtons { label: t("saveClient"), oncancel: close, onsave: save } },
            div { class: "space-y-7 pt-2",
                div { class: "flex gap-6 items-start",
                    div { class: "relative group shrink-0",
                        FileDrop { ondrop: move |f: Vec<PathBuf>| if let Some(f) = f.first() { take_image(form, "photo_url", f) },
                            button { r#type: "button", onclick: pick, class: "relative block rounded-[28px] overflow-hidden",
                                Avatar { src: photo.clone(), icon: icon.clone(), name, size: 112.0, rounded: "rounded-[28px]" }
                                span { class: "absolute inset-0 bg-black/45 opacity-0 group-hover:opacity-100 transition-opacity grid place-items-center text-white", Icon { n: "camera", s: 22.0 } }
                            }
                        }
                        if !photo.is_empty() {
                            button { r#type: "button", onclick: move |_| form.set("photo_url", ""), class: "absolute -top-2 -end-2 w-8 h-8 rounded-full bg-card shadow-lift grid place-items-center text-bad opacity-0 group-hover:opacity-100 transition-opacity", Icon { n: "trash-2", s: 14.0 } }
                        } else {
                            div { class: "mt-3 w-[112px]",
                                p { class: "text-[10px] font-bold uppercase tracking-[0.12em] text-ink-3 mb-1.5 text-center", {t("avatarIcon")} }
                                div { class: "grid grid-cols-4 gap-1",
                                    for (key, n) in AVATAR_ICONS.into_iter().chain([("initials", "")]) {
                                        button { key: "{key}", r#type: "button", title: if key == "initials" { t("initials") } else { key.to_owned() }, onclick: move |_| form.set("avatar_icon", key), class: "h-6 rounded-md grid place-items-center text-[9px] font-bold transition-colors", class: if icon == key { "bg-brand text-brand-on" } else { "bg-soft text-ink-2 hover:bg-raised hover:text-ink" },
                                            if n.is_empty() { "AB" } else { Icon { n, s: 13.0 } } }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "flex-1 grid grid-cols-2 gap-4",
                        Field { label: format!("{} *", t("fullName")), class: "col-span-2", Input { form, name: "full_name", focus: id.is_none(), class: "text-base font-semibold", placeholder: "Lina Haddad" } }
                        Field { label: t("company"), Input { form, name: "company_name", placeholder: "Lumina Creative Lab" } }
                        Field { label: t("status"), div { class: "field flex items-center gap-2", StatusBadge { value: status } span { class: "text-[11px] text-ink-3", {t("auto")} } } }
                    }
                }
                Part { title: t("contact"),
                    div { class: "grid grid-cols-2 gap-4",
                        Field { label: t("email"), Input { form, name: "email", placeholder: "name@company.com" } }
                        Field { label: t("phone"), Input { form, name: "phone", placeholder: "+216 …" } }
                        Field { label: t("address"), Input { form, name: "address" } }
                        Field { label: t("taxId"), hint: t("taxIdHint"), Input { form, name: "tax_id", class: "font-mono", placeholder: "1234567A" } }
                        FolderField { form, class: "col-span-2", hint: t("localFolderHint"), placeholder: "D:\\Clients\\Lumina", open: true }
                    }
                }
                Part { title: t("socialLinks"),
                    div { class: "grid grid-cols-2 gap-3",
                        for s in SOCIALS { div { key: "{s}", class: "relative", Input { form, name: s, class: "ps-10", placeholder: t(s) } span { class: "absolute start-3 top-1/2 -translate-y-1/2 text-ink-3", Icon { n: social_icon(s) } } } }
                    }
                }
                Part { title: t("notes"), TextArea { form, name: "notes", rows: 4, placeholder: t("notesPh") } }
                Problem { text: problem() }
            }
        }
    }
}
