//! Repères de composition et calque fantôme : dessinés par le canevas seulement, jamais exportés.

use crate::app::StoryApp;
use crate::commands::{Cmd, Guide, label};
use crate::widgets::*;
use egui::{Color32, Pos2, Rect, Shape, Stroke, Ui, pos2, vec2};
use kurbo::Affine;
use storycraft_core::*;

const THIRDS: Color32 = Color32::from_rgb(0x12, 0x9a, 0xb5);
const SAFE: Color32 = Color32::from_rgb(0xe0, 0x7a, 0x10);
const VERTICAL: Color32 = Color32::from_rgb(0xc2, 0x1f, 0x8a);

/// Cadre 9:16 le plus grand, centré dans `f`.
pub fn vertical_frame(f: Rect) -> Rect {
    let w = f.width().min(f.height() * 9.0 / 16.0);
    Rect::from_center_size(f.center(), vec2(w, w * 16.0 / 9.0))
}

/// Partie d'un cadre 9:16 que l'interface des réseaux sociaux ne couvre pas.
pub fn vertical_safe(v: Rect) -> Rect {
    let (w, h) = (v.width(), v.height());
    Rect::from_min_max(v.min + vec2(w * 0.06, h * 0.14), v.max - vec2(w * 0.06, h * 0.35))
}

impl StoryApp {
    pub fn paint_guides(&self, ui: &Ui, f: Rect) {
        let g = self.settings.guides;
        let p = ui.painter();
        let line = |a: Pos2, b: Pos2, c: Color32| p.line_segment([a, b], Stroke::new(1.0, c));
        let dashed = |r: Rect, c: Color32| {
            let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            p.extend(Shape::dashed_line(&pts, Stroke::new(1.0, c), 5.0, 4.0));
        };
        if g.vertical {
            let v = vertical_frame(f);
            // Hors du cadre 9:16, l'image est assombrie.
            let dim = Color32::from_black_alpha(46);
            for r in [Rect::from_min_max(f.min, pos2(v.min.x, f.max.y)), Rect::from_min_max(pos2(v.max.x, f.min.y), f.max)] {
                if r.width() > 0.5 {
                    p.rect_filled(r, 0.0, dim);
                }
            }
            p.rect_stroke(v, 0.0, Stroke::new(1.5, VERTICAL), egui::StrokeKind::Inside);
            dashed(vertical_safe(v), VERTICAL);
        }
        if g.safe {
            // SMPTE ST 2046-1 : 93 % pour l'action, 90 % pour les titres.
            p.rect_stroke(f.scale_from_center(0.93), 0.0, Stroke::new(1.0, SAFE), egui::StrokeKind::Middle);
            dashed(f.scale_from_center(0.90), SAFE);
        }
        if g.thirds {
            for k in [1.0 / 3.0, 2.0 / 3.0] {
                let (x, y) = (f.min.x + f.width() * k, f.min.y + f.height() * k);
                line(pos2(x, f.min.y), pos2(x, f.max.y), THIRDS);
                line(pos2(f.min.x, y), pos2(f.max.x, y), THIRDS);
            }
        }
        if g.center {
            let (c, k) = (f.center(), f.height().min(f.width()) * 0.06);
            line(c - vec2(k, 0.0), c + vec2(k, 0.0), THIRDS);
            line(c - vec2(0.0, k), c + vec2(0.0, k), THIRDS);
        }
    }

    /// Dessin du plan précédent, par-dessus le plan actif.
    pub fn paint_ghost(&mut self, ui: &Ui, f: Rect) {
        let Some(prev) = self.active_index().and_then(|i| i.checked_sub(1)).and_then(|i| self.project.shots.get(i)) else { return };
        let items = self.project.drawn(prev).into_owned();
        if items.is_empty() {
            return;
        }
        let id = prev.id;
        // Par paliers : un zoom continu ne redessine pas à chaque image.
        let w = ((f.width() as f64 / 64.0).ceil() * 64.0).min(1600.0);
        let h = self.project.frame_h() * w / FRAME_W;
        let tex = self.thumb(ui.ctx(), format!("ghost-{id}"), &items, Affine::scale(w / FRAME_W), w, h);
        let a = (self.settings.ghost_opacity.clamp(0.05, 1.0) * 255.0) as u8;
        ui.painter().image(tex, f, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(a));
    }

    /// Réglages des repères et du calque fantôme.
    pub fn guides_menu(&mut self, ui: &mut Ui) {
        ui.set_width(250.0);
        let mut g = self.settings.guides;
        section(ui, tr("Repères de composition"));
        for k in Guide::ALL {
            ui.checkbox(k.of(&mut g), label(&Cmd::Guide(k)));
        }
        let mut ghost = self.settings.ghost;
        divider(ui);
        ui.checkbox(&mut ghost, label(&Cmd::ToggleGhost));
        let mut pc = (self.settings.ghost_opacity * 100.0).round();
        ui.add_enabled_ui(ghost, |ui| ui.add(egui::Slider::new(&mut pc, 5.0..=90.0).suffix(" %").max_decimals(0)));
        faint(ui, tr("Visibles à l'écran seulement, jamais exportés."));
        if g != self.settings.guides || ghost != self.settings.ghost || (pc / 100.0 - self.settings.ghost_opacity).abs() > 0.004 {
            (self.settings.guides, self.settings.ghost, self.settings.ghost_opacity) = (g, ghost, pc / 100.0);
            let _ = self.settings.save();
        }
    }
}
