//! Plans : liste de gauche, sélection multiple, séquences et onglet « Plan ».

use crate::app::StoryApp;
use crate::commands::Cmd;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{Align, Align2, Color32, CursorIcon, Layout, Modifiers, RichText, ScrollArea, Sense, Stroke, Ui, pos2, vec2};
use kurbo::Affine;
use storycraft_core::page::Slot;
use storycraft_core::*;

/// Où se trouve une vignette de plan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tile {
    List,
    Grid,
    /// Plan de tournage : jour, ou hors planning.
    Day(Option<u64>),
}

impl StoryApp {
    // --- Sélection -------------------------------------------------------------------------------

    /// Plans sélectionnés, dans l'ordre du projet ; à défaut, le plan actif.
    pub fn selected_shots(&self) -> Vec<u64> {
        let on = |id: &u64| self.shot_sel.contains(id) || self.active == Some(*id);
        self.project.shots.iter().map(|s| s.id).filter(on).collect()
    }

    /// Change de plan actif sans toucher à la sélection de plans.
    fn focus_shot(&mut self, id: u64) {
        let keep = std::mem::take(&mut self.shot_sel);
        self.activate(Some(id));
        self.shot_sel = keep;
    }

    /// Clic sur un plan : Cmd ajoute ou retire, Maj étend depuis le plan actif.
    pub fn click_shot(&mut self, i: usize, m: Modifiers) {
        let Some(id) = self.project.shots.get(i).map(|s| s.id) else { return };
        if m.shift
            && let Some(a) = self.active_index()
        {
            let (lo, hi) = (a.min(i), a.max(i));
            self.shot_sel = self.project.shots[lo..=hi].iter().map(|s| s.id).collect();
        } else if m.command {
            self.shot_sel = self.selected_shots();
            if !self.shot_sel.contains(&id) {
                self.shot_sel.push(id);
                self.focus_shot(id);
            } else if self.shot_sel.len() > 1 {
                self.shot_sel.retain(|s| *s != id);
                if self.active == Some(id) {
                    self.focus_shot(self.shot_sel[0]);
                }
            }
        } else {
            self.activate(Some(id));
        }
    }

    // --- Actions ---------------------------------------------------------------------------------

    /// Statut commun aux plans sélectionnés.
    pub fn common_status(&self) -> Option<Status> {
        let mut all = self.selected_shots().into_iter().filter_map(|id| self.project.shot(id)).map(|s| s.status);
        let first = all.next()?;
        all.all(|s| s == first).then_some(first)
    }

    pub fn set_status(&mut self, s: Status) {
        let ids = self.selected_shots();
        if ids.iter().any(|id| self.project.shot(*id).is_some_and(|x| x.status != s)) {
            self.mutate("", |p| p.shots.iter_mut().filter(|x| ids.contains(&x.id)).for_each(|x| x.status = s));
        }
    }

    /// Statuts à choisir ; renvoie celui choisi.
    fn status_choices(&self, ui: &mut Ui) -> Option<Status> {
        let now = self.common_status();
        let mut pick = None;
        for s in Status::ALL {
            ui.horizontal(|ui| {
                status_dot(ui, s);
                if ui.selectable_label(now == Some(s), s.label(i18n::ui())).clicked() {
                    pick = Some(s);
                }
            });
        }
        pick
    }

    fn status_field(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(tr("Statut"));
            let now = self.common_status();
            let text = now.map_or(tr("valeurs multiples"), |s| s.label(i18n::ui()));
            if let Some(s) = now {
                status_dot(ui, s);
            }
            let mut pick = None;
            egui::ComboBox::from_id_salt("shot-status").width(110.0).selected_text(text).show_ui(ui, |ui| pick = self.status_choices(ui));
            if let Some(s) = pick {
                self.set_status(s);
            }
        });
    }

    pub fn delete_shots(&mut self) {
        let ids = self.selected_shots();
        let Some(first) = self.project.shots.iter().position(|s| ids.contains(&s.id)) else { return };
        let next = self.mutate("", |p| {
            p.shots.retain(|s| !ids.contains(&s.id));
            if p.shots.is_empty() {
                p.add_shot(0);
            }
            p.shots[first.min(p.shots.len() - 1)].id
        });
        self.activate(Some(next));
        if ids.len() > 1 {
            self.toast(tn!(ids.len(), "{n} plan supprimé.", "{n} plans supprimés."));
        }
    }

    pub fn duplicate_shots(&mut self) {
        let ids = self.selected_shots();
        let Some(last) = self.project.shots.iter().rposition(|s| ids.contains(&s.id)) else { return };
        // Les copies se suivent, après le dernier plan choisi.
        let new = self.mutate("", |p| {
            let seq = p.shots[last].seq;
            let mut copies: Vec<Shot> = p.shots.iter().filter(|s| ids.contains(&s.id)).cloned().collect();
            for s in &mut copies {
                (s.id, s.num, s.seq, s.status) = (p.id(), None, seq, Status::Todo);
                p.refresh_ids(&mut s.items);
            }
            let new: Vec<u64> = copies.iter().map(|s| s.id).collect();
            p.shots.splice(last + 1..last + 1, copies);
            new
        });
        if let Some(id) = new.first() {
            self.activate(Some(*id));
            self.shot_sel = new;
        }
    }

    /// Décale les plans sélectionnés d'un cran.
    pub fn shift_shots(&mut self, down: bool) {
        let ids = self.selected_shots();
        let at: Vec<usize> = ids.iter().filter_map(|id| self.project.shot_index(*id)).collect();
        let (Some(first), Some(last)) = (at.first().copied(), at.last().copied()) else { return };
        let (to, over) = if down { (last + 2, last + 1) } else { (first.saturating_sub(1), first.wrapping_sub(1)) };
        let Some(hint) = self.project.shots.get(over).map(|s| s.seq) else { return };
        self.drop_shots(&ids, to, Some(hint));
    }

    pub fn drop_shots(&mut self, ids: &[u64], to: usize, hint: Option<Option<u64>>) {
        let mut p = self.project.clone();
        p.move_shots(ids, to, hint);
        p.fix_sequences();
        if p != self.project {
            self.mutate("", |q| *q = p);
        }
    }

    // --- Liste -----------------------------------------------------------------------------------

    /// Liste des plans, avec séquences.
    pub fn shots_list(&mut self, ui: &mut Ui) {
        {
            let ctx = ui.ctx().clone();
            ui.horizontal(|ui| {
                let n = self.selected_shots().len();
                let title = if n > 1 { tf!("Plans ({n})", n = n) } else { tr("Plans").into() };
                ui.label(RichText::new(title).font(theme::semibold(12.5)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (icon, c) in [("trash-2", Cmd::DeleteShot), ("copy", Cmd::DuplicateShot), ("sc-sequence", Cmd::NewSequence), ("plus", Cmd::AddShot)] {
                        if self.icon_button_at(ui, icon, vec2(21.0, 24.0), 14.0, false, crate::commands::label(&c)).clicked() {
                            self.run(&ctx, c);
                        }
                    }
                });
            });
            divider(ui);
            ScrollArea::vertical().id_salt("shots").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let w = ui.available_width() - 4.0;
                let mut i = 0;
                while i < self.project.shots.len() {
                    if self.project.opens_sequence(i) {
                        self.sequence_row(ui, i, w);
                    } else if i > 0 && self.project.shots[i].seq.is_none() && self.project.shots[i - 1].seq.is_some() {
                        faint(ui, tr("Hors séquence"));
                    }
                    self.shot_tile(ui, i, w, Tile::List);
                    i += 1;
                }
            });
        }
    }

    /// En-tête de séquence : nom, durée ; se glisse pour déplacer tous ses plans.
    pub fn sequence_row(&mut self, ui: &mut Ui, i: usize, w: f32) {
        let Some(rank) = self.project.sequence_rank(i) else { return };
        let seq = self.project.sequences[rank].clone();
        let (r, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click_and_drag());
        let members: Vec<u64> = self.project.shots.iter().filter(|s| s.seq == Some(seq.id)).map(|s| s.id).collect();
        if let Some((id, mut text)) = self.seq_rename.clone()
            && id == seq.id
        {
            let e = ui.put(r, egui::TextEdit::singleline(&mut text).id(egui::Id::unique(("seq-name", id))).hint_text(tr("Nom de la séquence")));
            let done = e.lost_focus();
            if !e.has_focus() && !done {
                e.request_focus();
            }
            if done {
                self.seq_rename = None;
                if text.trim() != seq.name && !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.mutate("", |p| p.sequence_mut(id).into_iter().for_each(|s| s.name = text.trim().into()));
                }
            } else {
                self.seq_rename = Some((id, text));
            }
            return;
        }
        ui.painter().rect_filled(r, 5.0, if resp.hovered() { theme::hover() } else { theme::sunken() });
        let t = self.project.sequence_seconds(seq.id);
        let (dur, over) = crate::checks::duration_text(t, self.project.sequence_target(seq.id));
        let color = if over { theme::warn() } else { theme::faint() };
        let g = ui.painter().layout_no_wrap(dur.clone(), egui::FontId::proportional(11.0), color);
        let inner = r.shrink2(vec2(6.0, 0.0));
        let title = match seq.name.trim() {
            "" => self.project.sequence_title(rank, i18n::ui()),
            n => format!("{}. {n}", rank + 1),
        };
        let left = egui::Rect::from_min_max(inner.min, pos2(inner.max.x - g.size().x - 6.0, inner.max.y));
        text_in(ui, left, &title, 12.0, theme::accent(), Align2::LEFT_CENTER);
        text_in(ui, inner, &dur, 11.0, color, Align2::RIGHT_CENTER);
        let label = self.project.sequence_title(rank, i18n::ui());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
        if resp.double_clicked() {
            self.seq_rename = Some((seq.id, seq.name.clone()));
        } else if resp.clicked() {
            self.focus_shot(members[0]);
            self.shot_sel = members.clone();
            self.reveal_shot(members[0]);
        }
        if resp.drag_started() {
            resp.dnd_set_drag_payload(Payload::Shots(members.clone()));
        }
        // Un gabarit lâché sur l'en-tête s'applique à toute la séquence.
        if let Some(h) = resp.dnd_hover_payload::<Payload>()
            && let Payload::Master(m) = &*h
        {
            ui.painter().rect_stroke(r, 5.0, Stroke::new(2.0, theme::accent()), egui::StrokeKind::Inside);
            if resp.dnd_release_payload::<Payload>().is_some() {
                let m = *m;
                self.apply_master_to(m, &members);
            }
        }
        if resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        resp.context_menu(|ui| {
            if ui.button(tr("Renommer")).clicked() {
                self.seq_rename = Some((seq.id, seq.name.clone()));
                ui.close();
            }
            if ui.button(tr("Durée visée…")).clicked() {
                self.dialogs.push(Dialog::Name { title: tr("Durée visée de la séquence"), text: seq.target.clone(), what: NameWhat::Target(seq.id), focus: true });
                ui.close();
            }
            if ui.button(tr("Plan au sol")).clicked() {
                self.open_floor_of(Some(seq.id));
                ui.close();
            }
            if ui.button(tr("Sélectionner ses plans")).clicked() {
                self.focus_shot(members[0]);
                self.shot_sel = members.clone();
                ui.close();
            }
            if ui.button(tr("Retirer la séquence")).on_hover_text(tr("Les plans restent.")).clicked() {
                self.mutate("", |p| p.dissolve_sequence(seq.id));
                ui.close();
            }
        });
        resp.on_hover_text(tr("Double-clic pour renommer, glisser pour déplacer la séquence"));
    }

    /// Vignette d'un plan, dans la liste, la grille ou le plan de tournage.
    pub fn shot_tile(&mut self, ui: &mut Ui, i: usize, w: f32, tile: Tile) {
        let grid = tile != Tile::List;
        let Some(shot) = self.project.shots.get(i).cloned() else { return };
        let ratio = self.project.setup.ratio.value() as f32;
        let (tw, th) = {
            let tw = w - 8.0;
            let th = (tw / ratio).min(if grid { w * 1.1 } else { 110.0 });
            (th * ratio, th)
        };
        let (r, resp) = ui.allocate_exact_size(vec2(w, th + if grid { 44.0 } else { 26.0 }), Sense::click_and_drag());
        if self.grid_reveal == Some(shot.id) && grid {
            self.grid_reveal = None;
            ui.scroll_to_rect(r, None);
        }
        let active = self.active == Some(shot.id);
        let picked = self.shot_sel.contains(&shot.id);
        let number = self.project.shot_number(i);
        if ui.is_rect_visible(r) {
            if grid || active || picked || resp.hovered() {
                let bg = if active || picked { theme::selected() } else if resp.hovered() { theme::hover() } else { theme::panel() };
                ui.painter().rect_filled(r, 6.0, bg);
            }
            let f = egui::Rect::from_min_size(pos2(r.center().x - tw / 2.0, r.min.y + 4.0), vec2(tw, th));
            ui.painter().rect_filled(f, 2.0, Color32::WHITE);
            let m = Affine::scale(tw as f64 / storycraft_core::FRAME_W);
            let key = if grid { format!("grid-{}", shot.id) } else { format!("shot-{}", shot.id) };
            let change = self.change_of(shot.id);
            let voice = self.voice_of(shot.id).and_then(|v| v.over());
            let drawn = self.project.drawn(&shot).into_owned();
            let tex = self.thumb(ui.ctx(), key, &drawn, m, tw as f64, th as f64);
            ui.painter().image(tex, f, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            ui.painter().rect_stroke(f, 2.0, Stroke::new(1.0, if active || picked { theme::accent() } else { theme::border() }), egui::StrokeKind::Outside);
            if let Some(k) = change {
                let t = k.label(i18n::ui());
                let g = ui.painter().layout_no_wrap(t.into(), theme::semibold(9.5), Color32::WHITE);
                let tag = egui::Rect::from_min_size(f.min + vec2(3.0, 3.0), g.size() + vec2(8.0, 3.0));
                ui.painter().rect_filled(tag, 3.0, theme::to_egui(k.color()));
                ui.painter().galley(tag.min + vec2(4.0, 1.5), g, Color32::WHITE);
            }
            let mut lr = egui::Rect::from_min_max(pos2(r.min.x + 6.0, f.max.y + 2.0), pos2(r.max.x - 6.0, f.max.y + 22.0));
            if grid {
                let text = self.project.setup.fields.iter().map(|d| shot.value(&d.id).trim()).find(|v| !v.is_empty()).unwrap_or_default().replace('\n', " ");
                let below = egui::Rect::from_min_max(pos2(lr.min.x, lr.max.y - 2.0), pos2(lr.max.x, lr.max.y + 16.0));
                text_in(ui, below, &text, 11.5, theme::faint(), Align2::LEFT_CENTER);
            }
            if grid || shot.status != Status::Todo {
                ui.painter().circle_filled(pos2(lr.min.x + 5.0, lr.center().y), 4.5, theme::to_egui(shot.status.color()));
                lr.min.x += 14.0;
            }
            text_in(ui, lr, &tf!("Plan {n}", n = number), 12.0, theme::text(), Align2::LEFT_CENTER);
            let dur = display_duration(&shot.duree);
            if voice.is_some() {
                let g = ui.painter().layout_no_wrap(dur.clone(), egui::FontId::proportional(11.5), theme::warn());
                self.icons.paint(ui.painter(), "sc-warn", pos2(lr.max.x - g.size().x - 10.0, lr.center().y), 12.0, theme::warn());
            }
            text_in(ui, lr, &dur, 11.5, if voice.is_some() { theme::warn() } else { theme::faint() }, Align2::RIGHT_CENTER);
        }
        let voice_tip = self.voice_tip(shot.id).filter(|x| x.1);
        let label = tf!("Vignette plan {n}", n = number);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
        if resp.clicked() {
            let m = ui.input(|i| i.modifiers);
            self.click_shot(i, m);
            if !grid {
                self.reveal_shot(shot.id);
            }
        }
        if resp.double_clicked() && grid {
            self.activate(Some(shot.id));
            (self.grid, self.schedule) = (false, false);
            self.reveal_shot(shot.id);
        }
        if resp.drag_started() {
            let ids = if picked { self.selected_shots() } else { vec![shot.id] };
            resp.dnd_set_drag_payload(Payload::Shots(ids));
        }
        if resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        if let Some(h) = resp.dnd_hover_payload::<Payload>()
            && let Payload::Shots(ids) = &*h
            && let Some(p) = ui.input(|i| i.pointer.hover_pos())
        {
            let after = if grid { p.x > r.center().x } else { p.y > r.center().y };
            let st = Stroke::new(2.5, theme::accent());
            if grid {
                ui.painter().vline(if after { r.max.x + 5.0 } else { r.min.x - 5.0 }, r.y_range(), st);
            } else {
                ui.painter().hline(r.x_range(), if after { r.max.y + 2.0 } else { r.min.y - 2.0 }, st);
            }
            if resp.dnd_release_payload::<Payload>().is_some() {
                match tile {
                    Tile::Day(day) => self.drop_in_day(ids, day, Some((shot.id, after))),
                    _ => self.drop_shots(ids, i + after as usize, Some(shot.seq)),
                }
            }
        }
        // Un gabarit lâché sur la vignette s'applique au plan (ou à toute la sélection).
        if let Some(h) = resp.dnd_hover_payload::<Payload>()
            && let Payload::Master(m) = &*h
        {
            ui.painter().rect_stroke(r, 6.0, Stroke::new(2.5, theme::accent()), egui::StrokeKind::Inside);
            if resp.dnd_release_payload::<Payload>().is_some() {
                let m = *m;
                self.drop_master(m, shot.id);
            }
        }
        if resp.secondary_clicked() && !picked {
            self.activate(Some(shot.id));
        }
        if let Tile::Day(_) = tile {
            // La pastille de statut se change d'un clic.
            let c = pos2(r.min.x + 11.0, r.max.y - 31.0);
            let s = ui.interact(egui::Rect::from_center_size(c, vec2(18.0, 18.0)), ui.scope_id().with(("status", shot.id)), Sense::click());
            if s.hovered() {
                ui.painter().circle_stroke(c, 6.5, Stroke::new(1.5, theme::accent()));
            }
            let l = tf!("Statut du plan {n}", n = number);
            s.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &l));
            let next = match shot.status {
                Status::Todo => Status::Approved,
                Status::Approved => Status::Done,
                Status::Done => Status::Todo,
            };
            if s.clicked() {
                self.mutate("", |p| p.shots[i].status = next);
            }
            s.on_hover_text(tf!("{statut}. Clic : {suivant}.", statut = shot.status.label(i18n::ui()), suivant = next.label(i18n::ui())));
        }
        resp.context_menu(|ui| self.shot_menu(ui, i));
        if let Some((t, _)) = voice_tip {
            resp.on_hover_text(t);
        }
    }

    fn shot_menu(&mut self, ui: &mut Ui, i: usize) {
        let ctx = ui.ctx().clone();
        if ui.button(tr("Dupliquer")).clicked() {
            self.duplicate_shots();
            ui.close();
        }
        if ui.button(tr("Insérer un plan avant")).clicked() {
            self.add_shot(i);
            ui.close();
        }
        if ui.button(tr("Insérer un plan après")).clicked() {
            self.add_shot(i + 1);
            ui.close();
        }
        ui.separator();
        for c in [Cmd::CopyShots, Cmd::PasteShots] {
            if ui.button(crate::commands::label(&c)).clicked() {
                self.run(&ctx, c);
                ui.close();
            }
        }
        ui.separator();
        ui.menu_button(tr("Statut"), |ui| {
            if let Some(s) = self.status_choices(ui) {
                self.set_status(s);
                ui.close();
            }
        });
        ui.menu_button(tr("Jour de tournage"), |ui| {
            if let Some(d) = self.day_choices(ui, None) {
                let ids = self.selected_shots();
                self.schedule_on(&ids, d);
                ui.close();
            }
        });
        ui.menu_button(tr("Séquence"), |ui| {
            if let Some(q) = self.sequence_choices(ui, None) {
                let ids = self.selected_shots();
                self.mutate("", |p| p.assign_sequence(&ids, q));
                ui.close();
            }
            if ui.button(tr("Nouvelle séquence…")).clicked() {
                self.run(&ctx, Cmd::NewSequence);
                ui.close();
            }
        });
        ui.separator();
        if ui.button(tr("Supprimer")).clicked() {
            self.delete_shots();
            ui.close();
        }
    }

    /// Séquences existantes et « Aucune » ; renvoie celle choisie.
    fn sequence_choices(&self, ui: &mut Ui, current: Option<Option<u64>>) -> Option<Option<u64>> {
        let mut pick = None;
        if ui.selectable_label(current == Some(None), tr("Aucune")).clicked() {
            pick = Some(None);
        }
        for (k, s) in self.project.sequences.iter().enumerate() {
            if ui.selectable_label(current == Some(Some(s.id)), self.project.sequence_title(k, i18n::ui())).clicked() {
                pick = Some(Some(s.id));
            }
        }
        pick
    }

    // --- Onglet « Plan » -------------------------------------------------------------------------

    pub fn shot_panel(&mut self, ui: &mut Ui) {
        let Some(i) = self.active_index() else {
            faint(ui, tr("Sélectionne un plan."));
            return;
        };
        let ids = self.selected_shots();
        if ids.len() > 1 {
            return self.many_shots_panel(ui, &ids);
        }
        let shot = self.project.shots[i].clone();
        ui.horizontal(|ui| {
            ui.label(tr("Plan n°"));
            let mut num = self.project.shot_number(i);
            if ui.add(egui::TextEdit::singleline(&mut num).id(egui::Id::unique(("shot-num", shot.id))).desired_width(52.0)).changed() {
                self.set_slot(&Slot::Num(shot.id), num);
            }
            let mut auto = shot.num.is_none();
            if ui.checkbox(&mut auto, tr("Auto")).on_hover_text(tr("Suit l'ordre des plans")).changed() {
                let keep = self.project.shot_number(i);
                self.mutate("", |p| p.shots[i].num = if auto { None } else { Some(keep) });
            }
        });
        ui.horizontal(|ui| {
            ui.label(tr("Durée"));
            let mut d = shot.duree.clone();
            if ui.add(egui::TextEdit::singleline(&mut d).id(egui::Id::unique(("shot-dur", shot.id))).hint_text(tr("ex. 3 s")).desired_width(90.0)).changed() {
                self.set_slot(&Slot::Duration(shot.id), d.clone());
            }
            if !d.trim().is_empty() && parse_duration(&d).is_none() {
                ui.label(RichText::new(tr("durée non reconnue")).color(theme::warn()).size(11.5));
            }
        });
        if let Some((t, over)) = self.voice_tip(shot.id) {
            ui.label(RichText::new(t).color(if over { theme::warn() } else { theme::faint() }).size(12.0));
        }
        self.sequence_field(ui, &ids);
        self.status_field(ui);
        divider(ui);
        let w = ui.available_width();
        for f in self.project.setup.fields.clone() {
            field_label(ui, &f);
            let mut v = shot.value(&f.id).to_string();
            let options: &[String] = if f.kind == FieldKind::List { &f.options } else { &[] };
            if suggest(ui, egui::Id::unique(("shot-field", shot.id, &f.id)), &mut v, options, w - 8.0, "") {
                self.set_slot(&Slot::Field(shot.id, f.id.clone()), v);
            }
        }
        divider(ui);
        self.shooting_fields(ui, &ids);
        divider(ui);
        self.shot_masters(ui, &shot);
        divider(ui);
        self.persp_section(ui, &shot);
    }

    fn sequence_field(&mut self, ui: &mut Ui, ids: &[u64]) {
        let ctx = ui.ctx().clone();
        let of = |id: &u64| self.project.shot(*id).and_then(|s| s.seq);
        let first = of(&ids[0]);
        let current = ids.iter().all(|id| of(id) == first).then_some(first);
        let text = match current {
            None => tr("valeurs multiples").to_string(),
            Some(None) => tr("Aucune").into(),
            Some(Some(q)) => self.project.sequences.iter().position(|s| s.id == q).map_or(String::new(), |k| self.project.sequence_title(k, i18n::ui())),
        };
        ui.horizontal(|ui| {
            ui.label(tr("Séquence"));
            let mut pick = None;
            let mut new = false;
            egui::ComboBox::from_id_salt("shot-seq").width((ui.available_width() - 12.0).max(80.0)).truncate().selected_text(text).show_ui(ui, |ui| {
                pick = self.sequence_choices(ui, current);
                ui.separator();
                new = ui.selectable_label(false, tr("Nouvelle séquence…")).clicked();
            });
            if let Some(q) = pick.filter(|q| current != Some(*q)) {
                self.mutate("", |p| p.assign_sequence(ids, q));
            }
            if new {
                self.run(&ctx, Cmd::NewSequence);
            }
        });
    }

    /// Plusieurs plans : chaque champ modifié l'est dans tous.
    fn many_shots_panel(&mut self, ui: &mut Ui, ids: &[u64]) {
        ui.label(RichText::new(tn!(ids.len(), "{n} plan sélectionné", "{n} plans sélectionnés")).font(theme::semibold(13.0)));
        let total: f64 = ids.iter().filter_map(|id| self.project.shot(*id)).map(|s| s.seconds()).sum();
        faint(ui, &tf!("Durée totale : {d}", d = format_duration(total, i18n::ui())));
        faint(ui, tr("Une modification s'applique à tous ces plans."));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(tr("Durée"));
            let (mut d, mixed) = self.common(ids, |s| s.duree.as_str());
            let e = egui::TextEdit::singleline(&mut d).id(egui::Id::unique("many-dur")).hint_text(if mixed { tr("valeurs multiples") } else { tr("ex. 3 s") });
            if ui.add(e.desired_width(120.0)).changed() {
                self.mutate("type:many-dur", |p| p.shots.iter_mut().filter(|s| ids.contains(&s.id)).for_each(|s| s.duree = d.clone()));
            }
        });
        self.sequence_field(ui, ids);
        self.status_field(ui);
        divider(ui);
        let w = ui.available_width();
        for f in self.project.setup.fields.clone() {
            let (mut v, mixed) = self.common(ids, |s| s.value(&f.id));
            let mut changed = false;
            ui.horizontal(|ui| {
                field_label(ui, &f);
                // Des valeurs différentes s'affichent vides : il faut pouvoir les effacer quand même.
                if mixed && self.icon_button(ui, "x", 10.0, false, &tf!("Effacer {champ} dans ces plans", champ = f.label)).clicked() {
                    changed = true;
                }
            });
            let options: &[String] = if f.kind == FieldKind::List { &f.options } else { &[] };
            changed |= suggest(ui, egui::Id::unique(("many-field", &f.id)), &mut v, options, w - 8.0, if mixed { tr("valeurs multiples") } else { "" });
            if changed {
                self.mutate(&format!("type:many-{}", f.id), |p| p.shots.iter_mut().filter(|s| ids.contains(&s.id)).for_each(|s| s.set_value(&f.id, v.clone())));
            }
        }
        divider(ui);
        self.shooting_fields(ui, ids);
    }

    /// Valeur commune à des plans, vide si elle diffère (second résultat : `true`).
    fn common(&self, ids: &[u64], get: impl Fn(&Shot) -> &str) -> (String, bool) {
        let mut all = ids.iter().filter_map(|id| self.project.shot(*id)).map(get);
        let first = all.next().unwrap_or_default().to_string();
        if all.all(|v| v == first) { (first, false) } else { (String::new(), true) }
    }
}

fn field_label(ui: &mut Ui, f: &FieldDef) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(&f.label).color(theme::faint()).size(12.0));
        if !f.visible {
            ui.label(RichText::new(tr("(masqué)")).color(theme::disabled()).size(11.0));
        }
    });
}
