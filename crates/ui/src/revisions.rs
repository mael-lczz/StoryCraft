//! Révisions envoyées : suivi des changements, comparaison et copie sans historique.

use crate::app::StoryApp;
use crate::newdoc::column;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{Align2, Color32, RichText, Sense, Stroke, Ui, pos2, vec2};
use kurbo::Affine;
use std::path::Path;
use std::sync::Arc;
use storycraft_core::past::{Past, Revision};
use storycraft_core::revision::{Change, Diff, Kind, Part};
use storycraft_core::*;

pub struct RevisionList {
    /// Révision choisie.
    pub at: Option<u64>,
    /// Plan comparé.
    pub shot: Option<u64>,
}

pub enum RevisionAct {
    Close,
    Delete(u64),
    Copy(u64),
    /// Reprend l'ancien état d'un plan, ou remet un plan supprimé.
    Restore(u64, u64),
    GoTo(u64),
}

impl StoryApp {
    /// Projet figé d'une révision.
    fn old_project(&mut self, id: u64) -> Option<Arc<Project>> {
        if self.cache.old.as_ref().is_none_or(|o| o.0 != id) {
            let p = self.assets.1.revision(id)?.state.project().ok()?;
            self.cache.old = Some((id, Arc::new(p)));
        }
        self.cache.old.as_ref().map(|o| o.1.clone())
    }

    /// Ce qui a changé depuis une révision.
    pub fn diff_with(&mut self, id: u64) -> Option<Diff> {
        if self.cache.diff.as_ref().is_none_or(|d| d.0 != self.rev || d.1 != id) {
            let old = self.old_project(id)?;
            let d = revision::diff(&old, &self.project);
            let marks = d.marks();
            self.cache.diff = Some((self.rev, id, d, marks));
        }
        self.cache.diff.as_ref().map(|d| d.2.clone())
    }

    /// Changement d'un plan depuis la dernière révision, si les marques sont affichées.
    pub fn change_of(&mut self, shot: u64) -> Option<Kind> {
        if !self.settings.show_changes {
            return None;
        }
        let last = self.assets.1.revisions.last()?.id;
        if self.cache.diff.as_ref().is_none_or(|d| d.0 != self.rev || d.1 != last) {
            self.diff_with(last)?;
        }
        self.cache.diff.as_ref()?.3.get(&shot).copied()
    }

    pub fn new_send(&self) -> Send {
        Send { name: self.assets.1.next_name(), note: String::new(), label: true, marks: true, summary: true }
    }

    /// Réglages d'envoi, dans la fenêtre d'export.
    pub fn send_options(&mut self, ui: &mut Ui, send: &mut Option<Send>) {
        let name = self.assets.1.next_name();
        let mut on = send.is_some();
        if ui.checkbox(&mut on, tf!("Envoyer comme {version}", version = send.as_ref().map_or(name, |s| s.name.clone()))).on_hover_text(tr("Garde une copie de cet état dans le projet, pour suivre ce qui change ensuite.")).changed() {
            *send = on.then(|| self.new_send());
        }
        let Some(s) = send else { return };
        ui.indent("send", |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Nom"));
                ui.add(egui::TextEdit::singleline(&mut s.name).id(egui::Id::unique("send-name")).desired_width(110.0));
            });
            ui.add(egui::TextEdit::multiline(&mut s.note).id(egui::Id::unique("send-note")).hint_text(tr("Note : pour qui, quels retours…")).desired_rows(2).desired_width(f32::INFINITY).return_key(Some(egui::KeyboardShortcut::new(egui::Modifiers::NONE, egui::Key::Enter))));
            ui.checkbox(&mut s.label, tr("Version et date au bas des pages"));
            let last = self.assets.1.revisions.last().map(|r| (r.id, r.name.clone()));
            match last {
                None => faint(ui, tr("Les changements seront suivis à partir de cet envoi.")),
                Some((id, old)) => {
                    let n = self.diff_with(id).map_or(0, |d| d.shots.len() + d.removed.len());
                    ui.checkbox(&mut s.marks, tf!("Repère sur les plans changés depuis {version}", version = old));
                    ui.checkbox(&mut s.summary, tf!("Page « Changements depuis {version} »", version = old));
                    faint(ui, &tn!(n, "{n} plan changé", "{n} plans changés"));
                }
            }
        });
    }

    /// Ce qu'un envoi ajoute aux pages, et les pages qui les suivent.
    pub fn send_extras(&mut self, s: &Send, when: u64) -> (revision::Extras, Vec<scene::Scene>) {
        let mut x = revision::Extras { floors: self.settings.print_floors, ..Default::default() };
        let mut tail = Vec::new();
        if s.label {
            x.label = Some(revision::stamp(&s.name, when, self.project.lang));
        }
        let last = self.assets.1.revisions.last().cloned();
        if let Some(r) = last
            && let (Some(d), Some(old)) = (self.diff_with(r.id), self.old_project(r.id))
        {
            if s.marks {
                x.marks = d.marks();
            }
            if s.summary {
                tail = revision::summary(&r, &old, &self.project, &d, &s.name, &s.note, when);
            }
        }
        (x, tail)
    }

    /// Fige l'état envoyé.
    pub fn record_send(&mut self, s: &Send) {
        match self.assets.1.send(&self.project, &s.name, &s.note) {
            Ok(_) => {
                self.cache.diff = None;
                self.touch();
            }
            Err(e) => self.error(tr("Révision impossible"), e),
        }
    }

    pub fn revisions_dialog(&mut self) {
        self.finish_edits();
        self.field_edit = None;
        let at = self.assets.1.revisions.last().map(|r| r.id);
        self.dialogs.push(Dialog::Revisions(Box::new(RevisionList { at, shot: None })));
    }

    pub fn revisions_body(&mut self, ui: &mut Ui, d: &mut RevisionList) -> Option<RevisionAct> {
        ui.heading(tr("Révisions"));
        faint(ui, tr("Un envoi se fait dans la fenêtre d'export PDF, en cochant « Envoyer comme… ». Les révisions sont dans le fichier du projet."));
        ui.add_space(6.0);
        let h = (ui.ctx().content_rect().height() - 250.0).clamp(240.0, 470.0);
        let list: Vec<Revision> = self.assets.1.revisions.iter().rev().cloned().collect();
        let mut act = None;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            column(ui, "revision-list", 190.0, h, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if list.is_empty() {
                    faint(ui, tr("Aucune révision pour l'instant."));
                }
                for r in &list {
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                    let on = d.at == Some(r.id);
                    if on || resp.hovered() {
                        ui.painter().rect_filled(rect, 5.0, if on { theme::selected() } else { theme::hover() });
                    }
                    let half = rect.height() / 2.0;
                    let top = egui::Rect::from_min_size(rect.min + vec2(10.0, 3.0), vec2(rect.width() - 16.0, half - 2.0));
                    text_in(ui, top, &r.name, 13.5, theme::text(), Align2::LEFT_CENTER);
                    text_in(ui, top.translate(vec2(0.0, half - 3.0)), &date::long(r.state.when, i18n::ui()), 11.0, theme::faint(), Align2::LEFT_CENTER);
                    let l = tf!("Révision {nom}", nom = r.name);
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, on, &l));
                    if resp.clicked() {
                        (d.at, d.shot) = (Some(r.id), None);
                    }
                }
            });
            let w = ui.available_width();
            column(ui, "revision-changes", w, h, |ui| {
                if let Some(id) = d.at {
                    act = self.changes_body(ui, d, id);
                }
            });
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if let Some(id) = d.at.filter(|id| list.iter().any(|r| r.id == *id)) {
                if ui.button(tr("Supprimer cette révision…")).clicked() {
                    act = Some(RevisionAct::Delete(id));
                }
                if ui.button(tr("Ouvrir une copie")).clicked() {
                    act = Some(RevisionAct::Copy(id));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::dialogs::primary(ui, tr("Fermer")) {
                    act = Some(RevisionAct::Close);
                }
            });
        });
        act
    }

    fn changes_body(&mut self, ui: &mut Ui, d: &mut RevisionList, id: u64) -> Option<RevisionAct> {
        let (Some(rev), Some(old), Some(diff)) = (self.assets.1.revision(id).cloned(), self.old_project(id), self.diff_with(id)) else {
            ui.label(RichText::new(tr("Cette révision est illisible.")).color(theme::warn()));
            return None;
        };
        if !rev.note.is_empty() {
            ui.label(&rev.note);
            ui.add_space(4.0);
        }
        if diff.is_empty() {
            faint(ui, tr("Rien n'a changé depuis cet envoi."));
            return None;
        }
        let mut act = None;
        if d.shot.is_none() {
            d.shot = diff.shots.iter().map(|c| c.shot).chain(diff.removed.iter().copied()).next();
        }
        if diff.title || diff.ratio {
            let what: Vec<&str> = [(diff.title, tr("titre")), (diff.ratio, tr("ratio"))].into_iter().filter(|x| x.0).map(|x| x.1).collect();
            faint(ui, &tf!("Projet : {liste}", liste = what.join(", ")));
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for Change { shot, kind, .. } in &diff.shots {
                let Some(i) = self.project.shot_index(*shot) else { continue };
                let t = format!("{} · {}", tf!("Plan {n}", n = self.project.shot_number(i)), kind.label(i18n::ui()));
                if chip(ui, &t, theme::to_egui(kind.color()), d.shot == Some(*shot)) {
                    d.shot = Some(*shot);
                }
            }
            for s in &diff.removed {
                let Some(i) = old.shot_index(*s) else { continue };
                let t = format!("{} · {}", tf!("Plan {n}", n = old.shot_number(i)), tr("supprimé"));
                if chip(ui, &t, theme::bad(), d.shot == Some(*s)) {
                    d.shot = Some(*s);
                }
            }
        });
        divider(ui);
        let shot = d.shot?;
        let (before, after) = (old.shot(shot).cloned(), self.project.shot(shot).cloned());
        let assets = rev.state.load(&self.assets).map(|x| x.1).unwrap_or_default();
        let gap = 12.0;
        let w = ((ui.available_width() - gap) / 2.0).floor();
        let l = i18n::ui();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (k, (s, p, title)) in [(&before, &*old, rev.name.clone()), (&after, &self.project.clone(), tr("Maintenant").to_string())].into_iter().enumerate() {
                ui.vertical(|ui| {
                    ui.set_width(w);
                    let n = s.as_ref().and_then(|s| p.shot_index(s.id)).map(|i| tf!("Plan {n}", n = p.shot_number(i)));
                    ui.label(RichText::new(match &n {
                        Some(n) => format!("{title}  ·  {n}"),
                        None => title,
                    }).font(theme::semibold(12.5)));
                    let ratio = p.setup.ratio.value() as f32;
                    let th = (w / ratio).min(190.0);
                    let (r, _) = ui.allocate_exact_size(vec2(w, th), Sense::hover());
                    let f = egui::Rect::from_center_size(r.center(), vec2(th * ratio, th));
                    match s {
                        Some(s) => {
                            ui.painter().rect_filled(f, 2.0, Color32::WHITE);
                            let m = Affine::scale(f.width() as f64 / FRAME_W);
                            let a = if k == 0 { &assets } else { &self.assets.clone() };
                            let drawn = p.drawn(s).into_owned();
                            let tex = self.thumb_with(ui.ctx(), format!("diff-{k}"), &drawn, m, f.width() as f64, th as f64, a);
                            ui.painter().image(tex, f, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                            ui.painter().rect_stroke(f, 2.0, Stroke::new(1.0, theme::border()), egui::StrokeKind::Outside);
                        }
                        None => text_in(ui, r, if k == 0 { tr("Ce plan n'existait pas.") } else { tr("Ce plan est supprimé.") }, 12.5, theme::faint(), Align2::CENTER_CENTER),
                    }
                });
            }
        });
        ui.add_space(4.0);
        // Champs qui diffèrent, l'un à côté de l'autre.
        let parts = match (&before, &after) {
            (Some(a), Some(b)) => revision::parts(&old, a, &self.project, b),
            _ => Vec::new(),
        };
        for part in &parts {
            let get = |s: &Option<Shot>, p: &Project| match (part, s) {
                (Part::Drawing, _) | (_, None) => String::new(),
                (Part::Number, Some(s)) => s.num.clone().unwrap_or_else(|| tr("automatique").into()),
                (Part::Duration, Some(s)) => display_duration(&s.duree),
                (Part::Field(f), Some(s)) => {
                    let _ = p;
                    s.value(f).to_string()
                }
            };
            let name = part.label(&self.project, &old, l);
            ui.label(RichText::new(if *part == Part::Drawing { tr("Le dessin a changé.").to_string() } else { name }).color(theme::faint()).size(12.0));
            if *part == Part::Drawing {
                continue;
            }
            let (a, b) = (get(&before, &old), get(&after, &self.project));
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (t, c) in [(a, theme::bad()), (b, theme::to_egui(Kind::New.color()))] {
                    egui::Frame::new().fill(theme::mix(theme::panel(), c, 0.16)).corner_radius(4.0).inner_margin(egui::Margin::symmetric(7, 4)).show(ui, |ui| {
                        ui.set_width(w - 14.0);
                        ui.label(if t.is_empty() { "—" } else { &t });
                    });
                }
            });
        }
        if let (Some(a), Some(b)) = (&before, &after)
            && parts.is_empty()
            && a.id == b.id
        {
            faint(ui, tr("Seule sa place a changé."));
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            match (&before, &after) {
                (Some(_), Some(_)) if !parts.is_empty() => {
                    if ui.button(tr("Reprendre l'ancienne version de ce plan")).clicked() {
                        act = Some(RevisionAct::Restore(id, shot));
                    }
                }
                (Some(_), None) => {
                    if ui.button(tr("Remettre ce plan")).clicked() {
                        act = Some(RevisionAct::Restore(id, shot));
                    }
                }
                _ => {}
            }
            if after.is_some() && ui.button(tr("Aller au plan")).clicked() {
                act = Some(RevisionAct::GoTo(shot));
            }
        });
        act
    }

    pub fn revision_act(&mut self, d: RevisionList, act: RevisionAct) {
        match act {
            RevisionAct::Close => {}
            RevisionAct::Delete(id) => {
                let name = self.assets.1.revision(id).map(|r| r.name.clone()).unwrap_or_default();
                self.dialogs.push(Dialog::Confirm {
                    title: tf!("Supprimer la révision {nom} ?", nom = name),
                    text: tr("Cet état envoyé sera définitivement perdu. Le projet lui-même ne change pas.").into(),
                    ok: tr("Supprimer"),
                    what: ConfirmWhat::DeleteRevision(id),
                });
            }
            RevisionAct::Copy(id) => {
                if let Some(p) = self.old_project(id) {
                    self.guard(After::OpenCopy(Box::new((*p).clone())));
                }
            }
            RevisionAct::Restore(id, shot) => {
                self.restore_shot(id, shot);
                self.dialogs.push(Dialog::Revisions(Box::new(d)));
            }
            RevisionAct::GoTo(shot) => {
                (self.grid, self.schedule) = (false, false);
                self.activate(Some(shot));
                self.reveal_shot(shot);
            }
        }
    }

    /// Reprend le contenu d'un plan tel qu'envoyé, ou remet un plan supprimé à sa place. Annulable.
    pub fn restore_shot(&mut self, id: u64, shot: u64) {
        let Some(old) = self.old_project(id) else { return };
        let Some(was) = old.shot(shot).cloned() else { return };
        // Ses gabarits reviennent s'ils sont restés tels quels ; sinon, le dessin d'alors revient en objets ordinaires.
        let uses: Vec<u64> = was.masters.iter().map(|u| u.master).collect();
        let kept = |p: &Project| uses.iter().all(|u| p.master_chain(*u).iter().map(|m| (m.id, &m.items)).eq(old.master_chain(*u).iter().map(|m| (m.id, &m.items))));
        let mut was = was;
        self.mutate("", |p| {
            if !kept(p) {
                let mut items = old.drawn(&was).into_owned();
                p.refresh_ids(&mut items);
                (was.items, was.masters) = (items, Vec::new());
            }
            match p.shot_mut(shot) {
            Some(s) => (s.num, s.duree, s.values, s.items, s.masters) = (was.num, was.duree, was.values, was.items, was.masters),
            None => {
                // Après le plus proche des plans qui le précédaient.
                let i = old.shot_index(shot).unwrap_or(0);
                let prev = old.shots[..i].iter().rev().find_map(|s| p.shot_index(s.id));
                let at = prev.map_or(0, |k| k + 1);
                let seq = prev.map(|k| p.shots[k].seq).filter(|q| *q == was.seq || p.shots.get(at).is_some_and(|n| n.seq == *q)).flatten();
                p.shots.insert(at, Shot { seq, ..was });
            }
            }
        });
        self.toast(tr("Plan repris. Annuler revient en arrière."));
    }

    // --- Copie à envoyer -------------------------------------------------------------------------

    /// Enregistre une copie sans historique ni révisions ; le projet ouvert ne change pas.
    pub fn save_clean(&mut self) {
        let name = format!("{} {}.{}", self.file_stem(), tr("copie"), store::EXT);
        let Some(p) = self.dialog().set_file_name(name).add_filter(tr("Projet StoryCraft"), &[store::EXT]).save_file() else { return };
        let p = if p.extension().is_none_or(|e| e != store::EXT) { p.with_extension(store::EXT) } else { p };
        self.save_clean_to(&p);
    }

    pub fn save_clean_to(&mut self, p: &Path) -> bool {
        self.finish_edits();
        if self.path.as_deref() == Some(p) {
            self.error(tr("Enregistrement impossible"), tr("Choisis un autre fichier : celui-ci est le projet ouvert, il perdrait son historique."));
            return false;
        }
        match store::save(p, &self.project, &Assets(self.assets.0.clone(), Past::default())) {
            Ok(()) => {
                self.toast(tr("Copie enregistrée, sans historique ni révisions."));
                true
            }
            Err(e) => {
                self.error(tr("Enregistrement impossible"), e);
                false
            }
        }
    }
}

/// Étiquette de plan changé.
fn chip(ui: &mut Ui, text: &str, color: Color32, on: bool) -> bool {
    let g = ui.painter().layout_no_wrap(text.into(), egui::FontId::proportional(12.0), theme::text());
    let (r, resp) = ui.allocate_exact_size(g.size() + vec2(24.0, 9.0), Sense::click());
    let bg = if on { theme::selected() } else if resp.hovered() { theme::hover() } else { theme::sunken() };
    ui.painter().rect(r, 5.0, bg, Stroke::new(1.0, if on { theme::accent() } else { theme::divider() }), egui::StrokeKind::Inside);
    ui.painter().circle_filled(pos2(r.min.x + 10.0, r.center().y), 4.0, color);
    ui.painter().galley(pos2(r.min.x + 18.0, r.center().y - g.size().y / 2.0), g, theme::text());
    let l = text.to_string();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &l));
    resp.clicked()
}
