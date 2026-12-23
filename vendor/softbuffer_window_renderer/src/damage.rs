//! Order Studio: draws only what is different from the picture before.
//!
//! The page is recorded as a list of drawing commands and compared with the list of the frame before. Only the
//! rectangles that changed are drawn again; what was scrolled is moved, and only the part that came in is drawn.
use anyrender::{ImageRenderer, PaintScene, Scene};
use anyrender::recording::RenderCommand;
use kurbo::{Affine, Rect, Shape, Stroke, Vec2};
use peniko::{Color, Fill, Style};
use std::collections::HashMap;

/// A rectangle of whole pixels: left, top, right, bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}
impl Area {
    const NONE: Area = Area { x0: 0, y0: 0, x1: 0, y1: 0 };
    fn new(r: Rect) -> Self {
        let n = |v: f64| v.clamp(-1e6, 1e6) as i32;
        Self { x0: n(r.x0.floor()), y0: n(r.y0.floor()), x1: n(r.x1.ceil()), y1: n(r.y1.ceil()) }
    }
    pub fn is_empty(self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }
    fn size(self) -> i64 {
        if self.is_empty() { 0 } else { i64::from(self.x1 - self.x0) * i64::from(self.y1 - self.y0) }
    }
    fn and(self, o: Area) -> Area {
        let a = Area { x0: self.x0.max(o.x0), y0: self.y0.max(o.y0), x1: self.x1.min(o.x1), y1: self.y1.min(o.y1) };
        if a.is_empty() { Area::NONE } else { a }
    }
    fn or(self, o: Area) -> Area {
        if self.is_empty() { return o; }
        if o.is_empty() { return self; }
        Area { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
    fn moved(self, dy: i32) -> Area {
        if self.is_empty() { self } else { Area { y0: self.y0 + dy, y1: self.y1 + dy, ..self } }
    }
    fn holds(self, o: Area) -> bool {
        o.is_empty() || (self.x0 <= o.x0 && self.y0 <= o.y0 && self.x1 >= o.x1 && self.y1 >= o.y1)
    }
}

/// What is known about a command: the pixels it can touch, and the layers it is in.
#[derive(Clone, Copy)]
struct Info {
    area: Area,
    /// The layer the command is in (the place of its push command); for the end of a layer, the layer itself
    layer: Option<u32>,
}

#[derive(Default)]
struct Frame {
    scene: Scene,
    info: Vec<Info>,
}

fn transform_of(c: &RenderCommand) -> Option<Affine> {
    Some(match c {
        RenderCommand::PushLayer(c) => c.transform,
        RenderCommand::PushClipLayer(c) => c.transform,
        RenderCommand::PushMaskLayer(c) => c.transform,
        RenderCommand::PopLayer => return None,
        RenderCommand::Stroke(c) => c.transform,
        RenderCommand::Fill(c) => c.transform,
        RenderCommand::GlyphRun(c) => c.transform,
        RenderCommand::BoxShadow(c) => c.transform,
    })
}

fn stroke_reach(s: &Stroke) -> f64 {
    s.width / 2.0 * s.miter_limit.clamp(1.0, 4.0)
}

/// The pixels a command can touch, without the layers it is in.
fn reach(c: &RenderCommand) -> Rect {
    match c {
        RenderCommand::PushLayer(c) => c.transform.transform_rect_bbox(c.clip.bounding_box()),
        RenderCommand::PushClipLayer(c) => c.transform.transform_rect_bbox(c.clip.bounding_box()),
        RenderCommand::PushMaskLayer(c) => c.transform.transform_rect_bbox(c.clip.bounding_box()),
        RenderCommand::PopLayer => Rect::ZERO,
        RenderCommand::Stroke(c) => { let w = stroke_reach(&c.style); c.transform.transform_rect_bbox(c.shape.bounding_box().inflate(w, w)).inflate(1.0, 1.0) }
        RenderCommand::Fill(c) => c.transform.transform_rect_bbox(c.shape.bounding_box()),
        RenderCommand::GlyphRun(c) => {
            let mut b = Rect::new(f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for g in &c.glyphs { let (x, y) = (f64::from(g.x), f64::from(g.y)); b = Rect::new(b.x0.min(x), b.y0.min(y), b.x1.max(x), b.y1.max(y)); }
            if c.glyphs.is_empty() { return Rect::ZERO; }
            // the largest letters stay well inside of this
            let s = f64::from(c.font_size) + if let Style::Stroke(s) = &c.style { stroke_reach(s) } else { 0.0 };
            c.transform.transform_rect_bbox(Rect::new(b.x0 - s, b.y0 - s * 1.4, b.x1 + s * 2.0, b.y1 + s * 0.8))
        }
        RenderCommand::BoxShadow(c) => {
            let far = c.std_dev.max(0.0) * 3.0 + c.spread.abs();
            let r = c.box_shape.rect;
            c.transform.transform_rect_bbox((r + c.offset).inflate(far, far).union(r))
        }
    }
}

impl Frame {
    fn new(mut scene: Scene, window: Area) -> Self {
        // borders without a width have no numbers in their shape: nothing to draw, and never equal to themselves
        scene.commands.retain(|c| !matches!(c, RenderCommand::Fill(c) if c.shape.is_nan() || c.shape.bounding_box().area() == 0.0));
        let mut open: Vec<(u32, Area)> = vec![];
        let info = scene.commands.iter().enumerate().map(|(i, c)| {
            let (layer, clip) = open.last().map_or((None, window), |l| (Some(l.0), l.1));
            match c {
                RenderCommand::PopLayer => { let l = open.pop(); Info { area: l.map_or(Area::NONE, |l| l.1), layer: l.map(|l| l.0) } }
                _ => {
                    let area = Area::new(reach(c)).and(clip);
                    if matches!(c, RenderCommand::PushLayer(_) | RenderCommand::PushClipLayer(_) | RenderCommand::PushMaskLayer(_)) { open.push((i as u32, area)) }
                    Info { area, layer }
                }
            }
        }).collect();
        Self { scene, info }
    }
    /// Whether the command is inside of that layer (at any depth).
    fn inside(&self, mut i: usize, layer: usize) -> bool {
        while let Some(l) = self.info[i].layer {
            if l as usize == layer { return true; }
            if l as usize == i { return false; }
            i = l as usize;
        }
        false
    }
}

/// The same drawing, `by` further.
fn same(a: &RenderCommand, b: &RenderCommand, by: Vec2) -> bool {
    use RenderCommand::*;
    let near = |a: Affine, b: Affine| {
        let (a, b) = (a.as_coeffs(), b.as_coeffs());
        (0..4).all(|i| (a[i] - b[i]).abs() < 1e-6) && (a[4] + by.x - b[4]).abs() < 1e-3 && (a[5] + by.y - b[5]).abs() < 1e-3
    };
    match (a, b) {
        (PopLayer, PopLayer) => true,
        (PushLayer(a), PushLayer(b)) => near(a.transform, b.transform) && a.alpha == b.alpha && a.blend == b.blend && a.fill == b.fill && a.clip == b.clip && a.filter == b.filter && a.backdrop_filter == b.backdrop_filter,
        (PushClipLayer(a), PushClipLayer(b)) => near(a.transform, b.transform) && a.fill == b.fill && a.clip == b.clip,
        (PushMaskLayer(a), PushMaskLayer(b)) => near(a.transform, b.transform) && a.fill == b.fill && a.mode == b.mode && a.clip == b.clip,
        (Stroke(a), Stroke(b)) => near(a.transform, b.transform) && a.brush == b.brush && a.brush_transform == b.brush_transform && a.shape == b.shape && a.anti_aliasing == b.anti_aliasing && a.style.width == b.style.width && a.style.dash_pattern == b.style.dash_pattern && a.style.dash_offset == b.style.dash_offset,
        (Fill(a), Fill(b)) => near(a.transform, b.transform) && a.brush == b.brush && a.fill == b.fill && a.brush_transform == b.brush_transform && a.shape == b.shape && a.anti_aliasing == b.anti_aliasing,
        (GlyphRun(a), GlyphRun(b)) => near(a.transform, b.transform) && a.glyphs == b.glyphs && a.font_size == b.font_size && a.brush == b.brush && a.brush_alpha == b.brush_alpha && a.font_data == b.font_data && a.normalized_coords == b.normalized_coords && a.embolden == b.embolden && a.glyph_transform == b.glyph_transform && a.hint == b.hint,
        (BoxShadow(a), BoxShadow(b)) => near(a.transform, b.transform) && a.box_shape == b.box_shape && a.offset == b.offset && a.spread == b.spread && a.std_dev == b.std_dev && a.color == b.color && a.kind == b.kind,
        _ => false,
    }
}

/// Something that was scrolled: the pixels that show it, its layer in the frame before, and how far.
#[derive(Clone, Copy)]
struct Scroll {
    area: Area,
    was: usize,
    by: i32,
}

/// Find what was scrolled up or down, by looking at the texts that are in both frames.
fn find_scroll(old: &Frame, new: &Frame) -> Option<Scroll> {
    let key = |c: &RenderCommand| match c {
        RenderCommand::GlyphRun(g) if g.glyphs.len() > 1 => {
            let mut k = g.glyphs.len() as u64;
            for x in &g.glyphs { k = k.wrapping_mul(0x100_0000_01b3) ^ u64::from(x.id) ^ (u64::from(x.x.to_bits()) << 17) }
            let t = g.transform.as_coeffs();
            Some((k, (t[4] * 8.0).round() as i64))
        }
        _ => None,
    };
    // texts that are there once
    let mut texts: HashMap<_, (usize, u32)> = HashMap::new();
    for (i, c) in old.scene.commands.iter().enumerate() {
        if let Some(k) = key(c) { texts.entry(k).and_modify(|t| t.1 += 1).or_insert((i, 1)); }
    }
    let mut votes: HashMap<i32, (u32, usize, usize)> = HashMap::new();
    for (j, c) in new.scene.commands.iter().enumerate() {
        let Some(&(i, 1)) = key(c).and_then(|k| texts.get(&k)) else { continue };
        let (Some(a), Some(b)) = (transform_of(&old.scene.commands[i]), transform_of(c)) else { continue };
        let by = b.as_coeffs()[5] - a.as_coeffs()[5];
        if by.abs() > 0.5 && (by - by.round()).abs() < 1e-3 { votes.entry(by.round() as i32).or_insert((0, i, j)).0 += 1; }
    }
    let (by, (n, i, j)) = votes.into_iter().max_by_key(|v| v.1.0)?;
    if n < 3 { return None; }
    // the innermost layer around the text that did not move itself
    let up = |f: &Frame, mut i: usize| { let mut v = vec![]; while let Some(l) = f.info[i].layer { if l as usize == i { break } v.push(l as usize); i = l as usize; } v };
    let (a, b) = (up(old, i), up(new, j));
    let (was, is) = a.iter().rev().zip(b.iter().rev()).take_while(|(a, b)| same(&old.scene.commands[**a], &new.scene.commands[**b], Vec2::ZERO)).last()?;
    // whole pixels only: the edges are drawn again
    let r = reach(&new.scene.commands[*is]);
    let whole = Area { x0: r.x0.ceil() as i32, y0: r.y0.ceil() as i32, x1: r.x1.floor() as i32, y1: r.y1.floor() as i32 };
    let area = new.info[*is].area.and(whole);
    (new.info[*is].area == old.info[*was].area && area.size() > 10_000 && by.abs() < area.y1 - area.y0).then_some(Scroll { area, was: *was, by })
}

/// Without the hardly visible rotation at the end of an animation: the renderer loses a part of edges that are almost level.
fn upright(t: Affine) -> Affine {
    let [a, b, c, d, x, y] = t.as_coeffs();
    if b.abs() < 5e-5 && c.abs() < 5e-5 { Affine::new([a, 0.0, 0.0, d, x, y]) } else { t }
}

/// Draw one command.
fn replay(c: &RenderCommand, to: &mut impl PaintScene, by: Affine) {
    match c {
        RenderCommand::PushLayer(c) => to.push_layer(c.fill, c.blend, c.alpha, by * upright(c.transform), &c.clip, c.filter.clone(), c.backdrop_filter.clone()),
        RenderCommand::PushClipLayer(c) => to.push_clip_layer(c.fill, by * upright(c.transform), &c.clip),
        RenderCommand::PushMaskLayer(c) => to.push_mask_layer(c.fill, c.mode, by * upright(c.transform), &c.clip),
        RenderCommand::PopLayer => to.pop_layer(),
        RenderCommand::Stroke(c) => to.stroke(&c.style, by * upright(c.transform), c.brush.as_ref(), c.brush_transform, &c.shape, c.anti_aliasing),
        RenderCommand::Fill(c) => to.fill(c.fill, by * upright(c.transform), c.brush.as_ref(), c.brush_transform, &c.shape, c.anti_aliasing),
        // (a bit further: a text that is right between two pixels must go to the same one in every part)
        RenderCommand::GlyphRun(c) => to.draw_glyphs(&c.font_data, c.font_size, c.hint, &c.normalized_coords, c.embolden, &c.style, c.brush.as_ref(), c.brush_alpha, Affine::translate((0.0, 0.01)) * by * upright(c.transform), c.glyph_transform, c.glyphs.iter().copied(), c.anti_aliasing),
        RenderCommand::BoxShadow(c) => to.draw_box_shadow(by * upright(c.transform), &c.box_shape, c.offset, c.spread, c.std_dev, c.color, c.kind),
    }
}

struct Damage(Vec<Area>);
impl Damage {
    fn add(&mut self, a: Area) {
        if a.is_empty() || self.0.iter().any(|o| o.holds(a)) { return; }
        let mut a = a;
        // put together what is close: drawing one larger part is cheaper than two that are almost the same
        while let Some(i) = self.0.iter().position(|o| { let u = o.or(a); u.size() <= o.size() + a.size() + 12_000 }) { a = a.or(self.0.swap_remove(i)); }
        self.0.push(a);
    }
    fn finish(mut self, window: Area) -> Vec<Area> {
        // not too many: put together those that waste the least
        while self.0.len() > 10 {
            let n = self.0.len();
            let waste = |&(i, j): &(usize, usize)| self.0[i].or(self.0[j]).size() - self.0[i].size() - self.0[j].size();
            let (i, j) = (0..n).flat_map(|i| (i + 1..n).map(move |j| (i, j))).min_by_key(waste).unwrap();
            let b = self.0.swap_remove(j);
            let a = self.0.swap_remove(i);
            self.add(a.or(b));
        }
        // the renderer works in cells of 4 pixels: keep to them so that parts look exactly like the whole
        let v: Vec<Area> = self.0.into_iter().map(|a| Area { x0: a.x0 & !3, y0: a.y0 & !3, x1: (a.x1 + 3) & !3, y1: (a.y1 + 3) & !3 }.and(window)).filter(|a| !a.is_empty()).collect();
        if v.iter().map(|a| a.size()).sum::<i64>() * 10 > window.size() * 9 { vec![window] } else { v }
    }
}

enum Cover {
    Nothing,
    /// The same colour everywhere, and whether nothing shows through
    Even(bool),
    Other,
}
/// What a command draws in a part of the window.
fn cover(c: &RenderCommand, part: Area) -> Cover {
    let r = Rect::new(f64::from(part.x0), f64::from(part.y0), f64::from(part.x1), f64::from(part.y1));
    match c {
        RenderCommand::Fill(c) => {
            let path = c.transform * c.shape.clone();
            // its edges are somewhere else
            if path.segments().any(|s| { let b = s.bounding_box(); b.x0 < r.x1 && b.x1 > r.x0 && b.y0 < r.y1 && b.y1 > r.y0 }) { return Cover::Other; }
            if path.winding(r.center()) == 0 { return Cover::Nothing; }
            match &c.brush { anyrender::Paint::Solid(color) => Cover::Even(color.components[3] >= 1.0), _ => Cover::Other }
        }
        // a shadow around a box is not drawn inside of the box
        RenderCommand::BoxShadow(c) if c.kind == anyrender::BoxShadowKind::Outset => {
            let b = c.transform.transform_rect_bbox(c.box_shape.rect);
            if b.x0 <= r.x0 && b.y0 <= r.y0 && b.x1 >= r.x1 && b.y1 >= r.y1 { Cover::Nothing } else { Cover::Other }
        }
        _ => Cover::Other,
    }
}

/// Compare two frames, the first one after its scrolled part was moved.
fn compare(old: &Frame, new: &Frame, scroll: Option<Scroll>, damage: &mut Damage) {
    let (a, b) = (&old.scene.commands, &new.scene.commands);
    let moved: Vec<bool> = match scroll { Some(s) => (0..a.len()).map(|i| i != s.was && !(matches!(a[i], RenderCommand::PopLayer) && old.info[i].layer == Some(s.was as u32)) && old.inside(i, s.was)).collect(), None => vec![false; a.len()] };
    let by = scroll.map_or(0, |s| s.by);
    // the layers that are in both frames: (where the new one is)
    let mut pair = vec![u32::MAX; a.len()];
    // the end of a layer is only the same as the end of the same layer
    let eq = |pair: &[u32], i: usize, j: usize| match (&a[i], &b[j]) {
        (RenderCommand::PopLayer, RenderCommand::PopLayer) => old.info[i].layer.map(|l| pair[l as usize]) == new.info[j].layer,
        (x, y) => same(x, y, Vec2::new(0.0, if moved[i] { f64::from(by) } else { 0.0 })),
    };
    let was = |i: usize| if let (true, Some(s)) = (moved[i], scroll) { old.info[i].area.moved(by).and(s.area) } else { old.info[i].area };
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && eq(&pair, i, j) {
            pair[i] = j as u32;
            // the same, but cut by a layer that is not the same: the layer is drawn again anyway. What was cut by the
            // edge of the scrolled part is in the part that came in.
            i += 1;
            j += 1;
            continue;
        }
        // the next place where both go on in the same way
        let fits = |i: usize, j: usize| i < a.len() && j < b.len() && eq(&pair, i, j) && (i + 1 >= a.len() || j + 1 >= b.len() || eq(&pair, i + 1, j + 1) || matches!(b[j], RenderCommand::GlyphRun(_) | RenderCommand::PopLayer));
        let next = (1..400usize).find_map(|d| (0..=d).find(|k| fits(i + k, j + d - k)).map(|k| (i + k, j + d - k)));
        let (i1, j1) = next.unwrap_or((a.len(), b.len()));
        while i < i1 { damage.add(was(i)); i += 1; }
        while j < j1 { damage.add(new.info[j].area); j += 1; }
    }
}

/// Draws the frames of a window into its pixels (`0x00RRGGBB`).
#[derive(Default)]
pub struct Painter {
    last: Option<(Frame, u32, u32)>,
    pixels: Vec<u8>,
    size: (u32, u32),
}

impl Painter {
    /// Forget the last frame: the next one is drawn completely.
    pub fn reset(&mut self) {
        self.last = None;
    }

    /// Give back the memory that is only needed while drawing.
    pub fn rest(&mut self) {
        self.pixels = Vec::new();
        self.size = (0, 0);
    }

    /// Draw the scene, and say which parts of the window are different now. `out` must still hold the last frame.
    pub fn draw<R: ImageRenderer>(&mut self, renderer: &mut R, scene: Scene, base: Color, out: &mut [u32], width: u32, height: u32) -> Vec<Area> {
        let window = Area { x0: 0, y0: 0, x1: width as i32, y1: height as i32 };
        let new = Frame::new(scene, window);
        let mut show = Damage(vec![]);
        let parts = match &self.last {
            Some((old, w, h)) if (*w, *h) == (width, height) => {
                let scroll = find_scroll(old, &new);
                let mut damage = Damage(vec![]);
                if let Some(s) = scroll {
                    let a = s.area;
                    // what came in, and what lies over or under the scrolled part without moving
                    damage.add(if s.by < 0 { Area { y0: a.y1 + s.by, ..a } } else { Area { y1: a.y0 + s.by, ..a } });
                    let all = old.info[s.was].area;
                    for edge in [Area { x1: a.x0, ..all }, Area { x0: a.x1, ..all }, Area { y1: a.y0, ..all }, Area { y0: a.y1, ..all }] { damage.add(edge) }
                    let mut covered = false;
                    // from the top to the bottom, until something hides all that is under it
                    for i in (0..old.info.len()).rev() {
                        let (info, c) = (old.info[i], &old.scene.commands[i]);
                        let hit = info.area.and(a);
                        if covered || hit.is_empty() || i == s.was || matches!(c, RenderCommand::PushLayer(_) | RenderCommand::PushClipLayer(_) | RenderCommand::PushMaskLayer(_) | RenderCommand::PopLayer) || old.inside(i, s.was) { continue; }
                        match cover(c, a) {
                            Cover::Nothing => {}
                            // (a part of it only, when a layer cuts it)
                            Cover::Even(solid) if i < s.was && info.area.holds(a) => covered = solid && info.layer == old.info[s.was].layer,
                            _ => {
                                damage.add(hit);
                                damage.add(hit.moved(s.by).and(a));
                            }
                        }
                    }
                }
                compare(old, &new, scroll, &mut damage);
                let damage = damage.finish(window);
                let drawn: i64 = damage.iter().map(|a| a.size()).sum();
                if let Some(s) = scroll && drawn < window.size() {
                    let (a, w) = (s.area, width as usize);
                    let (x0, x1) = (a.x0 as usize, a.x1 as usize);
                    let mut row = |from: i32, to: i32| out.copy_within(from as usize * w + x0..from as usize * w + x1, to as usize * w + x0);
                    if s.by < 0 { for y in a.y0..a.y1 + s.by { row(y - s.by, y) } } else { for y in (a.y0 + s.by..a.y1).rev() { row(y - s.by, y) } }
                    show.0.push(a);
                }
                damage
            }
            _ => vec![window],
        };
        for part in &parts {
            self.draw_part(renderer, &new, base, *part, out, width);
            show.add(*part);
        }
        self.last = Some((new, width, height));
        show.0.into_iter().map(|a| a.and(window)).collect()
    }

    fn draw_part<R: ImageRenderer>(&mut self, renderer: &mut R, frame: &Frame, base: Color, part: Area, out: &mut [u32], width: u32) {
        let (w, h) = ((part.x1 - part.x0) as u32, (part.y1 - part.y0) as u32);
        if self.size != (w, h) { renderer.resize(w, h); self.size = (w, h); } else { renderer.reset(); }
        let len = w as usize * h as usize * 4;
        if self.pixels.len() < len { self.pixels.resize(len, 0) }
        let shift = Affine::translate((-f64::from(part.x0), -f64::from(part.y0)));
        renderer.render(|painter| {
            painter.fill(Fill::NonZero, Affine::IDENTITY, base, None, &Rect::new(0.0, 0.0, f64::from(w), f64::from(h)), anyrender::AntiAliasing::Enabled);
            // layers that are not in this part are skipped with all that is in them
            let mut skip = 0u32;
            for (c, info) in frame.scene.commands.iter().zip(&frame.info) {
                let push = matches!(c, RenderCommand::PushLayer(_) | RenderCommand::PushClipLayer(_) | RenderCommand::PushMaskLayer(_));
                if skip > 0 {
                    if push { skip += 1 } else if matches!(c, RenderCommand::PopLayer) { skip -= 1 }
                    continue;
                }
                // (a mask hides what is outside of it: it always counts)
                if info.area.and(part).is_empty() && !matches!(c, RenderCommand::PopLayer | RenderCommand::PushMaskLayer(_)) {
                    if push { skip = 1 }
                    continue;
                }
                replay(c, painter, shift);
            }
        }, &mut self.pixels[..len]);
        for (y, row) in self.pixels[..len].chunks_exact(w as usize * 4).enumerate() {
            let at = (part.y0 as usize + y) * width as usize + part.x0 as usize;
            for (p, o) in row.as_chunks::<4>().0.iter().zip(&mut out[at..at + w as usize]) {
                *o = u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2]);
            }
        }
    }
}
