//! Durées visées, temps de voix et contrôle du projet avant export.

use crate::app::StoryApp;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{RichText, ScrollArea, Sense, Ui, vec2};
use std::collections::HashMap;
use storycraft_core::check::{self, Check, Issue};
use storycraft_core::revision::{Diff, Kind};
use storycraft_core::speech::Voice;
use storycraft_core::*;

/// Ce qui se recalcule seulement quand le projet change.
#[derive(Default)]
pub struct Cache {
    voices: Option<(u64, HashMap<u64, Voice>)>,
    issues: Option<(u64, Vec<String>, Vec<Issue>)>,
    /// Différences avec la révision d'identifiant donné.
    pub(crate) diff: Option<(u64, u64, Diff, HashMap<u64, Kind>)>,
    /// Projet figé de cette révision.
    pub(crate) old: Option<(u64, std::sync::Arc<Project>)>,
}

/// « 34 s / 30 s, +4 s », et `true` si la durée visée est dépassée. Vide sans rien à dire.
pub fn duration_text(total: f64, target: Option<f64>) -> (String, bool) {
    let d = |t| format_duration(t, i18n::ui());
    match (target, check::over(total, target)) {
        (None, _) if total <= 0.0 => (String::new(), false),
        (None, _) => (d(total), false),
        (Some(t), None) => (format!("{} / {}", d(total), d(t)), false),
        (Some(t), Some(o)) => (format!("{} / {}, +{}", d(total), d(t), d(o)), true),
    }
}

impl StoryApp {
    pub fn voice_of(&mut self, shot: u64) -> Option<Voice> {
        if self.cache.voices.as_ref().is_none_or(|v| v.0 != self.rev) {
            let map = speech::voices(&self.project).into_iter().map(|v| (self.project.shots[v.shot].id, v)).collect();
            self.cache.voices = Some((self.rev, map));
        }
        self.cache.voices.as_ref()?.1.get(&shot).copied()
    }

    /// Temps de voix d'un plan, et `true` s'il dépasse.
    pub fn voice_tip(&mut self, shot: u64) -> Option<(String, bool)> {
        let v = self.voice_of(shot)?;
        let d = |t| format_duration(t, i18n::ui());
        Some(match v.over() {
            Some(o) => (tf!("Voix : environ {d}, {trop} de trop", d = d(v.seconds), trop = d(o)), true),
            None => (tf!("Voix : environ {d}", d = d(v.seconds)), false),
        })
    }

    /// Problèmes du projet, contrôles désactivés exclus.
    pub fn issues(&mut self) -> Vec<Issue> {
        let off: Vec<String> = self.settings.checks_off.iter().cloned().chain([i18n::ui().code().to_string()]).collect();
        if self.cache.issues.as_ref().is_none_or(|c| c.0 != self.rev || c.1 != off) {
            let set = &self.settings.checks_off;
            let list = check::issues(&self.project, &self.assets, |c| set.contains(c.id()));
            self.cache.issues = Some((self.rev, off, list));
        }
        self.cache.issues.as_ref().map(|c| c.2.clone()).unwrap_or_default()
    }

    pub fn check_dialog(&mut self) {
        self.finish_edits();
        self.field_edit = None;
        self.dialogs.push(Dialog::Check);
    }

    /// (problème choisi, fermer)
    pub fn check_body(&mut self, ui: &mut Ui) -> (Option<Issue>, bool) {
        ui.heading(tr("Vérifier le projet"));
        let list = self.issues();
        faint(ui, &if list.is_empty() { tr("Rien à signaler.").to_string() } else { tn!(list.len(), "{n} point à vérifier. Un clic mène au plan.", "{n} points à vérifier. Un clic mène au plan.") });
        ui.add_space(4.0);
        let mut pick = None;
        let h = (ui.ctx().content_rect().height() - 300.0).clamp(180.0, 460.0);
        ScrollArea::vertical().id_salt("check").max_height(h).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for c in Check::ALL {
                let mine: Vec<&Issue> = list.iter().filter(|i| i.check == c).collect();
                let mut on = !self.settings.checks_off.contains(c.id());
                ui.add_space(4.0);
                let title = if on && !mine.is_empty() { format!("{} ({})", c.label(), mine.len()) } else { c.label().to_string() };
                let color = if !on { theme::disabled() } else if mine.is_empty() { theme::faint() } else { theme::warn() };
                if ui.checkbox(&mut on, RichText::new(title).color(color).font(theme::semibold(13.0))).changed() {
                    if on {
                        self.settings.checks_off.remove(c.id());
                    } else {
                        self.settings.checks_off.insert(c.id().into());
                    }
                    let _ = self.settings.save();
                }
                for i in mine {
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(r, 5.0, theme::hover());
                    }
                    let t = egui::Rect::from_min_max(r.min + vec2(24.0, 0.0), r.max - vec2(8.0, 0.0));
                    text_in(ui, t, &i.text, 12.5, theme::text(), egui::Align2::LEFT_CENTER);
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &i.text));
                    if resp.clicked() {
                        pick = Some(i.clone());
                    }
                }
            }
        });
        ui.add_space(14.0);
        let mut close = false;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| close = crate::dialogs::primary(ui, tr("Fermer")));
        (pick, close)
    }

    pub fn go_to_issue(&mut self, i: &Issue) {
        (self.grid, self.schedule) = (false, false);
        self.leave_board();
        if let Some(id) = i.shot {
            self.activate(Some(id));
            self.reveal_shot(id);
            if i.check != Check::EmptyFrame {
                self.focus_tab(Tab::Shot);
            }
        } else {
            self.goto_page(0);
            self.focus_tab(Tab::Page);
        }
        if let Some(s) = i.slot.clone().filter(|_| i.check != Check::Overflow) {
            self.start_field(s, None);
        }
    }

    /// Rappel discret, dans la fenêtre d'export.
    pub fn check_hint(&mut self, ui: &mut Ui) {
        let n = self.issues().len();
        if n == 0 {
            return;
        }
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(16.0, 20.0), Sense::hover());
            self.icons.paint(ui.painter(), "sc-warn", r.center(), 13.0, theme::warn());
            ui.label(RichText::new(tn!(n, "{n} point à vérifier", "{n} points à vérifier")).color(theme::warn()).size(12.5));
            if ui.button(tr("Voir##contrôles")).clicked() {
                self.check_dialog();
            }
        });
    }
}
