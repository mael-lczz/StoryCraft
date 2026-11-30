//! Rendu d'une scène en pixels (aperçu à l'écran).

use crate::assets::Assets;
use crate::color::Rgba;
use crate::fonts;
use crate::scene::{Op, Scene};
use kurbo::{Affine, BezPath, PathEl};
use tiny_skia::*;

fn ts(m: Affine) -> Transform {
    let c = m.as_coeffs();
    Transform::from_row(c[0] as f32, c[1] as f32, c[2] as f32, c[3] as f32, c[4] as f32, c[5] as f32)
}

pub fn path_to_skia(p: &BezPath) -> Option<Path> {
    let mut b = PathBuilder::new();
    for el in p.elements() {
        match *el {
            PathEl::MoveTo(p) => b.move_to(p.x as f32, p.y as f32),
            PathEl::LineTo(p) => b.line_to(p.x as f32, p.y as f32),
            PathEl::QuadTo(a, p) => b.quad_to(a.x as f32, a.y as f32, p.x as f32, p.y as f32),
            PathEl::CurveTo(a, c, p) => b.cubic_to(a.x as f32, a.y as f32, c.x as f32, c.y as f32, p.x as f32, p.y as f32),
            PathEl::ClosePath => b.close(),
        }
    }
    b.finish()
}

fn paint(c: Rgba) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c.0[0], c.0[1], c.0[2], c.0[3]);
    p.anti_alias = true;
    p
}

struct Outline(BezPath);
impl ttf_parser::OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to((x as f64, y as f64));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to((x as f64, y as f64));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.quad_to((x1 as f64, y1 as f64), (x as f64, y as f64));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.curve_to((x1 as f64, y1 as f64), (x2 as f64, y2 as f64), (x as f64, y as f64));
    }
    fn close(&mut self) {
        self.0.close_path();
    }
}

/// Contours d'un texte, origine sur la ligne de base.
pub fn text_path(font: fonts::FontId, size: f64, text: &str) -> BezPath {
    let mut out = BezPath::new();
    for g in fonts::shape(font, text) {
        let f = fonts::font(g.font);
        let mut o = Outline(BezPath::new());
        if f.face.outline_glyph(g.gid, &mut o).is_some() {
            let k = size / f.upem;
            o.0.apply_affine(Affine::new([k, 0.0, 0.0, -k, g.x * size, 0.0]));
            out.extend(o.0.elements().iter().copied());
        }
    }
    out
}

/// Rend `scene` avec la transformation `view` (page → pixels).
pub fn render(scene: &Scene, assets: &Assets, view: Affine, pix: &mut Pixmap) {
    render_ops(&scene.ops, assets, view, pix);
}

/// Fin du calque ouvert juste avant `ops`.
fn layer_end(ops: &[Op]) -> usize {
    let mut depth = 1;
    for (i, op) in ops.iter().enumerate() {
        match op {
            Op::PushLayer { .. } => depth += 1,
            Op::PopLayer => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return i;
        }
    }
    ops.len()
}

fn render_ops(ops: &[Op], assets: &Assets, view: Affine, pix: &mut Pixmap) {
    let (w, h) = (pix.width(), pix.height());
    let t = ts(view);
    let mut clips: Vec<Option<Mask>> = Vec::new();
    let mut i = 0;
    while i < ops.len() {
        let op = &ops[i];
        i += 1;
        let mask = clips.last().and_then(|m| m.as_ref());
        match op {
            Op::PushLayer { opacity, bounds } => {
                let inner = &ops[i..i + layer_end(&ops[i..])];
                i += inner.len() + 1;
                let b = view.transform_rect_bbox(*bounds).expand().intersect(kurbo::Rect::new(0.0, 0.0, w as f64, h as f64));
                if b.width() < 1.0 || b.height() < 1.0 {
                    continue;
                }
                let Some(mut layer) = Pixmap::new(b.width() as u32, b.height() as u32) else { continue };
                render_ops(inner, assets, Affine::translate((-b.x0, -b.y0)) * view, &mut layer);
                let paint = PixmapPaint { opacity: *opacity as f32, ..Default::default() };
                pix.draw_pixmap(b.x0 as i32, b.y0 as i32, layer.as_ref(), &paint, Transform::identity(), mask);
            }
            Op::PopLayer => {}
            Op::Path { path, fill, stroke } => {
                let Some(p) = path_to_skia(path) else { continue };
                if let Some(c) = fill {
                    pix.fill_path(&p, &paint(*c), FillRule::Winding, t, mask);
                }
                if let Some(s) = stroke {
                    let st = Stroke {
                        width: s.width as f32,
                        line_cap: if s.round { LineCap::Round } else { LineCap::Butt },
                        line_join: if s.round { LineJoin::Round } else { LineJoin::Miter },
                        dash: s.dash.and_then(|d| StrokeDash::new(vec![d[0].max(0.01) as f32, d[1].max(0.01) as f32], 0.0)),
                        ..Default::default()
                    };
                    pix.stroke_path(&p, &paint(s.color), &st, t, mask);
                }
            }
            Op::Text { text, font, size, color, m } => {
                if let Some(p) = path_to_skia(&text_path(*font, *size, text)) {
                    pix.fill_path(&p, &paint(*color), FillRule::Winding, ts(view * *m), mask);
                }
            }
            Op::Image { asset, m } => {
                let Some(a) = assets.get(asset) else { continue };
                let full = view * *m;
                let scale = full.determinant().abs().sqrt();
                let mips = a.mips();
                if mips.is_empty() {
                    continue;
                }
                let level = ((1.0 / scale.max(1e-6)).log2().floor().max(0.0) as usize).min(mips.len() - 1);
                let mip = &mips[level];
                let to_mip = Affine::new([a.w as f64 / mip.width() as f64, 0.0, 0.0, a.h as f64 / mip.height() as f64, 0.0, 0.0]);
                let rect = Rect::from_xywh(0.0, 0.0, mip.width() as f32, mip.height() as f32).unwrap();
                let pat = Pattern::new(mip.as_ref(), SpreadMode::Pad, FilterQuality::Bilinear, 1.0, Transform::identity());
                let p = Paint { shader: pat, anti_alias: true, ..Default::default() };
                pix.fill_rect(rect, &p, ts(full * to_mip), mask);
            }
            Op::PushClip(path) => {
                let Some(p) = path_to_skia(path) else {
                    clips.push(Mask::new(w, h));
                    continue;
                };
                let m = match mask {
                    Some(m) => {
                        let mut m = m.clone();
                        m.intersect_path(&p, FillRule::Winding, true, t);
                        Some(m)
                    }
                    None => Mask::new(w, h).map(|mut m| {
                        m.fill_path(&p, FillRule::Winding, true, t);
                        m
                    }),
                };
                clips.push(m);
            }
            Op::PopClip => {
                clips.pop();
            }
        }
    }
}

/// Rend une page entière à l'échelle donnée (pixels par point).
pub fn render_page(scene: &Scene, assets: &Assets, scale: f64) -> Option<Pixmap> {
    let mut pix = Pixmap::new((scene.w * scale).round().max(1.0) as u32, (scene.h * scale).round().max(1.0) as u32)?;
    render(scene, assets, Affine::scale(scale), &mut pix);
    Some(pix)
}

/// PNG d'une image RVBA.
pub fn encode_rgba(w: u32, h: u32, px: &[u8]) -> Result<Vec<u8>, String> {
    let bad = || crate::tr("image illisible").to_string();
    let img = image::RgbaImage::from_raw(w, h, px.to_vec()).ok_or_else(bad)?;
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).map_err(|_| bad())?;
    Ok(out.into_inner())
}
