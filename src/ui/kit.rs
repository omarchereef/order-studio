//! The building blocks of every screen.
use std::collections::HashMap;
use std::sync::LazyLock;

use dioxus_native::prelude::*;

use super::ctx::*;
use super::fmt;
use crate::tr;
use crate::value::{Get, Row};

/* ── Icons (Lucide) ─────────────────────────────────── */

static ICONS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| include_str!("../../assets/icons.txt").lines().filter_map(|l| l.split_once('\t')).collect());

/// The shapes of an icon, on a square of 24.
pub fn icon_shapes(n: &str) -> &'static str {
    let shapes = ICONS.get(n).copied().unwrap_or_default();
    debug_assert!(n.is_empty() || !shapes.is_empty(), "no icon called {n}");
    shapes
}

#[component]
pub fn Icon(#[props(into)] n: String, #[props(default = 16.0)] s: f64, #[props(default, into)] class: String, #[props(default = 2.0)] w: f64, #[props(default)] fill: bool) -> Element {
    let shapes = icon_shapes(&n);
    rsx! {
        svg {
            class, width: "{s}", height: "{s}", view_box: "0 0 24 24", fill: if fill { "currentColor" } else { "none" },
            stroke: "currentColor", stroke_width: "{w}", stroke_linecap: "round", stroke_linejoin: "round",
            dangerous_inner_html: "{shapes}",
        }
    }
}

/* ── Colours of statuses and priorities ─────────────── */

pub fn tone_of(value: &str) -> &'static str {
    match value {
        "Active" | "Received" | "Delivered" | "Published" => "ok",
        "Completed" | "Low" => "info",
        "Postponed" | "Pending" | "Medium" => "warn",
        "Canceled" | "Lost" | "Overdue" | "High" => "bad",
        "Potential" => "violet",
        "Archived" => "cyan",
        _ => "mute",
    }
}
pub fn dot(tone: &str) -> &'static str {
    match tone {
        "ok" => "bg-ok",
        "info" => "bg-info",
        "warn" => "bg-warn",
        "bad" => "bg-bad",
        "violet" => "bg-violet",
        "cyan" => "bg-cyan",
        "brand" => "bg-brand",
        _ => "bg-ink-3",
    }
}
pub fn pill(tone: &str) -> &'static str {
    match tone {
        "ok" => "bg-ok/10 text-ok",
        "info" => "bg-info/10 text-info",
        "warn" => "bg-warn/15 text-warn",
        "bad" => "bg-bad/10 text-bad",
        "violet" => "bg-violet/10 text-violet",
        "cyan" => "bg-cyan/10 text-cyan",
        "brand" => "bg-brand/10 text-brand-ink",
        _ => "bg-ink-3/15 text-ink-2",
    }
}

/* ── Page ───────────────────────────────────────────── */

#[component]
pub fn Page(#[props(default, into)] class: String, children: Element) -> Element {
    rsx! { div { class: "page-in max-w-[1400px] mx-auto px-5 sm:px-8 lg:px-10 pt-6 pb-24 {class}", {children} } }
}

#[component]
pub fn PageHeader(#[props(default, into)] eyebrow: String, #[props(into)] title: String, #[props(default, into)] accent: String, #[props(default, into)] subtitle: String, actions: Option<Element>) -> Element {
    rsx! {
        div { class: "flex flex-col lg:flex-row lg:items-end justify-between gap-6 mb-8",
            div { class: "min-w-0",
                if !eyebrow.is_empty() { p { class: "eyebrow mb-3", "{eyebrow}" } }
                h1 { class: "font-display text-[2.6rem] sm:text-5xl font-extrabold tracking-[-0.045em] leading-[1.02] text-ink text-balance", "{title}" if !accent.is_empty() { " " span { class: "text-brand/35 dark:text-brand-2/60", "{accent}" } } }
                if !subtitle.is_empty() { p { class: "mt-3 text-[15px] text-ink-2 max-w-xl leading-relaxed", "{subtitle}" } }
            }
            if let Some(a) = actions { div { class: "flex flex-wrap items-center gap-3 shrink-0", {a} } }
        }
    }
}

/// Something that leads to another screen.
#[component]
pub fn Link(#[props(into)] to: String, #[props(default, into)] class: String, #[props(default, into)] title: String, children: Element) -> Element {
    rsx! { div { class: "cursor-pointer {class}", title, onclick: move |e| { e.stop_propagation(); go(to.clone()); }, {children} } }
}

/* ── Badges ─────────────────────────────────────────── */

#[component]
pub fn StatusBadge(#[props(into)] value: String, #[props(default, into)] label: String, #[props(default, into)] class: String, #[props(default)] big: bool) -> Element {
    let tone = tone_of(&value);
    let label = if label.is_empty() { t(&value) } else { label };
    rsx! {
        span { class: "inline-flex items-center gap-1.5 rounded-full font-bold uppercase tracking-[0.08em] whitespace-nowrap {pill(tone)} {class}",
            class: if big { "h-7 px-3 text-[11px]" } else { "h-6 px-2.5 text-[10px]" },
            span { class: "w-1.5 h-1.5 rounded-full {dot(tone)}" }
            "{label}"
        }
    }
}

#[component]
pub fn Tag(#[props(default = "mute".to_owned(), into)] tone: String, #[props(default, into)] class: String, children: Element) -> Element {
    rsx! { span { class: "inline-flex items-center gap-1 h-6 px-2.5 rounded-md text-[10px] font-bold uppercase tracking-[0.1em] {pill(&tone)} {class}", {children} } }
}

/// "Due in 3 days", "2 days late"…
#[component]
pub fn Due(#[props(into)] date: String, #[props(default)] done: bool) -> Element {
    let (class, text) = match fmt::days_until(&date) {
        None => ("text-ink-3", t("noDeadline")),
        Some(_) if done => ("text-ink-2", fmt::date_short(&date)),
        Some(d) if d < 0 => ("text-bad font-semibold", tr!("overdueBy", n = -d)),
        Some(0) => ("text-warn font-semibold", t("dueToday")),
        Some(d) if d <= 7 => ("text-ink font-semibold", tr!("dueIn", n = d)),
        Some(_) => ("text-ink-2", fmt::date_short(&date)),
    };
    rsx! { span { class, "{text}" } }
}

/// The priority of a row, Medium when it has none.
pub fn priority(r: &Row) -> &str {
    Some(r.s("priority")).filter(|p| !p.is_empty()).unwrap_or("Medium")
}
#[component]
pub fn PriorityTag(value: String, #[props(default, into)] class: String) -> Element {
    rsx! { Tag { tone: tone_of(&value), class, {t(&value.to_lowercase())} } }
}

/// A small button with only an icon, for the actions of a card.
#[component]
pub fn Act(#[props(into)] n: String, #[props(default, into)] title: String, #[props(default)] danger: bool, #[props(default = 28.0)] size: f64, onclick: EventHandler<()>) -> Element {
    rsx! {
        button { r#type: "button", title, class: "rounded-lg grid place-items-center text-ink-3 transition-colors", class: if danger { "hover:text-bad hover:bg-bad/10" } else { "hover:text-brand-ink hover:bg-brand-soft" },
            style: "width:{size}px;height:{size}px", onpointerdown: move |e| e.stop_propagation(), onclick: move |e| { e.stop_propagation(); onclick.call(()); }, Icon { n, s: (size * 0.47).round() } }
    }
}

/// A line that says what is wrong in a form.
#[component]
pub fn Problem(text: String) -> Element {
    rsx! { if !text.is_empty() { div { class: "fade-in flex items-center gap-2 p-3 rounded-xl bg-bad/10 text-bad text-sm font-medium", Icon { n: "alert-circle" } "{text}" } } }
}

/// The buttons at the bottom of a window: Cancel and Save.
#[component]
pub fn SaveButtons(#[props(into)] label: String, oncancel: EventHandler<()>, onsave: EventHandler<()>) -> Element {
    rsx! {
        button { r#type: "button", class: "btn btn-soft", onclick: move |_| oncancel.call(()), {t("cancel")} }
        button { r#type: "button", class: "btn btn-primary min-w-[130px]", onclick: move |_| onsave.call(()), Icon { n: "save" } "{label}" }
    }
}

/// "< Projects" at the top of a page.
#[component]
pub fn BackLink(#[props(into)] label: String, #[props(default, into)] to: String) -> Element {
    rsx! {
        button { class: "inline-flex items-center gap-2 text-sm font-semibold text-ink-3 hover:text-brand-ink transition-colors mb-6 group", onclick: move |_| if to.is_empty() { back() } else { go(to.clone()) },
            Icon { n: "arrow-left", class: "transition-transform group-hover:-translate-x-1 rtl:-scale-x-100" } "{label}"
        }
    }
}

/* ── Pictures ───────────────────────────────────────── */

/// Address of a picture of the data folder, made smaller to fit `width` pixels.
pub fn asset(url: &str, width: u32) -> String {
    // a picture chosen on this computer and not saved yet
    if std::path::Path::new(url).is_absolute() && !url.starts_with("/uploads") {
        return blitz_traits::net::Url::from_file_path(url).map(|u| format!("{u}?w={width}")).unwrap_or_default();
    }
    if url.contains("://") { url.to_owned() } else { format!("os://data/{}?w={width}", url.trim_start_matches('/')) }
}

/// A picture of the data folder.
#[component]
pub fn Picture(#[props(into)] url: String, width: u32, #[props(default, into)] class: String) -> Element {
    rsx! { img { src: asset(&url, width), class } }
}

const TINTS: [&str; 6] = [
    "from-indigo-500 to-violet-500", "from-sky-500 to-indigo-500", "from-fuchsia-500 to-purple-600", "from-emerald-500 to-teal-500",
    "from-amber-500 to-orange-500", "from-rose-500 to-pink-500",
];
/// What a client can show instead of a photo, with the Lucide icon of each
pub const AVATAR_ICONS: [(&str, &str); 12] = [
    ("user", "user"), ("briefcase", "briefcase"), ("building", "building-2"), ("store", "store"), ("palette", "palette"), ("camera", "camera"),
    ("clapperboard", "clapperboard"), ("rocket", "rocket"), ("star", "star"), ("heart", "heart"), ("crown", "crown"), ("globe", "globe"),
];

/// A photo, an icon, or initials. `icon`: "" shows a person, "initials" shows letters.
#[component]
pub fn Avatar(
    #[props(default, into)] src: String, #[props(into)] name: String, #[props(default = 40.0)] size: f64, #[props(default = "rounded-full".to_owned(), into)] rounded: String,
    #[props(default, into)] class: String, #[props(default)] ring: bool, #[props(default = "initials".to_owned(), into)] icon: String,
) -> Element {
    let ring = if ring { "ring-2 ring-card" } else { "" };
    if !src.is_empty() {
        let src = asset(&src, (size * 2.0) as u32);
        return rsx! { img { src, class: "object-cover shrink-0 bg-raised {rounded} {ring} {class}", style: "width:{size}px;height:{size}px" } };
    }
    let tint = TINTS[name.encode_utf16().map(usize::from).sum::<usize>() % TINTS.len()];
    let icon = (icon != "initials").then(|| AVATAR_ICONS.iter().find(|(k, _)| *k == icon).map_or("user", |(_, i)| i));
    rsx! {
        div { class: "shrink-0 grid place-items-center font-display font-bold text-white bg-gradient-to-br {tint} {rounded} {ring} {class}",
            style: "width:{size}px;height:{size}px;font-size:{(size * 0.36).max(10.0)}px",
            if let Some(n) = icon { Icon { n, s: (size * 0.5).round(), w: 2.1 } } else { "{fmt::initials(&name)}" }
        }
    }
}
/// The avatar of a client row, or of a row that carries `client_name`, `client_photo_url`…
#[component]
pub fn ClientAvatar(row: R, #[props(default = 40.0)] size: f64, #[props(default = "rounded-full".to_owned(), into)] rounded: String, #[props(default)] ring: bool, #[props(default, into)] class: String) -> Element {
    let p = if row.contains_key("full_name") { "" } else { "client_" };
    let (photo, icon) = (row.s(&format!("{p}photo_url")), row.s(&format!("{p}avatar_icon")));
    let name = if p.is_empty() { row.s("full_name") } else { row.s("client_name") };
    rsx! { Avatar { src: photo, name, size, rounded, ring, class, icon: if icon.is_empty() { "user" } else { icon } } }
}

/* ── Things that move ───────────────────────────────── */

/// Goes from 0 to 1 in `ms`, fast at first, when the component appears and each time `of` changes.
/// It moves 30 times a second: enough for the eye, and half the work of the screen's 60.
pub fn use_run<T: PartialEq + Clone + 'static>(of: &T, ms: u64) -> f64 {
    let mut at = use_signal(|| 0.0);
    let mut seen = use_hook(|| CopyValue::new(None::<T>));
    let mut task = use_hook(|| CopyValue::new(None::<dioxus_native::prelude::dioxus_vdom::Task>));
    let now = at();
    if seen.peek().as_ref() == Some(of) { return now; }
    seen.set(Some(of.clone()));
    let run = spawn(async move {
        at.set(0.0);
        // the first picture of a screen takes longer than the others: wait for it
        sleep(100).await;
        // a slow picture does not make it jump
        let (mut last, mut t) = (std::time::Instant::now(), 0.0);
        loop {
            t = (t + last.elapsed().as_secs_f64().min(0.05) * 1000.0 / ms as f64).min(1.0);
            last = std::time::Instant::now();
            at.set(1.0 - (1.0 - t).powi(3));
            if t >= 1.0 { break; }
            sleep(33).await;
        }
    });
    if let Some(old) = task.replace(Some(run)) { old.cancel(); }
    0.0
}

/// Where the number in a text is, and the number: "$1,250.50" → (1..9, 1250.5)
fn number_in(text: &str) -> Option<(std::ops::Range<usize>, f64)> {
    let digit = |c: char| c.is_ascii_digit();
    let (from, to) = (text.find(digit)?, text.rfind(digit)? + 1);
    let from = if text[..from].ends_with('-') { from - 1 } else { from };
    Some((from..to, text[from..to].replace(',', "").parse().ok()?))
}

/// A text with a number that counts up to its value, and from the old value to a new one.
#[component]
pub fn Count(#[props(into)] text: String) -> Element {
    let mut from = use_hook(|| CopyValue::new(0.0));
    let mut shown = use_hook(|| CopyValue::new((String::new(), 0.0)));
    let k = use_run(&text, 700);
    let Some((place, to)) = number_in(&text) else { return rsx! { "{text}" } };
    if shown.peek().0 != text { let at = shown.peek().1; from.set(at); }
    let now = *from.peek() + (to - *from.peek()) * k;
    shown.set((text.clone(), now));
    if k >= 1.0 { return rsx! { "{text}" }; }
    rsx! { "{text[..place.start].to_owned()}{fmt::grouped(now.round(), 0)}{text[place.end..].to_owned()}" }
}

/// Keeps something on screen for a moment after it is closed, so that it can fade out: (is there, is leaving)
pub fn use_leave(open: bool, ms: u64) -> (bool, bool) {
    let mut gone = use_signal(|| true);
    use_effect(use_reactive!(|open| {
        if open { gone.set(false); } else if !*gone.peek() { spawn(async move { sleep(ms).await; gone.set(true); }); }
    }));
    (open || !gone(), !open)
}

/// Marks the windows opened by `edit` and `create`, which `close_editor` closes.
#[derive(Clone, Copy)]
pub struct InEditor;

/// For a window that is there until `onclose`: whether it is leaving, and what starts that.
fn use_closing(onclose: EventHandler<()>) -> (bool, Callback<()>) {
    let editor = use_hook(|| try_consume_context::<InEditor>().is_some());
    let mut leaving = use_signal(|| false);
    let close = use_callback(move |()| {
        if editor { return onclose.call(()); }
        if leaving.replace(true) { return; }
        spawn(async move { sleep(LEAVE).await; onclose.call(()); });
    });
    (leaving() || (editor && EDITOR_LEAVES()), close)
}

/// The light behind the chosen one of a row of buttons, that slides from one to the next.
#[derive(Clone, Copy, PartialEq)]
pub struct Slider {
    pub frame: Signal<Option<std::rc::Rc<MountedData>>>,
    pub buttons: Signal<HashMap<String, std::rc::Rc<MountedData>>>,
    /// left, top, width, height in the frame, once it is known
    pub at: Signal<Option<(f64, f64, f64, f64)>>,
    pub measure: Callback<()>,
}
pub fn use_slider(value: &str) -> Slider {
    let frame = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let buttons = use_signal(HashMap::<String, std::rc::Rc<MountedData>>::new);
    let mut at = use_signal(|| None);
    let value = value.to_owned();
    let measure = use_callback({ let value = value.clone(); move |()| {
        let (Some(f), Some(b)) = (frame.peek().clone(), buttons.peek().get(&value).cloned()) else { return at.set(None) };
        spawn(async move {
            let (Ok(f), Ok(b), scrolled) = (f.get_client_rect().await, b.get_client_rect().await, f.get_scroll_offset().await.map_or(0.0, |s| s.x)) else { return };
            if b.size.width < 1.0 { return; }
            let place = Some((b.origin.x - f.origin.x + scrolled, b.origin.y - f.origin.y, b.size.width, b.size.height));
            if *at.peek() != place { at.set(place); }
        });
    } });
    use_effect(use_reactive!(|value| { let _ = value; measure.call(()); }));
    Slider { frame, buttons, at, measure }
}
#[component]
pub fn Light(slider: Slider, class: &'static str) -> Element {
    let Some((x, y, w, h)) = (slider.at)() else { return VNode::empty() };
    rsx! { div { class: "absolute left-0 top-0 bg-card shadow-soft pointer-events-none transition-[transform,width] duration-300 ease-[cubic-bezier(.22,1,.36,1)] {class}", style: "transform:translate({x}px,{y}px);width:{w}px;height:{h}px" } }
}

/* ── Progress ───────────────────────────────────────── */

#[component]
pub fn Progress(value: f64, #[props(default, into)] class: String, #[props(default, into)] bar: String, #[props(default = "h-1.5".to_owned(), into)] height: String) -> Element {
    let bar = if bar.is_empty() { "bg-gradient-to-r from-brand-2 to-brand".to_owned() } else { bar };
    rsx! {
        div { class: "w-full rounded-full bg-raised overflow-hidden {height} {class}",
            div { class: "fill-in h-full rounded-full transition-[width] duration-500 {bar}", style: "width:{value.clamp(0.0, 100.0)}%" }
        }
    }
}

/* ── Choices ────────────────────────────────────────── */

#[derive(Clone, PartialEq, Default)]
pub struct Opt {
    pub value: String,
    pub label: String,
    pub icon: &'static str,
    pub count: Option<usize>,
    pub dot: &'static str,
}
pub fn opt(value: impl Into<String>, label: impl Into<String>) -> Opt {
    Opt { value: value.into(), label: label.into(), ..Opt::default() }
}
pub fn opt_icon(value: impl Into<String>, label: impl Into<String>, icon: &'static str) -> Opt {
    Opt { value: value.into(), label: label.into(), icon, ..Opt::default() }
}

#[component]
pub fn Segmented(options: Vec<Opt>, #[props(into)] value: String, onchange: EventHandler<String>, #[props(default)] sm: bool, #[props(default, into)] class: String, #[props(default)] grow: bool) -> Element {
    let mut slider = use_slider(&value);
    rsx! {
        div { class: "relative inline-flex p-1 rounded-2xl bg-raised/60 gap-0.5 {class}", onmounted: move |e| slider.frame.set(Some(e.data())),
            Light { slider, class: "rounded-xl" }
            for o in options {
                button { key: "{o.value}", r#type: "button", title: "{o.label}",
                    class: "relative inline-flex items-center justify-center gap-1.5 font-semibold rounded-xl transition-colors duration-200 whitespace-nowrap",
                    class: if sm { "h-8 px-2.5 text-xs" } else { "h-9 px-3.5 text-[13px]" },
                    class: if o.value != value { "text-ink-2 hover:text-ink" } else if (slider.at)().is_some() { "text-brand-ink" } else { "text-brand-ink bg-card shadow-soft" },
                    onmounted: { let v = o.value.clone(); move |e| { slider.buttons.write().insert(v.clone(), e.data()); } }, onresize: move |_| slider.measure.call(()),
                    class: if grow { "flex-1" },
                    onclick: { let v = o.value.clone(); move |_| onchange.call(v.clone()) },
                    if !o.dot.is_empty() { span { class: "w-1.5 h-1.5 rounded-full {o.dot}" } }
                    if !o.icon.is_empty() { Icon { n: o.icon, s: if sm { 15.0 } else { 16.0 } } }
                    if !o.label.is_empty() { span { "{o.label}" } }
                    if let Some(n) = o.count { span { class: "text-[10px] opacity-60", "{n}" } }
                }
            }
        }
    }
}

/* ── Layers above the page ──────────────────────────── */

pub static LAYERS: GlobalSignal<Vec<(u64, Element)>> = Signal::global(Vec::new);

/// Draws its content above everything else.
#[component]
pub fn Layer(children: Element) -> Element {
    let id = use_hook(next_id);
    use_drop(move || LAYERS.write().retain(|(i, _)| *i != id));
    let mut layers = LAYERS.write();
    match layers.iter_mut().find(|(i, _)| *i == id) {
        Some(l) => l.1 = children,
        None => layers.push((id, children)),
    }
    drop(layers);
    VNode::empty()
}

/// A key pressed anywhere in the window.
#[derive(Clone, PartialEq, Debug)]
pub struct KeyPress {
    /// "Escape", "Enter", "ArrowDown", "k"…
    pub key: String,
    pub ctrl: bool,
    pub shift: bool,
}
type KeyHandler = (u64, Callback<KeyPress, bool>);
static KEYS: GlobalSignal<Vec<KeyHandler>> = Signal::global(Vec::new);

/// The last listener that accepts the key gets it.
pub fn press_key(k: &KeyPress) {
    let handlers: Vec<KeyHandler> = KEYS.peek().clone();
    let _ = handlers.iter().rev().any(|(_, f)| f.call(k.clone()));
}
/// Listen to the keys pressed anywhere while the component is on screen; return true to keep the key.
pub fn use_keys(f: impl FnMut(KeyPress) -> bool + 'static) {
    let f = use_callback(f);
    let id = use_hook(|| {
        let id = next_id();
        KEYS.write().push((id, f));
        id
    });
    use_drop(move || KEYS.write().retain(|(i, _)| *i != id));
}
#[component]
pub fn OnEscape(then: EventHandler<()>) -> Element {
    use_keys(move |k| { let hit = k.key == "Escape"; if hit { then.call(()) } hit });
    VNode::empty()
}

#[component]
pub fn Modal(
    onclose: EventHandler<()>, #[props(default, into)] title: String, #[props(default, into)] subtitle: String, #[props(default, into)] icon: String, footer: Option<Element>,
    #[props(default = "md".to_owned(), into)] size: String, #[props(default, into)] class: String, children: Element,
) -> Element {
    let width = match size.as_str() {
        "sm" => "max-w-md",
        "lg" => "max-w-4xl",
        "xl" => "max-w-6xl",
        _ => "max-w-2xl",
    };
    let (leaving, close) = use_closing(onclose);
    rsx! {
        if !leaving { OnEscape { then: move |()| close.call(()) } }
        Layer {
            div { class: "fixed inset-0 z-[70] flex items-center justify-center p-6", class: if leaving { "pointer-events-none" },
                div { class: if leaving { "fade-out" } else { "fade-in" }, class: "absolute inset-0 bg-[#0b0a1f]/55", onclick: move |_| close.call(()) }
                div { role: "dialog", class: if leaving { "sink" } else { "rise" }, class: "relative w-full bg-card shadow-pop rounded-3xl flex flex-col max-h-[92vh] ring-1 ring-line/50 {width} {class}",
                    if !title.is_empty() {
                        div { class: "flex items-start gap-4 px-8 pt-6 pb-4",
                            if !icon.is_empty() { div { class: "w-11 h-11 rounded-2xl bg-brand-soft text-brand-ink grid place-items-center shrink-0", Icon { n: icon, s: 20.0 } } }
                            div { class: "flex-1 min-w-0",
                                h2 { class: "font-display text-xl font-extrabold tracking-tight text-ink", "{title}" }
                                if !subtitle.is_empty() { p { class: "text-sm text-ink-2 mt-0.5", "{subtitle}" } }
                            }
                            button { class: "btn btn-ghost btn-icon -me-2", onclick: move |_| close.call(()), Icon { n: "x", s: 18.0 } }
                        }
                    }
                    div { class: "flex-1 min-h-0 overflow-y-auto px-8 pb-6", {children} }
                    if let Some(f) = footer { div { class: "px-8 py-4 bg-soft/60 rounded-b-3xl flex items-center justify-end gap-3", {f} } }
                }
            }
        }
    }
}

/// A sheet on the side of the window.
#[component]
pub fn Drawer(onclose: EventHandler<()>, #[props(default = "max-w-xl".to_owned(), into)] width: String, children: Element) -> Element {
    let (leaving, close) = use_closing(onclose);
    rsx! {
        if !leaving { OnEscape { then: move |()| close.call(()) } }
        Layer {
            div { class: "fixed inset-0 z-[60]", class: if leaving { "pointer-events-none" },
                div { class: if leaving { "fade-out" } else { "fade-in" }, class: "absolute inset-0 bg-[#0b0a1f]/45", onclick: move |_| close.call(()) }
                aside { class: if leaving { "drawer-out" } else { "drawer-in" }, class: "absolute top-0 bottom-0 end-0 w-full bg-canvas shadow-pop flex flex-col {width}", {children} }
            }
        }
    }
}

/// The size of the window
pub static WINDOW: GlobalSignal<(f64, f64)> = Signal::global(|| (1440.0, 900.0));

/// Where a floating panel goes: under `anchor` (x, y, width, height), or above it when there is no room.
fn place(anchor: (f64, f64, f64, f64), size: (f64, f64), end: bool) -> (f64, f64) {
    let (x, y, w, h) = anchor;
    let (ww, wh) = *WINDOW.read();
    let left = if end != rtl() { x + w - size.0 } else { x };
    let below = y + h + 8.0;
    let top = if below + size.1 > wh - 8.0 && y - size.1 - 8.0 > 8.0 { y - size.1 - 8.0 } else { below.min((wh - size.1 - 8.0).max(8.0)) };
    (left.min(ww - size.0 - 8.0).max(8.0), top)
}

/// A panel that opens next to its trigger. A click outside closes it.
#[component]
pub fn Popover(
    open: Signal<bool>, trigger: Element, #[props(default)] end: bool, #[props(default = 260.0)] width: f64, #[props(default, into)] class: String,
    #[props(default, into)] wrap: String, #[props(default)] onopen: EventHandler<()>, children: Element,
) -> Element {
    let mut open = open;
    let mut node = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let mut anchor = use_signal(|| (0.0, 0.0, 0.0, 0.0));
    let mut height = use_signal(|| 0.0);
    let width = if width > 0.0 { width } else { anchor().2 };
    let (left, top) = place(anchor(), (width, height()), end);
    let (there, leaving) = use_leave(open(), 110);
    rsx! {
        span { class: "inline-flex {wrap}", onmounted: move |e| node.set(Some(e.data())),
            onclick: move |e| {
                e.stop_propagation();
                if open() { return open.set(false); }
                spawn(async move {
                    let Some(n) = node.peek().clone() else { return };
                    if let Ok(r) = n.get_client_rect().await {
                        anchor.set((r.origin.x, r.origin.y, r.size.width, r.size.height));
                    }
                    onopen.call(());
                    open.set(true);
                });
            },
            {trigger}
        }
        if there {
            if !leaving { OnEscape { then: move |()| open.set(false) } }
            Layer {
                if !leaving { div { class: "fixed inset-0 z-[79]", onclick: move |_| open.set(false), oncontextmenu: move |_| open.set(false) } }
                div { class: if leaving { "pop-out pointer-events-none" } else { "pop-in" }, class: "fixed z-[80] glass rounded-2xl shadow-pop ring-1 ring-line/60 p-1.5 max-h-[70vh] overflow-y-auto {class}",
                    style: "left:{left}px;top:{top}px;width:{width}px",
                    onresize: move |e| if let Ok(s) = e.get_border_box_size() { height.set(s.height) },
                    {children}
                }
            }
        }
    }
}

#[component]
pub fn MenuItem(#[props(default, into)] icon: String, onclick: EventHandler<MouseEvent>, #[props(default)] active: bool, #[props(default)] danger: bool, right: Option<Element>, children: Element) -> Element {
    rsx! {
        button { r#type: "button", onclick: move |e| onclick.call(e),
            class: "w-full flex items-center gap-2.5 px-2.5 h-9 rounded-xl text-[13px] font-medium text-start transition-colors",
            class: if danger { "text-bad hover:bg-bad/10" } else if active { "bg-brand-soft text-brand-ink" } else { "text-ink-2 hover:bg-raised/70 hover:text-ink" },
            if !icon.is_empty() { Icon { n: icon, s: 16.0, class: "shrink-0" } }
            span { class: "flex-1 min-w-0 truncate", {children} }
            if right.is_some() { {right} } else if active { Icon { n: "check", s: 15.0 } }
        }
    }
}
#[component]
pub fn MenuLabel(children: Element) -> Element {
    rsx! { p { class: "kicker px-2.5 pt-2 pb-1.5", {children} } }
}
#[component]
pub fn MenuSep() -> Element {
    rsx! { div { class: "h-px bg-line/70 my-1.5 mx-1" } }
}

/* ── Right-click menus ──────────────────────────────── */

#[derive(Clone)]
pub enum Item {
    Header(String),
    Sep,
    Do { icon: &'static str, label: String, danger: bool, then: std::rc::Rc<dyn Fn()> },
}
/// `icon`: an icon, or the classes of a coloured dot ("bg-…")
pub fn item(icon: &'static str, label: impl Into<String>, then: impl Fn() + 'static) -> Item {
    Item::Do { icon, label: label.into(), danger: false, then: std::rc::Rc::new(then) }
}
pub fn item_danger(icon: &'static str, label: impl Into<String>, then: impl Fn() + 'static) -> Item {
    Item::Do { icon, label: label.into(), danger: true, then: std::rc::Rc::new(then) }
}
static MENU: GlobalSignal<Option<(f64, f64, Vec<Item>)>> = Signal::global(|| None);

/// Open a menu at the pointer: `oncontextmenu: move |e| menu(&e, vec![…])`
pub fn menu(e: &MouseEvent, items: Vec<Item>) {
    e.prevent_default();
    e.stop_propagation();
    let p = e.client_coordinates();
    if !items.is_empty() {
        *MENU.write() = Some((p.x, p.y, items));
    }
}

#[component]
pub fn MenuHost() -> Element {
    let mut size = use_signal(|| (210.0, 0.0));
    let Some((x, y, items)) = MENU.read().clone() else { return VNode::empty() };
    let close = || *MENU.write() = None;
    let (ww, wh) = *WINDOW.read();
    let (w, h) = size();
    let left = x.min(ww - w - 6.0).max(6.0);
    let top = if y + h > wh - 6.0 { (y - h).max(6.0) } else { y };
    rsx! {
        OnEscape { then: move |()| close() }
        div { class: "fixed inset-0 z-[94]", onmousedown: move |_| close(), onwheel: move |_| close(), oncontextmenu: move |e| { e.prevent_default(); close(); } }
        div { role: "menu", class: "pop-in fixed z-[95] min-w-[210px] max-w-[300px] p-1.5 rounded-2xl bg-card shadow-pop ring-1 ring-line/60", style: "left:{left}px;top:{top}px",
            onresize: move |e| if let Ok(s) = e.get_border_box_size() { size.set((s.width, s.height)) },
            for (i, it) in items.into_iter().enumerate() {
                match it {
                    Item::Sep => rsx! { div { key: "{i}", class: "h-px bg-line/70 my-1.5 mx-1" } },
                    Item::Header(text) => rsx! { p { key: "{i}", class: "px-2.5 pt-1.5 pb-1 text-[10px] font-bold uppercase tracking-[0.14em] text-ink-3 truncate", "{text}" } },
                    Item::Do { icon, label, danger, then } => rsx! {
                        button { key: "{i}", r#type: "button", onclick: move |_| { close(); then(); },
                            class: "w-full flex items-center gap-2.5 px-2.5 h-9 rounded-xl text-[13px] font-medium text-start transition-colors",
                            class: if danger { "text-bad hover:bg-bad/10" } else { "text-ink-2 hover:bg-raised/70 hover:text-ink" },
                            if icon.starts_with("bg-") { span { class: "w-3.5 h-3.5 rounded-full shrink-0 {icon}" } } else { Icon { n: icon, s: 15.0, class: "shrink-0" } }
                            span { class: "flex-1 truncate", "{label}" }
                        }
                    },
                }
            }
        }
    }
}

/* ── Forms ──────────────────────────────────────────── */

#[component]
pub fn Field(#[props(default, into)] label: String, #[props(default, into)] hint: String, #[props(default, into)] class: String, children: Element) -> Element {
    rsx! {
        div { class: "block {class}",
            if !label.is_empty() { span { class: "label", "{label}" } }
            {children}
            if !hint.is_empty() { span { class: "block text-xs text-ink-3 mt-1.5 leading-relaxed", "{hint}" } }
        }
    }
}

/// The values of a form being filled.
#[derive(Clone, Copy, PartialEq)]
pub struct Form(pub Signal<Row>);
pub fn use_form(start: impl FnOnce() -> Row) -> Form {
    Form(use_signal(start))
}
impl Form {
    pub fn text(&self, key: &str) -> String {
        match self.0.read().v(key) {
            serde_json::Value::Number(n) => n.to_string(),
            v => crate::value::text(v),
        }
    }
    pub fn get(&self, key: &str) -> serde_json::Value {
        self.0.read().v(key).clone()
    }
    pub fn id(&self, key: &str) -> i64 {
        self.0.read().i(key)
    }
    pub fn on(&self, key: &str) -> bool {
        self.0.read().b(key)
    }
    pub fn set(mut self, key: &str, v: impl Into<serde_json::Value>) {
        self.0.write().insert(key.to_owned(), v.into());
    }
    pub fn all(&self) -> Row {
        self.0.read().clone()
    }
}

/// A text box tied to a value of a form.
#[component]
pub fn Input(
    form: Form, #[props(into)] name: String, #[props(default, into)] placeholder: String, #[props(default, into)] class: String, #[props(default)] focus: bool,
    #[props(default)] number: bool, #[props(default, into)] dir: String, #[props(default)] onenter: EventHandler<()>,
) -> Element {
    let value = form.text(&name);
    rsx! {
        TextBox {
            value, placeholder, class: "field {class}", focus, dir, onenter,
            onchange: move |v: String| if number { if let Some(n) = parse_number(&v) { form.set(&name, n) } } else { form.set(&name, v) },
        }
    }
}
/// "12,5" and "12.5" are the same number; an empty box is null; anything else is refused.
pub fn parse_number(s: &str) -> Option<serde_json::Value> {
    let s: String = s.trim().replace(',', ".").chars().map(|c| match c { '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8), c => c }).collect();
    if s.is_empty() {
        return Some(serde_json::Value::Null);
    }
    // keep "12." while it is being typed
    s.strip_suffix('.').unwrap_or(&s).parse::<f64>().ok().map(|n| if s.ends_with('.') { s.into() } else { crate::value::number(n) })
}

/// A box to type in: one line, or many when it has a `height`. The words shown while it is empty are drawn by us
/// (the engine does not know `placeholder`), so `class` is given to the frame around the input.
#[component]
pub fn TextBox(
    #[props(into)] value: String, onchange: EventHandler<String>, #[props(default, into)] placeholder: String, #[props(default, into)] class: String, #[props(default)] focus: bool,
    #[props(default, into)] dir: String, height: Option<f64>, #[props(default)] onenter: EventHandler<()>, #[props(default)] onblur: EventHandler<()>, #[props(default)] onfocus: EventHandler<()>,
    #[props(default)] onkey: EventHandler<KeyboardEvent>,
) -> Element {
    let mut writing = use_signal(|| false);
    let mut node = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let grab = move || if let Some(d) = node.peek().clone() { spawn(async move { let _ = d.set_focus(true).await; }); };
    let empty = value.is_empty();
    let mounted = move |e: Event<MountedData>| { node.set(Some(e.data())); if focus { grab() } };
    let typed = move |e: FormEvent| onchange.call(e.value());
    let key = move |e: KeyboardEvent| { onkey.call(e.clone()); if height.is_none() && e.key() == Key::Named(NamedKey::Enter) && !*EDITOR_LEAVES.peek() { onenter.call(()) } };
    let mut focused = move |on: bool| { writing.set(on); if on { onfocus.call(()) } else { onblur.call(()) } };
    let inner = "[grid-area:1/1] w-full min-w-0 h-full bg-transparent outline-none resize-none";
    let dir = (!dir.is_empty()).then_some(dir);
    let written = dir.clone();
    rsx! {
        div { class: "grid grid-cols-[minmax(0,1fr)] cursor-text {class}", class: if height.is_none() { "items-center" }, class: if writing() { "writing" }, style: if let Some(h) = height { "height:{h}px" }, dir, onclick: move |_| if !writing() { grab() },
            if empty && !placeholder.is_empty() { span { class: "[grid-area:1/1] text-ink-3 pointer-events-none", class: if height.is_none() { "truncate" }, "{placeholder}" } }
            if height.is_some() {
                textarea { class: inner, value, dir: written, onmounted: mounted, oninput: typed, onkeydown: key, onfocus: move |_| focused(true), onblur: move |_| focused(false) }
            } else {
                input { r#type: "text", class: inner, value, dir: written, onmounted: mounted, oninput: typed, onkeydown: key, onfocus: move |_| focused(true), onblur: move |_| focused(false) }
            }
        }
    }
}

#[component]
pub fn TextArea(form: Form, #[props(into)] name: String, #[props(default, into)] placeholder: String, #[props(default = 3)] rows: u32, #[props(default, into)] class: String) -> Element {
    rsx! { TextBox { value: form.text(&name), onchange: move |v| form.set(&name, v), placeholder, height: rows as f64 * 23.0 + 26.0, class: "field area {class}" } }
}

#[component]
pub fn SearchInput(#[props(into)] value: String, onchange: EventHandler<String>, #[props(default, into)] placeholder: String, #[props(default, into)] class: String, #[props(default)] focus: bool) -> Element {
    let filled = !value.is_empty();
    rsx! {
        div { class: "relative group {class}",
            TextBox { value, onchange, placeholder, focus, class: "field ps-10 pe-9 bg-card shadow-soft dark:bg-soft dark:shadow-none" }
            Icon { n: "search", s: 17.0, class: "absolute start-3.5 top-1/2 -translate-y-1/2 text-ink-3" }
            if filled {
                button { onclick: move |_| onchange.call(String::new()), class: "absolute end-2 top-1/2 -translate-y-1/2 w-7 h-7 grid place-items-center rounded-lg text-ink-3 hover:bg-raised hover:text-ink", Icon { n: "x", s: 14.0 } }
            }
        }
    }
}

/// One choice of a [`Select`].
#[derive(Clone, PartialEq, Default)]
pub struct Choice {
    pub value: String,
    pub label: String,
    /// Shown after the label, in grey
    pub sub: String,
    pub group: String,
    pub icon: &'static str,
    /// A row whose avatar is shown
    pub avatar: Option<R>,
}
pub fn choice(value: impl ToString, label: impl Into<String>) -> Choice {
    Choice { value: value.to_string(), label: label.into(), ..Choice::default() }
}
pub fn client_choices() -> Vec<Choice> {
    clients().iter().map(|c| Choice { sub: c.s("company_name").to_owned(), avatar: Some(c.clone()), ..choice(c.id(), c.s("full_name")) }).collect()
}
#[component]
fn ChoiceLabel(c: Choice) -> Element {
    rsx! {
        span { class: "flex items-center gap-2 min-w-0",
            if let Some(row) = c.avatar { ClientAvatar { row, size: 22.0 } }
            if !c.icon.is_empty() { Icon { n: c.icon, s: 15.0, class: "shrink-0" } }
            span { class: "truncate", "{c.label}" }
            if !c.sub.is_empty() { span { class: "text-ink-3 truncate", "{c.sub}" } }
        }
    }
}

/// A list to choose from, with a search box when it is long.
#[component]
pub fn Select(#[props(into)] value: String, choices: Vec<Choice>, onchange: EventHandler<String>, #[props(default, into)] placeholder: String, #[props(default, into)] class: String) -> Element {
    let mut q = use_signal(String::new);
    let mut open = use_signal(|| false);
    let selected = choices.iter().find(|c| c.value == value).cloned();
    let long = choices.len() > 7;
    let needle = q.read().to_lowercase();
    let mut shown: Vec<Choice> = choices.into_iter().filter(|c| c.label.to_lowercase().contains(&needle) || c.sub.to_lowercase().contains(&needle)).collect();
    let mut groups: Vec<(String, Vec<Choice>)> = vec![];
    for c in shown.drain(..) {
        match groups.iter_mut().find(|(g, _)| *g == c.group) {
            Some(g) => g.1.push(c),
            None => groups.push((c.group.clone(), vec![c])),
        }
    }
    rsx! {
        Popover { open, width: 0.0, wrap: "flex w-full", onopen: move |()| q.set(String::new()),
            trigger: rsx! {
                button { r#type: "button", class: "field flex items-center gap-2 text-start w-full {class}",
                    span { class: "flex-1 min-w-0 truncate", class: if selected.is_none() { "text-ink-3" },
                        if let Some(c) = &selected { ChoiceLabel { c: c.clone() } } else { "{placeholder}" }
                    }
                    Icon { n: "chevron-down", s: 16.0, class: "text-ink-3 shrink-0" }
                }
            },
            if long {
                div { class: "relative mb-1.5",
                    TextBox { value: q(), focus: true, onchange: move |v| q.set(v), placeholder: t("search"), class: "w-full h-9 ps-9 pe-3 rounded-xl bg-soft text-sm outline-none text-ink" }
                    Icon { n: "search", s: 15.0, class: "absolute start-3 top-1/2 -translate-y-1/2 text-ink-3" }
                }
            }
            if groups.is_empty() { p { class: "text-sm text-ink-3 px-3 py-4 text-center", {t("noResults")} } }
            for (g, items) in groups {
                div { key: "{g}",
                    if !g.is_empty() { MenuLabel { "{g}" } }
                    for c in items {
                        MenuItem { key: "{c.value}", active: c.value == value, onclick: { let v = c.value.clone(); move |_| { open.set(false); onchange.call(v.clone()); } }, ChoiceLabel { c } }
                    }
                }
            }
        }
    }
}

/// A day chosen in a small calendar.
#[component]
pub fn DateBox(#[props(into)] value: String, onchange: EventHandler<String>, #[props(default, into)] class: String) -> Element {
    use chrono::{Datelike, Days, Months};
    let mut open = use_signal(|| false);
    let chosen = fmt::parse_date(&value);
    let mut month = use_signal(fmt::today);
    let first = month().with_day(1).unwrap_or_else(fmt::today);
    let start = first - Days::new(u64::from(first.weekday().num_days_from_monday()));
    let has = chosen.is_some();
    rsx! {
        Popover { open, width: 292.0, wrap: "flex w-full", class: "!p-3", onopen: move |()| month.set(chosen.unwrap_or_else(fmt::today)),
            trigger: rsx! {
                button { r#type: "button", class: "field flex items-center gap-2 text-start w-full {class}",
                    span { class: "flex-1 truncate", class: if !has { "text-ink-3" }, if has { "{fmt::date(&value)}" } else { {t("pickDate")} } }
                    if has {
                        span { class: "text-ink-3 hover:text-bad shrink-0", onclick: move |e| { e.stop_propagation(); onchange.call(String::new()); }, Icon { n: "x", s: 14.0 } }
                    }
                    Icon { n: "calendar-days", s: 15.0, class: "text-ink-3 shrink-0" }
                }
            },
            div { class: "flex items-center justify-between mb-2",
                button { class: "btn btn-ghost btn-icon h-8 w-8", onclick: move |_| month.set(first - Months::new(1)), Icon { n: "chevron-left", class: "rtl:-scale-x-100" } }
                p { class: "font-display font-bold text-sm text-ink", "{fmt::month_name(first.month(), true)} {first.year()}" }
                button { class: "btn btn-ghost btn-icon h-8 w-8", onclick: move |_| month.set(first + Months::new(1)), Icon { n: "chevron-right", class: "rtl:-scale-x-100" } }
            }
            div { class: "grid grid-cols-7 gap-0.5 text-center",
                for d in 0..7u32 { span { key: "w{d}", class: "text-[10px] font-semibold text-ink-3 h-6 truncate", "{fmt::weekday_name(d, false)}" } }
                for d in (0..42u64).map(|i| start + Days::new(i)) {
                    button { key: "{d}", r#type: "button", class: "h-8 rounded-lg text-[12.5px] font-medium grid place-items-center transition-colors",
                        class: if Some(d) == chosen { "bg-brand text-brand-on" } else if d == fmt::today() { "bg-brand-soft text-brand-ink" } else if d.month() == first.month() { "text-ink hover:bg-raised" } else { "text-ink-3/60 hover:bg-raised" },
                        onclick: move |_| { open.set(false); onchange.call(fmt::iso(d)); },
                        "{d.day()}"
                    }
                }
            }
            div { class: "flex items-center justify-between mt-2 pt-2 border-t border-line/60",
                button { class: "btn btn-ghost btn-sm", onclick: move |_| { open.set(false); onchange.call(String::new()); }, {t("clear")} }
                button { class: "btn btn-soft btn-sm", onclick: move |_| { open.set(false); onchange.call(fmt::iso(fmt::today())); }, {t("today")} }
            }
        }
    }
}
#[component]
pub fn DateInput(form: Form, #[props(into)] name: String) -> Element {
    let value = form.text(&name);
    rsx! { DateBox { value, onchange: move |v: String| form.set(&name, v) } }
}

/// The round tick of a task.
#[component]
pub fn TaskCheck(checked: bool, onchange: EventHandler<()>, #[props(default)] disabled: bool, #[props(default = 22.0)] size: f64) -> Element {
    rsx! {
        button { r#type: "button", disabled, onclick: move |e| { e.stop_propagation(); if !disabled { onchange.call(()) } }, style: "width:{size}px;height:{size}px",
            class: "shrink-0 rounded-full grid place-items-center transition-all duration-300 active:scale-[.85]",
            class: if checked { "bg-ok text-white" } else { "ring-2 ring-inset ring-ink-3/40 hover:ring-brand hover:bg-brand-soft" },
            class: if disabled { "opacity-40 cursor-not-allowed" },
            if checked { span { class: "spring-in", Icon { n: "check", s: size * 0.6, w: 3.5 } } }
        }
    }
}

/// The tick on a card while several are being chosen.
#[component]
pub fn SelectTick(on: bool) -> Element {
    rsx! {
        div { class: "spring-in w-6 h-6 rounded-full grid place-items-center shadow-soft", class: if on { "bg-brand text-brand-on" } else { "bg-card/90 ring-2 ring-ink-3/40" },
            if on { Icon { n: "check", s: 14.0, w: 3.0 } }
        }
    }
}

#[component]
pub fn Empty(#[props(default, into)] icon: String, #[props(into)] title: String, #[props(default, into)] text: String, action: Option<Element>, #[props(default, into)] class: String) -> Element {
    rsx! {
        div { class: "rise flex flex-col items-center justify-center text-center py-16 px-6 rounded-3xl bg-soft/60 {class}",
            if !icon.is_empty() { div { class: "mb-5 w-16 h-16 rounded-2xl bg-card shadow-soft grid place-items-center text-brand-ink", Icon { n: icon, s: 26.0 } } }
            h3 { class: "font-display text-lg font-bold text-ink", "{title}" }
            if !text.is_empty() { p { class: "text-sm text-ink-2 mt-1.5 max-w-sm", "{text}" } }
            if let Some(a) = action { div { class: "mt-5", {a} } }
        }
    }
}

#[component]
pub fn Stat(#[props(into)] icon: String, #[props(into)] label: String, #[props(into)] value: String, #[props(default, into)] sub: String, #[props(default = "brand".to_owned(), into)] tone: String, #[props(default)] hero: bool, onclick: Option<EventHandler<()>>) -> Element {
    rsx! {
        div { class: "item-in relative overflow-hidden rounded-3xl p-6 flex flex-col justify-between min-h-[168px] group",
            class: if hero { "hero-gradient text-white shadow-glow" } else { "surface" },
            class: if onclick.is_some() { "cursor-pointer surface-hover" },
            onclick: move |_| if let Some(f) = onclick { f.call(()) },
            div { class: "relative flex items-start justify-between gap-3",
                div { class: "w-11 h-11 rounded-2xl grid place-items-center transition-transform duration-300 group-hover:scale-110 group-hover:-rotate-3", class: if hero { "bg-white/15" } else { "{pill(&tone)}" }, Icon { n: icon, s: 20.0 } }
                p { class: "kicker text-end", class: if hero { "!text-white/70" }, "{label}" }
            }
            div { class: "relative mt-5",
                p { class: "font-display text-[2.1rem] font-extrabold tracking-tight leading-none", class: if hero { "text-white" } else { "text-ink" }, Count { text: value } }
                if !sub.is_empty() { p { class: "text-[13px] font-medium mt-2", class: if hero { "text-white/75" } else { "text-ink-2" }, "{sub}" } }
            }
        }
    }
}

/* ── Social links ───────────────────────────────────── */

pub const SOCIALS: [&str; 7] = ["website", "facebook", "instagram", "linkedin", "twitter", "tiktok", "youtube"];
pub fn social_icon(kind: &str) -> &'static str {
    match kind {
        "facebook" => "facebook",
        "instagram" => "instagram",
        "linkedin" => "linkedin",
        "twitter" => "twitter",
        "youtube" => "youtube",
        "tiktok" => "music-2",
        _ => "globe",
    }
}
#[component]
pub fn SocialLinks(client: R, #[props(default, into)] class: String) -> Element {
    let links: Vec<(&str, String)> = SOCIALS.iter().filter(|k| client.b(k)).map(|k| (*k, client.s(k).to_owned())).collect();
    rsx! {
        if !links.is_empty() {
            div { class: "flex flex-wrap gap-2 {class}",
                for (kind, url) in links {
                    button { key: "{kind}", title: "{kind}", onclick: move |e| { e.stop_propagation(); open_url(&url); },
                        class: "w-10 h-10 rounded-xl bg-soft text-ink-2 grid place-items-center transition-all duration-200 hover:bg-brand hover:text-brand-on",
                        Icon { n: social_icon(kind), s: 17.0 }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::number_in;
    #[test]
    fn numbers_are_found_in_texts() {
        assert_eq!(number_in("$1,250.50"), Some((1..9, 1250.5)));
        assert_eq!(number_in("$-300"), Some((1..5, -300.0)));
        assert_eq!(number_in("65%"), Some((0..2, 65.0)));
        assert_eq!(number_in("12,000 DT"), Some((0..6, 12000.0)));
        assert_eq!(number_in("—"), None);
    }
}
