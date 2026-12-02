//! Grille de perspective : dessinée par le canevas (jamais par la page), points de fuite à
//! déplacer, magnétisme des fuyantes et réglages du plan.

use crate::app::StoryApp;
use crate::snap;
use crate::theme;
use crate::widgets::*;
use egui::{Color32, CursorIcon, Sense, Stroke, Ui, pos2, vec2};
use kurbo::Point;
use storycraft_core::*;

impl StoryApp {
    /// Grille du plan, si les grilles sont affichées.
    pub fn grid_of(&self, shot: u64) -> Option<&Perspective> {
        if !self.settings.perspective || self.editing.is_some() {
            return None;
        }
        self.project.shot(shot)?.persp.as_ref()
    }

    /// Portée du magnétisme des fuyantes, en unités de case ; `None` s'il est coupé.
    fn persp_reach(&self, shot: u64, mods: egui::Modifiers) -> Option<f64> {
        (self.settings.snap && !mods.command && self.grid_of(shot).is_some()).then(|| snap::REACH * 1.6 * self.unit_of(shot))
    }

    /// `p` ramené sur une fuyante dessinée (ou une croisée).
    pub fn persp_point(&self, shot: u64, p: Point, mods: egui::Modifiers) -> Option<Point> {
        let reach = self.persp_reach(shot, mods)?;
        let area = self.project.frame_rect().inflate(400.0, 400.0);
        self.grid_of(shot)?.snap_point(p, area, reach)
    }

    /// `p` ramené sur la fuyante issue de `a`.
    pub fn persp_dir(&self, shot: u64, a: Point, p: Point, mods: egui::Modifiers) -> Option<Point> {
        let reach = self.persp_reach(shot, mods)?;
        self.grid_of(shot)?.snap_dir(a, p, reach)
    }

    /// Unités de case par point d'écran.
    fn unit_of(&self, shot: u64) -> f64 {
        self.frame_screen(shot).map_or(1.0, |a| 1.0 / a.determinant().abs().sqrt())
    }

    /// Grilles des cases visibles, et points de fuite du plan actif à déplacer.
    pub fn perspective(&mut self, ui: &mut Ui) {
        if !self.settings.perspective || self.editing.is_some() {
            return;
        }
        let shots: Vec<u64> = self.pages.iter().filter(|(_, c)| c.tex.is_some()).flat_map(|(_, c)| c.page.cells.iter().map(|x| x.shot)).collect();
        for shot in shots {
            let (Some(g), Some(m)) = (self.grid_of(shot).cloned(), self.frame_screen(shot)) else { continue };
            let f = self.project.frame_rect();
            let to = |p: Point| {
                let q = m * p;
                pos2(q.x as f32, q.y as f32)
            };
            let clip = egui::Rect::from_two_pos(to(f.origin()), to(Point::new(f.x1, f.y1))).intersect(self.canvas_rect);
            let painter = ui.painter().with_clip_rect(clip);
            let a = (g.opacity.clamp(0.05, 1.0) * 255.0) as u8;
            let line = Color32::from_rgba_unmultiplied(0x2f, 0x80, 0xed, a);
            let horizon = Color32::from_rgba_unmultiplied(0xe8, 0x40, 0x1c, a.saturating_add(40));
            for (k, p0, p1) in g.lines(f) {
                let st = if k == usize::MAX { Stroke::new(1.4, horizon) } else { Stroke::new(0.8, line) };
                painter.line_segment([to(p0), to(p1)], st);
            }
            if self.active == Some(shot) {
                self.vanishing_handles(ui, shot, &g, m);
            }
        }
    }

    fn vanishing_handles(&mut self, ui: &mut Ui, shot: u64, g: &Perspective, m: kurbo::Affine) {
        for (k, v) in g.points.iter().enumerate() {
            let q = m * *v;
            let c = pos2(q.x as f32, q.y as f32);
            let r = egui::Rect::from_center_size(c, vec2(16.0, 16.0));
            if !self.canvas_rect.intersects(r) {
                continue;
            }
            let resp = ui.interact(r, ui.scope_id().with(("vanish", shot, k)), Sense::drag()).on_hover_cursor(CursorIcon::Move);
            let hot = resp.hovered() || resp.dragged();
            let col = if hot { theme::accent() } else { Color32::from_rgb(0x2f, 0x80, 0xed) };
            let p = ui.painter();
            p.circle(c, 6.5, Color32::WHITE, Stroke::new(1.6, col));
            p.line_segment([c - vec2(10.0, 0.0), c + vec2(10.0, 0.0)], Stroke::new(1.2, col));
            p.line_segment([c - vec2(0.0, 10.0), c + vec2(0.0, 10.0)], Stroke::new(1.2, col));
            let resp = resp.on_hover_text(tf!("Point de fuite {n} : glisser pour le déplacer", n = k + 1));
            if resp.dragged()
                && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
            {
                let at = m.inverse() * Point::new(pos.x as f64, pos.y as f64);
                self.mutate(&format!("persp:{shot}:{k}"), |p| {
                    if let Some(g) = p.shot_mut(shot).and_then(|s| s.persp.as_mut())
                        && let Some(v) = g.points.get_mut(k)
                    {
                        *v = at;
                    }
                });
            }
            if resp.drag_stopped() {
                self.history.key.clear();
            }
        }
    }

    // --- Onglet Plan -----------------------------------------------------------------------------

    pub fn persp_section(&mut self, ui: &mut Ui, shot: &Shot) {
        section(ui, tr("Grille de perspective"));
        let n = shot.persp.as_ref().map_or(0, |g| g.points.len());
        ui.horizontal(|ui| {
            for (k, l) in [(0, tr("Aucune##grille")), (1, tr("1 point")), (2, tr("2 points")), (3, tr("3 points"))] {
                if ui.selectable_label(n == k, l).clicked() && n != k {
                    let f = self.project.frame_rect();
                    self.mutate("", |p| {
                        if let Some(s) = p.shot_mut(shot.id) {
                            match (k, &mut s.persp) {
                                (0, g) => *g = None,
                                (k, Some(g)) => g.set_count(k, f),
                                (k, g) => *g = Some(Perspective::new(k, f)),
                            }
                        }
                    });
                }
            }
        });
        let Some(g) = shot.persp.clone() else { return };
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tr("Densité")).color(theme::faint()));
            let mut d = g.density;
            if ui.add(egui::Slider::new(&mut d, 4..=96)).changed() {
                self.mutate(&format!("prop:density{}", shot.id), |p| p.shot_mut(shot.id).and_then(|s| s.persp.as_mut()).into_iter().for_each(|g| g.density = d));
            }
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tr("Opacité")).color(theme::faint()));
            let mut pc = (g.opacity * 100.0).round();
            if ui.add(egui::Slider::new(&mut pc, 5.0..=100.0).suffix(" %").max_decimals(0)).changed() {
                self.mutate(&format!("prop:popacity{}", shot.id), |p| p.shot_mut(shot.id).and_then(|s| s.persp.as_mut()).into_iter().for_each(|g| g.opacity = pc / 100.0));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.menu_button(tr("Copier la grille vers…"), |ui| {
                let picked: Vec<u64> = self.selected_shots().into_iter().filter(|s| *s != shot.id).collect();
                let seq: Vec<u64> = shot.seq.map(|q| self.project.shots.iter().filter(|s| s.seq == Some(q) && s.id != shot.id).map(|s| s.id).collect()).unwrap_or_default();
                let all: Vec<u64> = self.project.shots.iter().map(|s| s.id).filter(|s| *s != shot.id).collect();
                let mut to = None;
                if ui.add_enabled(!picked.is_empty(), egui::Button::new(tn!(picked.len(), "Le plan sélectionné", "Les {n} plans sélectionnés"))).clicked() {
                    to = Some(picked);
                }
                if ui.add_enabled(!seq.is_empty(), egui::Button::new(tr("Toute la séquence"))).clicked() {
                    to = Some(seq);
                }
                if ui.button(tr("Tous les plans")).clicked() {
                    to = Some(all);
                }
                if let Some(ids) = to {
                    let n = ids.len();
                    self.mutate("", |p| p.shots.iter_mut().filter(|s| ids.contains(&s.id)).for_each(|s| s.persp = Some(g.clone())));
                    self.toast(tn!(n, "Grille copiée vers {n} plan.", "Grille copiée vers {n} plans."));
                    ui.close();
                }
            });
        });
        faint(ui, tr("Glisse les points de fuite, même hors de la case. Les tracés s'alignent sur les fuyantes (⌘ suspend). Jamais imprimée ni exportée."));
        if !self.settings.perspective {
            faint(ui, tr("Les grilles sont masquées : Affichage › Grilles de perspective."));
        }
    }
}
