//! Export PDF vectoriel (krilla) : texte réel avec polices incorporées, tracés et images.

use crate::assets::Assets;
use crate::color::Rgba;
use crate::fonts::{self, FontId};
use crate::scene::{Op, Scene};
use krilla::color::rgb;
use krilla::geom::{Path, PathBuilder, Point, Size, Transform};
use krilla::image::Image;
use krilla::metadata::Metadata;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule, LineCap, LineJoin, Stroke, StrokeDash};
use krilla::surface::Surface;
use krilla::text::{Font, GlyphId, KrillaGlyph};
use krilla::{Data, Document};
use kurbo::{Affine, BezPath, PathEl};
use std::collections::HashMap;

fn tr(m: Affine) -> Transform {
    let c = m.as_coeffs();
    Transform::from_row(c[0] as f32, c[1] as f32, c[2] as f32, c[3] as f32, c[4] as f32, c[5] as f32)
}

fn path(p: &BezPath) -> Option<Path> {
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

fn color(c: Rgba) -> (krilla::paint::Paint, NormalizedF32) {
    (rgb::Color::new(c.0[0], c.0[1], c.0[2]).into(), NormalizedF32::new(c.0[3] as f32 / 255.0).unwrap_or(NormalizedF32::ONE))
}

fn fill(c: Rgba) -> Fill {
    let (paint, opacity) = color(c);
    Fill { paint, opacity, rule: FillRule::NonZero }
}

struct Ctx<'a> {
    assets: &'a Assets,
    fonts: HashMap<FontId, Font>,
    images: HashMap<String, Image>,
}

impl Ctx<'_> {
    fn font(&mut self, id: FontId) -> Option<Font> {
        if let Some(f) = self.fonts.get(&id) {
            return Some(f.clone());
        }
        let f = Font::new(Data::from(fonts::font(id).bytes.to_vec()), 0)?;
        self.fonts.insert(id, f.clone());
        Some(f)
    }

    fn image(&mut self, key: &str) -> Result<Option<(Image, u32, u32)>, String> {
        let Some(a) = self.assets.get(key) else { return Ok(None) };
        if !self.images.contains_key(key) {
            let d = Data::from(a.bytes.clone());
            let img = if a.jpeg { Image::from_jpeg(d, true)? } else { Image::from_png(d, true)? };
            self.images.insert(key.into(), img);
        }
        Ok(Some((self.images[key].clone(), a.w, a.h)))
    }

    fn draw(&mut self, s: &mut Surface<'_>, scene: &Scene) -> Result<(), String> {
        // Découpes empilées ; `false` = découpe vide, rien n'est visible (comme dans l'aperçu).
        let mut clips: Vec<bool> = Vec::new();
        for op in &scene.ops {
            let hidden = clips.contains(&false);
            match op {
                Op::PushLayer { opacity, .. } => s.push_opacity(NormalizedF32::new(*opacity as f32).unwrap_or(NormalizedF32::ONE)),
                Op::PopLayer => s.pop(),
                Op::Path { .. } | Op::Text { .. } | Op::Image { .. } if hidden => {}
                Op::Path { path: p, fill: f, stroke } => {
                    let Some(p) = path(p) else { continue };
                    if f.is_none() && stroke.is_none() {
                        continue;
                    }
                    s.set_fill(f.map(fill));
                    s.set_stroke(stroke.as_ref().map(|st| {
                        let (paint, opacity) = color(st.color);
                        Stroke {
                            paint,
                            opacity,
                            width: st.width as f32,
                            miter_limit: 4.0,
                            line_cap: if st.round { LineCap::Round } else { LineCap::Butt },
                            line_join: if st.round { LineJoin::Round } else { LineJoin::Miter },
                            dash: st.dash.map(|d| StrokeDash { array: vec![d[0].max(0.01) as f32, d[1].max(0.01) as f32], offset: 0.0 }),
                        }
                    }));
                    s.draw_path(&p);
                }
                Op::Text { text, font, size, color, m } => {
                    s.push_transform(&tr(*m));
                    s.set_stroke(None);
                    s.set_fill(Some(fill(*color)));
                    // Une suite de glyphes par police (Inter, puis police de secours).
                    let placed = fonts::shape(*font, text);
                    let mut i = 0;
                    while i < placed.len() {
                        let id = placed[i].font;
                        let mut j = i;
                        while j < placed.len() && placed[j].font == id {
                            j += 1;
                        }
                        let glyphs: Vec<KrillaGlyph> = placed[i..j]
                            .iter()
                            .map(|g| KrillaGlyph::new(GlyphId::new(g.gid.0 as u32), g.adv as f32, 0.0, 0.0, 0.0, g.range.clone(), None))
                            .collect();
                        if let Some(f) = self.font(id) {
                            s.draw_glyphs(Point::from_xy((placed[i].x * size) as f32, 0.0), &glyphs, f, text, *size as f32, false);
                        }
                        i = j;
                    }
                    s.pop();
                }
                Op::Image { asset, m } => {
                    if let Some((img, w, h)) = self.image(asset)? {
                        s.push_transform(&tr(*m));
                        if let Some(size) = Size::from_wh(w as f32, h as f32) {
                            s.draw_image(img, size);
                        }
                        s.pop();
                    }
                }
                Op::PushClip(p) => {
                    let p = path(p);
                    clips.push(p.is_some());
                    if let Some(p) = p {
                        s.push_clip_path(&p, &FillRule::NonZero);
                    }
                }
                Op::PopClip => {
                    if clips.pop() == Some(true) {
                        s.pop();
                    }
                }
            }
        }
        Ok(())
    }
}

/// Écrit les pages dans un document PDF.
pub fn write(title: &str, lang: crate::Lang, pages: &[Scene], assets: &Assets) -> Result<Vec<u8>, String> {
    let mut doc = Document::new();
    let mut ctx = Ctx { assets, fonts: HashMap::new(), images: HashMap::new() };
    for scene in pages {
        let settings = PageSettings::from_wh(scene.w as f32, scene.h as f32).ok_or("Format de page invalide")?;
        let mut page = doc.start_page_with(settings);
        let mut s = page.surface();
        ctx.draw(&mut s, scene)?;
        s.finish();
        page.finish();
    }
    doc.set_metadata(Metadata::new().title(title.to_string()).creator("StoryCraft".into()).language(lang.code().into()));
    doc.finish().map_err(|e| crate::tf!("Export PDF : {e}", e = format!("{e:?}")))
}
