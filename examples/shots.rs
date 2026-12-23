//! Draw screens of the app without a window, to look at them or compare them.
//!
//! `cargo run --example shots -- OUT_DIR "/projects|en|light" "/|ar|dark|click=300,200;wait=500;type=abc;key=Enter;menu=400,300" …`
//! uses the data folder in `ORDER_STUDIO_DATA`.
use std::time::{Duration, Instant};

use anyrender::render_to_buffer;
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_traits::events::*;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::DioxusDocument;
use blitz_dom::Document;
use dioxus_native::prelude::ScopeId;
use dioxus_native::prelude::{Code, Key, Location, Modifiers};
use order_studio::paths::Paths;
use order_studio::session::Session;
use order_studio::ui;
use order_studio::ui::kit::{KeyPress, press_key};

static SIZE: std::sync::LazyLock<(u32, u32)> = std::sync::LazyLock::new(|| {
    // `SIZE=1100x760`
    let size = std::env::var("SIZE").unwrap_or_else(|_| "1440x900".into());
    let (w, h) = size.split_once('x').expect("WIDTHxHEIGHT");
    (w.parse().unwrap(), h.parse().unwrap())
});

struct Screen {
    doc: DioxusDocument,
    start: Instant,
}
impl Screen {
    fn pump(&mut self, ms: u64) {
        let until = Instant::now() + Duration::from_millis(ms);
        loop {
            self.doc.poll(None);
            let t = self.start.elapsed().as_secs_f64();
            self.doc.inner.borrow_mut().resolve(t);
            if Instant::now() >= until { break }
            std::thread::sleep(Duration::from_millis(15));
        }
    }
    fn event(&mut self, e: UiEvent) {
        self.doc.handle_ui_event(e);
    }
    fn pointer(&self, x: f32, y: f32, button: MouseEventButton, buttons: MouseEventButtons) -> BlitzPointerEvent {
        BlitzPointerEvent {
            id: BlitzPointerId::mouse(), is_primary: true,
            coords: PointerCoords { page_x: x, page_y: y, screen_x: x, screen_y: y, client_x: x, client_y: y },
            button, buttons, mods: Modifiers::empty(), details: PointerDetails::default(), element: Default::default(), active_pointers: Default::default(),
        }
    }
    fn mouse(&mut self, what: &str, x: f32, y: f32) {
        let main = MouseEventButton::Main;
        match what {
            "move" => { let e = self.pointer(x, y, main, MouseEventButtons::None); self.event(UiEvent::PointerMove(e)) }
            "drag" => { let e = self.pointer(x, y, main, MouseEventButtons::Primary); self.event(UiEvent::PointerMove(e)) }
            "down" => { self.mouse("move", x, y); let e = self.pointer(x, y, main, MouseEventButtons::Primary); self.event(UiEvent::PointerDown(e)) }
            "up" => { let e = self.pointer(x, y, main, MouseEventButtons::None); self.event(UiEvent::PointerUp(e)) }
            "menu" => {
                self.mouse("move", x, y);
                let e = self.pointer(x, y, MouseEventButton::Secondary, MouseEventButtons::Secondary);
                self.event(UiEvent::PointerDown(e));
                let e = self.pointer(x, y, MouseEventButton::Secondary, MouseEventButtons::None);
                self.event(UiEvent::PointerUp(e));
            }
            _ => { self.mouse("down", x, y); self.mouse("up", x, y) }
        }
    }
    fn key(&mut self, key: Key) {
        let text = match &key { Key::Character(c) => Some(c.as_str().into()), _ => None };
        let name = match &key { Key::Character(c) => c.to_string(), k => k.to_string() };
        self.doc.vdom.in_scope(ScopeId::ROOT, || press_key(&KeyPress { key: name, ctrl: false, shift: false }));
        let e = |state| BlitzKeyEvent { key: key.clone(), code: Code::Unidentified, modifiers: Modifiers::empty(), location: Location::Standard, is_auto_repeating: false, is_composing: false, state, text: text.clone() };
        let (down, up) = (e(KeyState::Pressed), e(KeyState::Released));
        self.event(UiEvent::KeyDown(down));
        self.event(UiEvent::KeyUp(up));
    }
    fn act(&mut self, step: &str) {
        let (what, arg) = step.split_once('=').unwrap_or((step, ""));
        let xy = || arg.split_once(',').map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap())).unwrap_or((0.0f32, 0.0f32));
        match what {
            "wait" => self.pump(arg.parse().unwrap()),
            "type" => arg.chars().for_each(|c| self.key(Key::Character(c.to_string()))),
            "key" => self.key(arg.parse().unwrap()),
            "wheel" => {
                let (x, y) = xy();
                let coords = PointerCoords { page_x: x, page_y: 450.0, screen_x: x, screen_y: 450.0, client_x: x, client_y: 450.0 };
                self.mouse("move", x, 450.0);
                self.event(UiEvent::Wheel(BlitzWheelEvent { phase: Default::default(), source: Default::default(), delta: BlitzWheelDelta::Pixels(0.0, -f64::from(y)), coords, buttons: MouseEventButtons::None, mods: Modifiers::empty(), element: Default::default() }));
            }
            // drop=x,y,/path/of/a/file : a file of the computer dropped there
            "drop" => {
                let mut parts = arg.splitn(3, ',');
                let mut n = || parts.next().unwrap();
                let (x, y): (f32, f32) = (n().parse().unwrap(), n().parse().unwrap());
                let mut data = BlitzDataTransfer::new();
                data.add_file(n().into());
                let coords = PointerCoords { page_x: x, page_y: y, screen_x: x, screen_y: y, client_x: x, client_y: y };
                let e = BlitzDragEvent::new(coords, data);
                self.event(UiEvent::DragOver(e.clone()));
                self.event(UiEvent::Drop(e));
            }
            _ => { let (x, y) = xy(); self.mouse(what, x, y) }
        }
        self.pump(120);
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("the folder for the pictures");
    let session = Session::open(Paths::from_env()).unwrap_or_else(|e| panic!("{}", e.0));
    let pictures = ui::images::Pictures::new(session.paths.clone(), None);
    let mut doc = ui::document(session, pictures);
    doc.inner.borrow_mut().set_viewport(Viewport::new(SIZE.0, SIZE.1, 1.0, ColorScheme::Light));
    doc.initial_build();
    let mut s = Screen { doc, start: Instant::now() };
    s.pump(300);
    for (i, shot) in args.enumerate() {
        let p: Vec<&str> = shot.split('|').collect();
        s.doc.vdom.in_scope(ScopeId::ROOT, || {
            ui::ctx::go(p[0]);
            ui::ctx::set_lang(p.get(1).unwrap_or(&"en"));
            ui::ctx::set_dark(p.get(2) == Some(&"dark"));
        });
        s.pump(900);
        for step in p.get(3).unwrap_or(&"").split(';').filter(|s| !s.is_empty()) {
            s.act(step);
        }
        s.pump(700);
        let t = Instant::now();
        s.doc.inner.borrow_mut().resolve(s.start.elapsed().as_secs_f64());
        let resolve = t.elapsed();
        let t = Instant::now();
        let pixels = render_to_buffer::<VelloCpuImageRenderer, _>(|scene| blitz_paint::paint_scene(scene, &mut s.doc.inner.borrow_mut(), 1.0, SIZE.0, SIZE.1, 0, 0), SIZE.0, SIZE.1);
        let name = format!("{out}/{i:02}{}-{}-{}.png", p[0].replace(['/', '?', '='], "_"), p.get(1).unwrap_or(&"en"), p.get(2).unwrap_or(&"light"));
        image::save_buffer(&name, &pixels, SIZE.0, SIZE.1, image::ColorType::Rgba8).unwrap();
        println!("{name} resolve {resolve:?} paint {:?}", t.elapsed());
    }
}
