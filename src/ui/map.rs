//! The work map: every client with their projects, tasks and notes around them.
use std::f64::consts::{PI, TAU};
use std::fmt::Write;
use std::rc::Rc;
use std::time::Instant;

use dioxus_native::prelude::*;
use dioxus_native::prelude::dioxus_html::geometry::WheelDelta;
use dioxus_native::prelude::dioxus_html::input_data::MouseButton;
use serde_json::{Value, json};

use super::ctx::*;
use super::kit::*;
use super::lists::type_icon;
use super::projects::has_text;
use super::tasks::toggle_task;
use super::{fmt, notes::paper};
use crate::value::Get;
use crate::{row, tr};

const CLIENT_R: f64 = 34.0;
const NOTE: (f64, f64) = (104.0, 70.0);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Client,
    Project,
    Task,
    Note,
}
/// Something on the map. `at` starts as the place given by the layout (from its parent, or on the map for a client).
#[derive(Clone, PartialEq, Debug)]
struct Node {
    key: Rc<str>,
    kind: Kind,
    row: R,
    parent: Option<usize>,
    /// The client it belongs to
    client: usize,
    faded: bool,
    /// How many notes are not shown
    more: usize,
    base: (f64, f64),
    at: (f64, f64),
}
impl Node {
    fn radius(&self) -> f64 {
        match self.kind { Kind::Client => CLIENT_R, Kind::Project if self.faded => 12.0, Kind::Project => 17.0, Kind::Task => 8.0, Kind::Note => 0.0 }
    }
    fn holds(&self, (x, y): (f64, f64)) -> bool {
        let (dx, dy) = (x - self.at.0, y - self.at.1);
        match self.kind {
            Kind::Note => dx.abs() <= NOTE.0 / 2.0 && (0.0..=NOTE.1).contains(&dy),
            Kind::Client => dx.hypot(dy) <= CLIENT_R + 8.0,
            Kind::Project => dx.hypot(dy) <= self.radius() + 6.0,
            Kind::Task => dx.hypot(dy) <= 11.0,
        }
    }
    fn name(&self) -> &str {
        match self.kind { Kind::Client => self.row.s("full_name"), Kind::Note => self.row.s("content"), _ => self.row.s("title") }
    }
}

/* ── Where things go ────────────────────────────────── */

/// A client with everything around them, like a small solar system.
struct Cluster {
    nodes: Vec<Node>,
    radius: f64,
}
fn cluster(client: &R, mut projects: Vec<R>, tasks: &[R], notes: &[R], done: bool) -> Cluster {
    const ORDER: [&str; 5] = ["Active", "Inactive", "Postponed", "Completed", "Canceled"];
    projects.sort_by_key(|p| ORDER.iter().position(|s| *s == p.s("status")).unwrap_or(9));
    let ck = format!("c{}", client.id());
    let node = |key: String, kind, row: &R, parent, base| Node { key: key.into(), kind, row: row.clone(), parent, client: 0, faded: false, more: 0, base, at: base };
    let mut nodes = vec![Node { faded: client.s("status") != "Active", ..node(ck.clone(), Kind::Client, client, None, (0.0, 0.0)) }];
    let n = projects.len() as f64;
    let ring = (44.0 + n * 18.0).max(120.0);
    let mut radius = CLIENT_R + 30.0;
    // the notes are above the client: keep that part of the ring free
    let (start, span) = if notes.is_empty() { (-PI / 2.0 + PI / n.max(2.0), TAU) } else { (-PI / 2.0 + 0.95, TAU - 1.9) };
    for (i, p) in projects.iter().enumerate() {
        let i = i as f64;
        let mut a = start + if notes.is_empty() { span * i / n } else if n == 1.0 { span * 0.25 } else { span * i / (n - 1.0) };
        // not under the client, where its name is
        if (a.sin() - 1.0).abs() < 0.02 { a += 0.35 }
        let place = nodes.len();
        nodes.push(Node { faded: ["Completed", "Canceled", "Postponed"].contains(&p.s("status")), ..node(format!("p{}", p.id()), Kind::Project, p, Some(0), (a.cos() * ring, a.sin() * ring)) });
        radius = radius.max(ring + 70.0);
        let own: Vec<&R> = tasks.iter().filter(|x| x.i("project_id") == p.id() && (done || !x.b("completed"))).collect();
        let fan = (own.len() as f64 * 0.2).clamp(0.4, PI * 0.95);
        for (j, x) in own.iter().enumerate() {
            let (line, col) = (j / 12, j % 12);
            let in_line = (own.len() - line * 12).min(12);
            let a = a + if in_line == 1 { 0.0 } else { -fan / 2.0 + fan * col as f64 / (in_line - 1) as f64 };
            let far = 58.0 + own.len().min(12) as f64 * 2.4 + line as f64 * 22.0;
            nodes.push(node(format!("t{}", x.id()), Kind::Task, x, Some(place), (a.cos() * far, a.sin() * far)));
            radius = radius.max(ring + far + 30.0);
        }
    }
    let shown = notes.len().min(3);
    for (i, x) in notes.iter().take(shown).enumerate() {
        let (x0, y0) = ((i as f64 - (shown - 1) as f64 / 2.0) * (NOTE.0 + 12.0), -ring - 70.0 - NOTE.1 / 2.0);
        nodes.push(Node { more: if i + 1 == shown { notes.len() - shown } else { 0 }, ..node(format!("n{}-{ck}", x.id()), Kind::Note, x, Some(0), (x0, y0)) });
        radius = radius.max((x0.abs() + NOTE.0 / 2.0).hypot(y0.abs() + NOTE.1 / 2.0) + 20.0);
    }
    Cluster { nodes, radius }
}

/// Everything to draw, each thing after its parent. The clients are put side by side, the largest first.
fn layout(clients: &[R], projects: &[R], tasks: &[R], notes: &[R], done: bool) -> Vec<Node> {
    let of = |id: i64| move |n: &&R| children(n, "tags").iter().any(|g| if g.s("kind") == "client" { g.id() == id } else { g.i("client_id") == id });
    let mut clusters: Vec<Cluster> = clients.iter().map(|c| {
        let id = c.id();
        cluster(c, projects.iter().filter(|p| p.i("client_id") == id).cloned().collect(), tasks, &notes.iter().filter(of(id)).cloned().collect::<Vec<_>>(), done)
    }).collect();
    let width = (clusters.iter().map(|c| (c.radius * 2.0).powi(2)).sum::<f64>().sqrt() * 1.5).max(1400.0);
    clusters.sort_by(|a, b| b.radius.total_cmp(&a.radius));
    let (mut out, mut x, mut y, mut tall) = (vec![], 0.0, 0.0, 0.0f64);
    for c in clusters {
        let d = c.radius * 2.0;
        if x > 0.0 && x + d > width { x = 0.0; y += tall + 40.0; tall = 0.0; }
        let first = out.len();
        out.extend(c.nodes.into_iter().map(|n| Node { parent: n.parent.map(|p| p + first), client: first, base: if n.parent.is_none() { (x + c.radius, y + c.radius) } else { n.base }, ..n }));
        x += d + 40.0;
        tall = tall.max(d);
    }
    out
}

/// Things being moved with the pointer; with Alt, what is around them stays where it is.
#[derive(Clone, PartialEq)]
struct Move {
    keys: Vec<Rc<str>>,
    by: (f64, f64),
    alone: bool,
}
fn point(v: &Value) -> Option<(f64, f64)> {
    Some((v["x"].as_f64()?, v["y"].as_f64()?))
}
/// Put every thing in its place: where it was moved to, or where the layout puts it.
fn place(nodes: &mut [Node], moved: &Value, now: Option<&Move>) {
    let is_held = |k: &Rc<str>| now.is_some_and(|m| m.keys.contains(k));
    for i in 0..nodes.len() {
        let n = &nodes[i];
        let (mut x, mut y) = point(&moved[&*n.key]).unwrap_or(n.base);
        if let Some(p) = n.parent { let p = nodes[p].at; x += p.0; y += p.1; }
        if let Some(m) = now {
            let own = is_held(&n.key);
            if own { x += m.by.0; y += m.by.1 }
            if m.alone && !own && n.parent.is_some_and(|p| is_held(&nodes[p].key)) { x -= m.by.0; y -= m.by.1 }
        }
        nodes[i].at = (x, y);
    }
}
/// Remember where things were moved to.
fn keep_move(nodes: &[Node], moved: &Value, m: &Move) -> Value {
    let mut out = moved.as_object().cloned().unwrap_or_default();
    let mut shift = |n: &Node, x: f64, y: f64| {
        let old = out.get(&*n.key).and_then(point).unwrap_or(n.base);
        out.insert(n.key.to_string(), json!({ "x": old.0 + x, "y": old.1 + y }));
    };
    for (i, n) in nodes.iter().enumerate().filter(|(_, n)| m.keys.contains(&n.key)) {
        shift(n, m.by.0, m.by.1);
        if m.alone { nodes.iter().filter(|c| c.parent == Some(i)).for_each(|c| shift(c, -m.by.0, -m.by.1)) }
    }
    out.into()
}

/// Left, top, width and height.
type Rect = (f64, f64, f64, f64);
fn bounds<'a>(nodes: impl Iterator<Item = &'a Node>) -> Option<Rect> {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for n in nodes {
        let r = match n.kind { Kind::Client => 60.0, Kind::Note => 70.0, _ => 30.0 };
        x0 = x0.min(n.at.0 - r); y0 = y0.min(n.at.1 - r); x1 = x1.max(n.at.0 + r); y1 = y1.max(n.at.1 + r);
    }
    (x1 > x0).then_some((x0, y0, x1 - x0, y1 - y0))
}

/// What part of the map is on screen: a point of the map is at `x + px * k` on screen.
#[derive(Clone, Copy, PartialEq)]
struct View {
    x: f64,
    y: f64,
    k: f64,
}
impl View {
    fn fit((x, y, w, h): Rect, area: Rect) -> View {
        let k = ((area.2 - 80.0) / w).min((area.3 - 80.0) / h).clamp(0.12, 1.4);
        View { k, x: (area.2 - w * k) / 2.0 - x * k, y: (area.3 - h * k) / 2.0 - y * k }
    }
    fn zoom(self, by: f64, (x, y): (f64, f64)) -> View {
        let k = (self.k * by).clamp(0.08, 4.0);
        let f = k / self.k;
        View { k, x: x - (x - self.x) * f, y: y - (y - self.y) * f }
    }
    fn on_map(self, (x, y): (f64, f64)) -> (f64, f64) {
        ((x - self.x) / self.k, (y - self.y) / self.k)
    }
}

/* ── The drawing ────────────────────────────────────── */

/// The colours of the interface, as an SVG drawing needs them.
fn ink(name: &str) -> &'static str {
    let (light, dark) = match name {
        "brand" => ("rgb(53,37,205)", "rgb(154,168,255)"),
        "ok" => ("rgb(22,163,74)", "rgb(74,222,128)"),
        "warn" => ("rgb(217,119,6)", "rgb(251,191,36)"),
        "bad" => ("rgb(220,38,38)", "rgb(255,110,132)"),
        "info" => ("rgb(37,99,235)", "rgb(125,170,255)"),
        "card" => ("rgb(255,255,255)", "rgb(21,26,33)"),
        "ink-2" => ("rgb(88,84,110)", "rgb(168,171,179)"),
        _ => ("rgb(138,134,160)", "rgb(114,118,130)"),
    };
    if super::ctx::dark() { dark } else { light }
}
fn status_ink(status: &str) -> &'static str {
    match status { "Active" => "ok", "Completed" => "info", "Postponed" => "warn", "Canceled" => "bad", "Inactive" => "ink-3", _ => "brand" }
}
fn status_dot(status: &str) -> &'static str {
    match status { "Active" => "bg-ok", "Completed" => "bg-info", "Postponed" => "bg-warn", "Canceled" => "bg-bad", _ => "bg-ink-3" }
}
fn icon_at(out: &mut String, name: &str, size: f64, color: &str) {
    let _ = write!(out, r#"<g transform="scale({}) translate(-12 -12)" fill="none" stroke="{color}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">{}</g>"#, size / 24.0, icon_shapes(name));
}

/// What the pointer is on: the rest of the map gets paler.
#[derive(Clone, Copy, PartialEq)]
struct Hover {
    node: usize,
    client: usize,
    project: Option<usize>,
}
impl Hover {
    fn new(nodes: &[Node], i: usize) -> Hover {
        let n = &nodes[i];
        Hover { node: i, client: n.client, project: match n.kind { Kind::Project => Some(i), Kind::Task => n.parent, _ => None } }
    }
    fn hides(&self, nodes: &[Node], i: usize) -> bool {
        let n = &nodes[i];
        n.client != self.client || self.project.is_some_and(|p| match n.kind { Kind::Project => i != p, Kind::Task => n.parent != Some(p), _ => false })
    }
}

/// Lines and circles.
fn drawing(nodes: &[Node], shown: &[usize], chosen: &[Rc<str>]) -> String {
    let mut out = String::new();
    let (brand, grey) = (ink("brand"), ink("ink-3"));
    for &i in shown {
        let n = &nodes[i];
        let Some(p) = n.parent.filter(|p| shown.contains(p)) else { continue };
        let ((x, y), (px, py)) = (n.at, nodes[p].at);
        let _ = match n.kind {
            Kind::Note => write!(out, r#"<path d="M{px} {py}L{x} {}" stroke="{}" stroke-opacity="{}" stroke-width="1.3" stroke-dasharray="3 4"/>"#, y + NOTE.1 / 2.0, ink("warn"), 0.45),
            Kind::Task => write!(out, r#"<path d="M{px} {py}L{x} {y}" stroke="{grey}" stroke-opacity=".3" stroke-width="1"/>"#),
            _ => {
                let (mx, my) = ((px + x) / 2.0 - (y - py) * 0.12, (py + y) / 2.0 + (x - px) * 0.12);
                let (color, op, w) = if n.faded { (grey, 0.3, 1.2) } else { (brand, 0.55, 2.0) };
                write!(out, r#"<path d="M{px} {py}Q{mx} {my} {x} {y}" fill="none" stroke="{color}" stroke-opacity="{op}" stroke-width="{w}"/>"#)
            }
        };
    }
    for &i in shown {
        let n = &nodes[i];
        let on = chosen.contains(&n.key);
        let r = n.radius();
        let _ = write!(out, r#"<g transform="translate({} {})" opacity="{}">"#, n.at.0, n.at.1, opacity(n));
        let mut circle = |r: f64, rest: String| { let _ = write!(out, r#"<circle r="{r}" {rest}/>"#); };
        match n.kind {
            Kind::Client => {
                let color = if n.row.s("status") == "Active" { brand } else { grey };
                circle(r + 8.0, format!(r#"fill="{color}" opacity="{}""#, if on { 0.32 } else { 0.15 }));
                if on { circle(r + 12.0, format!(r#"fill="none" stroke="{brand}" stroke-width="2.5" stroke-dasharray="5 4""#)) }
                circle(r + 3.0, format!(r#"fill="none" stroke="{color}" stroke-width="2.5""#));
            }
            Kind::Project => {
                let color = ink(status_ink(n.row.s("status")));
                circle(r + 6.0, format!(r#"fill="{color}" opacity="{}""#, if on { 0.3 } else { 0.13 }));
                if on { circle(r + 9.0, format!(r#"fill="none" stroke="{brand}" stroke-width="2.2""#)) }
                circle(r, format!(r#"fill="{}" stroke="{color}" stroke-width="{}""#, ink("card"), if n.faded { 1.6 } else { 2.6 }));
                let done = TAU * (r + 3.0) * n.row.n("progress") / 100.0;
                if !n.faded && done > 0.0 { circle(r + 3.0, format!(r#"fill="none" stroke="{color}" stroke-width="2.4" stroke-dasharray="{done} 999" transform="rotate(-90)" stroke-linecap="round" opacity=".9""#)) }
                icon_at(&mut out, type_icon(n.row.s("type")).unwrap_or("briefcase"), if n.faded { 12.0 } else { 16.0 }, color);
            }
            Kind::Task => {
                let done = n.row.b("completed");
                if on { circle(r + 5.0, format!(r#"fill="none" stroke="{brand}" stroke-width="2""#)) }
                let color = ink(if done { "ok" } else { match n.row.s("priority") { "High" => "bad", "Low" => "info", _ => "warn" } });
                circle(r, format!(r#"fill="{}" stroke="{color}" stroke-width="1.8""#, if done { color } else { ink("card") }));
                icon_at(&mut out, if done { "check" } else { "list-todo" }, 9.0, if done { "white" } else { ink("ink-2") });
            }
            Kind::Note => {}
        }
        out.push_str("</g>");
    }
    out
}
fn opacity(n: &Node) -> f64 {
    if n.faded { 0.5 } else { 1.0 }
}
fn cut(s: &str, len: usize) -> String {
    if s.chars().count() > len { s.chars().take(len - 1).chain(['…']).collect() } else { s.to_owned() }
}

/// What a part of the drawing shows.
#[derive(Clone, PartialEq)]
enum Part {
    /// All but the clients that are being moved
    Rest(Vec<usize>),
    /// The clients that are being moved: only these are drawn again at every step
    Held(Vec<usize>),
    /// What the pointer is on, over the rest that is paler
    Lit(Hover),
}

/// A part of the map, drawn at its real size; the view moves and scales it.
#[component]
fn Drawing(nodes: Memo<Vec<Node>>, shown: Memo<Vec<usize>>, chosen: Signal<Vec<Rc<str>>>, names: Memo<(bool, bool)>, part: ReadSignal<Part>) -> Element {
    // (where the things that are not moved are does not change while others are)
    let own = use_memo(move || {
        let n = nodes.read();
        let part = part.read();
        let is_in = |i: &usize| match &*part { Part::Rest(c) => !c.contains(&n[*i].client), Part::Held(c) => c.contains(&n[*i].client), Part::Lit(h) => *i < n.len() && !h.hides(&n, *i) };
        shown.read().iter().filter(|i| is_in(i)).map(|i| (*i, n[*i].clone())).collect::<Vec<_>>()
    });
    let own = own.read();
    let hover = if let Part::Lit(h) = &*part.read() { Some(*h) } else { None };
    // a list of its own, with the parents where they are now
    let place = |i: usize| own.iter().position(|o| o.0 == i);
    let nodes: Vec<Node> = own.iter().map(|(_, n)| Node { parent: n.parent.and_then(place), ..n.clone() }).collect();
    let shown: Vec<usize> = (0..nodes.len()).collect();
    let hovered = hover.and_then(|h| place(h.node));
    let chosen = chosen.read();
    let (names, task_names) = names();
    let Some((x, y, w, h)) = bounds(shown.iter().map(|i| &nodes[*i])) else { return VNode::empty() };
    // room for the names around
    let (x, y, w, h) = (x - 40.0, y - 40.0, w + 80.0, h + 80.0);
    // a name under a thing: the middle of the text, its base line, size and weight
    let text = |i: usize, (px, py): (f64, f64), size: f64, class: &str, middle: bool, s: String| {
        let top = py - size * 0.863;
        let place = if middle { "justify-center" } else { "" };
        rsx! {
            div { key: "{nodes[i].key}{size}", class: "absolute w-0 flex whitespace-nowrap leading-none map-name {place} {class}", dir: "ltr", style: "left:{px}px;top:{top}px;font-size:{size}px;opacity:{opacity(&nodes[i])}", span { dir: fmt::direction(&s), "{s}" } }
        }
    };
    let on = |i: usize| chosen.contains(&nodes[i].key) || hovered == Some(i);
    let of = |k: Kind| shown.iter().copied().filter(|i| nodes[*i].kind == k).collect::<Vec<_>>();
    rsx! {
        svg { class: "absolute", style: "left:{x}px;top:{y}px", width: "{w}", height: "{h}", view_box: "{x} {y} {w} {h}", dangerous_inner_html: drawing(&nodes, &shown, &chosen) }
        for i in of(Kind::Note) {
            {
                let n = &nodes[i];
                let color = n.row.s("color");
                let class = if color.is_empty() || color == "default" { "bg-amber-100 dark:bg-amber-300/20" } else { paper(color) };
                let words = n.row.s("content").to_owned();
                rsx! {
                    div { key: "{n.key}", class: "absolute p-1.5 pt-1 rounded-[3px] text-[8.5px] leading-[1.3] text-ink overflow-hidden sticky-note {class}", class: if on(i) && chosen.contains(&n.key) { "ring-2 ring-brand" },
                        style: "left:{n.at.0 - NOTE.0 / 2.0}px;top:{n.at.1}px;width:{NOTE.0}px;height:{NOTE.1}px;opacity:{opacity(&nodes[i])}",
                        div { class: "flex items-center gap-1 text-[7.5px] font-bold uppercase tracking-wider text-ink-3 mb-0.5", Icon { n: "sticky-note", s: 8.0 } {t("note")} if n.row.b("important") { Icon { n: "star", s: 7.0, fill: true } } }
                        div { dir: fmt::direction(&words), class: "line-clamp-4 whitespace-pre-wrap break-words", "{words}" }
                        if n.more > 0 { span { class: "absolute bottom-0.5 end-1 font-bold text-ink-3", "+{n.more}" } }
                    }
                }
            }
        }
        for i in of(Kind::Client) {
            {
                let n = &nodes[i];
                rsx! {
                    div { key: "{n.key}", class: "absolute", style: "left:{n.at.0 - CLIENT_R}px;top:{n.at.1 - CLIENT_R}px;width:{CLIENT_R * 2.0}px;height:{CLIENT_R * 2.0}px;opacity:{opacity(&nodes[i])}",
                        ClientAvatar { row: n.row.clone(), size: CLIENT_R * 2.0 }
                        div { class: "absolute w-[19px] h-[19px] rounded-full bg-card text-ink-2 grid place-items-center", style: "left:49px;top:49px;border:1.5px solid {ink(status_ink(n.row.s(\"status\")))}", Icon { n: "users", s: 10.0, w: 2.2 } }
                    }
                }
            }
        }
        for i in of(Kind::Client) {
            {text(i, (nodes[i].at.0, nodes[i].at.1 + CLIENT_R + 24.0), 14.0, "font-extrabold text-ink", true, nodes[i].row.s("full_name").into())}
            if names && nodes[i].row.b("company_name") { {text(i, (nodes[i].at.0, nodes[i].at.1 + CLIENT_R + 39.0), 10.0, "text-ink-3", true, nodes[i].row.s("company_name").into())} }
        }
        if names {
            for i in of(Kind::Project) { {text(i, (nodes[i].at.0, nodes[i].at.1 + nodes[i].radius() + 16.0), if nodes[i].faded { 9.5 } else { 11.5 }, "font-bold text-ink", true, cut(nodes[i].name(), 26))} }
        }
        for i in of(Kind::Task).into_iter().filter(|i| task_names || on(*i)) { {text(i, (nodes[i].at.0 + 13.0, nodes[i].at.1 + 3.5), 9.0, "text-ink-2", false, cut(nodes[i].name(), 30))} }
    }
}

/// Points that show how the map moves.
#[component]
fn Grid(view: Signal<View>, area: Signal<Rect>) -> Element {
    let step = use_memo(move || { let mut s = 28.0 * view.read().k; while s < 16.0 { s *= 2.0 } s });
    let points = use_memo(move || {
        let ((.., w, h), step) = (area(), step());
        let mut d = String::new();
        for y in 0..=(h / step) as i32 + 1 {
            for x in 0..=(w / step) as i32 + 1 { let _ = write!(d, "M{:.1} {:.1}h1.6v1.6h-1.6z", f64::from(x) * step, f64::from(y) * step); }
        }
        (w + step, h + step, d)
    });
    let (v, step, points) = (view(), step(), points.read());
    let (w, h, d) = &*points;
    // one step further shows the same points: only their place changes when the map moves
    rsx! { svg { class: "absolute", style: "left:{v.x.rem_euclid(step) - step}px;top:{v.y.rem_euclid(step) - step}px", width: "{w + step}", height: "{h + step}", dangerous_inner_html: r#"<path d="{d}" fill="{ink("ink-3")}" fill-opacity=".3"/>"# } }
}

/* ── The screen ─────────────────────────────────────── */

/// What the pointer is doing since the button went down.
#[derive(Clone, PartialEq)]
enum Doing {
    Pan { from: View },
    Hold { node: usize, keys: Vec<Rc<str>>, add: bool, alone: bool },
    Box { from: (f64, f64), add: bool },
    Jump,
}
#[derive(Clone, PartialEq)]
struct Gesture {
    doing: Doing,
    start: (f64, f64),
    moved: bool,
}

const MINI: (f64, f64) = (200.0, 130.0);
/// Scale and origin of the small map
fn mini_scale((x, y, w, h): Rect) -> View {
    let pad = 8.0;
    let (iw, ih) = (MINI.0 - pad * 2.0, MINI.1 - pad * 2.0);
    let k = (iw / w).min(ih / h);
    View { k, x: pad + (iw - w * k) / 2.0 - x * k, y: pad + (ih - h * k) / 2.0 - y * k }
}

fn open_page(n: &Node) {
    let id = n.row.id();
    match n.kind {
        Kind::Client => go(format!("/clients/{id}")),
        Kind::Project => go(format!("/projects/{id}")),
        Kind::Task => go(format!("/tasks/{id}")),
        Kind::Note => edit("noteView", &n.row),
    }
}
fn edit_node(n: &Node) {
    edit(match n.kind { Kind::Client => "client", Kind::Project => "project", Kind::Task => "task", Kind::Note => "note" }, &n.row);
}

#[component]
pub fn WorkMap() -> Element {
    let filter = use_kept("os-map-filter", "active");
    let show = use_kept("os-map-show", "all");
    let done = use_kept("os-map-done", false);
    let small_map = use_kept("os-map-minimap", true);
    let moved = use_kept("os-map-pos", json!({}));
    let mut search = use_signal(String::new);
    let mut chosen = use_signal(Vec::<Rc<str>>::new);
    let mut panel = use_signal(|| None::<Rc<str>>);
    let mut hover = use_signal(|| None::<Hover>);
    // what the pointer is on right now
    let mut aim = use_signal(|| None::<Hover>);
    // what the pointer was on fades out while the next thing lights up
    let mut lit = use_signal(Vec::<(Hover, bool)>::new);
    let mut held = use_signal(|| None::<Move>);
    let mut boxed = use_signal(|| None::<Rect>);
    let mut gesture = use_signal(|| None::<Gesture>);
    let mut view = use_signal(|| View { x: 0.0, y: 0.0, k: 1.0 });
    let mut area = use_signal(|| (0.0, 0.0, 0.0, 0.0));
    let mut fitted = use_signal(String::new);
    let mut last_click = use_signal(|| None::<(Rc<str>, Instant)>);
    let mut inside = use_signal(|| false);
    let mut frame = use_signal(|| None::<Rc<MountedData>>);

    let base = use_memo(move || {
        let (f, q) = (filter.text(), search.read().trim().to_lowercase());
        let clients: Vec<R> = clients().iter().filter(|c| match f.as_str() { "all" => true, "active" => c.s("status") == "Active", _ => ["Archived", "Inactive"].contains(&c.s("status")) } && has_text(c, &["full_name", "company_name"], &q)).cloned().collect();
        layout(&clients, &projects(), &tasks(), &notes(), done.on())
    });
    let nodes = use_memo(move || { let mut n = base.read().clone(); place(&mut n, &moved.get(), held.read().as_ref()); n });
    let shown = use_memo(move || {
        let kind = match show.text().as_str() { "clients" => Some(Kind::Client), "projects" => Some(Kind::Project), "tasks" => Some(Kind::Task), "notes" => Some(Kind::Note), _ => None };
        base.read().iter().enumerate().filter(|(_, n)| kind.is_none_or(|k| n.kind == k)).map(|(i, _)| i).collect::<Vec<_>>()
    });
    let names = use_memo(move || { let k = view.read().k; (k > 0.5, k > 1.3) });
    let limits = use_memo(move || { let n = nodes.read(); bounds(shown.read().iter().map(|i| &n[*i])) });
    let mut fit = move || if let Some(b) = *limits.peek() { view.set(View::fit(b, *area.peek())) };
    // show everything when the screen opens and when another part of the map is asked for
    use_effect(move || {
        let what = format!("{}|{}|{}", filter.text(), search.read(), show.text());
        if area.read().2 > 100.0 && limits.read().is_some() && *fitted.peek() != what { fitted.set(what); fit(); }
    });
    // what is under the pointer changed with the data
    use_effect(move || {
        let n = base.read();
        hover.set(None);
        aim.set(None);
        if panel.peek().as_ref().is_some_and(|k| !n.iter().any(|x| x.key == *k)) { panel.set(None) }
    });
    use_effect(move || {
        let h = hover();
        let mut l = lit.peek().clone();
        let is_now = |x: &Hover| h.is_some_and(|h| (h.client, h.project) == (x.client, x.project));
        for x in &mut l { x.1 = is_now(&x.0); if x.1 && let Some(h) = h { x.0 = h } }
        if let Some(h) = h && !l.iter().any(|x| x.1) { l.push((h, true)) }
        if *lit.peek() != l { lit.set(l) }
        spawn(async move {
            futures_timer::Delay::new(std::time::Duration::from_millis(260)).await;
            if hover.peek().as_ref().map(|h| (h.client, h.project)) == h.map(|h| (h.client, h.project)) && lit.peek().iter().any(|x| !x.1) { lit.write().retain(|x| x.1) }
        });
    });
    let held_clients = use_memo(move || {
        let (h, n) = (held.read(), base.read());
        let mut c: Vec<usize> = h.as_ref().map_or(vec![], |m| n.iter().filter(|x| m.keys.contains(&x.key)).map(|x| x.client).collect());
        c.dedup();
        c
    });
    let rest = use_memo(move || Part::Rest(held_clients()));
    let mine = use_memo(move || Part::Held(held_clients()));
    use_keys(move |k| match k.key.as_str() {
        "Escape" if !chosen.peek().is_empty() || panel.peek().is_some() => { chosen.set(vec![]); panel.set(None); true }
        "a" | "A" if k.ctrl && *inside.peek() => { let n = nodes.peek(); chosen.set(shown.peek().iter().map(|i| n[*i].key.clone()).collect()); true }
        _ => false,
    });

    let measure = move || if let Some(f) = frame.peek().clone() { spawn(async move { if let Ok(r) = f.get_client_rect().await { let r = (r.origin.x, r.origin.y, r.size.width, r.size.height); if *area.peek() != r { area.set(r) } } }); };
    // from the window to the map
    let local = move |p: dioxus_html::geometry::ClientPoint| { let a = area.peek(); (p.x - a.0, p.y - a.1) };
    let under = move |at: (f64, f64)| { let (n, p) = (nodes.peek(), view.peek().on_map(at)); shown.peek().iter().rev().copied().find(|i| n[*i].holds(p)) };
    let mut jump = move |at: (f64, f64)| if let Some(b) = *limits.peek() {
        let a = *area.peek();
        let left = if rtl() { a.2 - 16.0 - MINI.0 } else { 16.0 };
        let (x, y) = mini_scale(b).on_map((at.0 - left, at.1 - (a.3 - 16.0 - MINI.1)));
        let k = view.peek().k;
        view.set(View { k, x: a.2 / 2.0 - x * k, y: a.3 / 2.0 - y * k });
    };
    let down = move |e: PointerEvent| {
        let at = local(e.client_coordinates());
        let (m, on) = (e.modifiers(), under(at));
        let (more, first) = (m.ctrl() || m.meta(), e.trigger_button() == Some(MouseButton::Primary));
        let doing = match on {
            _ if e.trigger_button() == Some(MouseButton::Auxiliary) => Doing::Pan { from: view() },
            Some(node) if first => {
                let (key, add) = (nodes.peek()[node].key.clone(), more || m.shift());
                let mut keys = if add || chosen.peek().contains(&key) { chosen() } else { vec![] };
                if !keys.contains(&key) { keys.push(key) }
                Doing::Hold { node, keys, add, alone: m.alt() }
            }
            None if first && more => Doing::Pan { from: view() },
            None if first => Doing::Box { from: view.peek().on_map(at), add: m.shift() },
            _ => return,
        };
        hover.set(None);
        aim.set(None);
        gesture.set(Some(Gesture { doing, start: at, moved: false }));
    };
    let mut jump_to = jump;
    let moving = move |e: PointerEvent| {
        let at = local(e.client_coordinates());
        let Some(mut g) = gesture.peek().clone() else { return };
        let by = (at.0 - g.start.0, at.1 - g.start.1);
        if !g.moved {
            if by.0.hypot(by.1) < 4.0 && g.doing != Doing::Jump { return; }
            g.moved = true;
            gesture.set(Some(g.clone()));
        }
        match g.doing {
            Doing::Pan { from } => view.set(View { x: from.x + by.0, y: from.y + by.1, k: from.k }),
            Doing::Hold { keys, alone, .. } => {
                let (n, k) = (nodes.peek(), view.peek().k);
                // what is around a thing moves with it: only move the outermost ones
                let is_outer = |key: &Rc<str>| {
                    let mut at = n.iter().find(|x| x.key == *key).and_then(|x| x.parent);
                    while let Some(p) = at { if keys.contains(&n[p].key) { return false; } at = n[p].parent; }
                    true
                };
                let keys = keys.iter().filter(|k| is_outer(k)).cloned().collect();
                drop(n);
                held.set(Some(Move { keys, by: (by.0 / k, by.1 / k), alone }));
            }
            Doing::Box { from, .. } => { let p = view.peek().on_map(at); boxed.set(Some((from.0.min(p.0), from.1.min(p.1), (p.0 - from.0).abs(), (p.1 - from.1).abs()))) }
            Doing::Jump => jump_to(at),
        }
    };
    let up = move |_: PointerEvent| {
        let Some(g) = gesture.take() else { return };
        match g.doing {
            Doing::Hold { node, add, .. } if !g.moved => {
                let n = nodes.peek()[node].clone();
                let again = last_click.take().is_some_and(|(k, at)| k == n.key && at.elapsed().as_millis() < 450);
                if again { return open_page(&n); }
                last_click.set(Some((n.key.clone(), Instant::now())));
                if add {
                    let mut l = chosen.write();
                    if l.contains(&n.key) { l.retain(|k| *k != n.key) } else { l.push(n.key) }
                } else {
                    chosen.set(vec![n.key.clone()]);
                    panel.set(Some(n.key));
                }
            }
            Doing::Hold { node, keys, .. } => {
                if let Some(m) = held.take() { let next = keep_move(&base.peek(), &moved.get(), &m); moved.set(next); }
                let key = nodes.peek()[node].key.clone();
                if !chosen.peek().contains(&key) { chosen.set(keys) }
            }
            Doing::Box { .. } if !g.moved => { chosen.set(vec![]); panel.set(None); }
            Doing::Box { add, .. } => if let Some((x, y, w, h)) = boxed.take() {
                let n = nodes.peek();
                let mut l = if add { chosen() } else { vec![] };
                for i in shown.peek().iter().map(|i| &n[*i]).filter(|n| (x..=x + w).contains(&n.at.0) && (y..=y + h).contains(&n.at.1)) { if !l.contains(&i.key) { l.push(i.key.clone()) } }
                chosen.set(l);
            },
            _ => {}
        }
    };
    // a quick click ends before the layer that follows the pointer everywhere is there
    let (mut moving_here, up_here) = (moving, up);
    let menu_at = move |e: MouseEvent| {
        e.prevent_default();
        let Some(i) = under(local(e.client_coordinates())) else { return };
        let n = nodes.peek()[i].clone();
        let (a, b, c, key) = (n.clone(), n.clone(), n.clone(), n.key.clone());
        let id = n.row.id();
        let mut items = vec![
            Item::Header(cut(n.name(), 40)),
            item("layers", t("showDetails"), move || { let (mut chosen, mut panel) = (chosen, panel); chosen.set(vec![key.clone()]); panel.set(Some(key.clone())); }),
            item("external-link", t("open"), move || open_page(&a)),
            item("pencil", t(match n.kind { Kind::Client => "editClient", Kind::Project => "editProject", _ => "edit" }), move || edit_node(&b)),
        ];
        match n.kind {
            Kind::Client => items.extend([
                item("folder-plus", t("newProject"), move || create_with("project", row! { "client_id": id })),
                item("sticky-note", t("addNote"), move || create_with("note", row! { "tags": json!([{ "kind": "client", "id": id, "label": c.row.s("full_name"), "photo": c.row.v("photo_url"), "icon": c.row.v("avatar_icon") }]) })),
            ]),
            Kind::Project => items.push(item("plus", t("newTask"), move || create_with("task", row! { "project_id": id }))),
            _ => {}
        }
        if moved.get().get(&*n.key).is_some() {
            items.extend([Item::Sep, item("rotate-ccw", t("resetPosition"), move || { let mut all = moved.get(); if let Some(o) = all.as_object_mut() { o.shift_remove(&*n.key); } moved.set(all); })]);
        }
        menu(&e, items);
    };

    // Going from one thing to the next, the map does not light up in between, and what the pointer only passes does not
    // make it darker.
    let turn = use_hook(|| Rc::new(std::cell::Cell::new(0u32)));
    let mut point_at = move |h: Option<Hover>| {
        if *aim.peek() == h { return; }
        aim.set(h);
        turn.set(turn.get() + 1);
        if h.is_some() && hover.peek().is_some() { return hover.set(h); }
        let (turn, now) = (turn.clone(), turn.get());
        spawn(async move {
            futures_timer::Delay::new(std::time::Duration::from_millis(if h.is_some() { 80 } else { 120 })).await;
            if turn.get() == now { hover.set(h) }
        });
    };
    let mut leave = point_at.clone();
    let v = view();
    let is_empty = shown.read().is_empty();
    let middle = move || { let a = *area.peek(); (a.2 / 2.0, a.3 / 2.0) };
    let tool = "w-9 h-9 rounded-xl grid place-items-center";
    let plain = "text-ink-2 hover:bg-raised hover:text-ink";
    let map_tool = if small_map.on() { "bg-brand-soft text-brand-ink" } else { plain };
    let any_moved = moved.get().as_object().is_some_and(|o| !o.is_empty());
    let details = panel.read().as_ref().and_then(|k| nodes.read().iter().find(|n| n.key == *k).cloned());
    let cursor = match gesture.read().as_ref().map(|g| &g.doing) { Some(Doing::Pan { .. }) => "cursor-grabbing", Some(Doing::Hold { .. }) => "cursor-pointer", _ => "cursor-default" };
    let height = WINDOW.read().1 - 112.0;
    rsx! {
        div { class: "flex flex-col", style: "height:{height}px",
            div { class: "shrink-0 px-10 pt-4 pb-4 flex flex-wrap items-center gap-3",
                div { class: "me-auto",
                    h1 { class: "font-display text-[1.9rem] font-extrabold tracking-[-0.04em] text-ink leading-tight flex items-center gap-3", Icon { n: "waypoints", s: 26.0, class: "text-brand-ink" } {t("workMap")} }
                    p { class: "text-sm text-ink-3", {t("workMapSub")} }
                }
                div { class: "relative",
                    TextBox { value: search(), onchange: move |v| search.set(v), placeholder: t("searchClients"), class: "h-10 w-48 ps-9 pe-8 rounded-xl bg-soft dark:bg-card text-sm text-ink" }
                    Icon { n: "search", s: 15.0, class: "absolute start-3 top-1/2 -translate-y-1/2 text-ink-3" }
                    if !search.read().is_empty() { button { onclick: move |_| search.set(String::new()), class: "absolute end-2 top-1/2 -translate-y-1/2 text-ink-3 hover:text-ink", Icon { n: "x", s: 14.0 } } }
                }
                Segmented { value: filter.text(), onchange: move |v: String| filter.set(v), options: vec![opt("active", t("active")), opt("all", t("all")), opt("archived", t("Archived"))] }
            }
            div { class: "shrink-0 px-10 pb-3 flex flex-wrap items-center gap-3",
                Segmented { sm: true, value: show.text(), onchange: move |v: String| show.set(v), options: vec![
                    opt_icon("all", t("everything"), "layers"), opt_icon("clients", t("clients"), "users"), opt_icon("projects", t("projects"), "briefcase"), opt_icon("tasks", t("tasks"), "list-todo"), opt_icon("notes", t("notes"), "sticky-note"),
                ] }
                button { onclick: move |_| done.set(!done.on()), class: "h-9 px-3 rounded-xl flex items-center gap-1.5 text-xs font-semibold transition-colors", class: if done.on() { "bg-brand-soft text-brand-ink" } else { "bg-soft dark:bg-card text-ink-3 hover:text-ink" }, Icon { n: "check-check", s: 14.0 } {t("showCompleted")} }
                span { class: "ms-auto hidden xl:flex items-center gap-3 text-[11px] text-ink-3",
                    span { class: "flex items-center gap-1", Icon { n: "mouse-pointer-2", s: 12.0 } {t("mapHintSelect")} }
                    span { class: "flex items-center gap-1", Icon { n: "hand", s: 12.0 } {t("mapHintPan")} }
                }
            }
            div { class: "relative flex-1 min-h-0 mx-10 mb-6 rounded-[28px] bg-soft/60 dark:bg-[#0d1218] ring-1 ring-line/50 overflow-hidden select-none", class: if hover.read().is_some() { "cursor-pointer" },
                onmounted: move |e| { frame.set(Some(e.data())); measure() }, onresize: move |_| measure(),
                onpointerenter: move |_| inside.set(true), onpointerleave: move |_| { inside.set(false); leave(None) },
                onpointermove: move |e| if gesture.peek().is_some() { moving_here(e) } else { let h = under(local(e.client_coordinates())).map(|i| Hover::new(&nodes.peek(), i)); point_at(h) },
                onpointerdown: down, onpointerup: up_here, oncontextmenu: menu_at,
                onwheel: move |e| {
                    e.prevent_default();
                    let dy = match e.delta() { WheelDelta::Pixels(d) => d.y, WheelDelta::Lines(d) => d.y * 100.0 / 3.0, WheelDelta::Pages(d) => d.y * 400.0 };
                    let next = view.peek().zoom((dy * 0.0015).exp(), local(e.client_coordinates()));
                    view.set(next);
                },
                Grid { view, area }
                if is_empty { div { class: "absolute inset-0 grid place-items-center", Empty { icon: "waypoints", title: t("mapEmpty"), text: t("mapEmptyText"), class: "bg-transparent" } } }
                div { class: "absolute left-0 top-0 w-0 h-0", dir: "ltr", style: "transform-origin:0 0;transform:translate({v.x}px,{v.y}px) scale({v.k})",
                    div { class: "absolute map-part", style: if hover.read().is_some() && held.read().is_none() { "opacity:.16" } else { "opacity:1" }, Drawing { nodes, shown, chosen, names, part: rest } }
                    if held.read().is_some() { Drawing { nodes, shown, chosen, names, part: mine } }
                    else { for (h, on) in lit() { div { key: "{h.client}-{h.project:?}", class: "absolute map-part map-lit", style: if on { "opacity:1" } else { "opacity:0" }, Drawing { nodes, shown, chosen, names, part: Part::Lit(h) } } } }
                }
                if let Some((x, y, w, h)) = boxed() { div { class: "absolute border border-dashed border-brand bg-brand/10", style: "left:{x * v.k + v.x}px;top:{y * v.k + v.y}px;width:{w * v.k}px;height:{h * v.k}px" } }
                div { class: "absolute bottom-4 end-4 flex flex-col gap-1 p-1 rounded-2xl bg-card/95 shadow-pop ring-1 ring-line/50", onpointerdown: move |e| e.stop_propagation(),
                    button { title: t("zoomIn"), class: "{tool} {plain}", onclick: move |_| { let n = view.peek().zoom(1.25, middle()); view.set(n) }, Icon { n: "zoom-in", s: 17.0 } }
                    button { title: t("zoomOut"), class: "{tool} {plain}", onclick: move |_| { let n = view.peek().zoom(0.8, middle()); view.set(n) }, Icon { n: "zoom-out", s: 17.0 } }
                    button { title: t("fitView"), class: "{tool} {plain}", onclick: move |_| fit(), Icon { n: "maximize" } }
                    button { title: t("miniMap"), class: "{tool} {map_tool}", onclick: move |_| small_map.set(!small_map.on()), Icon { n: "map" } }
                    if any_moved { button { title: t("resetLayout"), class: "{tool} {plain}", onclick: move |_| moved.set(json!({})), Icon { n: "rotate-ccw" } } }
                }
                if small_map.on() && let Some(b) = limits() {
                    div { class: "absolute bottom-4 start-4 rounded-2xl bg-card/95 shadow-pop ring-1 ring-line/50 overflow-hidden cursor-crosshair",
                        onpointerdown: move |e| { e.stop_propagation(); let at = local(e.client_coordinates()); jump(at); gesture.set(Some(Gesture { doing: Doing::Jump, start: at, moved: true })) },
                        SmallMap { nodes, shown, limits: b, view, area }
                    }
                }
                div { class: "absolute top-4 start-4 flex flex-wrap items-center gap-x-4 gap-y-1 px-3.5 py-2 rounded-2xl bg-card/95 ring-1 ring-line/50 text-[11px] text-ink-2 pointer-events-none",
                    for s in ["Active", "Inactive", "Completed", "Postponed", "Canceled"] { span { key: "{s}", class: "flex items-center gap-1.5", span { class: "w-2.5 h-2.5 rounded-full {status_dot(s)}" } {t(s)} } }
                    if chosen.read().len() > 1 { span { class: "font-bold text-brand-ink", {tr!("nSelected", n = chosen.read().len())} } }
                    span { class: "text-ink-3", "{(v.k * 100.0).round()}%" }
                }
                if let Some(n) = details { Details { n, onclose: move |()| panel.set(None) } }
            }
        }
        if gesture.read().is_some() { Layer { div { class: "fixed inset-0 z-[90] {cursor}", onpointermove: moving, onpointerup: up } } }
    }
}

/// The whole map in a corner, with the part on screen.
#[component]
fn SmallMap(nodes: Memo<Vec<Node>>, shown: Memo<Vec<usize>>, limits: Rect, view: Signal<View>, area: Signal<Rect>) -> Element {
    let (s, v, a) = (mini_scale(limits), view(), area());
    let points = use_memo(use_reactive!(|limits| {
        let (s, nodes) = (mini_scale(limits), nodes.read());
        let mut out = String::new();
        for n in shown.read().iter().map(|i| &nodes[*i]) {
            let (r, color, op) = match n.kind { Kind::Client => (3.2, "brand", 0.9), Kind::Project => (2.0, "ok", 0.9), Kind::Task => (1.2, "ink-3", 0.6), Kind::Note => (1.2, "warn", 0.9) };
            let _ = write!(out, r#"<circle cx="{:.1}" cy="{:.1}" r="{r}" fill="{}" opacity="{op}"/>"#, n.at.0 * s.k + s.x, n.at.1 * s.k + s.y, ink(color));
        }
        out
    }));
    let (x, y) = (-v.x / v.k * s.k + s.x, -v.y / v.k * s.k + s.y);
    rsx! {
        svg { class: "block", width: "{MINI.0}", height: "{MINI.1}", view_box: "0 0 {MINI.0} {MINI.1}", dangerous_inner_html: points() }
        div { class: "absolute rounded-[3px] border border-brand bg-brand/10", style: "left:{x}px;top:{y}px;width:{(a.2 / v.k * s.k).max(4.0)}px;height:{(a.3 / v.k * s.k).max(4.0)}px" }
    }
}

/* ── The details of a thing, beside the map ─────────── */

fn fact(icon: &str, text: &str) -> Element {
    rsx! { if !text.is_empty() { div { class: "flex items-center gap-2.5 text-[13px] text-ink-2 min-w-0", Icon { n: icon, s: 14.0, class: "text-ink-3 shrink-0" } span { class: "truncate", "{text}" } } } }
}
fn small_button(icon: &str, text: String, then: impl Fn() + 'static) -> Element {
    rsx! { button { class: "btn btn-soft btn-sm", onclick: move |_| then(), Icon { n: icon, s: 13.0 } "{text}" } }
}
fn date_or_none(s: &str) -> String {
    if s.is_empty() { String::new() } else { fmt::date_short(s) }
}
/// A task that can be ticked
#[component]
fn Tick(x: R, size: f64) -> Element {
    rsx! { TaskCheck { checked: x.b("completed"), size, onchange: move |()| toggle_task(&x) } }
}

#[component]
fn Details(n: Node, onclose: EventHandler<()>) -> Element {
    let x = n.row.clone();
    let id = x.id();
    let is_done = x.b("completed");
    let (kind, body) = match n.kind {
        Kind::Client => {
            let own: Vec<R> = projects().iter().filter(|p| p.i("client_id") == id).cloned().collect();
            let open = tasks().iter().filter(|x| !x.b("completed") && own.iter().any(|p| p.id() == x.i("project_id"))).count();
            let numbers = [(own.len(), t("projects")), (own.iter().filter(|p| p.s("status") == "Active").count(), t("active")), (open, t("openTasks"))];
            ("client", rsx! {
                div { class: "flex items-center gap-3", ClientAvatar { row: x.clone(), size: 56.0, rounded: "rounded-2xl" }
                    div { class: "min-w-0", p { class: "font-display font-extrabold text-ink text-lg leading-tight truncate", {x.s("full_name").to_owned()} } if x.b("company_name") { p { class: "text-xs text-ink-3 truncate", {x.s("company_name").to_owned()} } } StatusBadge { value: x.s("status"), class: "mt-1.5" } }
                }
                div { class: "grid grid-cols-3 gap-2 mt-4", for (v, l) in numbers { div { key: "{l}", class: "rounded-xl bg-soft p-2.5 text-center", p { class: "font-display font-extrabold text-ink", "{v}" } p { class: "text-[10px] text-ink-3 truncate", "{l}" } } } }
                div { class: "space-y-2 mt-4", {fact("mail", x.s("email"))} {fact("phone", x.s("phone"))} }
                if !own.is_empty() { div { class: "mt-4 space-y-1.5", for p in own.iter().take(8) { div { key: "{p.id()}", class: "flex items-center gap-2 text-[13px]", span { class: "w-2 h-2 rounded-full shrink-0 {status_dot(p.s(\"status\"))}" } span { class: "flex-1 truncate text-ink", {p.s("title").to_owned()} } span { class: "text-[11px] text-ink-3", "{p.n(\"progress\")}%" } } } } }
            })
        }
        Kind::Project => {
            let own: Vec<R> = tasks().iter().filter(|y| y.i("project_id") == id).cloned().collect();
            ("project", rsx! {
                p { class: "font-display font-extrabold text-ink text-lg leading-tight", {x.s("title").to_owned()} }
                p { class: "text-xs text-ink-3 mt-0.5", {format!("{} · {}", x.s("client_name"), x.s("type"))} }
                div { class: "flex items-center gap-2 mt-2", StatusBadge { value: x.s("status") } if x.b("priority") { Tag { tone: tone_of(x.s("priority")), {t(&x.s("priority").to_lowercase())} } } }
                div { class: "flex items-center gap-3 mt-4", Progress { value: x.n("progress"), class: "flex-1" } span { class: "text-xs font-bold text-ink-2", "{x.n(\"progress\")}%" } }
                div { class: "space-y-2 mt-4", {fact("receipt-text", &fmt::money(x.n("price")))} {fact("calendar-days", &date_or_none(x.s("deadline")))} }
                if !own.is_empty() { div { class: "mt-4 space-y-1.5 max-h-[220px] overflow-y-auto -me-2 pe-2",
                    for y in own { div { key: "{y.id()}", class: "flex items-center gap-2.5", Tick { x: y.clone(), size: 20.0 } span { class: "text-[13px] flex-1 truncate", class: if y.b("completed") { "line-through text-ink-3" } else { "text-ink" }, {y.s("title").to_owned()} } } }
                } }
            })
        }
        Kind::Task => ("task", rsx! {
            div { class: "flex items-start gap-3", Tick { x: x.clone(), size: 24.0 } p { class: "font-display font-extrabold text-lg leading-tight", class: if is_done { "line-through text-ink-3" } else { "text-ink" }, {x.s("title").to_owned()} } }
            div { class: "flex items-center gap-2 mt-3", Tag { tone: tone_of(priority(&x)), {t(&priority(&x).to_lowercase())} } if is_done { StatusBadge { value: "Completed" } } }
            div { class: "space-y-2 mt-4", {fact("briefcase", x.s("project_title"))} {fact("users", x.s("client_name"))} {fact("calendar-days", &date_or_none(x.s("due_date")))} }
            if x.b("description") { p { class: "text-[13px] text-ink-2 mt-4 whitespace-pre-wrap leading-relaxed", {x.s("description").to_owned()} } }
        }),
        Kind::Note => {
            let class = if x.b("color") && x.s("color") != "default" { paper(x.s("color")) } else { "bg-soft" };
            ("note", rsx! { p { dir: fmt::direction(x.s("content")), class: "text-[14px] text-ink whitespace-pre-wrap leading-relaxed rounded-xl p-3 max-h-[360px] overflow-y-auto {class}", {x.s("content").to_owned()} } })
        }
    };
    let (a, b) = (n.clone(), n.clone());
    rsx! {
        aside { class: "absolute top-4 end-16 w-[310px] flex flex-col rounded-3xl bg-card shadow-pop ring-1 ring-line/60 overflow-hidden pop-in cursor-default", style: "max-height:{WINDOW.read().1 - 330.0}px",
            onpointerdown: move |e| e.stop_propagation(), onpointermove: move |e| e.stop_propagation(), onwheel: move |e| e.stop_propagation(), oncontextmenu: move |e| { e.prevent_default(); e.stop_propagation() },
            div { class: "flex items-center gap-2 px-4 pt-3.5 pb-2",
                span { class: "text-[10px] font-bold uppercase tracking-[0.14em] text-ink-3 flex-1 truncate", {t(kind)} }
                button { onclick: move |_| onclose.call(()), title: t("close"), class: "w-7 h-7 rounded-lg grid place-items-center text-ink-3 hover:bg-raised hover:text-ink", Icon { n: "x", s: 15.0 } }
            }
            div { class: "flex-1 min-h-0 overflow-y-auto px-4 pb-4", {body} }
            div { class: "px-4 py-3 border-t border-line/60 flex flex-wrap gap-2",
                button { class: "btn btn-primary btn-sm", onclick: move |_| open_page(&a), Icon { n: "external-link", s: 13.0 } {t("openPage")} }
                {small_button("pencil", t("edit"), move || edit_node(&b))}
                if n.kind == Kind::Client { {small_button("folder-plus", t("project"), move || create_with("project", row! { "client_id": id }))} }
                if n.kind == Kind::Project { {small_button("plus", t("task"), move || create_with("task", row! { "project_id": id }))} {small_button("receipt-text", t("invoice"), move || go(format!("/invoices/new?project={id}")))} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::Row;

    fn some() -> Vec<Node> {
        let r = |v: Row| Rc::new(v);
        let clients = [r(row! { "id": 1, "full_name": "A", "status": "Active" }), r(row! { "id": 2, "full_name": "B", "status": "Active" })];
        let projects = [r(row! { "id": 5, "client_id": 1, "status": "Active" }), r(row! { "id": 6, "client_id": 1, "status": "Canceled" })];
        let tasks = [r(row! { "id": 8, "project_id": 5, "completed": 0 }), r(row! { "id": 9, "project_id": 5, "completed": 1 })];
        let notes = [r(row! { "id": 3, "tags": json!([{ "kind": "project", "id": 6, "client_id": 1 }, { "kind": "client", "id": 2 }]) })];
        layout(&clients, &projects, &tasks, &notes, false)
    }
    fn at(nodes: &[Node], key: &str) -> (f64, f64) {
        nodes.iter().find(|n| &*n.key == key).unwrap().at
    }

    #[test]
    fn everything_is_on_the_map_after_its_parent() {
        let n = some();
        let keys: Vec<&str> = n.iter().map(|n| &*n.key).collect();
        assert_eq!(keys, ["c1", "p5", "t8", "p6", "n3-c1", "c2", "n3-c2"]);
        assert!(n.iter().enumerate().all(|(i, n)| n.parent.is_none_or(|p| p < i)));
        assert_eq!(n[6].client, 5);
    }
    #[test]
    fn moving_takes_what_is_around() {
        let mut n = some();
        place(&mut n, &json!({}), None);
        let before = n.clone();
        let near = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1) < 1e-6;
        for alone in [false, true] {
            let m = Move { keys: vec!["p5".into()], by: (10.0, -4.0), alone };
            place(&mut n, &json!({}), Some(&m));
            let during = n.clone();
            // the same place once it is saved
            place(&mut n, &keep_move(&some(), &json!({}), &m), None);
            for k in ["c1", "p5", "t8", "p6"] { assert!(near(at(&n, k), at(&during, k)), "{k}") }
            let (p, t) = (at(&before, "p5"), at(&before, "t8"));
            assert!(near(at(&n, "p5"), (p.0 + 10.0, p.1 - 4.0)));
            assert!(near(at(&n, "t8"), if alone { t } else { (t.0 + 10.0, t.1 - 4.0) }));
            assert!(near(at(&n, "c1"), at(&before, "c1")));
        }
    }
    #[test]
    fn the_view_keeps_the_point_under_the_pointer() {
        let v = View { x: 12.0, y: -40.0, k: 0.8 };
        let (a, b) = (v.on_map((300.0, 200.0)), v.zoom(1.7, (300.0, 200.0)).on_map((300.0, 200.0)));
        assert!((a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
        let f = View::fit((0.0, 0.0, 1000.0, 500.0), (0.0, 0.0, 580.0, 580.0));
        assert_eq!((f.k, f.x, f.y), (0.5, 40.0, 165.0));
    }
}
