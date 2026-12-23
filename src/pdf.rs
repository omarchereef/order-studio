//! Pages of HTML as a PDF: laid out by the engine of the interface, written as text and shapes (not as a picture).
use std::collections::HashMap;
use std::sync::Arc;

use anyrender::recording::RenderCommand;
use anyrender::{Paint, Scene};
use blitz_dom::DocumentConfig;
use blitz_html::HtmlDocument;
use blitz_traits::shell::{ColorScheme, Viewport};
use krilla::color::rgb;
use krilla::geom::{Path, PathBuilder, Point, Size, Transform};
use krilla::metadata::Metadata;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule, Stroke};
use krilla::surface::Surface;
use krilla::text::{Font, GlyphId, KrillaGlyph};
use peniko::kurbo::{Affine, BezPath, PathEl};
use skrifa::MetadataProvider;
use skrifa::raw::TableProvider;
use skrifa::raw::tables::gsub::{ExtensionSubtable, SingleSubst, SubstitutionLookup};

use crate::fail::Res;
use crate::invoice::{PAGE, Pages};
use crate::paths::Paths;
use crate::ui::{fonts, images::PicturesNow};

/// A CSS pixel is 3/4 of a point.
const POINT: f64 = 0.75;
/// White left at the end and at the start of a page inside a long document
const EDGE: f64 = 40.0;
/// What the foot of the sheet takes on the last page
const FOOT: f64 = 150.0;

fn lay_out(paths: &Paths, body: &str) -> blitz_dom::BaseDocument {
    let html = format!("<!DOCTYPE html><html><head><style>*{{box-sizing:border-box;margin:0;padding:0}}</style></head><body>{body}</body></html>");
    let mut doc = HtmlDocument::from_html(&html, DocumentConfig {
        viewport: Some(Viewport::new(PAGE.0 as u32, PAGE.1 as u32, 1.0, ColorScheme::Light)),
        net_provider: Some(Arc::new(PicturesNow(paths.clone()))),
        font_ctx: Some(fonts()),
        ..Default::default()
    }).into_inner();
    // the second time with the size of the pictures
    doc.resolve(0.0);
    doc.resolve(0.0);
    doc
}

/// `sheet` gives the HTML for some pages. Its elements of class `part` are never cut in two.
pub fn write(paths: &Paths, title: &str, sheet: &dyn Fn(&Pages) -> String) -> Res<Vec<u8>> {
    let mut pages = Pages { count: 1, gaps: vec![] };
    let mut doc = lay_out(paths, &sheet(&pages));
    // move down the first part that is cut, look again, and so on
    for _ in 0..200 {
        let parts = doc.query_selector_all(".part").map_err(|_| "The page could not be read")?;
        let places: Vec<(f64, f64)> = parts.iter().filter_map(|p| doc.get_client_bounding_rect(*p)).map(|r| (r.y, r.y + r.height)).collect();
        let cut = places.iter().enumerate().find_map(|(i, &(top, bottom))| {
            let gap = pages.gaps.iter().find(|g| g.0 == i).map_or(0.0, |g| g.1);
            let end = ((top + gap) / PAGE.1).floor() * PAGE.1 + PAGE.1;
            // a part longer than a page is cut anyway
            (gap == 0.0 && bottom > end - EDGE && bottom - top < PAGE.1 - 2.0 * EDGE).then_some((i, end + EDGE - top))
        });
        let last = places.last().map_or(0.0, |p| p.1);
        let count = ((last + FOOT) / PAGE.1).ceil().max(1.0) as usize;
        match cut {
            Some(gap) => pages.gaps.push(gap),
            None if count > pages.count => pages.count = count,
            None => break,
        }
        doc = lay_out(paths, &sheet(&pages));
    }

    let mut scene = Scene::default();
    blitz_paint::paint_scene(&mut scene, &mut doc, 1.0, PAGE.0 as u32, (PAGE.1 * pages.count as f64) as u32, 0, 0);
    let mut out = krilla::Document::new();
    out.set_metadata(Metadata::new().title(title.to_owned()).creator("Order Studio".into()));
    let mut fonts = Fonts::default();
    let size = PageSettings::from_wh((PAGE.0 * POINT) as f32, (PAGE.1 * POINT) as f32).ok_or("Bad page")?;
    for n in 0..pages.count {
        let mut page = out.start_page_with(size.clone());
        let mut surface = page.surface();
        let top = PAGE.1 * n as f64;
        draw(&mut surface, &scene, Affine::scale(POINT) * Affine::translate((0.0, -top)), &mut fonts);
        surface.finish();
        page.finish();
    }
    out.finish().map_err(|e| format!("The PDF could not be written: {e:?}").into())
}

/// The fonts used so far, with the letter of each of their glyphs so that the text can be searched and copied.
#[derive(Default)]
struct Fonts(HashMap<(u64, u32), Option<(Font, HashMap<u32, char>)>>);

impl Fonts {
    fn get(&mut self, data: &peniko::FontData) -> Option<&(Font, HashMap<u32, char>)> {
        self.0.entry((data.data.id(), data.index)).or_insert_with(|| {
            let bytes = data.data.data();
            let font = Font::new(bytes.to_vec().into(), data.index)?;
            let face = skrifa::FontRef::from_index(bytes, data.index).ok()?;
            let mut letters = face.charmap().mappings().fold(HashMap::new(), |mut m, (c, g)| {
                if let Some(c) = char::from_u32(c) { m.entry(g.to_u32()).or_insert(c); }
                m
            });
            for (from, to) in other_shapes(&face) {
                if let Some(c) = letters.get(&from).copied() { letters.entry(to).or_insert(c); }
            }
            Some((font, letters))
        }).as_ref()
    }
}

/// The glyphs a font draws in place of another one, such as a higher hyphen between capitals: they stand for the same letter.
fn other_shapes(face: &skrifa::FontRef) -> Vec<(u32, u32)> {
    let mut out = vec![];
    let mut add = |s: SingleSubst| match s {
        SingleSubst::Format1(s) => if let Ok(c) = s.coverage() { out.extend(c.iter().map(|g| (g.to_u32(), (g.to_u32() as u16).wrapping_add_signed(s.delta_glyph_id()).into()))) },
        SingleSubst::Format2(s) => if let Ok(c) = s.coverage() { out.extend(c.iter().zip(s.substitute_glyph_ids()).map(|(g, to)| (g.to_u32(), to.get().to_u32()))) },
        _ => {}
    };
    let Ok(lookups) = face.gsub().and_then(|g| g.lookup_list()) else { return vec![] };
    for lookup in lookups.lookups().iter().flatten() {
        match lookup {
            SubstitutionLookup::Single(l) => l.subtables().iter().flatten().for_each(&mut add),
            SubstitutionLookup::Extension(l) => for x in l.subtables().iter().flatten() {
                if let ExtensionSubtable::Single(x) = x && let Ok(s) = x.extension() { add(s) }
            },
            _ => {}
        }
    }
    out
}

fn matrix(a: Affine) -> Transform {
    let [sx, ky, kx, sy, tx, ty] = a.as_coeffs().map(|v| v as f32);
    Transform::from_row(sx, ky, kx, sy, tx, ty)
}
fn path(shape: &BezPath) -> Option<Path> {
    let mut b = PathBuilder::new();
    let p = |p: peniko::kurbo::Point| (p.x as f32, p.y as f32);
    for el in shape.elements() {
        match *el {
            PathEl::MoveTo(a) => { let (x, y) = p(a); b.move_to(x, y) }
            PathEl::LineTo(a) => { let (x, y) = p(a); b.line_to(x, y) }
            PathEl::QuadTo(a, z) => { let ((ax, ay), (x, y)) = (p(a), p(z)); b.quad_to(ax, ay, x, y) }
            PathEl::CurveTo(a, c, z) => { let ((ax, ay), (cx, cy), (x, y)) = (p(a), p(c), p(z)); b.cubic_to(ax, ay, cx, cy, x, y) }
            PathEl::ClosePath => b.close(),
        }
    }
    b.finish()
}
fn part(v: f32) -> NormalizedF32 {
    NormalizedF32::new(v.clamp(0.0, 1.0)).unwrap_or(NormalizedF32::ONE)
}
fn rule(fill: peniko::Fill) -> FillRule {
    if fill == peniko::Fill::EvenOdd { FillRule::EvenOdd } else { FillRule::NonZero }
}
fn ink(paint: &Paint, alpha: f32) -> Option<(rgb::Color, NormalizedF32)> {
    let Paint::Solid(c) = paint else { return None };
    let c = c.to_rgba8();
    (c.a > 0).then(|| (rgb::Color::new(c.r, c.g, c.b), part(f32::from(c.a) / 255.0 * alpha)))
}

/// What our sheets use: text, plain shapes, pictures, clips, opacity and "multiply". Shadows and gradients are left out.
fn draw(s: &mut Surface, scene: &Scene, page: Affine, fonts: &mut Fonts) {
    // how many things each layer pushed
    let mut layers: Vec<usize> = vec![];
    for command in &scene.commands {
        match command {
            RenderCommand::PushLayer(l) => {
                let mut n = clip(s, page * l.transform, &l.clip, l.fill);
                if l.blend.mix == peniko::Mix::Multiply { s.push_blend_mode(krilla::blend::BlendMode::Multiply); n += 1; }
                if l.alpha < 1.0 { s.push_opacity(part(l.alpha)); n += 1; }
                layers.push(n);
            }
            RenderCommand::PushClipLayer(l) => layers.push(clip(s, page * l.transform, &l.clip, l.fill)),
            RenderCommand::PushMaskLayer(_) => layers.push(0),
            RenderCommand::PopLayer => for _ in 0..layers.pop().unwrap_or(0) { s.pop() },
            RenderCommand::Fill(f) => {
                let Some(shape) = path(&f.shape) else { continue };
                s.push_transform(&matrix(page * f.transform));
                if let Paint::Image(brush) = &f.brush {
                    let (w, h) = (brush.image.width, brush.image.height);
                    let mut pixels = brush.image.data.data().to_vec();
                    if brush.image.format == peniko::ImageFormat::Bgra8 { pixels.chunks_exact_mut(4).for_each(|p| p.swap(0, 2)) }
                    if let Some(size) = Size::from_wh(w as f32, h as f32).filter(|_| pixels.len() == (w * h * 4) as usize) {
                        s.push_clip_path(&shape, &rule(f.fill));
                        s.push_transform(&matrix(f.brush_transform.unwrap_or_default()));
                        s.draw_image(krilla::image::Image::from_rgba8(pixels, w, h), size);
                        s.pop();
                        s.pop();
                    }
                } else if let Some((color, opacity)) = ink(&f.brush, 1.0) {
                    s.set_stroke(None);
                    s.set_fill(Some(Fill { paint: color.into(), opacity, rule: rule(f.fill) }));
                    s.draw_path(&shape);
                }
                s.pop();
            }
            RenderCommand::Stroke(l) => {
                if let (Some(shape), Some((color, opacity))) = (path(&l.shape), ink(&l.brush, 1.0)) {
                    s.push_transform(&matrix(page * l.transform));
                    s.set_fill(None);
                    s.set_stroke(Some(Stroke { paint: color.into(), opacity, width: l.style.width as f32, ..Stroke::default() }));
                    s.draw_path(&shape);
                    s.pop();
                }
            }
            RenderCommand::GlyphRun(run) => {
                let at = page * run.transform;
                let Some(first) = run.glyphs.first() else { continue };
                // a run of another page
                let y = (at * peniko::kurbo::Point::new(first.x.into(), first.y.into())).y;
                if y < -20.0 || y > PAGE.1 * POINT + 20.0 { continue }
                let (Some((font, letters)), Some((color, opacity))) = (fonts.get(&run.font_data), ink(&run.brush, run.brush_alpha)) else { continue };
                let mut text = String::new();
                let size = run.font_size;
                let glyphs: Vec<KrillaGlyph> = run.glyphs.iter().enumerate().map(|(i, g)| {
                    let from = text.len();
                    text.push(letters.get(&g.id).copied().unwrap_or(' '));
                    let next = run.glyphs.get(i + 1).map_or(0.0, |n| n.x - g.x);
                    KrillaGlyph::new(GlyphId::new(g.id), next / size, 0.0, (first.y - g.y) / size, 0.0, from..text.len(), None)
                }).collect();
                s.push_transform(&matrix(at));
                s.set_stroke(None);
                s.set_fill(Some(Fill { paint: color.into(), opacity, rule: FillRule::NonZero }));
                s.draw_glyphs(Point::from_xy(first.x, first.y), &glyphs, font.clone(), &text, size, false);
                s.pop();
            }
            RenderCommand::BoxShadow(_) => {}
        }
    }
}
fn clip(s: &mut Surface, at: Affine, shape: &BezPath, fill: peniko::Fill) -> usize {
    let mut shape = shape.clone();
    shape.apply_affine(at);
    path(&shape).map_or(0, |p| { s.push_clip_path(&p, &rule(fill)); 1 })
}
