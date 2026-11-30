//! Fenêtre « Historique des versions ».

use crate::app::StoryApp;
use crate::home::ago;
use crate::newdoc::column;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{Align2, Color32, Sense, Stroke, TextureHandle, TextureOptions, Ui, pos2, vec2};
use storycraft_core::store::{self, Version};
use storycraft_core::*;

pub struct VersionList {
    pub list: Vec<Version>,
    pub at: usize,
    loaded: Option<Loaded>,
}

/// Rang de la version chargée, son contenu et son aperçu.
type Loaded = (usize, Result<(Project, Assets), String>, Option<TextureHandle>);

pub enum VersionAct {
    Close,
    Restore,
    Copy,
    Keep,
    Clear,
}

impl StoryApp {
    pub fn versions_dialog(&mut self) {
        let Some(p) = &self.path else {
            return self.error(tr("Historique des versions"), tr("Enregistre d'abord le projet : son historique commence là. D'ici là, la récupération garde une copie."));
        };
        let list = store::versions(p);
        self.dialogs.push(Dialog::Versions(Box::new(VersionList { list, at: 0, loaded: None })));
    }

    pub fn versions_body(&mut self, ui: &mut Ui, d: &mut VersionList) -> Option<VersionAct> {
        ui.heading(tr("Historique des versions"));
        ui.add_space(4.0);
        if self.settings.versions == 0 {
            faint(ui, tr("L'historique est désactivé dans les paramètres."));
        }
        let h = (ui.ctx().content_rect().height() - 230.0).clamp(240.0, 440.0);
        if d.loaded.as_ref().is_none_or(|l| l.0 != d.at)
            && let Some(v) = d.list.get(d.at)
        {
            let res = store::load_version(&v.file);
            let tex = res.as_ref().ok().and_then(|(p, a)| preview(ui, p, a));
            d.loaded = Some((d.at, res, tex));
        }
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            column(ui, "version-list", 210.0, h, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if d.list.is_empty() {
                    faint(ui, tr("Aucune version pour l'instant. Une version est gardée à l'enregistrement et toutes les dix minutes de travail."));
                }
                for (i, v) in d.list.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                    let on = i == d.at;
                    if on || resp.hovered() {
                        ui.painter().rect_filled(r, 5.0, if on { theme::selected() } else { theme::hover() });
                    }
                    let t = ago(v.when.elapsed().unwrap_or_default());
                    text_in(ui, r.shrink2(vec2(10.0, 0.0)), &t, 13.0, theme::text(), Align2::LEFT_CENTER);
                    let l = tf!("Version {date}", date = t);
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, on, &l));
                    if resp.clicked() {
                        d.at = i;
                    }
                }
            });
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
            ui.painter().rect_filled(r, 7.0, theme::canvas());
            let note = egui::Rect::from_min_max(pos2(r.min.x + 8.0, r.max.y - 26.0), r.max - vec2(8.0, 4.0));
            match &d.loaded {
                Some((_, Ok((p, _)), tex)) => {
                    if let Some(t) = tex {
                        let area = r.shrink2(vec2(14.0, 20.0)).translate(vec2(0.0, -8.0));
                        let s = t.size_vec2();
                        let at = egui::Rect::from_center_size(area.center(), s * (area.width() / s.x).min(area.height() / s.y));
                        ui.painter().image(t.id(), at, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        ui.painter().rect_stroke(at, 0.0, Stroke::new(1.0, theme::border()), egui::StrokeKind::Outside);
                    }
                    let t = format!("{}  ·  {}", tn!(p.shots.len(), "{n} plan", "{n} plans"), format_duration(p.total_seconds(), i18n::ui()));
                    text_in(ui, note, &t, 11.5, theme::faint(), Align2::CENTER_CENTER);
                }
                Some((_, Err(e), _)) => text_in(ui, note, e, 12.0, theme::warn(), Align2::CENTER_CENTER),
                None => {}
            }
        });
        ui.add_space(12.0);
        let mut act = None;
        ui.horizontal(|ui| {
            if ui.add_enabled(self.settings.versions > 0, egui::Button::new(tr("Garder une version maintenant"))).clicked() {
                act = Some(VersionAct::Keep);
            }
            if ui.add_enabled(!d.list.is_empty(), egui::Button::new(tr("Effacer l'historique…"))).clicked() {
                act = Some(VersionAct::Clear);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let ok = matches!(&d.loaded, Some((_, Ok(_), _)));
                if ui.add_enabled_ui(ok, |ui| crate::dialogs::primary(ui, tr("Restaurer"))).inner {
                    act = Some(VersionAct::Restore);
                }
                if ui.add_enabled(ok, egui::Button::new(tr("Ouvrir une copie"))).clicked() {
                    act = Some(VersionAct::Copy);
                }
                if ui.button(tr("Fermer")).clicked() {
                    act = Some(VersionAct::Close);
                }
            });
        });
        act
    }

    /// Reprend une version : l'état actuel rejoint l'historique et la restauration s'annule.
    pub fn restore_version(&mut self, d: VersionList) {
        let Some((_, Ok((p, a)), _)) = d.loaded else { return };
        self.finish_edits();
        self.field_edit = None;
        self.keep_version(std::time::Duration::ZERO);
        for (k, x) in a.0 {
            self.assets.0.entry(k).or_insert(x);
        }
        self.mutate("", |q| *q = p);
        self.active = self.active.filter(|id| self.project.shot(*id).is_some()).or(self.project.shots.first().map(|s| s.id));
        self.selection.clear();
        self.prune_selection();
        self.fit = true;
        self.toast(tr("Version restaurée. Annuler revient en arrière."));
    }

    pub fn copy_version(&mut self, d: VersionList) {
        if let Some(v) = d.list.get(d.at) {
            self.guard(After::OpenVersion(v.file.clone()));
        }
    }
}

fn preview(ui: &Ui, p: &Project, a: &Assets) -> Option<TextureHandle> {
    let l = layout(&p.setup);
    let scene = page::build(p, &l, a, 0, None).scene;
    let k = (900.0 / scene.w).min(900.0 / scene.h);
    let pix = raster::render_page(&scene, a, k)?;
    let img = egui::ColorImage::from_rgba_premultiplied([pix.width() as usize, pix.height() as usize], pix.data());
    Some(ui.ctx().load_texture("version", img, TextureOptions::LINEAR))
}
