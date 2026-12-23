//! What stays in memory after going through the screens again and again.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::{Mutex, atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering::Relaxed}};
use std::time::{Duration, Instant};
use anyrender::Scene;
use blitz_dom::Document;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::ScopeId;
use order_studio::{paths::Paths, session::Session, ui};

static LIVE: AtomicIsize = AtomicIsize::new(0);
static ON: AtomicBool = AtomicBool::new(false);
static N: AtomicUsize = AtomicUsize::new(0);
static KEPT: Mutex<Option<HashMap<usize, (usize, Vec<usize>)>>> = Mutex::new(None);
thread_local!(static BUSY: Cell<bool> = const { Cell::new(false) });
struct A;
fn note(p: *mut u8, size: usize) {
    if !ON.load(Relaxed) || BUSY.get() { return; }
    // about one for each 64 KB
    let before = N.fetch_add(size, Relaxed);
    if before / 65536 == (before + size) / 65536 { return; }
    BUSY.set(true);
    let mut v = Vec::with_capacity(60);
    backtrace::trace(|f| { v.push(f.ip() as usize); v.len() < 60 });
    KEPT.lock().unwrap().get_or_insert_default().insert(p as usize, (size.max(65536), v));
    BUSY.set(false);
}
fn gone(p: *mut u8) {
    if BUSY.get() || !ON.load(Relaxed) { return; }
    BUSY.set(true);
    if let Some(m) = KEPT.lock().unwrap().as_mut() { m.remove(&(p as usize)); }
    BUSY.set(false);
}
unsafe impl GlobalAlloc for A {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { let p = unsafe { System.alloc(l) }; LIVE.fetch_add(l.size() as isize, Relaxed); note(p, l.size()); p }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as isize, Relaxed); gone(p); unsafe { System.dealloc(p, l) } }
}
#[global_allocator]
static G: A = A;
fn rss() -> usize { std::fs::read_to_string("/proc/self/status").unwrap().lines().find_map(|l| l.strip_prefix("RssAnon:")).unwrap().trim().trim_end_matches(" kB").trim().parse::<usize>().unwrap() / 1024 }

fn main() {
    let (w, h) = (1920u32, 1040u32);
    let session = Session::open(Paths::from_env()).unwrap_or_else(|e| panic!("{}", e.0));
    let pictures = ui::images::Pictures::new(session.paths.clone(), None);
    let mut doc = ui::document(session, pictures);
    doc.inner.borrow_mut().set_viewport(Viewport::new(w, h, 1.0, ColorScheme::Light));
    doc.initial_build();
    // RENDER=1: draws too
    let render = std::env::var("RENDER").is_ok();
    let mut renderer = <anyrender_vello_cpu::VelloCpuImageRenderer as anyrender::ImageRenderer>::new(w, h);
    let mut painter = softbuffer_window_renderer::damage::Painter::default();
    let mut pixels = vec![0u32; (w * h) as usize];
    let start = Instant::now();
    let pages: Vec<String> = std::env::var("PAGES").unwrap_or("/,/projects,/clients,/tasks,/boards/1,/notes,/finance,/invoices,/map".into()).split(',').map(Into::into).collect();
    for round in 0..std::env::var("ROUNDS").map_or(8, |r| r.parse().unwrap()) {
        if round == usize::from(!render) * 3 { ON.store(true, Relaxed); }
        for page in &pages {
            doc.vdom.in_scope(ScopeId::ROOT, || ui::ctx::go(page));
            let t = Instant::now();
            while t.elapsed() < Duration::from_millis(350) {
                doc.poll(None);
                doc.inner.borrow_mut().resolve(start.elapsed().as_secs_f64());
                let mut s = Scene::new();
                blitz_paint::paint_scene(&mut s, &mut doc.inner.borrow_mut(), 1.0, w, h, 0, 0);
                if render { painter.draw(&mut renderer, s, peniko::Color::WHITE, &mut pixels, w, h); }
                std::thread::sleep(Duration::from_millis(20));
            }
            if round == 0 { println!("  {page} {} MB in use, {} taken", LIVE.load(Relaxed) >> 20, rss()); }
        }
        println!("round {round}: {:.1} MB in use, {} MB taken", LIVE.load(Relaxed) as f64 / 1048576.0, rss());
    }
    ON.store(false, Relaxed);
    let kept = KEPT.lock().unwrap().take().unwrap();
    let mut groups: HashMap<Vec<String>, usize> = HashMap::new();
    for (size, trace) in kept.into_values() {
        let mut names = vec![];
        for ip in trace {
            backtrace::resolve(ip as *mut _, |s| if let Some(n) = s.name() { let n = format!("{n:#}"); if !["alloc::", "core::", "std::", "heap::", "hashbrown", "backtrace", "<alloc", "__rust", "<core", "<hashbrown"].iter().any(|x| n.starts_with(x)) { names.push(n) } });
            if names.len() >= 7 { break }
        }
        *groups.entry(names).or_default() += size;
    }
    let mut v: Vec<_> = groups.into_iter().collect();
    v.sort_by_key(|g| std::cmp::Reverse(g.1));
    for (names, size) in v.into_iter().take(14) { println!("{} KB\n    {}", size >> 10, names.iter().map(|n| n.chars().take(130).collect::<String>()).collect::<Vec<_>>().join("\n    ")); }
}
