//! How long the app takes to draw what someone does with it, and how much memory it keeps.
//!
//! `SIZE=1920x1040 cargo run --release --example perf`, with the data folder in `ORDER_STUDIO_DATA`.
//! `PAGE=/map` looks at one screen, `SCALE=1.25` at a scaled one. `CHECK=1` compares every frame, of which only parts are
//! drawn, with the same frame drawn completely. `FLICKER=1` looks for pictures that come and go.
//! `FILM=dir` keeps pictures of how a screen comes in.
use std::time::{Duration, Instant};

use anyrender::{ImageRenderer, Scene};
use softbuffer_window_renderer::damage::Painter;
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_dom::Document;
use blitz_traits::events::*;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::DioxusDocument;
use dioxus_native::prelude::{Modifiers, ScopeId};
use order_studio::{paths::Paths, session::Session, ui};

const BASE: peniko::Color = peniko::Color::from_rgb8(250, 248, 255);

/// The scale of the screen: `SCALE=1.25`
fn scale() -> f64 {
    std::env::var("SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0)
}

fn memory() -> f64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines().find_map(|l| l.strip_prefix("RssAnon:")).and_then(|l| l.trim().trim_end_matches(" kB").trim().parse::<f64>().ok()).unwrap_or(0.0) / 1024.0
}

fn save_picture(file: &str, pixels: &[u32], w: u32, h: u32) {
    let rgb: Vec<u8> = pixels.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
    image::save_buffer(file, &rgb, w, h, image::ColorType::Rgb8).unwrap();
}

struct App {
    doc: DioxusDocument,
    renderer: VelloCpuImageRenderer,
    painter: Painter,
    pixels: Vec<u32>,
    size: (u32, u32),
    start: Instant,
    checked: u32,
    wrong: u32,
}
impl App {
    /// One picture of the window, as the app makes it: (data and components, style and layout, drawing)
    fn frame(&mut self) -> [f64; 3] {
        let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
        let t = Instant::now();
        self.doc.poll(None);
        let poll = ms(t);
        let t = Instant::now();
        self.doc.inner.borrow_mut().resolve(self.start.elapsed().as_secs_f64());
        let resolve = ms(t);
        let t = Instant::now();
        let (w, h) = self.size;
        let mut scene = Scene::new();
        blitz_paint::paint_scene(&mut scene, &mut self.doc.inner.borrow_mut(), scale(), w, h, 0, 0);
        self.painter.draw(&mut self.renderer, scene, BASE, &mut self.pixels, w, h);
        let time = [poll, resolve, ms(t)];
        if std::env::var("CHECK").is_ok() {
            let mut scene = Scene::new();
            blitz_paint::paint_scene(&mut scene, &mut self.doc.inner.borrow_mut(), scale(), w, h, 0, 0);
            let mut whole = vec![0; self.pixels.len()];
            Painter::default().draw(&mut VelloCpuImageRenderer::new(w, h), scene, BASE, &mut whole, w, h);
            let far = |a: u32, b: u32| (0..3).any(|k| ((a >> (k * 8)) as u8).abs_diff((b >> (k * 8)) as u8) > 6);
            let wrong = whole.iter().zip(&self.pixels).filter(|(a, b)| far(**a, **b)).count();
            self.checked += 1;
            if wrong > 0 {
                self.wrong += 1;
                if self.wrong < 6 { save_picture(&format!("{}/order-studio-wrong{}a.png", std::env::temp_dir().display(), self.wrong), &self.pixels, w, h); save_picture(&format!("{}/order-studio-wrong{}b.png", std::env::temp_dir().display(), self.wrong), &whole, w, h); }
            }
        }
        time
    }
    fn settle(&mut self) {
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(700) {
            self.frame();
        }
    }
    fn coords(x: f32, y: f32) -> PointerCoords {
        PointerCoords { page_x: x, page_y: y, screen_x: x, screen_y: y, client_x: x, client_y: y }
    }
    fn hover(&mut self, x: f32, y: f32) {
        self.doc.handle_ui_event(UiEvent::PointerMove(BlitzPointerEvent {
            id: BlitzPointerId::mouse(), is_primary: true, coords: Self::coords(x, y), button: MouseEventButton::Main, buttons: MouseEventButtons::None,
            mods: Modifiers::empty(), details: PointerDetails::default(), element: Default::default(), active_pointers: Default::default(),
        }));
    }
    fn wheel(&mut self, dy: f64) {
        let coords = Self::coords(self.size.0 as f32 * 0.6, self.size.1 as f32 * 0.6);
        self.doc.handle_ui_event(UiEvent::Wheel(BlitzWheelEvent { phase: Default::default(), source: Default::default(), delta: BlitzWheelDelta::Lines(0.0, dy), coords, buttons: MouseEventButtons::None, mods: Modifiers::empty(), element: Default::default() }));
    }
    fn measure(&mut self, name: &str, frames: usize, mut act: impl FnMut(&mut App, usize)) {
        let mut all = vec![];
        for i in 0..frames {
            let t = Instant::now();
            act(self, i);
            let event = t.elapsed().as_secs_f64() * 1000.0;
            let [a, b, c] = self.frame();
            std::thread::sleep(Duration::from_secs_f64(1.0 / 60.0).saturating_sub(t.elapsed()));
            all.push([event + a + b + c, event, a, b, c]);
        }
        all.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let n = all.len() as f64;
        let mean = |k: usize| all.iter().map(|f| f[k]).sum::<f64>() / n;
        println!("{name:<34} {:6.1} ms (event {:5.1}, components {:5.1}, layout {:5.1}, drawing {:5.1})  slowest {:6.1}", mean(0), mean(1), mean(2), mean(3), mean(4), all.last().unwrap()[0]);
    }
}

/// Look for pictures that come and go while the pointer rests, or right after something changed.
fn flicker(app: &mut App) {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let (w, h) = app.size;
    let save = std::env::var("FLICKER").unwrap_or_default();
    let shot = |app: &mut App| { app.frame(); let mut s = DefaultHasher::new(); app.pixels.hash(&mut s); s.finish() };
    // the pointer going over the map in small steps, and resting there
    app.doc.vdom.in_scope(ScopeId::ROOT, || ui::ctx::go("/map"));
    app.settle();
    let (mut at_rest, mut jumps, mut before) = (0, 0, app.pixels.clone());
    for i in 0..200 {
        app.hover(w as f32 * (0.15 + 0.003 * i as f32), h as f32 * 0.447);
        let first = shot(app);
        // how much of the window is different from the step before
        let changed = app.pixels.iter().zip(&before).filter(|(a, b)| a != b).count();
        if changed > 5000 { jumps += 1 }
        before.copy_from_slice(&app.pixels);
        if (0..4).map(|_| shot(app)).any(|x| x != first) { at_rest += 1 }
    }
    println!("map, 200 small steps: the whole map changed at once {jumps} times; changed again while the pointer rests {at_rest} times");
    for page in ["/map", "/", "/projects", "/clients", "/boards/1"] {
        app.doc.vdom.in_scope(ScopeId::ROOT, || ui::ctx::go(page));
        app.settle();
        let (mut resting, mut brief, mut n) = (0, 0, 0);
        for i in 0..70 {
            if i % 7 == 6 { app.wheel(if i % 14 == 6 { -3.0 } else { 3.0 }) } else { app.hover(w as f32 * (0.2 + 0.075 * (i % 10) as f32), h as f32 * (0.25 + 0.1 * (i / 10) as f32)) }
            let first = shot(app);
            let keep = app.pixels.clone();
            let next: Vec<u64> = (0..6).map(|_| shot(app)).collect();
            let changes = std::iter::once(&first).chain(&next).zip(&next).filter(|(a, b)| a != b).count();
            if changes > 0 {
                brief += 1;
                if save.len() > 1 && n < 3 {
                    n += 1;
                    let name = page.replace('/', "_");
                    save_picture(&format!("{save}/{name}{i}a.png"), &keep, w, h);
                    save_picture(&format!("{save}/{name}{i}b.png"), &app.pixels, w, h);
                }
            }
            let t = Instant::now();
            while t.elapsed() < Duration::from_millis(400) { app.frame(); }
            let (a, b, c) = (shot(app), shot(app), shot(app));
            if a != b || b != c { resting += 1 }
        }
        println!("{page}: of 70 moves, the picture changed again after the first one {brief} times, and never came to rest {resting} times");
    }
}

fn main() {
    let size = std::env::var("SIZE").unwrap_or_else(|_| "1920x1040".into());
    let (w, h) = size.split_once('x').map(|(w, h)| (w.parse().unwrap(), h.parse().unwrap())).unwrap();
    let session = Session::open(Paths::from_env()).unwrap_or_else(|e| panic!("{}", e.0));
    let pictures = ui::images::Pictures::new(session.paths.clone(), None);
    let mut doc = ui::document(session, pictures);
    doc.inner.borrow_mut().set_viewport(Viewport::new(w, h, scale() as f32, ColorScheme::Light));
    doc.initial_build();
    let mut app = App { doc, renderer: VelloCpuImageRenderer::new(w, h), pixels: vec![0; (w * h) as usize], painter: Painter::default(), size: (w, h), start: Instant::now(), checked: 0, wrong: 0 };
    app.settle();
    println!("started: {:.0} MB", memory());
    if std::env::var("FLICKER").is_ok() { return flicker(&mut app); }
    let (cx, cy) = (w as f32 * 0.6, h as f32 * 0.6);
    let rounds: usize = std::env::var("ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(3);
    for round in 0..rounds {
        let only = std::env::var("PAGE").unwrap_or_default();
        for page in ["/", "/projects", "/clients", "/tasks", "/boards/1", "/notes", "/finance", "/invoices", "/map"].into_iter().filter(|p| only.is_empty() || *p == only) {
            app.doc.vdom.in_scope(ScopeId::ROOT, || ui::ctx::go(page));
            if round == 0 {
                app.measure(&format!("{page} open"), 1, |_, _| {});
                // the cards that come in, the numbers that count, the bars that grow
                let film = std::env::var("FILM").ok();
                app.measure(&format!("{page} comes in"), 50, |a, i| if let Some(dir) = film.as_ref().filter(|_| i % 6 == 0) { save_picture(&format!("{dir}/{}{i:02}.png", page.replace('/', "_")), &a.pixels, w, h) });
            }
            app.settle();
            if round == 0 {
                app.measure(&format!("{page} still"), 10, |_, _| {});
                app.measure(&format!("{page} hover"), 30, |a, i| a.hover(cx - 200.0 + i as f32 * 14.0, cy - 100.0 + i as f32 * 6.0));
                app.measure(&format!("{page} wheel"), 100, |a, i| if i % 8 == 0 { a.wheel(if i < 60 { -3.0 } else { 3.0 }) });
            }
            println!("    {page}: {:.0} MB{}", memory(), if app.checked > 0 { format!(", {} of {} frames are not like the whole", app.wrong, app.checked) } else { String::new() });
        }
    }
}
