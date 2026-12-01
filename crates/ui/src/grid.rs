//! Vue grille : tous les plans, à réordonner à la souris.

use crate::app::StoryApp;
use crate::shots::Tile;
use crate::widgets::*;
use crate::{commands, theme};
use egui::{Align, Frame, Layout, Margin, RichText, ScrollArea, Ui, vec2};
use storycraft_core::*;

impl StoryApp {
    pub fn toggle_grid(&mut self) {
        self.finish_edits();
        self.field_edit = None;
        self.crop = None;
        self.schedule = false;
        self.grid = !self.grid;
        if let Some(id) = self.active {
            self.reveal_shot(id);
        }
    }

    pub fn grid_view(&mut self, ui: &mut Ui) {
        let frame = Frame::new().fill(theme::canvas()).inner_margin(Margin { left: 18, right: 6, top: 10, bottom: 0 });
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(commands::label(&commands::Cmd::ToggleGrid)).font(theme::semibold(14.0)));
                faint(ui, tr("Glisser pour réordonner, double-clic pour ouvrir un plan."));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(14.0);
                    ui.add(egui::Slider::new(&mut self.grid_size, 120.0..=420.0).show_value(false)).on_hover_text(tr("Taille des vignettes"));
                    for s in Status::ALL.into_iter().rev() {
                        let n = self.project.shots.iter().filter(|x| x.status == s).count();
                        if n > 0 {
                            ui.label(RichText::new(format!("{} : {n}", s.label(i18n::ui()))).color(theme::muted()).size(12.0));
                            status_dot(ui, s);
                            ui.add_space(6.0);
                        }
                    }
                });
            });
            ui.add_space(6.0);
            ScrollArea::vertical().id_salt("grid").auto_shrink(false).show(ui, |ui| {
                let gap = 10.0;
                let full = ui.available_width() - 14.0;
                let cols = ((full + gap) / (self.grid_size + gap)).floor().max(1.0) as usize;
                let w = ((full - gap * (cols - 1) as f32) / cols as f32).floor();
                ui.spacing_mut().item_spacing = vec2(gap, gap);
                let mut i = 0;
                while i < self.project.shots.len() {
                    let seq = self.project.shots[i].seq;
                    if self.project.opens_sequence(i) {
                        self.sequence_row(ui, i, full);
                    } else if i > 0 && seq.is_none() {
                        faint(ui, tr("Hors séquence"));
                    }
                    let end = (i..self.project.shots.len()).find(|k| self.project.shots[*k].seq != seq).unwrap_or(self.project.shots.len());
                    while i < end {
                        let row = i..(i + cols).min(end);
                        i = row.end;
                        ui.horizontal(|ui| {
                            for k in row {
                                self.shot_tile(ui, k, w, Tile::Grid);
                            }
                        });
                    }
                }
                ui.add_space(30.0);
            });
        });
    }
}
