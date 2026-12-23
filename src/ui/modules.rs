//! Sections for other kinds of workspaces: content (creators), orders, products and purchases (small business).
use dioxus_native::prelude::*;
use serde_json::{json, Value};

use super::collection::*;
use super::ctx::*;
use super::drag::{FileDrop, Marquee, Movable, moving, real_click};
use super::kit::*;
use super::lists::{CONTENT_FORMATS, ORDER_CHANNELS, ORDER_STATUSES, PLATFORMS, label};
use super::projects::{FolderField, has_text, keep_image, pick_image, take_image};
use super::fmt;
use crate::store::modules::{self, Module, STAGES, order_total};
use crate::value::{Get, Row, num, number, or_null};
use crate::{row, tr};

/// The same colours as in the rest of the app, by status of an order
fn order_tone(status: &str) -> &'static str {
    match status {
        "New" => "Potential",
        "Confirmed" => "Pending",
        "Shipped" => "Completed",
        "Delivered" => "Active",
        "Paid" => "Received",
        "Returned" => "Postponed",
        _ => "Canceled",
    }
}
fn stage_dot(stage: &str) -> &'static str {
    match stage {
        "Script" => "bg-violet",
        "Production" => "bg-warn",
        "Editing" => "bg-cyan",
        "Scheduled" => "bg-info",
        "Published" => "bg-ok",
        _ => "bg-ink-3",
    }
}
/// 12.3K, 4.5M
fn short(n: f64) -> String {
    if n >= 1e6 { format!("{:.1}M", n / 1e6) } else if n >= 1e3 { format!("{:.1}K", n / 1e3) } else { number(n).to_string() }
}
/// Halves go up, like in the earlier versions
fn rounded(v: f64) -> String {
    fmt::money((v + 0.5).floor())
}
fn format_name(f: &str) -> String {
    t(&format!("fmt_{}", f.replace(' ', "")))
}
fn platforms(c: &Row) -> Vec<String> {
    c.v("platforms").as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect()
}
fn is_low(p: &Row) -> bool {
    p.n("stock") <= if p.v("low_stock").is_null() { 3.0 } else { p.n("low_stock") }
}
/// "2× Mug, 1× Poster"
fn order_lines(o: &Row) -> String {
    children(o, "items").iter().map(|it| format!("{}× {}", number(it.n("qty")), it.s("name"))).collect::<Vec<_>>().join(", ")
}

fn remove(m: Module, title: &str, row: &R, name: &str) {
    let id = row.id();
    ask_delete(t(title), name, move || { write(|db| modules::delete(db, m, id)); });
}
fn remove_many(m: Module, sel: Selection, ids: Vec<i64>) {
    ask_delete(tr!("deleteNItems", n = ids.len()), t("cannotUndo"), move || {
        if write(|db| ids.iter().try_for_each(|id| modules::delete(db, m, *id))).is_some() { sel.exit() }
    });
}
fn patch(m: Module, id: i64, data: Row) {
    write(|db| modules::edit(db, m, id, &data));
}

/// A row or a card that opens its window with a click, and can be chosen.
#[component]
fn Thing(
    kind: &'static str, row: R, sel: Selection, #[props(default, into)] class: String, menu_of: Callback<(), Vec<Item>>, #[props(default)] movable: bool, #[props(default)] ondrop: EventHandler<()>, children: Element,
) -> Element {
    let id = row.id();
    rsx! {
        Movable { kind, id, class: "rise", fixed: !movable || sel.on(), ondrop, onhold: move |()| sel.begin(Some(id)), oncontextmenu: move |e| menu(&e, menu_of.call(())),
            div { class: "bg-card cursor-pointer select-none hover:shadow-lift transition-all {class}", class: if sel.pick(id) == Pick::Yes { "ring-2 ring-brand" },
                onclick: move |e| if real_click() && !sel.clicked(id, &e) { edit(kind, &row) },
                {children}
            }
        }
    }
}
#[component]
fn FolderButton(path: String, #[props(default, into)] class: String, #[props(default = 14.0)] size: f64) -> Element {
    rsx! {
        button { title: "{path}", class: "grid place-items-center text-ink-3 hover:bg-brand-soft hover:text-brand-ink {class}", onpointerdown: move |e| e.stop_propagation(),
            onclick: move |e| { e.stop_propagation(); open_folder(&path) }, Icon { n: "folder-open", s: size } }
    }
}
fn actions(sel: Selection, kind: &'static str, text: &str) -> Element {
    rsx! { SelectButton { sel } {new_button(kind, text, "h-11")} }
}
fn new_button(kind: &'static str, text: &str, class: &str) -> Element {
    rsx! { button { class: "btn btn-primary {class}", onclick: move |_| create(kind), Icon { n: "plus", s: 17.0 } {t(text)} } }
}

/* ── Content ────────────────────────────────────────── */

fn content_menu(c: &R) -> Vec<Item> {
    let (a, b, d) = (c.clone(), c.clone(), c.clone());
    let mut out = vec![Item::Header(c.s("title").into()), item("pencil", t("edit"), move || edit("content", &a))];
    if c.b("folder_path") { let p = c.s("folder_path").to_owned(); out.push(item("folder-open", t("openFolder"), move || open_folder(&p))) }
    if c.b("url") { let u = c.s("url").to_owned(); out.push(item("external-link", t("openPost"), move || open_url(&u))) }
    out.push(item("copy", t("duplicate"), move || {
        let mut copy = (*b).clone();
        copy.extend(row! { "title": format!("{} (2)", b.s("title")), "stage": "Idea", "views": 0, "likes": 0, "comments": 0 });
        write(|db| modules::create(db, Module::Content, &copy));
    }));
    out.extend([Item::Sep, Item::Header(t("moveTo"))]);
    let id = c.id();
    for s in STAGES.iter().filter(|s| **s != c.s("stage")) {
        out.push(item(stage_dot(s), t(&format!("stage_{s}")), move || patch(Module::Content, id, row! { "stage": *s })));
    }
    out.extend([Item::Sep, item_danger("trash-2", t("delete"), move || remove(Module::Content, "deleteContent", &d, d.s("title")))]);
    out
}

#[component]
fn ContentCard(c: R) -> Element {
    let days = if c.s("stage") == "Published" { None } else { fmt::days_until(c.s("publish_date")) };
    let urgency = match days { Some(d) if d < 0 => "text-bad", Some(0..=2) => "text-warn", _ => "" };
    let (client, folder) = (c.b("client_id"), c.s("folder_path").to_owned());
    rsx! {
        if c.b("cover_url") { Picture { url: c.s("cover_url"), width: 500, class: "w-full h-28 object-cover" } }
        div { class: "p-3",
            div { class: "flex items-center gap-1.5 mb-1.5 text-ink-3",
                for p in platforms(&c) { Icon { key: "{p}", n: social_icon(&p), s: 13.0 } }
                if c.b("format") { span { class: "text-[10px] font-bold uppercase tracking-wider ms-auto", {format_name(c.s("format"))} } }
            }
            p { dir: fmt::direction(c.s("title")), class: "text-sm font-semibold text-ink leading-snug", {c.s("title").to_owned()} }
            div { class: "flex items-center flex-wrap gap-2 mt-2.5 text-[11px] text-ink-3",
                if c.b("publish_date") { span { class: "inline-flex items-center gap-1 font-semibold {urgency}", Icon { n: "calendar-days", s: 11.0 } {fmt::date_short(c.s("publish_date"))} } }
                if c.s("stage") == "Published" && c.n("views") > 0.0 { span { class: "inline-flex items-center gap-1", Icon { n: "eye", s: 11.0 } {short(c.n("views"))} } }
                if client { span { class: "inline-flex items-center gap-1 ms-auto", ClientAvatar { row: c.clone(), size: 18.0 } if c.n("deal_amount") > 0.0 { {fmt::money_short(c.n("deal_amount"))} } } }
                if !folder.is_empty() { FolderButton { path: folder, size: 13.0, class: if client { "w-6 h-6 rounded-md" } else { "w-6 h-6 rounded-md ms-auto" } } }
            }
        }
    }
}
#[component]
fn ContentRow(c: R) -> Element {
    let stage = c.s("stage").to_owned();
    let counts = [("eye", c.n("views")), ("heart", c.n("likes")), ("message-circle", c.n("comments"))];
    rsx! {
        div { class: "grid grid-cols-[48px_minmax(0,2fr)_120px_110px_120px_32px] items-center gap-4 p-2.5 pe-4",
            div { class: "w-12 h-12 rounded-xl bg-soft overflow-hidden grid place-items-center text-ink-3", if c.b("cover_url") { Picture { url: c.s("cover_url"), width: 96, class: "w-12 h-12 object-cover" } } else { Icon { n: "clapperboard", s: 18.0 } } }
            div { class: "min-w-0",
                p { class: "font-semibold text-ink truncate", {c.s("title").to_owned()} }
                p { class: "text-xs text-ink-3 flex items-center gap-1.5", for p in platforms(&c) { Icon { key: "{p}", n: social_icon(&p), s: 12.0 } } if c.b("client_name") { span { "· " {c.s("client_name").to_owned()} } } }
            }
            span { class: "flex items-center gap-1.5 text-xs font-semibold text-ink-2", span { class: "w-2 h-2 rounded-full {stage_dot(&stage)}" } {t(&format!("stage_{stage}"))} }
            span { class: "text-xs text-ink-2", if c.b("publish_date") { {fmt::date_short(c.s("publish_date"))} } else { "—" } }
            span { class: "flex items-center gap-2.5 text-[11px] text-ink-3", for (icon, n) in counts { span { key: "{icon}", class: "flex items-center gap-0.5", Icon { n: icon, s: 11.0 } {short(n)} } } }
            div { if c.b("folder_path") { FolderButton { path: c.s("folder_path"), size: 15.0, class: "w-8 h-8 rounded-lg" } } }
        }
    }
}

#[component]
pub fn Content() -> Element {
    let view = use_kept("os-content-view", "board");
    let mut platform = use_signal(|| None::<&'static str>);
    let mut search = use_signal(String::new);
    let mut over = use_signal(|| None::<&'static str>);
    let sel = use_selection();
    let items = content();
    let q = search.read().to_lowercase();
    let on = |c: &R, p: &str| platforms(c).iter().any(|x| x == p);
    let visible: Vec<R> = items.iter().filter(|c| platform().is_none_or(|p| on(c, p)) && has_text(c, &["title", "description", "client_name"], &q)).cloned().collect();
    let ids: Vec<i64> = visible.iter().map(|c| c.id()).collect();
    let published: Vec<&R> = items.iter().filter(|c| c.s("stage") == "Published").collect();
    let soon = items.iter().filter(|c| c.s("stage") != "Published" && fmt::days_until(c.s("publish_date")).is_some_and(|d| (0..=7).contains(&d))).count();
    let boxes = [
        ("inProgress", items.iter().filter(|c| !["Idea", "Published"].contains(&c.s("stage"))).count().to_string()), ("thisWeek", soon.to_string()),
        ("published", published.len().to_string()), ("totalViews", short(published.iter().map(|c| c.n("views")).sum())),
    ];
    let used: Vec<&'static str> = PLATFORMS.into_iter().filter(|p| items.iter().any(|c| on(c, p))).collect();
    let tab = |on: bool| if on { "bg-card text-brand-ink shadow-soft" } else { "text-ink-2 hover:text-ink" };
    let held = moving("content").is_some();
    let vw = view.text();
    let thing = move |c: R, board: bool| {
        let (id, m) = (c.id(), c.clone());
        rsx! {
            Thing { key: "{id}", kind: "content", row: c.clone(), sel, movable: board, menu_of: move |()| content_menu(&m), class: if board { "rounded-2xl overflow-hidden ring-1 ring-line/60" } else { "rounded-2xl" },
                ondrop: { let stage = c.s("stage").to_owned(); move |()| if let Some(to) = over.take().filter(|to| *to != stage) { patch(Module::Content, id, row! { "stage": to }) } },
                if board { ContentCard { c } } else { ContentRow { c } }
            }
        }
    };
    rsx! {
        Page {
            PageHeader { eyebrow: t("creatorStudio"), title: label("content"), subtitle: t("contentPageSub"), actions: actions(sel, "content", "newContent") }
            div { class: "grid grid-cols-4 gap-4 mb-7",
                for (k, v) in boxes { div { key: "{k}", class: "rounded-2xl bg-card p-4 ring-1 ring-line/50", p { class: "kicker", {t(k)} } p { class: "font-display text-2xl font-extrabold text-ink mt-1", "{v}" } } }
            }
            div { class: "flex flex-wrap items-center gap-3 mb-6",
                SearchInput { value: search(), onchange: move |v| search.set(v), placeholder: t("searchContent"), class: "flex-1 min-w-[220px] max-w-md" }
                div { class: "flex items-center gap-1 p-1 rounded-2xl bg-raised/60",
                    button { onclick: move |_| platform.set(None), class: "h-8 px-3 rounded-xl text-xs font-semibold {tab(platform().is_none())}", {t("all")} }
                    for p in used { button { key: "{p}", title: t(p), onclick: move |_| platform.set(Some(p)), class: "h-8 w-9 rounded-xl grid place-items-center {tab(platform() == Some(p))}", Icon { n: social_icon(p), s: 15.0 } } }
                }
                Segmented { value: vw.clone(), onchange: move |v: String| view.set(v), options: vec![opt_icon("board", t("pipeline"), "columns-3"), opt_icon("list", t("list"), "rows-3")] }
            }
            Marquee { kind: "content", class: "min-h-[50vh]", onselect: move |x| sel.boxed(x),
                if items.is_empty() {
                    Empty { icon: "clapperboard", title: t("noContentYet"), text: t("noContentText"), action: new_button("content", "newContent", "") }
                } else if vw == "board" {
                    div { class: "flex gap-4 overflow-x-auto pb-4 -mx-1 px-1",
                        for s in STAGES.iter().copied() {
                            {
                                let list: Vec<R> = visible.iter().filter(|c| c.s("stage") == s).cloned().collect();
                                rsx! {
                                    div { key: "{s}", onpointerenter: move |_| if moving("content").is_some() { over.set(Some(s)) },
                                        class: "shrink-0 w-[250px] rounded-[22px] bg-soft/80 dark:bg-[#11161d] ring-1 p-2.5 transition-all", class: if held && over() == Some(s) { "ring-2 ring-brand/50" } else { "ring-line/50" },
                                        div { class: "flex items-center gap-2 px-1.5 pb-2.5 pt-1",
                                            span { class: "w-2 h-2 rounded-full {stage_dot(s)}" }
                                            h3 { class: "font-display font-bold text-[14px] text-ink flex-1", {t(&format!("stage_{s}"))} }
                                            span { class: "text-[11px] font-bold text-ink-3 bg-raised rounded-md px-1.5 py-0.5", "{list.len()}" }
                                            button { onclick: move |_| create_with("content", row! { "stage": s }), class: "w-6 h-6 rounded-md grid place-items-center text-ink-3 hover:bg-card hover:text-ink", Icon { n: "plus", s: 14.0 } }
                                        }
                                        div { class: "space-y-2.5 min-h-[60px]", for c in list { {thing(c, true)} } }
                                    }
                                }
                            }
                        }
                    }
                } else {
                    div { class: "flex flex-col gap-2", for c in visible { {thing(c, false)} } }
                }
            }
        }
        SelectionBar { sel, all: ids, ondelete: move |ids| remove_many(Module::Content, sel, ids) }
    }
}

/* ── Orders ─────────────────────────────────────────── */

fn buyer(o: &Row) -> &str {
    if o.b("customer_name") { o.s("customer_name") } else { o.s("client_name") }
}
fn order_menu(o: &R) -> Vec<Item> {
    let (id, a, b) = (o.id(), o.clone(), o.clone());
    let mut out = vec![Item::Header(format!("{} · {}", o.s("number"), buyer(o))), item("pencil", t("edit"), move || edit("order", &a)), Item::Sep, Item::Header(t("status"))];
    for s in ORDER_STATUSES.into_iter().filter(|s| *s != o.s("status")) {
        out.push(item("", t(&format!("os_{s}")), move || patch(Module::Orders, id, row! { "status": s })));
    }
    out.extend([Item::Sep, item_danger("trash-2", t("delete"), move || remove(Module::Orders, "deleteOrder", &b, b.s("number")))]);
    out
}

#[component]
pub fn Orders() -> Element {
    let mut status = use_signal(String::new);
    let mut search = use_signal(String::new);
    let sel = use_selection();
    let items = orders();
    let stats = read(modules::stats);
    let (f, q) = (status(), search.read().to_lowercase());
    let visible: Vec<R> = items.iter().filter(|o| (f.is_empty() || o.s("status") == f) && (has_text(o, &["number", "customer_name", "client_name", "phone"], &q) || order_lines(o).to_lowercase().contains(&q))).cloned().collect();
    let ids: Vec<i64> = visible.iter().map(|o| o.id()).collect();
    let options = ORDER_STATUSES.iter().map(|s| Opt { count: Some(items.iter().filter(|o| o.s("status") == *s).count()), ..opt(*s, t(&format!("os_{s}"))) }).collect::<Vec<_>>();
    rsx! {
        Page {
            PageHeader { eyebrow: t("sales"), title: label("orders"), subtitle: t("ordersSub"), actions: actions(sel, "order", "newOrder") }
            div { class: "grid grid-cols-2 xl:grid-cols-4 gap-5 mb-8",
                Stat { icon: "shopping-bag", tone: "info", label: t("openOrders"), value: number(stats.n("open")).to_string(), sub: tr!("nTotal", n = number(stats.n("orders"))) }
                Stat { icon: "trending-up", tone: "ok", label: t("salesThisMonth"), value: rounded(stats.n("monthSales")), sub: format!("{}: {}", t("allTime"), rounded(stats.n("sales"))) }
                Stat { icon: "wallet", tone: "warn", label: t("expensesModule"), value: rounded(stats.n("expenses")) }
                Stat { icon: "trending-up", hero: true, label: t("profit"), value: rounded(stats.n("profit")), sub: t("salesMinusExpenses") }
            }
            div { class: "flex flex-wrap items-center gap-3 mb-5",
                SearchInput { value: search(), onchange: move |v| search.set(v), placeholder: t("searchOrders"), class: "flex-1 min-w-[220px] max-w-md" }
                FilterChips { all: t("all"), total: items.len(), value: f, options, onchange: move |v| status.set(v) }
            }
            Marquee { kind: "order", class: "min-h-[40vh]", onselect: move |x| sel.boxed(x),
                if items.is_empty() { Empty { icon: "shopping-bag", title: t("noOrdersYet"), text: t("noOrdersText"), action: new_button("order", "newOrder", "") } }
                div { class: "flex flex-col gap-2",
                    for o in visible {
                        Thing { key: "{o.id()}", kind: "order", row: o.clone(), sel, class: "rounded-2xl", menu_of: { let o = o.clone(); move |()| order_menu(&o) },
                            div { class: "grid grid-cols-[110px_minmax(0,1.4fr)_minmax(0,1.4fr)_120px_110px_120px] items-center gap-4 px-4 py-3",
                                span { class: "font-mono text-[13px] font-semibold text-ink", {o.s("number").to_owned()} }
                                span { class: "flex items-center gap-2.5 min-w-0",
                                    if o.b("client_id") { ClientAvatar { row: o.clone(), size: 28.0 } }
                                    span { class: "min-w-0", span { class: "block text-sm font-semibold text-ink truncate", if buyer(&o).is_empty() { "—" } else { {buyer(&o).to_owned()} } } span { class: "block text-[11px] text-ink-3 truncate", dir: "ltr", {o.s("phone").to_owned()} } }
                                }
                                span { class: "text-[13px] text-ink-2 truncate", {order_lines(&o)} }
                                span { class: "text-xs text-ink-3", {t(&format!("ch_{}", o.s("channel")))} " · " {fmt::date_short(o.s("date"))} }
                                span { StatusBadge { value: order_tone(o.s("status")), label: t(&format!("os_{}", o.s("status"))) } }
                                span { class: "font-display font-extrabold text-ink text-end", {fmt::money(o.n("total"))} }
                            }
                        }
                    }
                }
            }
        }
        SelectionBar { sel, all: ids, ondelete: move |ids| remove_many(Module::Orders, sel, ids) }
    }
}

/* ── Products ───────────────────────────────────────── */

fn product_menu(p: &R) -> Vec<Item> {
    let (a, b, c) = (p.clone(), p.clone(), p.clone());
    let mut out = vec![Item::Header(p.s("name").into()), item("pencil", t("edit"), move || edit("product", &a))];
    if p.b("folder_path") { let f = p.s("folder_path").to_owned(); out.push(item("folder-open", t("openFolder"), move || open_folder(&f))) }
    out.extend([
        item("shopping-cart", t("restock"), move || create_with("expense", row! { "title": format!("{} · {}", t("restock"), b.s("name")), "product_id": b.id(), "qty": 10, "amount": number(b.n("cost") * 10.0) })),
        Item::Sep,
        item_danger("trash-2", t("delete"), move || remove(Module::Products, "deleteProduct", &c, c.s("name"))),
    ]);
    out
}

#[component]
pub fn Products() -> Element {
    let mut search = use_signal(String::new);
    let mut category = use_signal(String::new);
    let sel = use_selection();
    let items = products();
    let mut categories: Vec<String> = vec![];
    for p in items.iter().filter(|p| p.b("category")) { if !categories.iter().any(|c| c == p.s("category")) { categories.push(p.s("category").into()) } }
    let (f, q) = (category(), search.read().to_lowercase());
    let visible: Vec<R> = items.iter().filter(|p| (f.is_empty() || p.s("category") == f) && has_text(p, &["name", "sku", "category"], &q)).cloned().collect();
    let ids: Vec<i64> = visible.iter().map(|p| p.id()).collect();
    let worth: f64 = items.iter().map(|p| p.n("stock") * p.n("cost")).sum();
    let low: Vec<&R> = items.iter().filter(|p| p.b("active") && is_low(p)).collect();
    let names = low.iter().take(2).map(|p| p.s("name")).collect::<Vec<_>>().join(", ");
    let options: Vec<Opt> = categories.iter().map(|c| Opt { count: Some(items.iter().filter(|p| p.s("category") == c).count()), ..opt(c.clone(), c.clone()) }).collect();
    rsx! {
        Page {
            PageHeader { eyebrow: t("catalog"), title: label("products"), subtitle: t("productsSub"), actions: actions(sel, "product", "newProduct") }
            div { class: "grid grid-cols-3 gap-5 mb-8",
                Stat { icon: "package", tone: "info", label: t("productsModule"), value: items.len().to_string(), sub: tr!("nActive", n = items.iter().filter(|p| p.b("active")).count()) }
                Stat { icon: "boxes", tone: "violet", label: t("stockValue"), value: rounded(worth), sub: t("atCost") }
                Stat { icon: "alert-triangle", tone: "bad", label: t("lowStock"), value: low.len().to_string(), sub: if names.is_empty() { t("allGood") } else { names } }
            }
            div { class: "flex flex-wrap items-center gap-3 mb-6",
                SearchInput { value: search(), onchange: move |v| search.set(v), placeholder: t("searchProducts"), class: "flex-1 min-w-[220px] max-w-md" }
                if !options.is_empty() { FilterChips { all: t("all"), total: items.len(), value: f, options, onchange: move |v| category.set(v) } }
            }
            Marquee { kind: "product", class: "min-h-[40vh]", onselect: move |x| sel.boxed(x),
                if items.is_empty() { Empty { icon: "package", title: t("noProductsYet"), text: t("noProductsText"), action: new_button("product", "newProduct", "") } }
                div { class: "grid grid-cols-[repeat(auto-fill,minmax(270px,1fr))] gap-5",
                    for p in visible {
                        Thing { key: "{p.id()}", kind: "product", row: p.clone(), sel, menu_of: { let p = p.clone(); move |()| product_menu(&p) }, class: if p.b("active") { "group rounded-3xl overflow-hidden shadow-soft dark:ring-1 dark:ring-line/60" } else { "group rounded-3xl overflow-hidden shadow-soft dark:ring-1 dark:ring-line/60 opacity-60" },
                            div { class: "h-[210px] bg-soft grid place-items-center overflow-hidden", if p.b("image_url") { Picture { url: p.s("image_url"), width: 600, class: "w-full h-[210px] object-cover transition-transform duration-500 group-hover:scale-105" } } else { Icon { n: "package", s: 32.0, class: "text-ink-3" } } }
                            div { class: "p-4",
                                div { class: "flex items-start gap-2", p { class: "flex-1 font-display font-bold text-ink leading-snug", {p.s("name").to_owned()} } span { class: "font-display font-extrabold text-brand-ink", {fmt::money(p.n("price"))} } }
                                div { class: "flex items-center gap-2 mt-2 text-[12px]",
                                    span { class: "px-2 h-6 rounded-md grid place-items-center font-bold", class: if is_low(&p) { "bg-bad/10 text-bad" } else { "bg-ok/10 text-ok" }, {tr!("nInStock", n = number(p.n("stock")))} }
                                    if p.b("category") { span { class: "text-ink-3 truncate", {p.s("category").to_owned()} } }
                                    if p.b("folder_path") { FolderButton { path: p.s("folder_path"), class: "ms-auto w-7 h-7 rounded-lg" } }
                                }
                            }
                        }
                    }
                }
            }
        }
        SelectionBar { sel, all: ids, ondelete: move |ids| remove_many(Module::Products, sel, ids) }
    }
}

/* ── Purchases ──────────────────────────────────────── */

fn expense_menu(x: &R) -> Vec<Item> {
    let (a, b) = (x.clone(), x.clone());
    vec![
        Item::Header(x.s("title").into()), item("pencil", t("edit"), move || edit("expense", &a)), Item::Sep,
        item_danger("trash-2", t("delete"), move || remove(Module::Expenses, "deleteExpense", &b, b.s("title"))),
    ]
}

#[component]
pub fn Expenses() -> Element {
    let mut search = use_signal(String::new);
    let sel = use_selection();
    let items = expenses();
    let q = search.read().to_lowercase();
    let visible: Vec<R> = items.iter().filter(|x| has_text(x, &["title", "supplier", "category", "product_name"], &q)).cloned().collect();
    let ids: Vec<i64> = visible.iter().map(|x| x.id()).collect();
    let month = &fmt::iso(fmt::today())[..7];
    let spent = |f: &dyn Fn(&R) -> bool| rounded(items.iter().filter(|x| f(x)).map(|x| x.n("amount")).sum());
    let or_dash = |s: &str| if s.is_empty() { "—".to_owned() } else { s.to_owned() };
    rsx! {
        Page {
            PageHeader { eyebrow: t("spending"), title: label("expenses"), subtitle: t("expensesSub"), actions: actions(sel, "expense", "newExpense") }
            div { class: "grid grid-cols-2 gap-5 mb-8",
                Stat { icon: "wallet", tone: "warn", label: t("thisMonth"), value: spent(&|x| x.s("date").starts_with(month)) }
                Stat { icon: "shopping-cart", tone: "info", label: t("allTime"), value: spent(&|_| true), sub: tr!("nTotal", n = items.len()) }
            }
            SearchInput { value: search(), onchange: move |v| search.set(v), placeholder: t("searchExpenses"), class: "max-w-md mb-5" }
            Marquee { kind: "expense", class: "min-h-[40vh]", onselect: move |x| sel.boxed(x),
                if items.is_empty() { Empty { icon: "shopping-cart", title: t("noExpensesYet"), text: t("noExpensesText"), action: new_button("expense", "newExpense", "") } }
                div { class: "flex flex-col gap-2",
                    for x in visible {
                        Thing { key: "{x.id()}", kind: "expense", row: x.clone(), sel, class: "rounded-2xl", menu_of: { let x = x.clone(); move |()| expense_menu(&x) },
                            div { class: "grid grid-cols-[minmax(0,2fr)_minmax(0,1fr)_minmax(0,1fr)_110px_120px] items-center gap-4 px-4 py-3",
                                span { class: "min-w-0", span { class: "block text-sm font-semibold text-ink truncate", {x.s("title").to_owned()} } if x.b("product_name") { span { class: "block text-[11px] text-ok", {format!("+{} · {}", number(x.n("qty")), x.s("product_name"))} } } }
                                span { class: "text-[13px] text-ink-2 truncate", {or_dash(x.s("supplier"))} }
                                span { class: "text-[13px] text-ink-3 truncate", {or_dash(x.s("category"))} }
                                span { class: "text-xs text-ink-3", {fmt::date(x.s("date"))} }
                                span { class: "font-display font-extrabold text-ink text-end", {fmt::money(x.n("amount"))} }
                            }
                        }
                    }
                }
            }
        }
        SelectionBar { sel, all: ids, ondelete: move |ids| remove_many(Module::Expenses, sel, ids) }
    }
}

/* ── The windows to add or edit ─────────────────────── */

/// What the form starts with: nothing, then what the caller asks for, then the thing being edited.
fn filled(mut f: Row, item: Option<&R>, preset: &Row) -> Row {
    f.extend(preset.clone());
    if let Some(x) = item { for (k, v) in f.iter_mut() { if !x.v(k).is_null() { *v = x.v(k).clone() } } }
    for k in ["date", "publish_date"] {
        if let Some(v) = f.get_mut(k) { *v = fmt::parse_date(v.as_str().unwrap_or("")).map(fmt::iso).unwrap_or_default().into() }
    }
    f
}
/// Save the form: `picture` is the field of its picture, `numbers` and `links` are the fields that hold numbers and ids.
fn save(m: Module, id: Option<i64>, form: Form, picture: Option<&str>, numbers: &[&str], links: &[&str]) {
    let mut data = form.all();
    if let Some(p) = picture { if shown(keep_image(&mut data, p, "asset")).is_none() { return; } }
    for k in numbers { data.insert((*k).into(), number(num(data.v(k)))); }
    for k in links { data.insert((*k).into(), form.text(k).parse::<i64>().map_or(Value::Null, Value::from)); }
    if let Some(d) = data.get_mut("publish_date") { *d = or_null(d) }
    if write(|db| match id { Some(id) => modules::edit(db, m, id, &data), None => modules::create(db, m, &data) }).is_some() {
        toast(t("saved"));
        close_editor();
    }
}
fn with_none(none: String, mut list: Vec<Choice>) -> Vec<Choice> {
    list.insert(0, choice("", none));
    list
}
fn product_choices(details: bool) -> Vec<Choice> {
    products().iter().map(|p| Choice { sub: if details { format!("{} · {}", number(p.n("stock")), fmt::money(p.n("price"))) } else { String::new() }, ..choice(p.id(), p.s("name")) }).collect()
}

#[component]
fn ImageField(form: Form, name: &'static str, #[props(into)] label: String, height: f64) -> Element {
    let url = form.text(name);
    rsx! {
        Field { label,
            FileDrop { ondrop: move |f: Vec<std::path::PathBuf>| if let Some(f) = f.first() { take_image(form, name, f) },
                div { class: "relative group",
                    button { r#type: "button", onclick: move |_| { spawn(pick_image(form, name)); }, class: "w-full rounded-2xl overflow-hidden grid place-items-center bg-soft hover:bg-raised transition-colors", style: "height:{height}px",
                        if url.is_empty() { span { class: "flex flex-col items-center gap-1 text-ink-3 text-xs", Icon { n: "image-plus", s: 20.0 } {t("upload")} } } else { img { src: asset(&url, 520), class: "w-full object-cover", style: "height:{height}px" } }
                    }
                    if !url.is_empty() { button { r#type: "button", onclick: move |_| form.set(name, ""), class: "absolute top-2 end-2 w-8 h-8 rounded-lg bg-card/90 grid place-items-center text-bad opacity-0 group-hover:opacity-100", Icon { n: "trash-2", s: 14.0 } } }
                }
            }
        }
    }
}

#[component]
pub fn ContentEditor(item: Option<R>, preset: Row) -> Element {
    let id = item.as_ref().map(|x| x.id());
    let form = use_form(|| filled(row! {
        "title": "", "description": "", "platforms": json!([]), "format": "Reel", "stage": "Idea", "publish_date": "", "url": "", "folder_path": "", "cover_url": "", "client_id": "",
        "deal_amount": 0, "views": 0, "likes": 0, "comments": 0, "notes": "",
    }, item.as_ref(), &preset));
    let close = |()| close_editor();
    let submit = move |()| if !form.text("title").trim().is_empty() { save(Module::Content, id, form, Some("cover_url"), &["deal_amount", "views", "likes", "comments"], &["client_id"]) };
    let chosen = platforms(&form.all());
    let toggle = move |p: &str| {
        let mut l = platforms(&form.all());
        if l.iter().any(|x| x == p) { l.retain(|x| x != p) } else { l.push(p.into()) }
        form.set("platforms", l);
    };
    rsx! {
        Modal { size: "lg", icon: "clapperboard", title: t(if id.is_some() { "editContent" } else { "newContent" }), subtitle: t("contentSub"), onclose: close, footer: rsx! { SaveButtons { label: t("save"), oncancel: close, onsave: submit } },
            div { class: "grid grid-cols-[minmax(0,1fr)_260px] gap-6 pt-2",
                div { class: "space-y-4 min-w-0",
                    Field { label: format!("{} *", t("title")), Input { form, name: "title", focus: true, class: "text-base font-semibold", placeholder: t("contentTitlePh"), onenter: submit } }
                    Field { label: t("platforms"),
                        div { class: "flex flex-wrap gap-2",
                            for p in PLATFORMS { button { key: "{p}", r#type: "button", onclick: move |_| toggle(p), class: "h-9 px-3 rounded-xl flex items-center gap-2 text-[13px] font-semibold transition-colors", class: if chosen.iter().any(|x| x == p) { "bg-brand text-brand-on" } else { "bg-soft text-ink-2 hover:bg-raised" }, Icon { n: social_icon(p), s: 14.0 } {t(p)} } }
                        }
                    }
                    div { class: "grid grid-cols-2 gap-4",
                        Field { label: t("format"), Select { value: form.text("format"), choices: CONTENT_FORMATS.iter().map(|f| choice(f, format_name(f))).collect::<Vec<_>>(), onchange: move |v: String| form.set("format", v) } }
                        Field { label: t("publishDate"), DateInput { form, name: "publish_date" } }
                    }
                    Field { label: t("stage"), Segmented { sm: true, class: "flex-wrap", value: form.text("stage"), onchange: move |v: String| form.set("stage", v), options: STAGES.iter().map(|s| opt(*s, t(&format!("stage_{s}")))).collect::<Vec<_>>() } }
                    Field { label: t("description"), TextArea { form, name: "description", placeholder: t("contentDescPh") } }
                    FolderField { form, hint: t("contentFolderHint"), placeholder: "D:\\Folder\\…", open: true }
                    Field { label: t("postLink"), Input { form, name: "url", dir: "ltr", placeholder: "https://…" } }
                }
                div { class: "space-y-4",
                    ImageField { form, name: "cover_url", label: t("cover"), height: 346.0 }
                    Field { label: t("sponsor"), Select { value: form.text("client_id"), choices: with_none(t("noSponsor"), client_choices()), onchange: move |v: String| form.set("client_id", v) } }
                    if form.on("client_id") { Field { label: t("dealAmount"), Input { form, name: "deal_amount", number: true, dir: "ltr" } } }
                    div { class: "grid grid-cols-3 gap-2", for k in ["views", "likes", "comments"] { Field { key: "{k}", label: t(k), Input { form, name: k, number: true, dir: "ltr", class: "h-10 px-2" } } } }
                }
            }
        }
    }
}

#[component]
pub fn ProductEditor(item: Option<R>, preset: Row) -> Element {
    let id = item.as_ref().map(|x| x.id());
    let form = use_form(|| filled(row! { "name": "", "sku": "", "category": "", "price": 0, "cost": 0, "stock": 0, "low_stock": 3, "image_url": "", "folder_path": "", "description": "", "active": true }, item.as_ref(), &preset));
    let close = |()| close_editor();
    let submit = move |()| if !form.text("name").trim().is_empty() { save(Module::Products, id, form, Some("image_url"), &["price", "cost", "stock", "low_stock"], &[]) };
    let (price, cost) = (num(&form.get("price")), num(&form.get("cost")));
    let margin = if price == 0.0 { 0.0 } else { ((price - cost) / price * 100.0).round() };
    let number_field = |name: &'static str| rsx! { Input { form, name, number: true, dir: "ltr" } };
    let active = form.on("active");
    rsx! {
        Modal { size: "lg", icon: "package", title: t(if id.is_some() { "editProduct" } else { "newProduct" }), onclose: close, footer: rsx! { SaveButtons { label: t("save"), oncancel: close, onsave: submit } },
            div { class: "grid grid-cols-[minmax(0,1fr)_240px] gap-6 pt-2",
                div { class: "space-y-4 min-w-0",
                    Field { label: format!("{} *", t("name")), Input { form, name: "name", focus: true, class: "text-base font-semibold", onenter: submit } }
                    div { class: "grid grid-cols-2 gap-4",
                        Field { label: t("sku"), Input { form, name: "sku", class: "font-mono" } }
                        Field { label: t("category"), Input { form, name: "category" } }
                        Field { label: t("sellPrice"), {number_field("price")} }
                        Field { label: t("costPrice"), hint: format!("{}: {margin}%", t("margin")), {number_field("cost")} }
                        Field { label: t("inStock"), {number_field("stock")} }
                        Field { label: t("lowStockAt"), {number_field("low_stock")} }
                    }
                    Field { label: t("description"), TextArea { form, name: "description" } }
                    FolderField { form, hint: t("productFolderHint"), placeholder: "D:\\Folder\\…", open: true }
                }
                div { class: "space-y-4",
                    ImageField { form, name: "image_url", label: t("photo"), height: 240.0 }
                    button { r#type: "button", onclick: move |_| form.set("active", !active), class: "flex items-center gap-2 text-sm text-ink-2",
                        span { class: "w-4 h-4 rounded grid place-items-center", class: if active { "bg-brand text-brand-on" } else { "ring-1 ring-ink-3" }, if active { Icon { n: "check", s: 12.0, w: 3.0 } } }
                        {t("activeProduct")}
                    }
                }
            }
        }
    }
}

#[component]
pub fn OrderEditor(item: Option<R>, preset: Row) -> Element {
    let id = item.as_ref().map(|x| x.id());
    let form = use_form(|| filled(row! {
        "client_id": "", "customer_name": "", "phone": "", "address": "", "channel": "Facebook", "items": json!([]), "shipping": 0, "discount": 0, "status": "New", "date": fmt::iso(fmt::today()), "notes": "",
    }, item.as_ref(), &preset));
    let close = |()| close_editor();
    let lines = move || form.get("items").as_array().cloned().unwrap_or_default();
    let submit = move |()| {
        let kept: Vec<Value> = lines().into_iter().filter(|it| it["product_id"].is_i64() || it["name"].as_str().is_some_and(|s| !s.is_empty())).map(|mut it| {
            for k in ["qty", "price"] { it[k] = number(num(&it[k])) }
            it
        }).collect();
        form.set("items", kept);
        save(Module::Orders, id, form, None, &["shipping", "discount"], &["client_id"]);
    };
    let pick_client = move |v: String| {
        if let Some(c) = v.parse().ok().and_then(|id| find(&clients(), id)) {
            for (k, from) in [("customer_name", "full_name"), ("phone", "phone"), ("address", "address")] { if !form.on(k) && c.b(from) { form.set(k, c.s(from)) } }
        }
        form.set("client_id", v);
    };
    let set_line = move |i: usize, patch: Value| {
        let mut l = lines();
        if let (Some(line), Value::Object(p)) = (l.get_mut(i).and_then(Value::as_object_mut), patch) { line.extend(p) }
        form.set("items", l);
    };
    let pick_product = move |i: usize, v: String| match v.parse().ok().and_then(|id| find(&products(), id)) {
        Some(p) => set_line(i, json!({ "product_id": p.id(), "name": p.s("name"), "price": p.v("price") })),
        None => set_line(i, json!({ "product_id": null })),
    };
    let list = lines();
    let total = order_total(&list, num(&form.get("shipping")), num(&form.get("discount")));
    let box_of = |i: usize, key: &'static str, v: &Value| {
        let value = if v.is_null() { String::new() } else { v.as_str().map_or_else(|| v.to_string(), str::to_owned) };
        rsx! { TextBox { value, dir: "ltr", class: "field h-11 px-2", onchange: move |s: String| if let Some(n) = parse_number(&s) { set_line(i, json!({ key: n })) } } }
    };
    rsx! {
        Modal { size: "lg", icon: "shopping-bag", title: item.as_ref().map_or_else(|| t("newOrder"), |o| format!("{} {}", t("order"), o.s("number"))), subtitle: t("orderSub"), onclose: close, footer: rsx! { SaveButtons { label: t("save"), oncancel: close, onsave: submit } },
            div { class: "space-y-5 pt-2",
                div { class: "grid grid-cols-2 gap-4",
                    Field { label: t("customer"), Select { value: form.text("client_id"), choices: with_none(t("newCustomer"), client_choices()), onchange: pick_client } }
                    Field { label: t("name"), Input { form, name: "customer_name" } }
                    Field { label: t("phone"), Input { form, name: "phone", dir: "ltr" } }
                    Field { label: t("address"), Input { form, name: "address" } }
                    Field { label: t("channel"), Select { value: form.text("channel"), choices: ORDER_CHANNELS.iter().map(|c| choice(c, t(&format!("ch_{c}")))).collect::<Vec<_>>(), onchange: move |v: String| form.set("channel", v) } }
                    Field { label: t("date"), DateInput { form, name: "date" } }
                }
                Field { label: t("status"), Segmented { sm: true, class: "flex-wrap", value: form.text("status"), onchange: move |v: String| form.set("status", v), options: ORDER_STATUSES.iter().map(|s| opt(*s, t(&format!("os_{s}")))).collect::<Vec<_>>() } }
                div {
                    div { class: "flex items-center justify-between mb-2", p { class: "kicker", {t("items")} }
                        button { r#type: "button", class: "btn btn-soft btn-sm", onclick: move |_| { let mut l = lines(); l.push(json!({ "product_id": null, "name": "", "qty": 1, "price": 0 })); form.set("items", l) }, Icon { n: "plus", s: 13.0 } {t("addLine")} }
                    }
                    div { class: "space-y-2",
                        if list.is_empty() { p { class: "text-sm text-ink-3 text-center py-4 rounded-2xl bg-soft/60", {t("noItems")} } }
                        for (i, it) in list.iter().enumerate() {
                            div { key: "{i}", class: "grid grid-cols-[minmax(0,1fr)_70px_100px_90px_32px] gap-2 items-center",
                                Select { value: it["product_id"].as_i64().map(|n| n.to_string()).unwrap_or_default(), placeholder: it["name"].as_str().unwrap_or(""), choices: with_none(t("customItem"), product_choices(true)), onchange: move |v| pick_product(i, v) }
                                {box_of(i, "qty", &it["qty"])}
                                {box_of(i, "price", &it["price"])}
                                span { class: "text-sm font-bold text-ink text-end truncate", {fmt::money(num(&it["qty"]) * num(&it["price"]))} }
                                button { r#type: "button", onclick: move |_| { let mut l = lines(); l.remove(i); form.set("items", l) }, class: "w-8 h-8 rounded-lg grid place-items-center text-ink-3 hover:bg-bad/10 hover:text-bad", Icon { n: "x", s: 14.0 } }
                                if !it["product_id"].is_i64() { TextBox { value: it["name"].as_str().unwrap_or(""), placeholder: t("itemName"), class: "field h-9 col-span-5 text-sm", onchange: move |v: String| set_line(i, json!({ "name": v })) } }
                            }
                        }
                    }
                }
                div { class: "grid grid-cols-3 gap-4 items-end",
                    Field { label: t("shipping"), Input { form, name: "shipping", number: true, dir: "ltr" } }
                    Field { label: t("discount"), Input { form, name: "discount", number: true, dir: "ltr" } }
                    div { class: "h-11 rounded-xl bg-brand-soft flex items-center justify-between px-4", span { class: "text-sm font-semibold text-brand-ink", {t("total")} } span { class: "font-display font-extrabold text-brand-ink", {fmt::money(total)} } }
                }
                Field { label: t("notes"), TextArea { form, name: "notes", rows: 2 } }
                p { class: "text-[11px] text-ink-3", {t("stockHint")} }
            }
        }
    }
}

#[component]
pub fn ExpenseEditor(item: Option<R>, preset: Row) -> Element {
    let id = item.as_ref().map(|x| x.id());
    let form = use_form(|| filled(row! { "title": "", "supplier": "", "category": "", "amount": 0, "date": fmt::iso(fmt::today()), "product_id": "", "qty": 0, "notes": "" }, item.as_ref(), &preset));
    let close = |()| close_editor();
    let submit = move |()| if !form.text("title").trim().is_empty() { save(Module::Expenses, id, form, None, &["amount", "qty"], &["product_id"]) };
    rsx! {
        Modal { icon: "shopping-cart", title: t(if id.is_some() { "editExpense" } else { "newExpense" }), subtitle: t("expenseSub"), onclose: close, footer: rsx! { SaveButtons { label: t("save"), oncancel: close, onsave: submit } },
            div { class: "grid grid-cols-2 gap-4 pt-2",
                Field { label: format!("{} *", t("title")), class: "col-span-2", Input { form, name: "title", focus: true, class: "text-base font-semibold", placeholder: t("expenseTitlePh"), onenter: submit } }
                Field { label: t("amount"), Input { form, name: "amount", number: true, dir: "ltr", class: "text-lg font-bold" } }
                Field { label: t("date"), DateInput { form, name: "date" } }
                Field { label: t("supplier"), Input { form, name: "supplier" } }
                Field { label: t("category"), Input { form, name: "category", placeholder: t("expenseCatPh") } }
                Field { label: t("restockProduct"), hint: t("restockHint"), Select { value: form.text("product_id"), choices: with_none(t("none"), product_choices(false)), onchange: move |v: String| form.set("product_id", v) } }
                if form.on("product_id") { Field { label: t("qty"), Input { form, name: "qty", number: true, dir: "ltr" } } }
                Field { label: t("notes"), class: "col-span-2", TextArea { form, name: "notes", rows: 2 } }
            }
        }
    }
}
