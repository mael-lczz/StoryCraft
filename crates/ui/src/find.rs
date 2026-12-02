//! Rechercher et remplacer.

use crate::app::StoryApp;
use crate::theme;
use crate::widgets::*;
use egui::{Frame, Key, Margin, Modifiers, RichText, ScrollArea, Stroke, vec2};
use storycraft_core::search::{self, Hit, Query, Spot};
use storycraft_core::*;

#[derive(Default)]
pub struct FindBar {
    pub query: Query,
    pub with: String,
    /// Occurrence courante.
    pub at: usize,
    pub focus: bool,
    hits: Vec<Hit>,
    /// Ce dont `hits` dépend.
    key: (u64, Query),
}

impl StoryApp {
    pub fn open_find(&mut self) {
        match &mut self.find {
            Some(f) => f.focus = true,
            None => self.find = Some(FindBar { focus: true, ..Default::default() }),
        }
    }

    fn spot_label(&self, s: &Spot) -> String {
        let shot = |id: &u64| self.project.shot_index(*id).map(|i| tf!("Plan {n}", n = self.project.shot_number(i))).unwrap_or_default();
        match s {
            Spot::Title => tr("Titre du projet").into(),
            Spot::Subtitle => tr("Sous-titre").into(),
            Spot::Credits => tr("Crédits").into(),
            Spot::Sequence(id) => self.project.sequences.iter().position(|q| q.id == *id).map_or(String::new(), |k| tf!("Séquence {n}", n = k + 1)),
            Spot::Number(id) => format!("{} · {}", shot(id), tr("Numéro")),
            Spot::Duration(id) => format!("{} · {}", shot(id), tr("Durée")),
            Spot::Field(id, f) => {
                let label = self.project.setup.fields.iter().find(|d| d.id == *f).map_or(f.as_str(), |d| d.label.as_str());
                format!("{} · {label}", shot(id))
            }
            Spot::Place(id) => format!("{} · {}", shot(id), tr("Lieu de tournage")),
            Spot::Day(id) => self.project.days.iter().position(|d| d.id == *id).map_or(String::new(), |k| tf!("Jour {n}", n = k + 1)),
            Spot::Drawn(id, _) => format!("{} · {}", shot(id), tr("Texte dessiné")),
            Spot::Master(id, _) => {
                let name = self.project.master(*id).map(|m| m.name.clone()).unwrap_or_default();
                format!("{} · {}", tf!("Gabarit « {nom} »", nom = name), tr("Texte dessiné"))
            }
            Spot::Floor(id, _) => self.project.floor(*id).map(|f| self.project.floor_title(f, i18n::ui())).unwrap_or_default(),
        }
    }

    /// Montre une occurrence.
    fn go_to(&mut self, h: &Hit) {
        if let Spot::Master(id, node) | Spot::Floor(id, node) = h.spot {
            self.edit_board(id);
            self.selection = vec![node];
            return;
        }
        let Some(id) = h.spot.shot() else { return };
        self.leave_board();
        self.activate(Some(id));
        self.reveal_shot(id);
        if let Spot::Drawn(_, node) = h.spot {
            self.selection = vec![node];
        }
    }

    /// Remplace l'occurrence courante, ou toutes.
    pub fn replace_hits(&mut self, all: bool) -> usize {
        let Some(f) = &self.find else { return 0 };
        let (q, with) = (f.query.clone(), f.with.clone());
        let only = if all { None } else { f.hits.get(f.at).cloned() };
        if !all && only.is_none() {
            return 0;
        }
        self.finish_edits();
        self.field_edit = None;
        let mut p = self.project.clone();
        let n = search::replace(&mut p, &q, &with, only.as_ref());
        if n > 0 && p != self.project {
            self.mutate("", |x| *x = p);
        }
        if all {
            self.toast(tn!(n, "{n} remplacement.", "{n} remplacements."));
        }
        n
    }

    pub fn find_bar(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.find.take() else { return };
        if f.key != (self.rev, f.query.clone()) {
            f.hits = search::find(&self.project, &f.query);
            f.key = (self.rev, f.query.clone());
        }
        let n = f.hits.len();
        f.at = f.at.min(n.saturating_sub(1));
        let mut go: Option<usize> = None;
        let (mut close, mut one, mut all) = (false, false, false);
        let pos = self.canvas_rect.right_top() + vec2(-392.0, 12.0);
        egui::Area::new(egui::Id::unique("find")).order(egui::Order::Middle).fixed_pos(pos.max(self.canvas_rect.min)).show(ctx, |ui| {
            let frame = Frame::new().fill(theme::panel()).stroke(Stroke::new(1.0, theme::control_edge())).corner_radius(8.0).inner_margin(Margin::same(10));
            frame.shadow(ui.visuals().popup_shadow).show(ui, |ui| {
                ui.set_width(356.0);
                ui.horizontal(|ui| {
                    let e = ui.add(egui::TextEdit::singleline(&mut f.query.text).id(egui::Id::unique("find-text")).hint_text(tr("Rechercher dans tous les champs")).desired_width(206.0));
                    if f.focus {
                        e.request_focus();
                        f.focus = false;
                    }
                    if e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && n > 0 {
                        go = Some((f.at + if e.changed() { 0 } else { 1 }) % n);
                        e.request_focus();
                    }
                    if e.changed() {
                        f.at = 0;
                    }
                    for (icon, tip, d) in [("chevron-left", tr("Occurrence précédente"), n.saturating_sub(1)), ("chevron-right", tr("Occurrence suivante"), 1)] {
                        if self.icon_button(ui, icon, 14.0, false, tip).clicked() && n > 0 {
                            go = Some((f.at + d) % n);
                        }
                    }
                    let t = if f.query.text.is_empty() { String::new() } else if n == 0 { "0".into() } else { format!("{} / {n}", f.at + 1) };
                    ui.label(RichText::new(t).color(if n == 0 { theme::warn() } else { theme::faint() }).size(12.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = self.icon_button(ui, "x", 13.0, false, tr("Fermer")).clicked();
                    });
                });
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut f.with).id(egui::Id::unique("find-with")).hint_text(tr("Remplacer par")).desired_width(150.0));
                    ui.add_enabled_ui(n > 0, |ui| {
                        one = ui.button(tr("Remplacer")).clicked();
                        all = ui.button(tr("Tout remplacer")).clicked();
                    });
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut f.query.case, tr("Respecter la casse"));
                    ui.checkbox(&mut f.query.word, tr("Mot entier"));
                });
                if n > 0 {
                    ScrollArea::vertical().id_salt("find-hits").max_height(172.0).min_scrolled_height(172.0).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        for (i, h) in f.hits.iter().enumerate().take(300) {
                            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 4.0, 34.0), egui::Sense::click());
                            if !ui.is_rect_visible(r) {
                                continue;
                            }
                            if i == f.at || resp.hovered() {
                                ui.painter().rect_filled(r, 4.0, if i == f.at { theme::selected() } else { theme::hover() });
                            }
                            let line = |k: f32| egui::Rect::from_min_size(r.min + vec2(6.0, 1.0 + k * 16.0), vec2(r.width() - 12.0, 16.0));
                            text_in(ui, line(0.0), &self.spot_label(&h.spot), 11.5, theme::accent(), egui::Align2::LEFT_CENTER);
                            text_in(ui, line(1.0), &excerpt(h), 12.0, theme::text(), egui::Align2::LEFT_CENTER);
                            if resp.clicked() {
                                go = Some(i);
                            }
                        }
                    });
                }
            });
        });
        close |= ctx.memory(|m| m.focused().is_some_and(|id| id == egui::Id::unique("find-text") || id == egui::Id::unique("find-with")))
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if let Some(i) = go {
            f.at = i;
            if let Some(h) = f.hits.get(i).cloned() {
                self.go_to(&h);
            }
        }
        if !close {
            self.find = Some(f);
        }
        if one || all {
            self.replace_hits(all);
        }
    }
}

/// Le texte autour de l'occurrence, sur une ligne.
fn excerpt(h: &Hit) -> String {
    let before: String = h.text[..h.start].chars().rev().take(18).collect::<Vec<_>>().into_iter().rev().collect();
    let cut = if before.len() < h.start { "…" } else { "" };
    format!("{cut}{before}{}", &h.text[h.start..]).replace(char::is_control, " ")
}
