//! Icônes SVG (Lucide, VectorCraft et originales), rendues à la taille utile puis teintées.

use egui::{Color32, ColorImage, Context, Painter, Rect, TextureHandle, TextureOptions, Vec2};
use std::collections::HashMap;

const ICONS: &[(&str, &str)] = &[
    ("chevron-down", include_str!("../../../assets/icons/chevron-down.svg")),
    ("chevron-left", include_str!("../../../assets/icons/chevron-left.svg")),
    ("chevron-right", include_str!("../../../assets/icons/chevron-right.svg")),
    ("chevrons-left", include_str!("../../../assets/icons/chevrons-left.svg")),
    ("chevrons-right", include_str!("../../../assets/icons/chevrons-right.svg")),
    ("circle-off", include_str!("../../../assets/icons/circle-off.svg")),
    ("copy", include_str!("../../../assets/icons/copy.svg")),
    ("dc-al-bottom", include_str!("../../../assets/icons/dc-al-bottom.svg")),
    ("dc-al-hcenter", include_str!("../../../assets/icons/dc-al-hcenter.svg")),
    ("dc-al-left", include_str!("../../../assets/icons/dc-al-left.svg")),
    ("dc-al-right", include_str!("../../../assets/icons/dc-al-right.svg")),
    ("dc-al-top", include_str!("../../../assets/icons/dc-al-top.svg")),
    ("dc-al-vcenter", include_str!("../../../assets/icons/dc-al-vcenter.svg")),
    ("dc-arrow-down", include_str!("../../../assets/icons/dc-arrow-down.svg")),
    ("dc-arrow-up", include_str!("../../../assets/icons/dc-arrow-up.svg")),
    ("dc-direct", include_str!("../../../assets/icons/dc-direct.svg")),
    ("dc-ellipse", include_str!("../../../assets/icons/dc-ellipse.svg")),
    ("dc-line", include_str!("../../../assets/icons/dc-line.svg")),
    ("dc-polygon", include_str!("../../../assets/icons/dc-polygon.svg")),
    ("dc-rect", include_str!("../../../assets/icons/dc-rect.svg")),
    ("dc-selection", include_str!("../../../assets/icons/dc-selection.svg")),
    ("dc-swap", include_str!("../../../assets/icons/dc-swap.svg")),
    ("sc-calendar", include_str!("../../../assets/icons/sc-calendar.svg")),
    ("sc-check", include_str!("../../../assets/icons/sc-check.svg")),
    ("eye", include_str!("../../../assets/icons/eye.svg")),
    ("eye-off", include_str!("../../../assets/icons/eye-off.svg")),
    ("file-plus", include_str!("../../../assets/icons/file-plus.svg")),
    ("flip-horizontal-2", include_str!("../../../assets/icons/flip-horizontal-2.svg")),
    ("flip-vertical-2", include_str!("../../../assets/icons/flip-vertical-2.svg")),
    ("folder-open", include_str!("../../../assets/icons/folder-open.svg")),
    ("group", include_str!("../../../assets/icons/group.svg")),
    ("hand", include_str!("../../../assets/icons/hand.svg")),
    ("history", include_str!("../../../assets/icons/history.svg")),
    ("house", include_str!("../../../assets/icons/house.svg")),
    ("image", include_str!("../../../assets/icons/image.svg")),
    ("info", include_str!("../../../assets/icons/info.svg")),
    ("layers", include_str!("../../../assets/icons/layers.svg")),
    ("layout-grid", include_str!("../../../assets/icons/layout-grid.svg")),
    ("library", include_str!("../../../assets/icons/library.svg")),
    ("lock", include_str!("../../../assets/icons/lock.svg")),
    ("lock-open", include_str!("../../../assets/icons/lock-open.svg")),
    ("maximize-2", include_str!("../../../assets/icons/maximize-2.svg")),
    ("menu", include_str!("../../../assets/icons/menu.svg")),
    ("minus", include_str!("../../../assets/icons/minus.svg")),
    ("pen-tool", include_str!("../../../assets/icons/pen-tool.svg")),
    ("plus", include_str!("../../../assets/icons/plus.svg")),
    ("redo-2", include_str!("../../../assets/icons/redo-2.svg")),
    ("rotate-ccw", include_str!("../../../assets/icons/rotate-ccw.svg")),
    ("rotate-cw", include_str!("../../../assets/icons/rotate-cw.svg")),
    ("save", include_str!("../../../assets/icons/save.svg")),
    ("sc-crop", include_str!("../../../assets/icons/sc-crop.svg")),
    ("sc-dist-h", include_str!("../../../assets/icons/sc-dist-h.svg")),
    ("sc-dist-v", include_str!("../../../assets/icons/sc-dist-v.svg")),
    ("sc-ghost", include_str!("../../../assets/icons/sc-ghost.svg")),
    ("sc-master", include_str!("../../../assets/icons/sc-master.svg")),
    ("sc-floor", include_str!("../../../assets/icons/sc-floor.svg")),
    ("sc-persp", include_str!("../../../assets/icons/sc-persp.svg")),
    ("sc-grip", include_str!("../../../assets/icons/sc-grip.svg")),
    ("sc-guides", include_str!("../../../assets/icons/sc-guides.svg")),
    ("sc-keys", include_str!("../../../assets/icons/sc-keys.svg")),
    ("sc-landscape", include_str!("../../../assets/icons/sc-landscape.svg")),
    ("sc-pipette", include_str!("../../../assets/icons/sc-pipette.svg")),
    ("sc-portrait", include_str!("../../../assets/icons/sc-portrait.svg")),
    ("sc-magnet", include_str!("../../../assets/icons/sc-magnet.svg")),
    ("sc-sequence", include_str!("../../../assets/icons/sc-sequence.svg")),
    ("sc-shot", include_str!("../../../assets/icons/sc-shot.svg")),
    ("sc-warn", include_str!("../../../assets/icons/sc-warn.svg")),
    ("search", include_str!("../../../assets/icons/search.svg")),
    ("settings", include_str!("../../../assets/icons/settings.svg")),
    ("shapes", include_str!("../../../assets/icons/shapes.svg")),
    ("star", include_str!("../../../assets/icons/star.svg")),
    ("trash-2", include_str!("../../../assets/icons/trash-2.svg")),
    ("type", include_str!("../../../assets/icons/type.svg")),
    ("undo-2", include_str!("../../../assets/icons/undo-2.svg")),
    ("ungroup", include_str!("../../../assets/icons/ungroup.svg")),
    ("x", include_str!("../../../assets/icons/x.svg")),
    ("zoom-in", include_str!("../../../assets/icons/zoom-in.svg")),
];

const APP_ICON: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/128x128/apps/storycraft.png");

#[derive(Default)]
pub struct Icons {
    cache: HashMap<(&'static str, u32), TextureHandle>,
    brand: Option<TextureHandle>,
}

fn rasterize(svg: &str, px: u32) -> ColorImage {
    let svg = svg.replace("currentColor", "#ffffff");
    let empty = ColorImage::filled([px as usize, px as usize], Color32::TRANSPARENT);
    let Ok(tree) = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()) else { return empty };
    let Some(mut pix) = resvg::tiny_skia::Pixmap::new(px, px) else { return empty };
    let k = px as f32 / tree.size().width().max(1.0);
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(k, k), &mut pix.as_mut());
    ColorImage::from_rgba_premultiplied([px as usize, px as usize], pix.data())
}

impl Icons {
    pub fn texture(&mut self, ctx: &Context, name: &str, size: f32) -> Option<egui::TextureId> {
        let (key, svg) = ICONS.iter().find(|i| i.0 == name)?;
        let px = (size * ctx.pixels_per_point()).round().max(1.0) as u32;
        let tex = self
            .cache
            .entry((key, px))
            .or_insert_with(|| ctx.load_texture(format!("icon-{key}-{px}"), rasterize(svg, px), TextureOptions::LINEAR));
        Some(tex.id())
    }

    pub fn paint(&mut self, p: &Painter, name: &str, center: egui::Pos2, size: f32, color: Color32) {
        if let Some(t) = self.texture(p.ctx(), name, size) {
            let ppp = p.pixels_per_point();
            let r = Rect::from_center_size(center, Vec2::splat(size));
            let min = egui::pos2((r.min.x * ppp).round() / ppp, (r.min.y * ppp).round() / ppp);
            p.image(t, Rect::from_min_size(min, r.size()), Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), color);
        }
    }

    pub fn brand(&mut self, ctx: &Context) -> egui::TextureId {
        self.brand
            .get_or_insert_with(|| {
                let pix = resvg::tiny_skia::Pixmap::decode_png(APP_ICON).expect("icône de l'app");
                let img = ColorImage::from_rgba_premultiplied([pix.width() as usize, pix.height() as usize], pix.data());
                ctx.load_texture("brand", img, TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR })
            })
            .id()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_renders() {
        for (name, svg) in ICONS {
            let img = rasterize(svg, 32);
            assert!(img.pixels.iter().any(|p| p.a() > 60), "{name} est vide");
        }
    }
}
