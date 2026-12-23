//! Invoices: the list, the editor with its live A4 preview, the PDF, and the invoice settings.
use dioxus_native::prelude::*;
use serde_json::{Value, json};

use super::collection::*;
use super::ctx::*;
use super::fmt;
use super::kit::*;
use super::projects::{has_text, keep_image, pick_image, take_image};
use crate::invoice::{PAGE, Pages, amount, sheet};
use crate::store::{self, invoices::totals};
use crate::value::{Get, Row, num};
use crate::{pdf, row};

const STATUSES: [&str; 3] = ["Draft", "Sent", "Paid"];

fn decimals(inv: &Row) -> i32 {
    if inv.v("decimals").is_null() { 3 } else { inv.i("decimals") as i32 }
}
fn set_status(id: i64, status: &'static str) {
    if write(|db| store::invoices::edit(db, id, &row! { "status": status })).is_some() { toast(t(if status == "Paid" { "invoicePaid" } else { "saved" })) }
}
fn delete_invoice(inv: &R) {
    let id = inv.id();
    ask_delete(t("deleteInvoice"), format!("{} · {}", inv.s("number"), inv.s("client_name")), move || if write(|db| store::invoices::delete(db, id)).is_some() { toast(t("deleted")) });
}
fn duplicate(inv: &R) {
    let copy: Row = ["client_id", "project_id", "items", "notes", "currency", "decimals", "language", "stamp", "signature"].iter().map(|k| ((*k).to_owned(), inv.v(k).clone())).collect();
    if let Some(new) = write(|db| store::invoices::create(db, &copy)) { go(format!("/invoices/{}", new.id())) }
}
/// Ask where to save the PDF, then write it.
fn save_pdf(id: i64) {
    dioxus_vdom::spawn_forever(async move {
        let Some(inv) = read_now(|db| store::invoices::get(db, id)) else { return };
        let who = inv.s("client_name");
        let name = format!("{}{}.pdf", inv.s("number"), if who.is_empty() { String::new() } else { format!(" - {who}") });
        let name: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c }).collect();
        let Some(file) = rfd::AsyncFileDialog::new().set_file_name(name).add_filter("PDF", &["pdf"]).save_file().await else { return };
        if shown(make_pdf(&inv).and_then(|bytes| Ok(std::fs::write(file.path(), bytes)?))).is_some() { toast(t("pdfSaved")) }
    });
}
/// The PDF of a saved invoice.
pub fn make_pdf(inv: &Row) -> crate::fail::Res<Vec<u8>> {
    let (paths, seller, client) = with_session(|s| -> crate::fail::Res<_> {
        let client = inv.link("client_id").and_then(|c| store::clients::get(&s.db, c).ok()).unwrap_or_default();
        Ok((s.paths.clone(), store::settings::read(&s.db, "invoice")?, client))
    })?;
    pdf::write(&paths, inv.s("number"), &|pages| sheet(inv, &seller, &client, pages, &|url| asset(url, 0)))
}

/* ── The list ───────────────────────────────────────── */

fn invoice_menu(inv: &R) -> Vec<Item> {
    let (id, status, copy, gone) = (inv.id(), inv.s("status"), inv.clone(), inv.clone());
    let mut out = vec![
        Item::Header(inv.s("number").into()), item("pencil", t("edit"), move || go(format!("/invoices/{id}"))), item("download", t("downloadPdf"), move || save_pdf(id)),
        item("copy", t("duplicate"), move || duplicate(&copy)), Item::Sep,
    ];
    for (to, icon, text) in [("Sent", "send", "markSent"), ("Paid", "check-circle-2", "markPaid"), ("Draft", "undo-2", "backToDraft")] {
        if status != to { out.push(item(icon, t(text), move || set_status(id, to))) }
    }
    out.extend([Item::Sep, item_danger("trash-2", t("delete"), move || delete_invoice(&gone))]);
    out
}

#[component]
fn Line(inv: R) -> Element {
    let id = inv.id();
    let (m, d) = (inv.clone(), inv.clone());
    let status = inv.s("status").to_owned();
    let tone = match status.as_str() { "Paid" => "Received", "Sent" => "Pending", _ => "Inactive" };
    let company = if inv.b("client_company") { inv.s("client_company") } else { inv.s("client_name") }.to_owned();
    rsx! {
        div { onclick: move |_| go(format!("/invoices/{id}")), oncontextmenu: move |e| menu(&e, invoice_menu(&m)), class: "group grid items-center gap-x-4 px-2 py-3.5 border-t border-line/50 hover:bg-soft/70 transition-colors cursor-pointer text-sm", style: COLUMNS,
            span { class: "font-mono text-[13px] font-semibold text-ink", dir: "ltr", {inv.s("number").to_owned()} }
            div { class: "flex items-center gap-3 min-w-0", ClientAvatar { row: inv.clone(), size: 34.0 } div { class: "min-w-0", p { class: "font-semibold text-ink truncate", "{company}" } p { class: "text-xs text-ink-3 truncate", if inv.b("project_title") { {inv.s("project_title").to_owned()} } else { "—" } } } }
            span { class: "text-ink-2", {fmt::date(inv.s("date"))} }
            span { class: "font-display font-extrabold text-ink whitespace-nowrap", {format!("{} {}", amount(inv.n("total"), decimals(&inv), "fr"), inv.s("currency"))} }
            div { StatusBadge { value: tone, label: t(&status) } }
            div { class: "flex justify-end opacity-0 group-hover:opacity-100 transition-opacity",
                Act { n: "download", size: 32.0, title: t("downloadPdf"), onclick: move |()| save_pdf(id) }
                if status != "Paid" { Act { n: "check-circle-2", size: 32.0, title: t("markPaid"), onclick: move |()| set_status(id, "Paid") } }
                Act { n: "trash-2", size: 32.0, title: t("delete"), danger: true, onclick: move |()| delete_invoice(&d) }
            }
        }
    }
}
const COLUMNS: &str = "grid-template-columns:1.1fr 1.7fr .9fr 1.1fr .8fr 104px";

#[component]
pub fn Invoices() -> Element {
    let mut status = use_signal(String::new);
    let mut search = use_signal(String::new);
    let mut settings = use_signal(|| false);
    let all = invoices();
    let (st, q) = (status(), search.read().trim().to_lowercase());
    let visible: Vec<R> = all.iter().filter(|i| (st.is_empty() || i.s("status") == st) && has_text(i, &["number", "client_name", "client_company", "project_title"], &q)).cloned().collect();
    let shown = use_more(visible.len(), 50, format!("{st}|{q}"));
    let of = |s: &str| all.iter().filter(|i| i.s("status") == s).count();
    let currency = all.first().map_or("DT", |i| i.s("currency")).to_owned();
    let sum = |s: &str| format!("{} {currency}", amount(all.iter().filter(|i| i.s("status") == s).map(|i| i.n("total")).sum(), 0, "fr"));
    let new = move |_: MouseEvent| go("/invoices/new");
    rsx! {
        Page {
            PageHeader { eyebrow: t("billing"), title: t("invoices"), subtitle: t("invoicesSub"), actions: rsx! {
                button { class: "btn btn-soft h-11", onclick: move |_| settings.set(true), Icon { n: "settings-2", s: 17.0 } {t("invoiceSettings")} }
                button { class: "btn btn-primary h-11", onclick: new, Icon { n: "plus", s: 18.0 } {t("newInvoice")} }
            } }
            div { class: "grid grid-cols-3 gap-5 mb-8",
                Stat { icon: "file-text", tone: "info", label: t("Draft"), value: of("Draft").to_string(), sub: sum("Draft") }
                Stat { icon: "send", tone: "warn", label: t("Sent"), value: of("Sent").to_string(), sub: sum("Sent") }
                Stat { icon: "check-circle-2", hero: true, label: t("Paid"), value: of("Paid").to_string(), sub: sum("Paid") }
            }
            div { class: "surface p-7",
                div { class: "flex items-center justify-between gap-4 mb-5",
                    FilterChips { all: t("all"), total: Some(all.len()), value: st, options: STATUSES.iter().map(|s| Opt { count: Some(of(s)), ..opt(*s, t(s)) }).collect::<Vec<_>>(), onchange: move |v| status.set(v) }
                    SearchInput { value: search(), onchange: move |v| search.set(v), placeholder: t("searchInvoices"), class: "w-72" }
                }
                if visible.is_empty() {
                    Empty { icon: "receipt-text", title: t(if all.is_empty() { "noInvoicesYet" } else { "noMatches" }), text: if all.is_empty() { t("noInvoicesText") } else { String::new() }, class: "bg-transparent",
                        action: all.is_empty().then(|| rsx! { button { class: "btn btn-primary", onclick: new, Icon { n: "plus" } {t("newInvoice")} } }) }
                } else {
                    div { class: "-mx-2",
                        div { class: "grid gap-x-4 px-2 pb-3", style: COLUMNS, for h in ["invoiceNo", "client", "date", "amount", "status"] { span { key: "{h}", class: "kicker", {t(h)} } } }
                        for inv in visible.into_iter().take(shown) { Line { key: "{inv.id()}", inv } }
                    }
                }
            }
        }
        if settings() { InvoiceSettings { onclose: move |()| settings.set(false) } }
    }
}

/* ── The editor ─────────────────────────────────────── */

fn project_line(p: &Row, tva: &Value) -> Value {
    json!({ "ref": format!("P-{:05}", p.id()), "description": p.s("title"), "details": p.s("description"), "qty": 1, "unit": "pcs", "price": p.v("price"), "tva": tva })
}

/// A box of a line of the invoice, with its name above.
#[component]
fn Cell(label: String, class: String, children: Element) -> Element {
    rsx! { div { class, span { class: "block text-[10px] font-bold uppercase text-ink-3 mb-0.5", "{label}" } {children} } }
}

#[component]
pub fn InvoicePage(id: i64) -> Element {
    let settings = read(|db| store::settings::read(db, "invoice"));
    let first = settings.clone();
    let form = use_form(move || {
        if id > 0 { return read_now(|db| store::invoices::get(db, id)).unwrap_or_default(); }
        let from = |name: &str| query(name).and_then(|v| v.parse::<i64>().ok());
        let (mut client, project) = (from("client"), from("project"));
        let mut items = vec![];
        if let Some(p) = project.and_then(|p| find(&projects(), p)) {
            client = client.or(p.link("client_id"));
            items.push(project_line(&p, first.v("tva")));
        }
        row! {
            "number": store::invoices::next_number(&first), "client_id": client, "project_id": project, "date": fmt::iso(fmt::today()), "due_date": "", "status": "Draft",
            "currency": first.v("currency"), "decimals": first.v("decimals"), "language": first.v("language"), "stamp": true, "signature": true, "notes": "", "items": items,
        }
    });
    let mut kept = use_signal(|| form.all());
    let mut settings_open = use_signal(|| false);
    let mut width = use_signal(|| 0.0);
    let inv = form.all();
    let dirty = inv != kept();
    if id > 0 && !inv.b("id") {
        return rsx! { Page { Empty { icon: "briefcase", title: t("invoiceNotFound"), action: rsx! { button { class: "btn btn-primary", onclick: move |_| go("/invoices"), {t("invoices")} } } } } };
    }
    let client = find(&clients(), inv.i("client_id"));
    let project = find(&projects(), inv.i("project_id"));
    let items: Vec<Value> = inv.v("items").as_array().cloned().unwrap_or_default();
    let places = decimals(&inv);
    let sums = totals(&items, places);
    let currency = inv.s("currency").to_owned();
    let money = |n: f64| format!("{} {currency}", amount(n, places, "fr"));

    let mut save = move || -> Option<i64> {
        if form.get("client_id").is_null() { toast_error(t("pickClientFirst")); return None; }
        let data = form.all();
        let new = write(|db| if id > 0 { store::invoices::edit(db, id, &data) } else { store::invoices::create(db, &data) })?;
        for (k, v) in &new { form.set(k, v.clone()) }
        kept.set(form.all());
        toast(t(if id > 0 { "saved" } else { "invoiceCreated" }));
        if id == 0 { replace(format!("/invoices/{}", new.id())) }
        Some(new.id())
    };
    let mut save_first = save;
    let export = move |_: MouseEvent| if let Some(id) = if dirty || id == 0 { save_first() } else { Some(id) } { save_pdf(id) };
    let put = use_callback(move |items: Vec<Value>| form.set("items", items));
    let set_item = { let items = items.clone(); use_callback(move |(i, key, v): (usize, &'static str, Value)| { let mut l = items.clone(); if let Some(it) = l.get_mut(i) { it[key] = v; } form.set("items", l); }) };
    let add = { let (items, tva) = (items.clone(), settings.v("tva").clone()); move |_: MouseEvent| { let mut l = items.clone(); l.push(json!({ "ref": "", "description": "", "details": "", "qty": 1, "unit": "pcs", "price": 0, "tva": tva })); put.call(l); } };
    let add_project = project.clone().map(|p| { let (items, tva) = (items.clone(), settings.v("tva").clone()); move |_: MouseEvent| { let mut l = items.clone(); l.push(project_line(&p, &tva)); put.call(l); } });
    let pick_client = move |v: String| {
        let id = v.parse::<i64>().unwrap_or(0);
        if project.as_ref().is_some_and(|p| p.i("client_id") != id) { form.set("project_id", Value::Null) }
        form.set("client_id", id);
    };
    let mut works = vec![choice("", t("noProject"))];
    works.extend(projects().iter().filter(|p| client.is_none() || p.i("client_id") == inv.i("client_id")).map(|p| Choice { sub: p.s("client_name").into(), ..choice(p.id(), p.s("title")) }));
    let incomplete = client.as_ref().filter(|c| !c.b("address") || !c.b("tax_id")).map(|c| c.id());
    let setup = !settings.b("name") || !(settings.b("signature_url") || settings.b("stamp_url"));
    let scale = (width() / PAGE.0).clamp(0.1, 1.0);
    let paper = sheet(&inv, &settings, &client.as_ref().map(|c| (**c).clone()).unwrap_or_default(), &Pages::default(), &|url| asset(url, 480));
    let number_box = move |i: usize, key: &'static str, v: &Value| rsx! { TextBox { class: "field h-10", dir: "ltr", value: crate::value::text(v), onchange: move |s: String| if let Some(n) = parse_number(&s) { set_item.call((i, key, n)) } } };
    let who = client.as_ref().map_or_else(|| t("pickClientFirst"), |c| c.s("full_name").to_owned());
    let count = items.len();
    rsx! {
        div { class: "max-w-[1500px] mx-auto px-10 pt-5 pb-24",
            div { class: "flex flex-wrap items-center gap-3 mb-6",
                button { class: "btn btn-ghost btn-icon h-10 w-10", onclick: move |_| go("/invoices"), Icon { n: "arrow-left", s: 18.0, class: "rtl:-scale-x-100" } }
                div { class: "me-auto min-w-0",
                    h1 { class: "font-display text-[1.8rem] font-extrabold tracking-[-0.04em] text-ink leading-tight", if id == 0 { {t("newInvoice")} } else { {inv.s("number").to_owned()} } }
                    p { class: "text-sm text-ink-3", "{who}" if dirty { span { class: "text-warn font-semibold", " · " {t("unsaved")} } } }
                }
                Segmented { value: inv.s("status"), onchange: move |v: String| form.set("status", v), options: STATUSES.iter().map(|s| opt(*s, t(s))).collect::<Vec<_>>() }
                button { class: "btn btn-soft btn-icon h-11 w-11", title: t("invoiceSettings"), onclick: move |_| settings_open.set(true), Icon { n: "settings-2", s: 17.0 } }
                button { class: "btn btn-soft h-11", onclick: export, Icon { n: "download" } {t("downloadPdf")} }
                button { class: "btn btn-primary h-11 min-w-[120px]", onclick: move |_| { save(); }, Icon { n: "save" } {t("save")} }
            }
            if setup { button { onclick: move |_| settings_open.set(true), class: "w-full mb-6 flex items-center gap-3 p-3.5 ps-4 rounded-2xl bg-brand-soft text-brand-ink text-sm font-semibold text-start", Icon { n: "stamp", s: 18.0 } {t("invoiceSetupHint")} } }
            div { class: "grid xl:grid-cols-[minmax(0,1fr)_minmax(0,1.05fr)] gap-8 items-start",
                div { class: "space-y-6",
                    div { class: "surface p-6 grid grid-cols-2 gap-4",
                        Field { label: format!("{} *", t("client")), class: "col-span-2", Select { value: inv.link("client_id").map(|i| i.to_string()).unwrap_or_default(), choices: client_choices(), placeholder: t("selectClient"), onchange: pick_client } }
                        if let Some(c) = incomplete { p { class: "col-span-2 -mt-2 text-[12px] text-warn flex gap-1", {t("clientMissingInfo")} button { class: "underline font-semibold", onclick: move |_| go(format!("/clients/{c}")), {t("openClient")} } } }
                        Field { label: t("project"), class: "col-span-2", Select { value: inv.link("project_id").map(|i| i.to_string()).unwrap_or_default(), choices: works, placeholder: t("noProject"), onchange: move |v: String| form.set("project_id", v.parse::<i64>().ok()) } }
                        Field { label: t("invoiceNo"), Input { form, name: "number", dir: "ltr", class: "font-mono text-[13px]" } }
                        Field { label: t("date"), DateBox { value: inv.s("date"), onchange: move |v: String| form.set("date", v) } }
                        Field { label: t("dueDate"), DateBox { value: inv.s("due_date"), onchange: move |v: String| form.set("due_date", v) } }
                        div { class: "grid grid-cols-2 gap-3", Field { label: t("currency"), Input { form, name: "currency" } } Field { label: t("decimals"), Input { form, name: "decimals", number: true } } }
                        div { class: "col-span-2 flex flex-wrap items-center gap-2 pt-1",
                            Segmented { sm: true, value: if inv.s("language") == "en" { "en" } else { "fr" }, onchange: move |v: String| form.set("language", v), options: vec![opt("fr", "FR"), opt("en", "EN")] }
                            for (key, icon) in [("stamp", "stamp"), ("signature", "pen-line")] { button { key: "{key}", r#type: "button", class: "btn btn-sm", class: if inv.b(key) { "btn-primary" } else { "btn-soft" }, onclick: move |_| form.set(key, !form.on(key)), Icon { n: icon, s: 13.0 } {t(key)} } }
                        }
                    }
                    div { class: "surface p-6",
                        div { class: "flex items-center justify-between mb-4",
                            h3 { class: "font-display text-lg font-extrabold text-ink", {t("invoiceLines")} }
                            div { class: "flex gap-2",
                                if let Some(add) = add_project { button { class: "btn btn-soft btn-sm", onclick: add, Icon { n: "briefcase", s: 13.0 } {t("addFromProject")} } }
                                button { class: "btn btn-primary btn-sm", onclick: add, Icon { n: "plus", s: 14.0 } {t("addLine")} }
                            }
                        }
                        if items.is_empty() { p { class: "text-sm text-ink-3 py-6 text-center rounded-2xl bg-soft/60", {t("noLines")} } }
                        div { class: "space-y-3",
                            for (i, it) in items.iter().enumerate() {
                                {
                                    let text = |k: &str| crate::value::text(&it[k]);
                                    let (up, down, less) = (items.clone(), items.clone(), items.clone());
                                    rsx! {
                                        div { key: "{i}", class: "rounded-2xl bg-soft/70 p-3.5 group flex items-start gap-2",
                                            span { class: "w-6 h-6 mt-2.5 rounded-lg bg-card text-[11px] font-bold text-ink-2 grid place-items-center shrink-0", "{i + 1}" }
                                            div { class: "flex-1 min-w-0 grid grid-cols-6 gap-2 [&_.field]:bg-card",
                                                TextBox { class: "field h-10 col-span-2 font-mono text-[12px]", placeholder: t("reference"), value: text("ref"), onchange: move |v: String| set_item.call((i, "ref", v.into())) }
                                                TextBox { class: "field h-10 col-span-4 font-semibold", placeholder: t("description"), value: text("description"), onchange: move |v: String| set_item.call((i, "description", v.into())) }
                                                TextBox { class: "field area col-span-6 text-[13px]", height: 68.0, placeholder: t("lineDetails"), value: text("details"), onchange: move |v: String| set_item.call((i, "details", v.into())) }
                                                Cell { label: t("qty"), class: "", {number_box(i, "qty", &it["qty"])} }
                                                Cell { label: t("unit"), class: "", TextBox { class: "field h-10", value: text("unit"), onchange: move |v: String| set_item.call((i, "unit", v.into())) } }
                                                Cell { label: t("unitPrice"), class: "col-span-2", {number_box(i, "price", &it["price"])} }
                                                Cell { label: "TVA %", class: "", {number_box(i, "tva", &it["tva"])} }
                                                Cell { label: t("total"), class: "text-end", span { class: "block pt-2.5 font-display font-extrabold text-ink text-sm whitespace-nowrap", {amount(num(&it["qty"]) * num(&it["price"]), places, "fr")} } }
                                            }
                                            div { class: "flex flex-col gap-0.5 opacity-40 group-hover:opacity-100 transition-opacity",
                                                Act { n: "chevron-up", onclick: move |()| if i > 0 { let mut l = up.clone(); l.swap(i, i - 1); put.call(l) } }
                                                Act { n: "chevron-down", onclick: move |()| if i + 1 < count { let mut l = down.clone(); l.swap(i, i + 1); put.call(l) } }
                                                Act { n: "trash-2", danger: true, onclick: move |()| { let mut l = less.clone(); l.remove(i); put.call(l) } }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "mt-5 pt-4 border-t border-line/60 flex flex-col items-end gap-1 text-sm",
                            for (label, n) in [(t("subtotal"), sums.ht), ("TVA".to_owned(), sums.tva)] { div { key: "{label}", class: "flex gap-8 text-ink-2", span { "{label}" } span { class: "font-semibold w-36 text-end", {money(n)} } } }
                            div { class: "flex gap-8 text-ink font-display font-extrabold text-lg", span { {t("netToPay")} } span { class: "min-w-36 text-end whitespace-nowrap", {money(sums.ttc)} } }
                        }
                    }
                    div { class: "surface p-6",
                        Field { label: t("notes"), hint: t("invoiceNotesHint"), TextArea { form, name: "notes", rows: 3 } }
                        if inv.s("status") == "Paid" && inv.b("project_id") { p { class: "mt-3 text-[12px] text-ok flex items-center gap-1.5", Icon { n: "check-circle-2", s: 14.0 } {t(if inv.b("payment_id") { "paymentRecorded" } else { "paymentWillRecord" })} } }
                    }
                }
                div {
                    p { class: "kicker mb-3", {t("preview")} }
                    div { class: "w-full", dir: "ltr", onresize: move |e| if let Ok(s) = e.get_border_box_size() && s.width != width() { width.set(s.width) },
                        div { class: "relative rounded-xl overflow-hidden shadow-pop ring-1 ring-line/60 bg-white", style: "width:{PAGE.0 * scale}px;height:{PAGE.1 * scale}px",
                            div { style: "position:absolute;left:0;top:0;width:{PAGE.0}px;transform-origin:0 0;transform:scale({scale})", dangerous_inner_html: "{paper}" }
                        }
                    }
                }
            }
        }
        if settings_open() { InvoiceSettings { onclose: move |()| settings_open.set(false) } }
    }
}

/* ── Settings ───────────────────────────────────────── */

#[component]
fn ImageSlot(form: Form, name: &'static str, label: String, hint: String) -> Element {
    let url = form.text(name);
    rsx! {
        div {
            p { class: "text-[12px] font-semibold text-ink-2 mb-1.5", "{label}" }
            super::drag::FileDrop { ondrop: move |f: Vec<std::path::PathBuf>| if let Some(f) = f.first() { take_image(form, name, f) },
                div { class: "relative group",
                    button { r#type: "button", onclick: move |_| { spawn(pick_image(form, name)); }, class: "w-full h-28 rounded-2xl grid place-items-center overflow-hidden transition-colors", class: if url.is_empty() { "bg-soft hover:bg-raised border-2 border-dashed border-line" } else { "bg-white ring-1 ring-line" },
                        if url.is_empty() { span { class: "flex flex-col items-center gap-1 text-ink-3 text-xs", Icon { n: "image-plus", s: 20.0 } "{hint}" } } else { Picture { url: url.clone(), width: 400, class: "max-h-24 max-w-[90%] object-contain" } }
                    }
                    if !url.is_empty() { button { r#type: "button", onclick: move |_| form.set(name, ""), class: "absolute top-1.5 end-1.5 w-7 h-7 rounded-lg bg-card shadow-soft grid place-items-center text-bad opacity-0 group-hover:opacity-100 transition-opacity", Icon { n: "trash-2", s: 13.0 } } }
                }
            }
        }
    }
}

const ACCENTS: [&str; 7] = ["#111111", "#3525cd", "#2563eb", "#0f766e", "#b45309", "#be123c", "#6d28d9"];

#[component]
fn InvoiceSettings(onclose: EventHandler<()>) -> Element {
    let form = use_form(|| read_now(|db| store::settings::read(db, "invoice")).unwrap_or_default());
    let save = move |()| {
        let mut data = form.all();
        for name in ["signature_url", "stamp_url", "logo_url"] { if shown(keep_image(&mut data, name, "asset")).is_none() { return; } }
        for (k, least) in [("next_number", 1.0), ("pad", 0.0), ("decimals", 0.0), ("tva", 0.0)] { let n = data.n(k).max(least); data.insert(k.into(), crate::value::number(n)); }
        if write(|db| store::settings::save(db, "invoice", &data)).is_some() { toast(t("saved")); onclose.call(()); }
    };
    let accent = form.text("accent");
    let text = |name: &'static str, placeholder: &str, class: &'static str, dir: &'static str| rsx! { Input { form, name, placeholder, class, dir } };
    let number = |name: &'static str| rsx! { Input { form, name, number: true, dir: "ltr" } };
    let mono = "font-mono text-[13px]";
    rsx! {
        Modal { size: "lg", icon: "settings-2", title: t("invoiceSettings"), subtitle: t("invoiceSettingsSub"), onclose, footer: rsx! { SaveButtons { label: t("save"), oncancel: onclose, onsave: save } },
            div { class: "space-y-7 pt-2",
                div {
                    p { class: "kicker mb-3", {t("stampSignature")} }
                    div { class: "grid grid-cols-3 gap-4", ImageSlot { form, name: "signature_url", label: t("signature"), hint: t("uploadPng") } ImageSlot { form, name: "stamp_url", label: t("stamp"), hint: t("uploadPng") } ImageSlot { form, name: "logo_url", label: t("logo"), hint: t("optional") } }
                    p { class: "text-[11px] text-ink-3 mt-2", {t("stampHint")} }
                }
                div {
                    p { class: "kicker mb-3", {t("yourBusiness")} }
                    div { class: "grid grid-cols-2 gap-4",
                        Field { label: t("fullName"), {text("name", "", "", "")} } Field { label: t("taxCode"), {text("tax_code", "1234567A", mono, "")} }
                        Field { label: t("address"), {text("address", "", "", "")} } Field { label: t("city"), {text("city", "3100 Kairouan", "", "")} }
                        Field { label: t("email"), {text("email", "", "", "ltr")} } Field { label: t("phone"), {text("phone", "", "", "ltr")} }
                        Field { label: t("bankName"), {text("bank", "", "", "")} } Field { label: "IBAN", {text("iban", "TN59 …", mono, "ltr")} }
                    }
                }
                div {
                    p { class: "kicker mb-3", {t("numbering")} }
                    div { class: "grid grid-cols-4 gap-4",
                        Field { label: t("prefix"), hint: "{{YYYY}}", class: "col-span-2", {text("prefix", "FAC-{YYYY}-", mono, "ltr")} }
                        Field { label: t("nextNumber"), {number("next_number")} } Field { label: t("digits"), {number("pad")} }
                        Field { label: t("currency"), {text("currency", "DT", "", "")} } Field { label: t("decimals"), {number("decimals")} }
                        Field { label: t("defaultTva"), {number("tva")} }
                        Field { label: t("accentColor"), {text("accent", "#111111", mono, "ltr")} }
                    }
                    div { class: "flex gap-2 mt-3 justify-end", for c in ACCENTS { button { key: "{c}", r#type: "button", onclick: move |_| form.set("accent", c), class: "w-7 h-7 rounded-lg", class: if c == accent { "ring-2 ring-brand ring-offset-2 ring-offset-card" }, style: "background:{c}" } } }
                    div { class: "grid grid-cols-2 gap-4 mt-4",
                        Field { label: t("invoiceLanguage"), Segmented { grow: true, class: "w-full", value: if form.text("language") == "en" { "en" } else { "fr" }, onchange: move |v: String| form.set("language", v), options: vec![opt("fr", "Français"), opt("en", "English")] } }
                        Field { label: t("footerNote"), Input { form, name: "footer_note", placeholder: t("footerNotePh") } }
                    }
                }
            }
        }
    }
}
