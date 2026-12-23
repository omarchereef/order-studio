use std::time::{Duration, Instant};
use anyrender::{ImageRenderer, PaintScene, Scene};
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_dom::Document;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::ScopeId;
use order_studio::{paths::Paths, session::Session, ui};
fn main() {
    let (w, h) = (1920u32, 1040u32);
    let session = Session::open(Paths::from_env()).unwrap_or_else(|e| panic!("{}", e.0));
    let pictures = ui::images::Pictures::new(session.paths.clone(), None);
    let mut doc = ui::document(session, pictures);
    doc.inner.borrow_mut().set_viewport(Viewport::new(w, h, 1.0, ColorScheme::Light));
    doc.initial_build();
    let start = Instant::now();
    let mut px = vec![0u8; (w * h * 4) as usize];
    for page in ["/", "/projects", "/clients", "/notes", "/map"] {
        doc.vdom.in_scope(ScopeId::ROOT, || ui::ctx::go(page));
        while start.elapsed().as_millis() % 1500 < 1400 { doc.poll(None); doc.inner.borrow_mut().resolve(start.elapsed().as_secs_f64()); std::thread::sleep(Duration::from_millis(5)); }
        for glyphs in [false, true] {
            let mut r = VelloCpuImageRenderer::new(w, h);
            r.set_glyph_caching(glyphs);
            let (mut rec, mut rep, mut tot) = (0.0, 0.0, 0.0);
            let mut n = 0;
            for i in 0..12 {
                r.reset();
                let t = Instant::now();
                let mut scene = Scene::new();
                blitz_paint::paint_scene(&mut scene, &mut doc.inner.borrow_mut(), 1.0, w, h, 0, 0);
                let a = t.elapsed().as_secs_f64() * 1e3;
                n = scene.commands.len();
                let t = Instant::now();
                let mut b = 0.0;
                r.render(|s| { scene.replay(s, kurbo_id()); b = t.elapsed().as_secs_f64() * 1e3; }, &mut px);
                let c = t.elapsed().as_secs_f64() * 1e3;
                if i >= 2 { rec += a / 10.0; rep += b / 10.0; tot += c / 10.0; }
            }
            println!("{page} glyph cache {glyphs}: {n} commands, record {rec:.1}, encode {rep:.1}, encode + pixels {tot:.1}");
        }
    }
}
fn kurbo_id() -> peniko::kurbo::Affine { peniko::kurbo::Affine::IDENTITY }
