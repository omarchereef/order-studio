//! Moving things with the pointer: cards to arrange or to drop somewhere, and the box that selects several of them.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use dioxus_native::prelude::*;
use dioxus_native::prelude::dioxus_html::geometry::PixelsVector2D;
use dioxus_native::prelude::dioxus_html::input_data::MouseButton;

use super::ctx::sleep;
use super::kit::Layer;

/// Something on screen: the kind of thing and its id.
pub type Thing = (&'static str, i64);
type Rect = (f64, f64, f64, f64);
type Node = Rc<MountedData>;

struct Grabbed {
    what: Thing,
    start: (f64, f64),
    /// Where the pointer is inside the thing, and the size of the thing
    grip: (f64, f64),
    size: (f64, f64),
    ghost: Element,
    fixed: bool,
    drop: EventHandler<()>,
}
struct Lasso {
    kind: &'static str,
    start: (f64, f64),
    scroll: f64,
    add: bool,
    moved: bool,
    done: EventHandler<(Vec<i64>, bool)>,
}

thread_local! {
    static GRABBED: RefCell<Option<Grabbed>> = const { RefCell::new(None) };
    static LASSO: RefCell<Option<Lasso>> = const { RefCell::new(None) };
    static NODES: RefCell<HashMap<Thing, Node>> = RefCell::default();
    static MAIN: RefCell<Option<Node>> = const { RefCell::new(None) };
    /// The pointer was used to move or to hold, so the click that follows does not count
    static USED: Cell<bool> = const { Cell::new(false) };
    static PRESS: Cell<u64> = const { Cell::new(0) };
}
/// What is being moved now
static MOVING: GlobalSignal<Option<Thing>> = Signal::global(|| None);
static POINTER: GlobalSignal<(f64, f64)> = Signal::global(|| (0.0, 0.0));
static BOX: GlobalSignal<Option<Rect>> = Signal::global(|| None);
static IN_BOX: GlobalSignal<Vec<Thing>> = Signal::global(Vec::new);

/// The id of the thing of this kind that is being moved.
pub fn moving(kind: &str) -> Option<i64> {
    MOVING.read().filter(|(k, _)| *k == kind).map(|(_, id)| id)
}
/// Whether the click that just happened was a real click, not the end of a move.
pub fn real_click() -> bool {
    !USED.take()
}
/// The part of the window that scrolls.
pub fn set_scroller(node: Node) {
    MAIN.set(Some(node));
}
pub fn scroll_to_top() {
    if let Some(n) = MAIN.with_borrow(Clone::clone) {
        spawn(async move { let _ = n.scroll(PixelsVector2D::zero(), ScrollBehavior::Instant).await; });
    }
}

pub async fn rect_of(what: Thing) -> Option<Rect> {
    let node = NODES.with_borrow(|n| n.get(&what).cloned())?;
    let r = node.get_client_rect().await.ok()?;
    Some((r.origin.x, r.origin.y, r.size.width, r.size.height))
}

/// The pointer moved anywhere in the window.
pub fn pointer_moved(e: &PointerEvent) {
    let p = e.client_coordinates();
    let at = (p.x, p.y);
    let far = |s: (f64, f64)| (at.0 - s.0).hypot(at.1 - s.1) >= 6.0;
    // moving away from something that stays in its place is not holding it
    if GRABBED.with_borrow(|g| g.as_ref().is_some_and(|g| g.fixed && far(g.start))) {
        PRESS.set(PRESS.get() + 1);
        GRABBED.set(None);
    }
    let started = GRABBED.with_borrow(|g| g.as_ref().filter(|g| !g.fixed && far(g.start)).map(|g| g.what));
    if let Some(what) = started {
        *POINTER.write() = at;
        if MOVING.peek().is_none() {
            USED.set(true);
            *MOVING.write() = Some(what);
        }
    }
    let lasso = LASSO.with_borrow_mut(|l| {
        let l = l.as_mut().filter(|l| l.moved || far(l.start))?;
        l.moved = true;
        Some((l.kind, l.start, l.scroll))
    });
    if let Some((kind, start, scroll)) = lasso {
        spawn(async move {
            // the start stays attached to the page when it scrolls
            let mut dy = 0.0;
            if let Some(main) = MAIN.with_borrow(Clone::clone) {
                let now = main.get_scroll_offset().await.map_or(scroll, |o| o.y);
                if let Ok(r) = main.get_client_rect().await {
                    let step = if at.1 > r.max_y() - 40.0 { 14.0 } else if at.1 < r.min_y() + 40.0 { -14.0 } else { 0.0 };
                    if step != 0.0 { let _ = main.scroll(PixelsVector2D::new(0.0, (now + step).max(0.0)), ScrollBehavior::Instant).await; }
                }
                dy = now - scroll;
            }
            let (x0, y0) = (start.0, start.1 - dy);
            let (l, t, r, b) = (x0.min(at.0), y0.min(at.1), x0.max(at.0), y0.max(at.1));
            let things: Vec<(Thing, Node)> = NODES.with_borrow(|n| n.iter().filter(|(k, _)| k.0 == kind).map(|(k, n)| (*k, n.clone())).collect());
            let mut hit = vec![];
            for (what, node) in things {
                if let Ok(q) = node.get_client_rect().await && q.max_x() >= l && q.min_x() <= r && q.max_y() >= t && q.min_y() <= b {
                    hit.push(what);
                }
            }
            if LASSO.with_borrow(Option::is_some) {
                *BOX.write() = Some((l, t, r - l, b - t));
                if *IN_BOX.peek() != hit { *IN_BOX.write() = hit; }
            }
        });
    }
}

/// The button was released anywhere in the window.
pub fn pointer_released() {
    PRESS.set(PRESS.get() + 1);
    let grabbed = GRABBED.take();
    if MOVING.peek().is_some() {
        if let Some(g) = grabbed { g.drop.call(()); }
        *MOVING.write() = None;
    }
    if let Some(l) = LASSO.take().filter(|l| l.moved) {
        let ids = std::mem::take(&mut *IN_BOX.write()).into_iter().map(|(_, id)| id).collect();
        *BOX.write() = None;
        l.done.call((ids, l.add));
    }
}

/// A thing that can be moved. `ondrop` is called when it is released, `onover` when something of the same kind passes
/// over it, `onhold` when it is pressed for a moment.
#[component]
pub fn Movable(
    kind: &'static str, id: i64, #[props(default, into)] class: String, #[props(default, into)] style: String, #[props(default)] fixed: bool,
    #[props(default)] ondrop: EventHandler<()>, #[props(default)] onover: EventHandler<i64>, onhold: Option<EventHandler<()>>,
    #[props(default)] oncontextmenu: EventHandler<MouseEvent>, children: Element,
) -> Element {
    let what = (kind, id);
    use_drop(move || { NODES.with_borrow_mut(|n| n.remove(&what)); });
    let ghost = children.clone();
    let carried = moving(kind) == Some(id);
    let boxed = IN_BOX.read().contains(&what);
    rsx! {
        div { class: "{class}", style: "{style}", class: if carried { "opacity-35" }, "data-marquee": if boxed { "1" },
            onmounted: move |e| NODES.with_borrow_mut(|n| { n.insert(what, e.data()); }),
            oncontextmenu: move |e| oncontextmenu.call(e),
            onpointerenter: move |_| if let Some(other) = moving(kind).filter(|o| *o != id) { onover.call(other) },
            onpointerdown: move |e: PointerEvent| {
                if e.trigger_button() != Some(MouseButton::Primary) { return; }
                e.stop_propagation();
                USED.set(false);
                let (p, press) = (e.client_coordinates(), PRESS.get() + 1);
                PRESS.set(press);
                let ghost = ghost.clone();
                spawn(async move {
                    let (x, y, w, h) = rect_of(what).await.unwrap_or((p.x, p.y, 200.0, 60.0));
                    if PRESS.get() != press { return; }
                    GRABBED.set(Some(Grabbed { what, start: (p.x, p.y), grip: (p.x - x, p.y - y), size: (w, h), ghost, fixed, drop: ondrop }));
                    if let Some(hold) = onhold {
                        sleep(500).await;
                        if PRESS.get() == press && MOVING.peek().is_none() {
                            GRABBED.set(None);
                            USED.set(true);
                            hold.call(());
                        }
                    }
                });
            },
            {children}
        }
    }
}

/// The thing under the pointer while it moves, and the selection box.
#[component]
pub fn DragLayer() -> Element {
    let moving = MOVING.read().is_some();
    let area = *BOX.read();
    let ghost = if moving { GRABBED.with_borrow(|g| g.as_ref().map(|g| (g.ghost.clone(), g.grip, g.size))) } else { None };
    rsx! {
        if let Some((ghost, grip, size)) = ghost { Ghost { grip, size, children: ghost } }
        if let Some((x, y, w, h)) = area {
            div { class: "fixed z-[75] pointer-events-none rounded-md border border-brand/70 bg-brand/10", style: "left:{x}px;top:{y}px;width:{w}px;height:{h}px" }
        }
    }
}
#[component]
fn Ghost(grip: (f64, f64), size: (f64, f64), children: Element) -> Element {
    let (x, y) = *POINTER.read();
    rsx! {
        div { class: "fixed z-[90] pointer-events-none cursor-grabbing", style: "left:0;top:0;width:{size.0}px;height:{size.1}px;transform:translate({x - grip.0}px,{y - grip.1}px) rotate(1.5deg) scale(1.03)", {children} }
    }
}

fn moved(ids: &[i64], id: i64, onto: i64) -> Option<Vec<i64>> {
    let (from, to) = (ids.iter().position(|i| *i == id)?, ids.iter().position(|i| *i == onto)?);
    let mut out = ids.to_vec();
    let it = out.remove(from);
    out.insert(to, it);
    Some(out)
}

/// Things that can be put in another order: the others make room while one of them moves.
#[component]
pub fn Sortable(
    kind: &'static str, items: Vec<(i64, Element)>, onorder: EventHandler<Vec<i64>>, #[props(default)] fixed: bool, #[props(default, into)] class: String,
    #[props(default, into)] cell: String, onhold: Option<EventHandler<i64>>, #[props(default)] onmenu: EventHandler<(MouseEvent, i64)>,
) -> Element {
    let mut live = use_signal(|| None::<Vec<i64>>);
    let ids: Vec<i64> = items.iter().map(|(id, _)| *id).collect();
    let order = if moving(kind).is_some() { live.read().clone() } else { None }.unwrap_or_else(|| ids.clone());
    let mut items: HashMap<i64, Element> = items.into_iter().collect();
    let shown: Vec<(i64, Element)> = order.iter().filter_map(|id| Some((*id, items.remove(id)?))).collect();
    rsx! {
        div { class,
            for (i, (id, node)) in shown.into_iter().enumerate() {
                Movable { key: "{id}", kind, id, fixed, class: "rise {cell}", style: "animation-delay:{i.min(12) * 28}ms",
                    ondrop: { let ids = ids.clone(); move |()| if let Some(o) = live.take().filter(|o| *o != ids) { onorder.call(o) } },
                    onover: { let order = order.clone(); move |other| live.set(moved(&order, other, id)) },
                    onhold: onhold.map(|h| EventHandler::new(move |()| h.call(id))),
                    oncontextmenu: move |e| onmenu.call((e, id)),
                    {node}
                }
            }
        }
    }
}

/// Press on an empty spot and move: every thing of this kind that the box touches is selected.
/// Shift or Ctrl adds to the current selection.
#[component]
pub fn Marquee(kind: &'static str, onselect: EventHandler<(Vec<i64>, bool)>, #[props(default, into)] class: String, children: Element) -> Element {
    rsx! {
        div { class,
            onpointerdown: move |e: PointerEvent| {
                if e.trigger_button() != Some(MouseButton::Primary) { return; }
                let (p, m) = (e.client_coordinates(), e.modifiers());
                let (add, press) = (m.shift() || m.ctrl() || m.meta(), PRESS.get() + 1);
                PRESS.set(press);
                spawn(async move {
                    let main = MAIN.with_borrow(Clone::clone);
                    let scroll = match main { Some(m) => m.get_scroll_offset().await.map_or(0.0, |o| o.y), None => 0.0 };
                    if PRESS.get() != press { return; }
                    LASSO.set(Some(Lasso { kind, start: (p.x, p.y), scroll, add, moved: false, done: onselect }));
                });
            },
            {children}
        }
    }
}

/// Draws a bar at the bottom of the window.
#[component]
pub fn FloatingBar(children: Element) -> Element {
    rsx! {
        Layer {
            div { class: "fixed bottom-6 inset-x-0 z-[55] flex justify-center pointer-events-none",
                div { class: "rise pointer-events-auto glass shadow-pop ring-1 ring-line/60 rounded-2xl ps-4 pe-2 py-2 flex items-center gap-2 max-w-[94vw]", {children} }
            }
        }
    }
}

/* ── Files dropped from the computer ────────────────── */

type Drop = (u64, Node, EventHandler<Vec<std::path::PathBuf>>);
thread_local!(static DROPS: RefCell<Vec<Drop>> = const { RefCell::new(vec![]) });

/// An area where files of the computer can be dropped.
#[component]
pub fn FileDrop(ondrop: EventHandler<Vec<std::path::PathBuf>>, children: Element) -> Element {
    let id = use_hook(super::ctx::next_id);
    use_drop(move || DROPS.with_borrow_mut(|d| d.retain(|x| x.0 != id)));
    rsx! { div { onmounted: move |e| DROPS.with_borrow_mut(|d| d.push((id, e.data(), ondrop))), {children} } }
}
/// Files were dropped at this point of the window: the area under it gets them.
pub fn files_dropped(at: (f64, f64), files: Vec<std::path::PathBuf>) {
    let areas: Vec<_> = DROPS.with_borrow(|d| d.iter().rev().map(|x| (x.1.clone(), x.2)).collect());
    spawn(async move {
        for (node, then) in areas {
            if let Ok(r) = node.get_client_rect().await && (r.min_x()..=r.max_x()).contains(&at.0) && (r.min_y()..=r.max_y()).contains(&at.1) {
                return then.call(files);
            }
        }
    });
}
