//! Money: what came in, what is expected, and every payment.
use chrono::{Datelike, Days, Months, NaiveDate};
use dioxus_native::prelude::*;

use super::collection::*;
use super::ctx::*;
use super::fmt;
use super::kit::*;
use super::projects::has_text;
use super::tasks::project_choices;
use crate::store;
use crate::value::{Get, Row};
use crate::{row, tr};

const STATUSES: [&str; 3] = ["Received", "Pending", "Overdue"];

pub fn delete_payment(p: &R) {
    let id = p.id();
    ask_delete(t("deletePayment"), format!("{} · {}", fmt::money(p.n("amount")), p.s("project_title")), move || if write(|db| store::money::delete(db, id)).is_some() { toast(t("deleted")) });
}

/// The income of the last 30 days, 12 weeks (from Monday) or 12 months.
fn series(received: &[(NaiveDate, f64)], period: &str) -> Vec<(String, f64)> {
    let today = fmt::today();
    let starts: Vec<NaiveDate> = match period {
        "day" => (0..30).rev().map(|i| today - Days::new(i)).collect(),
        "week" => { let monday = today - Days::new(u64::from(today.weekday().num_days_from_monday())); (0..12).rev().map(|i| monday - Days::new(i * 7)).collect() }
        _ => { let first = today - Days::new(u64::from(today.day0())); (0..12).rev().map(|i| first - Months::new(i)).collect() }
    };
    starts.iter().map(|&from| {
        let to = match period { "day" => from + Days::new(1), "week" => from + Days::new(7), _ => from + Months::new(1) };
        let label = if matches!(period, "day" | "week") { fmt::date_short(&fmt::iso(from)) } else { fmt::month_name(from.month(), false).to_owned() };
        (label, received.iter().filter(|(d, _)| (from..to).contains(d)).map(|x| x.1).sum())
    }).collect()
}

/// The parts of a sum as a ring with small gaps, that closes when it appears. A part: (the name of its colour, its value)
#[component]
fn Ring(parts: Vec<(&'static str, f64)>) -> Element {
    let shown = use_run(&(), 700);
    let whole: f64 = parts.iter().map(|x| x.1).sum();
    let mut from = 0.0;
    let mut ring = parts.iter().map(|(color, v)| {
        let to = from + v / whole * 100.0 * shown;
        let end = if parts.len() > 1 { (to - 1.4).max(from) } else { to };
        let s = format!("rgb(var(--{color})) {from}% {end}%, rgb(var(--card)) {end}% {to}%, ");
        from = to;
        s
    }).collect::<String>();
    ring.push_str(&format!("rgb(var(--card)) {from}% 100%"));
    rsx! { div { class: "w-[104px] h-[104px] shrink-0 rounded-full grid place-items-center", style: "background-image:conic-gradient({ring})", div { class: "w-[72px] h-[72px] rounded-full bg-card" } } }
}

/// The distance between the lines of a chart: 4 steps that reach the highest value.
fn step(max: f64) -> f64 {
    if max <= 0.0 { return 1.0; }
    let rough = max / 4.0;
    let digits = rough.log10().floor() + 1.0;
    let (unit, scale) = (10f64.powf(digits), if digits == 1.0 { 0.1 } else { 0.05 });
    // rounded: 0.15 × 10000 is not exactly 1500 for a computer
    ((rough / unit / scale - 1e-9).ceil() * scale * unit * 1e4).round() / 1e4
}

#[component]
fn Chart(data: Vec<(String, f64)>, days: bool) -> Element {
    let mut on = use_signal(|| None::<usize>);
    let gap = step(data.iter().map(|x| x.1).fold(0.0, f64::max));
    let last = data.len() - 1;
    let tip = on().and_then(|i| data.get(i).cloned().map(|d| (i, d)));
    let n = data.len();
    rsx! {
        div { class: "relative h-[280px] text-[11px] text-ink-3", dir: "ltr",
            for i in 0..5 {
                span { key: "t{i}", class: "absolute text-right", style: "left:0;width:52px;top:{i * 60 + 1}px", {fmt::money_short(gap * f64::from(4 - i))} }
                div { class: "absolute border-t border-dashed border-line", style: "left:60px;right:4px;top:{i * 60 + 8}px" }
            }
            div { class: "absolute flex", style: "left:60px;right:4px;top:8px;height:240px",
                for (i, (_, v)) in data.iter().enumerate() {
                    div { key: "{i}", class: "flex-1 h-full flex flex-col justify-end items-center rounded-xl", style: "padding:0 {100 / (n * 6)}%", class: if on() == Some(i) { "bg-brand-soft/70" }, onpointerenter: move |_| on.set(Some(i)), onpointerleave: move |_| on.set(None),
                        div { class: "grow-in w-full max-w-[44px]", class: if days { "rounded-t-md" } else { "rounded-t-[10px] rounded-b" }, class: "bg-gradient-to-b from-brand-2 to-brand",
                            style: format!("height:{}px;opacity:{}", v / (gap * 4.0) * 240.0, if i == last { 1.0 } else { 0.55 + i as f64 / last as f64 * 0.35 }) }
                    }
                }
            }
            div { class: "absolute flex font-semibold", style: "left:60px;right:4px;top:256px",
                for (i, (label, _)) in data.iter().enumerate() { span { key: "{i}", class: "flex-1 flex justify-center whitespace-nowrap", style: "width:0", if !days || i % 5 == 0 { "{label}" } } }
            }
            if let Some((i, (label, value))) = tip {
                div { class: "absolute z-10 glass rounded-xl shadow-pop ring-1 ring-line/60 px-3.5 py-2.5 pointer-events-none whitespace-nowrap", style: if i * 2 < n { format!("top:20px;left:calc(60px + {}%)", (i + 1) * 92 / n) } else { format!("top:20px;right:{}%", (n - i) * 94 / n) },
                    p { class: "text-[11px] text-ink-3 font-semibold", "{label}" } p { class: "font-display font-extrabold text-ink text-base", {fmt::money(value)} }
                }
            }
        }
    }
}

#[component]
pub fn Finance() -> Element {
    let mut search = use_signal(String::new);
    let mut status = use_signal(String::new);
    let period = use_kept("os-finance-period", "month");
    let stats = read(store::money::stats);
    let (payments, projects, clients) = (payments(), projects(), clients());
    let received: Vec<(NaiveDate, f64)> = payments.iter().filter(|p| p.s("status") == "Received").filter_map(|p| Some((fmt::parse_date(p.s("payment_date"))?, p.n("amount")))).collect();
    let by = period.text();
    let data = series(&received, &by);
    let months = series(&received, "month");
    let (this, before) = (months[11].1, months[10].1);
    let (total, current): (f64, f64) = (data.iter().map(|x| x.1).sum(), data.last().map_or(0.0, |x| x.1));
    let portfolio: f64 = projects.iter().map(|p| p.n("price")).sum();
    let count = |s: &str| payments.iter().filter(|p| p.s("status") == s).count();
    let income = stats.n("totalIncome");
    let trend = if before > 0.0 { let g = ((this - before) / before * 100.0).round(); tr!("vsLastMonth", n = format!("{}{g}", if g > 0.0 { "+" } else { "" })) } else { tr!("thisMonthV", v = fmt::money(this)) };

    let mut types: Vec<(String, f64)> = vec![];
    for p in payments.iter().filter(|p| p.s("status") == "Received") {
        let kind = find(&projects, p.i("project_id")).map(|x| x.s("type").to_owned()).filter(|x| !x.is_empty()).unwrap_or_else(|| t("other"));
        match types.iter_mut().find(|x| x.0 == kind) { Some(x) => x.1 += p.n("amount"), None => types.push((kind, p.n("amount"))) }
    }
    types.sort_by(|a, b| b.1.total_cmp(&a.1));
    let all_types = types.iter().map(|x| x.1).sum::<f64>().max(1.0);
    let parts: Vec<(&str, f64, &str, &str)> = [("Received", income, "ok", "bg-ok"), ("Pending", stats.n("pendingPayments"), "warn", "bg-warn"), ("Overdue", stats.n("overduePayments"), "bad", "bg-bad")].into_iter().filter(|x| x.1 > 0.0).collect();
    let best = children(&stats, "revenueByClient");
    let top = best.first().map_or(1.0, |c| c.n("total_revenue"));

    let (q, st) = (search.read().to_lowercase(), status());
    let visible: Vec<R> = payments.iter().filter(|p| (st.is_empty() || p.s("status") == st) && has_text(p, &["client_name", "project_title", "notes", "company_name"], &q)).cloned().collect();
    let shown = use_more(visible.len(), 60, format!("{q}|{st}"));
    let (range, now) = match by.as_str() { "day" => ("last30Days", "today"), "week" => ("last12Weeks", "thisWeek"), _ => ("last12Months", "thisMonth") };
    let columns = "grid grid-cols-[minmax(0,2.4fr)_minmax(0,1fr)_minmax(0,1fr)_minmax(0,1fr)_80px] items-center";
    rsx! {
        Page {
            PageHeader { eyebrow: t("financialPerformance"), title: t("financeOverview"), subtitle: t("financeSub"),
                actions: rsx! { button { class: "btn btn-primary h-11", onclick: move |_| create("payment"), Icon { n: "plus", s: 18.0 } {t("recordPayment")} } } }
            div { class: "grid grid-cols-2 xl:grid-cols-4 gap-5",
                Stat { icon: "wallet", tone: "ok", label: t("totalIncome"), value: fmt::money(income.round()), sub: trend }
                Stat { icon: "hourglass", tone: "warn", label: t("pendingPayments"), value: fmt::money(stats.n("pendingPayments").round()), sub: tr!("nPayments", n = count("Pending")) }
                Stat { icon: "trending-up", hero: true, label: t("portfolioValue"), value: fmt::money(portfolio.round()), sub: tr!("collectedPct", n = if portfolio > 0.0 { (income / portfolio * 100.0).round() } else { 0.0 }) }
                Stat { icon: "alert-triangle", tone: "bad", label: t("overduePayments"), value: fmt::money(stats.n("overduePayments").round()), sub: tr!("nPayments", n = count("Overdue")) }
            }
            div { class: "grid xl:grid-cols-[minmax(0,1.7fr)_minmax(0,1fr)] gap-6 mt-8",
                div { class: "rounded-[32px] bg-soft/80 dark:bg-card p-7",
                    div { class: "flex items-center justify-between mb-6",
                        div { h3 { class: "font-display text-xl font-extrabold tracking-tight text-ink", {t("revenueTrends")} } p { class: "text-xs text-ink-3 mt-0.5", {t(range)} " · " {fmt::money(total)} } }
                        div { class: "flex items-center gap-4",
                            Segmented { value: by.clone(), onchange: move |v: String| period.set(v), options: vec![opt("day", t("byDay")), opt("week", t("byWeek")), opt("month", t("byMonth"))] }
                            div { class: "text-end", p { class: "kicker", {t(now)} } p { class: "font-display font-extrabold text-ink text-lg", {fmt::money(current)} } }
                        }
                    }
                    // another period is another chart, whose bars grow again
                    for by in [by.clone()] { Chart { key: "{by}", data: data.clone(), days: by == "day" } }
                }
                div { class: "surface p-7 flex flex-col",
                    h3 { class: "font-display text-xl font-extrabold tracking-tight text-ink", {t("byServiceType")} }
                    div { class: "space-y-4 mt-6 flex-1",
                        if types.is_empty() { p { class: "text-sm text-ink-3", {t("noIncomeYet")} } }
                        for ((name, v), bar) in types.into_iter().zip(["bg-brand", "bg-brand-2", "bg-violet", "bg-cyan", "bg-ink-3"]) {
                            {
                                let pct = (v / all_types * 100.0).round();
                                rsx! { div { key: "{name}", div { class: "flex justify-between text-sm mb-1.5", span { class: "text-ink font-medium truncate", "{name}" } span { class: "text-ink-2 font-semibold", "{pct}%" } } Progress { value: pct, height: "h-2", bar } } }
                            }
                        }
                    }
                    if !parts.is_empty() {
                        div { class: "flex items-center gap-5 mt-6 pt-6 border-t border-line/60",
                            Ring { parts: parts.iter().map(|x| (x.2, x.1)).collect::<Vec<_>>() }
                            div { class: "space-y-2 flex-1 min-w-0", for (name, v, _, dot) in parts { div { key: "{name}", class: "flex items-center gap-2 text-[13px]", span { class: "w-2.5 h-2.5 rounded-full {dot}" } span { class: "text-ink-2 flex-1", {t(name)} } span { class: "font-bold text-ink", {fmt::money_short(v)} } } } }
                        }
                    }
                }
            }
            if !best.is_empty() {
                div { class: "mt-8 surface p-7",
                    h3 { class: "font-display text-xl font-extrabold tracking-tight text-ink mb-5", {t("topClients")} }
                    div { class: "grid grid-cols-3 xl:grid-cols-5 gap-4",
                        for (i, c) in best.into_iter().take(5).enumerate() {
                            div { key: "{c.id()}", class: "item-in p-4 rounded-2xl bg-soft relative overflow-hidden",
                                span { class: "absolute top-3 end-4 font-display text-3xl font-extrabold text-ink/5", "#{i + 1}" }
                                ClientAvatar { row: find(&clients, c.id()).unwrap_or(c.clone()), size: 40.0, rounded: "rounded-xl" }
                                p { class: "font-semibold text-sm text-ink mt-3 truncate", {c.s("full_name").to_owned()} }
                                p { class: "font-display text-lg font-extrabold text-brand-ink", {fmt::money(c.n("total_revenue"))} }
                                Progress { value: c.n("total_revenue") / top * 100.0, height: "h-1", class: "mt-2" }
                            }
                        }
                    }
                }
            }
            div { class: "mt-8 surface p-7",
                div { class: "flex items-center justify-between gap-4 mb-5",
                    div { h3 { class: "font-display text-xl font-extrabold tracking-tight text-ink", {t("paymentHistory")} } p { class: "text-xs text-ink-3 mt-0.5", {t("paymentHistorySub")} } }
                    div { class: "flex items-center gap-3",
                        FilterChips { all: t("all"), total: payments.len(), value: st, onchange: move |v| status.set(v), options: STATUSES.iter().map(|s| Opt { count: Some(count(s)), ..opt(*s, t(s)) }).collect::<Vec<_>>() }
                        SearchInput { value: search(), onchange: move |v| search.set(v), placeholder: t("searchPayments"), class: "w-64" }
                    }
                }
                if visible.is_empty() {
                    if payments.is_empty() { Empty { icon: "receipt-text", title: t("noPaymentsYet"), text: t("noPaymentsText"), class: "bg-transparent", action: rsx! { button { class: "btn btn-primary", onclick: move |_| create("payment"), Icon { n: "hand-coins" } {t("recordPayment")} } } } }
                    else { Empty { icon: "receipt-text", title: t("noMatches"), class: "bg-transparent" } }
                } else {
                    div { class: "text-sm -mx-2",
                        div { class: columns, for h in ["client", "date", "amount", "status"] { span { key: "{h}", class: "kicker font-semibold pb-3 px-2 text-start", {t(h)} } } }
                        for p in visible.into_iter().take(shown) {
                            {
                                let client = find(&clients, p.i("client_id")).unwrap_or(p.clone());
                                let (m, e, d) = (p.clone(), p.clone(), p.clone());
                                rsx! {
                                    div { key: "{p.id()}", class: "group border-t border-line/50 hover:bg-soft/70 transition-colors {columns}",
                                        oncontextmenu: move |ev| { let (e, d) = (m.clone(), m.clone()); menu(&ev, vec![Item::Header(format!("{} · {}", fmt::money(m.n("amount")), m.s("project_title"))), item("pencil", t("edit"), move || edit("payment", &e)), Item::Sep, item_danger("trash-2", t("delete"), move || delete_payment(&d))]) },
                                        div { class: "px-2 py-3.5 flex items-center gap-3 min-w-0", ClientAvatar { row: client, size: 38.0, rounded: "rounded-xl" }
                                            div { class: "min-w-0", p { class: "font-semibold text-ink truncate", {p.s("client_name").to_owned()} } p { class: "text-xs text-ink-3 truncate", {p.s("project_title").to_owned()} if p.b("notes") { " · " {p.s("notes").to_owned()} } } } }
                                        span { class: "px-2 text-ink-2", {fmt::date(p.s("payment_date"))} }
                                        span { class: "px-2 font-display font-extrabold text-ink", {fmt::money(p.n("amount"))} }
                                        span { class: "px-2", StatusBadge { value: p.s("status") } }
                                        div { class: "px-2 flex justify-end opacity-0 group-hover:opacity-100 transition-opacity", Act { n: "pencil", size: 32.0, onclick: move |()| edit("payment", &e) } Act { n: "trash-2", size: 32.0, danger: true, onclick: move |()| delete_payment(&d) } }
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

/// The window to add or edit a payment.
#[component]
pub fn PaymentEditor(item: Option<R>, preset: Row) -> Element {
    let id = item.as_ref().map(|p| p.id());
    let mut problem = use_signal(String::new);
    let form = use_form(|| {
        let mut f = row! { "project_id": "", "amount": "", "status": "Received", "payment_date": fmt::iso(fmt::today()), "notes": "" };
        f.extend(preset.clone());
        if let Some(p) = &item {
            for (k, v) in f.iter_mut() { *v = p.v(k).clone() }
            f.insert("payment_date".into(), fmt::parse_date(p.s("payment_date")).map(fmt::iso).unwrap_or_default().into());
        }
        f
    });
    let close = |()| close_editor();
    let project = find(&projects(), form.text("project_id").parse().unwrap_or(0));
    let save = move |()| {
        let mut data = form.all();
        let Ok(project) = form.text("project_id").parse::<i64>() else { return problem.set(t("pickProject")) };
        if data.n("amount") <= 0.0 { return problem.set(t("amountRequired")); }
        data.insert("project_id".into(), project.into());
        data.insert("amount".into(), crate::value::number(data.n("amount")));
        if !data.b("payment_date") { data.insert("payment_date".into(), serde_json::Value::Null); }
        match with_session(|s| s.write(|db| match id { Some(id) => store::money::edit(db, id, &data), None => store::money::create(db, &data).map(|_| ()) })) {
            Ok(()) => { bump(); toast(t("paymentSaved")); close_editor(); }
            Err(e) => problem.set(e.0),
        }
    };
    rsx! {
        Modal { size: "sm", icon: "hand-coins", title: t(if id.is_some() { "editPayment" } else { "recordPayment" }), subtitle: t("paymentSub"), onclose: close, footer: rsx! { SaveButtons { label: t("save"), oncancel: close, onsave: save } },
            div { class: "space-y-5 pt-2",
                Field { label: format!("{} *", t("project")), if id.is_some() { div { class: "field flex items-center text-ink-2", {project.as_ref().map(|p| p.s("title").to_owned()).unwrap_or_default()} } } else { Select { value: form.text("project_id"), choices: project_choices(true), placeholder: t("selectProject"), onchange: move |v: String| form.set("project_id", v) } } }
                Field { label: format!("{} *", t("amount")), hint: project.as_ref().map_or(String::new(), |p| format!("{}: {}", t("projectPrice"), fmt::money(p.n("price")))), Input { form, name: "amount", number: true, focus: true, class: "text-xl font-display font-bold", placeholder: "0", onenter: save } }
                Field { label: t("status"), Segmented { grow: true, class: "w-full", value: form.text("status"), onchange: move |v: String| form.set("status", v), options: STATUSES.iter().map(|s| opt(*s, t(s))).collect::<Vec<_>>() } }
                Field { label: t("date"), DateInput { form, name: "payment_date" } }
                Field { label: t("notes"), Input { form, name: "notes", placeholder: t("paymentNotesPh") } }
                Problem { text: problem() }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn lines_of_a_chart_are_round() {
        for (max, expected) in [(0.0, 1.0), (4.0, 1.0), (1234.0, 350.0), (10000.0, 2500.0), (90.0, 25.0)] {
            assert!((super::step(max) - expected).abs() < 1e-6, "{max}: {}", super::step(max));
        }
    }
}
