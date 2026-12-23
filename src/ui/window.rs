//! The window of the app on the desktop.
use std::sync::Arc;

use futures_util::StreamExt;
use blitz_shell::{BlitzShellProxy, WindowConfig, create_default_event_loop};
use dioxus_native::prelude::*;
use dioxus_native::winit::dpi::{LogicalSize, PhysicalPosition};
use dioxus_native::winit::event::{ElementState, WindowEvent};
use dioxus_native::winit::icon::{Icon, RgbaIcon};
use dioxus_native::winit::keyboard::{Key as WKey, ModifiersState};
use dioxus_native::winit::window::{ResizeDirection, Window, WindowAttributes};
use dioxus_native::{Color, DioxusNativeApplication, DioxusNativeWindowRenderer, RendererOptions, use_window_event};
use serde_json::Value;

use super::kit::{KeyPress, press_key};
use crate::fail::Res;
use crate::session::Session;
use crate::value::num;

thread_local!(static ASKED: std::cell::Cell<Option<crate::instance::Asked>> = const { std::cell::Cell::new(None) });

fn state_file() -> std::path::PathBuf {
    crate::paths::Paths::app_dir().join("window.json")
}

pub fn run(session: Session, asked: crate::instance::Asked) -> Res<()> {
    ASKED.set(Some(asked));
    let state: Value = std::fs::read(state_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let size = |k: &str, default: f64, min: f64| Some(num(&state[k])).filter(|v| *v > 0.0).unwrap_or(default).max(min);
    let mut attributes = WindowAttributes::default()
        .with_title("Order Studio")
        .with_decorations(false)
        .with_surface_size(LogicalSize::new(size("width", 1440.0, 960.0), size("height", 900.0, 640.0)))
        .with_min_surface_size(LogicalSize::new(960.0, 640.0))
        .with_maximized(crate::value::truthy(&state["maximized"]));
    if state["x"].is_number() && state["y"].is_number() {
        attributes = attributes.with_position(PhysicalPosition::new(num(&state["x"]) as i32, num(&state["y"]) as i32));
    }
    if let Ok(img) = image::load_from_memory(include_bytes!("../../assets/icon-256.png")) {
        let img = img.into_rgba8();
        let (w, h) = img.dimensions();
        attributes = attributes.with_window_icon(RgbaIcon::new(img.into_raw(), w, h).ok().map(Icon::from));
    }
    #[cfg(windows)]
    {
        use dioxus_native::winit::platform::windows::{CornerPreference, WindowAttributesWindows};
        attributes = attributes.with_platform_attributes(Box::new(WindowAttributesWindows::default().with_undecorated_shadow(true).with_corner_preference(CornerPreference::Round)));
    }

    let event_loop = create_default_event_loop();
    let (proxy, events) = BlitzShellProxy::new(event_loop.create_proxy());
    let pictures = super::images::Pictures::new(session.paths.clone(), Some(Arc::new(proxy.clone())));
    let doc = super::document(session, pictures);
    let renderer = DioxusNativeWindowRenderer::with_options(RendererOptions { base_color: Some(Color::from_rgb8(250, 248, 255)), ..Default::default() });
    let config = WindowConfig::with_attributes(Box::new(doc), renderer, attributes);
    let app = DioxusNativeApplication::new(proxy, events, config);
    event_loop.run_app(app).map_err(|e| e.to_string().into())
}

/// The window, when there is one (there is none in the tests).
pub fn window() -> Option<Arc<dyn Window>> {
    try_consume_context()
}

static STATE: GlobalSignal<(bool, bool)> = Signal::global(|| (window().is_some_and(|w| w.is_maximized()), true));
pub fn maximized() -> bool {
    STATE.read().0
}
pub fn focused() -> bool {
    STATE.read().1
}
pub fn minimize() {
    if let Some(w) = window() { w.set_minimized(true) }
}
pub fn toggle_maximize() {
    if let Some(w) = window() { w.set_maximized(!w.is_maximized()) }
}
/// Bring the window in front of the others.
pub fn show() {
    if let Some(w) = window() {
        w.set_minimized(false);
        w.focus_window();
    }
}
/// Make the button of the task bar blink, when the window is not in front.
pub fn call_attention() {
    if let Some(w) = window() { w.request_user_attention(Some(dioxus_native::winit::window::UserAttentionType::Informational)) }
}
/// Move the window with the pointer.
pub fn drag() {
    if let Some(w) = window() { let _ = w.drag_window(); }
}

pub fn close() {
    if let Some(w) = window() {
        remember(&*w);
    }
    if let Some(shell) = try_consume_context::<Arc<dyn blitz_traits::shell::ShellProvider>>() {
        shell.request_window_close();
    }
}

/// Keep the place and the size of the window for the next time.
fn remember(w: &dyn Window) {
    let maximized = w.is_maximized();
    let mut state: Value = std::fs::read(state_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| serde_json::json!({}));
    state["maximized"] = maximized.into();
    if !maximized && w.is_minimized() != Some(true) {
        let size = w.surface_size().to_logical::<f64>(w.scale_factor());
        state["width"] = size.width.round().into();
        state["height"] = size.height.round().into();
        if let Ok(p) = w.outer_position() {
            state["x"] = p.x.into();
            state["y"] = p.y.into();
        }
    }
    let _ = std::fs::create_dir_all(crate::paths::Paths::app_dir());
    let _ = std::fs::write(state_file(), state.to_string());
}

/// Listens to what happens to the window. Only used when there is one.
#[component]
pub fn WindowEvents() -> Element {
    let mut mods = use_signal(ModifiersState::empty);
    // the app was started again: show this window
    use_future(|| async {
        let Some(mut asked) = ASKED.take() else { return };
        while asked.next().await.is_some() { show(); }
    });
    use_window_event(move |e, _| match e {
        WindowEvent::ModifiersChanged(m) => mods.set(m.state()),
        WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
            let key = match &event.key_without_modifiers {
                WKey::Named(n) => format!("{n:?}"),
                WKey::Character(c) => c.to_lowercase(),
                _ => return,
            };
            press_key(&KeyPress { key, ctrl: mods.peek().control_key() || mods.peek().meta_key(), shift: mods.peek().shift_key() });
        }
        WindowEvent::Focused(on) => STATE.write().1 = *on,
        WindowEvent::SurfaceResized(_) => {
            let now = window().is_some_and(|w| w.is_maximized());
            if now != maximized() { STATE.write().0 = now }
        }
        WindowEvent::CloseRequested => {
            if let Some(w) = window() {
                remember(&*w);
            }
        }
        _ => {}
    });
    VNode::empty()
}

/// The thin borders that resize the window.
#[component]
pub fn ResizeEdges() -> Element {
    use ResizeDirection::*;
    let edges = [
        (North, "top-0 inset-x-0 h-[4px] cursor-ns-resize"), (South, "bottom-0 inset-x-0 h-[4px] cursor-ns-resize"),
        (West, "left-0 inset-y-0 w-[4px] cursor-ew-resize"), (East, "right-0 inset-y-0 w-[4px] cursor-ew-resize"),
        (NorthWest, "top-0 left-0 w-2 h-2 cursor-nwse-resize"), (NorthEast, "top-0 right-0 w-2 h-2 cursor-nesw-resize"),
        (SouthWest, "bottom-0 left-0 w-2 h-2 cursor-nesw-resize"), (SouthEast, "bottom-0 right-0 w-2 h-2 cursor-nwse-resize"),
    ];
    rsx! {
        for (dir, class) in edges {
            div { key: "{dir:?}", class: "fixed z-[99] {class}", onmousedown: move |_| if let Some(w) = window() { let _ = w.drag_resize_window(dir); } }
        }
    }
}
