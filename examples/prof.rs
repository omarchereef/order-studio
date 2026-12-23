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
        let mut r = VelloCpuImageRenderer::new(w, h);
        for what in ["all", "no shadows", "no images", "no layers", "no texts", "no paths"] {
            let mut scene = Scene::new();
            blitz_paint::paint_scene(&mut scene, &mut doc.inner.borrow_mut(), 1.0, w, h, 0, 0);
            use anyrender::recording::RenderCommand::*;
            scene.commands.retain(|c| match (what, c) { ("no shadows", BoxShadow(_)) | ("no layers", PushLayer(_) | PushClipLayer(_) | PopLayer) | ("no texts", GlyphRun(_)) => false, ("no images", Fill(f)) => !matches!(f.brush, anyrender::Paint::Image(_)), ("no paths", Fill(f)) => matches!(f.brush, anyrender::Paint::Image(_)), ("no paths", Stroke(_)) => false, _ => true });
            let n = scene.commands.len();
            let mut best = f64::MAX;
            let mut enc = 0.0;
            for _ in 0..6 { let sc = scene.clone(); r.reset(); let t = Instant::now(); let mut e = 0.0; r.render(|s| { s.fill(peniko::Fill::NonZero, kurbo_id(), peniko::Color::WHITE, None, &peniko::kurbo::Rect::new(0.0, 0.0, 1920.0, 1040.0), anyrender::AntiAliasing::Enabled); sc.replay(s, kurbo_id()); e = t.elapsed().as_secs_f64() * 1e3 }, &mut px); let v = t.elapsed().as_secs_f64() * 1e3; if v < best { best = v; enc = e } }
            println!("{page} {what}: {n} commands, encode {enc:.1}, total {best:.1}");
        }
    }
}
fn kurbo_id() -> peniko::kurbo::Affine { peniko::kurbo::Affine::IDENTITY }
