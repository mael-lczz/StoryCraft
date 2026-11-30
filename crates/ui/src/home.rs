//! Accueil : nouveau projet, ouverture, récents et récupération.

use crate::app::StoryApp;
use crate::commands::Cmd;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{Align2, Color32, Frame, Margin, RichText, ScrollArea, Sense, Stroke, Ui, vec2};

impl StoryApp {
    pub fn home(&mut self, ui: &mut Ui) {
        let frame = Frame::new().fill(theme::CANVAS).inner_margin(Margin::same(28));
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let w = ui.available_width().min(920.0);
                let side = ((ui.available_width() - w) / 2.0).max(0.0);
                ui.horizontal_top(|ui| {
                    ui.add_space(side);
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        self.home_body(ui);
                    });
                });
            });
        });
    }

    fn home_body(&mut self, ui: &mut Ui) {
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            let brand = self.icons.brand(ui.ctx());
            let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
            ui.painter().image(brand, r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new("StoryCraft").font(theme::semibold(26.0)));
                faint(ui, "Storyboards vectoriels, prêts à imprimer.");
            });
        });
        ui.add_space(16.0);
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            let primary = egui::Button::new(RichText::new("Nouveau projet").color(Color32::from_gray(20)).font(theme::semibold(13.0))).fill(theme::ACCENT).min_size(vec2(150.0, 32.0));
            if ui.add(primary).clicked() {
                self.run(&ctx, Cmd::New);
            }
            if ui.add(egui::Button::new("Ouvrir…").min_size(vec2(110.0, 32.0))).clicked() {
                self.run(&ctx, Cmd::Open);
            }
        });
        if !self.recoveries.is_empty() {
            ui.add_space(20.0);
            section(ui, "Projets non enregistrés à récupérer");
            let mut act = None;
            for p in &self.recoveries {
                ui.horizontal(|ui| {
                    let when = p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map_or(String::new(), ago);
                    let title = storycraft_core::store::load(p).map(|x| x.0.title).unwrap_or_default();
                    let title = if title.trim().is_empty() { "Sans titre".to_string() } else { title };
                    ui.label(format!("{title}  ·  {when}"));
                    if ui.button("Récupérer").clicked() {
                        act = Some((p.clone(), true));
                    }
                    if ui.button("Supprimer").clicked() {
                        act = Some((p.clone(), false));
                    }
                });
            }
            match act {
                Some((p, true)) => self.open_path(&p),
                Some((p, false)) => self.dialogs.push(Dialog::Confirm {
                    title: "Supprimer cette récupération ?".into(),
                    text: "Le projet non enregistré sera définitivement perdu.".into(),
                    ok: "Supprimer",
                    what: ConfirmWhat::DeleteFile(p),
                }),
                None => {}
            }
        }
        ui.add_space(20.0);
        section(ui, "Démarrer avec un modèle");
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            for (i, t) in self.templates.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(150.0, 150.0), Sense::click());
                let bg = if resp.hovered() { theme::HOVER } else { theme::PANEL };
                ui.painter().rect(r, 8.0, bg, Stroke::new(1.0, if resp.hovered() { theme::ACCENT } else { theme::DIVIDER }), egui::StrokeKind::Inside);
                page_icon(ui, egui::Rect::from_center_size(r.center() - vec2(0.0, 16.0), vec2(96.0, 96.0)), &t.setup);
                let label = egui::Rect::from_min_max(egui::pos2(r.min.x + 8.0, r.max.y - 40.0), r.max - vec2(8.0, 4.0));
                text_rows(ui, label, &t.name, 12.0, theme::TEXT, Align2::CENTER_CENTER, 2);
                let name = t.name.clone();
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                if resp.on_hover_text(&t.name).clicked() {
                    pick = Some(i);
                }
            }
        });
        if let Some(i) = pick {
            self.new_project(self.templates[i].setup.clone());
        }
        if !self.settings.recent.is_empty() {
            ui.add_space(20.0);
            section(ui, "Projets récents");
            let mut open = None;
            for (i, p) in self.settings.recent.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, 5.0, theme::HOVER);
                }
                let missing = !p.exists();
                let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let c = if missing { theme::DISABLED } else { theme::TEXT };
                text_in(ui, egui::Rect::from_min_size(r.min + vec2(10.0, 0.0), vec2(260.0, 34.0)), &name, 13.0, c, Align2::LEFT_CENTER);
                let dir = p.parent().map(|d| d.display().to_string()).unwrap_or_default();
                let dir = if missing { format!("Introuvable : {dir}") } else { dir };
                text_in(ui, egui::Rect::from_min_max(r.min + vec2(285.0, 0.0), r.max), &dir, 12.0, theme::FAINT, Align2::LEFT_CENTER);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                if resp.clicked() {
                    open = Some(i);
                }
            }
            if let Some(i) = open {
                self.run(&ctx, Cmd::OpenRecent(i));
            }
        }
    }
}

fn ago(d: std::time::Duration) -> String {
    let m = d.as_secs() / 60;
    match m {
        0 => "à l'instant".into(),
        1..60 => format!("il y a {m} min"),
        60..1440 => format!("il y a {} h", m / 60),
        _ => format!("il y a {} j", m / 1440),
    }
}

/// Miniature schématique d'une mise en page, calculée par le vrai moteur.
pub fn page_icon(ui: &Ui, r: egui::Rect, s: &storycraft_core::Setup) {
    let l = storycraft_core::layout(s);
    let k = (r.width() / l.page_w as f32).min(r.height() / l.page_h as f32);
    let page = egui::Rect::from_center_size(r.center(), vec2(l.page_w as f32, l.page_h as f32) * k);
    let p = ui.painter();
    p.rect_filled(page, 1.5, Color32::WHITE);
    let map = |q: kurbo::Rect| egui::Rect::from_min_max(page.min + vec2(q.x0 as f32, q.y0 as f32) * k, page.min + vec2(q.x1 as f32, q.y1 as f32) * k);
    for c in &l.cells {
        let o = c.origin().to_vec2();
        p.rect_filled(map(l.frame + o), 0.0, Color32::from_rgb(0xff, 0xc9, 0x9c));
        for area in [l.tech, l.below] {
            let a = map(area + o);
            let mut y = a.min.y + 2.0;
            while y < a.max.y - 1.0 && a.width() > 2.0 {
                p.hline(a.x_range(), y, Stroke::new(0.8, Color32::from_gray(190)));
                y += 4.0;
            }
        }
    }
}
