//! Plan de tournage : les plans par jour puis par lieu, sans toucher à l'ordre de l'histoire.

use crate::app::StoryApp;
use crate::commands::{Cmd, label};
use crate::shots::Tile;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{Align, Align2, Frame, Layout, Margin, RichText, ScrollArea, Sense, Stroke, Ui, vec2};
use storycraft_core::*;

impl StoryApp {
    pub fn toggle_schedule(&mut self) {
        self.finish_edits();
        self.field_edit = None;
        self.crop = None;
        self.grid = false;
        self.schedule = !self.schedule;
        self.day_rename = None;
        self.place_rename = None;
        if let Some(id) = self.active {
            self.grid_reveal = self.schedule.then_some(id);
        }
    }

    pub fn schedule_on(&mut self, ids: &[u64], day: Option<u64>) {
        let mut p = self.project.clone();
        p.schedule(ids, day, None);
        if p != self.project {
            self.mutate("", |q| *q = p);
        }
    }

    /// Dépôt de plans dans un jour, avant ou après un plan. Un plan sans lieu prend celui du plan visé.
    pub fn drop_in_day(&mut self, ids: &[u64], day: Option<u64>, at: Option<(u64, bool)>) {
        let mut p = self.project.clone();
        let mut before = at.map(|x| x.0);
        if let (Some((id, true)), Some(d)) = (at, day.and_then(|d| p.day(d))) {
            before = d.shots.iter().position(|s| *s == id).and_then(|i| d.shots.get(i + 1)).copied();
        }
        if let Some(place) = at.and_then(|x| p.shot(x.0)).map(|s| s.place.clone()).filter(|_| day.is_some()) {
            p.shots.iter_mut().filter(|s| ids.contains(&s.id) && s.place.trim().is_empty()).for_each(|s| s.place = place.clone());
        }
        p.schedule(ids, day, before);
        if p != self.project {
            self.mutate("", |q| *q = p);
        }
    }

    /// Dépôt sur le nom d'un lieu : les plans y sont tournés.
    fn drop_in_place(&mut self, ids: &[u64], day: Option<u64>, place: &str) {
        let mut p = self.project.clone();
        p.shots.iter_mut().filter(|s| ids.contains(&s.id)).for_each(|s| s.place = place.into());
        p.schedule(ids, day, None);
        if p != self.project {
            self.mutate("", |q| *q = p);
        }
    }

    /// Jours et « Non planifié » ; renvoie celui choisi.
    pub fn day_choices(&mut self, ui: &mut Ui, current: Option<Option<u64>>) -> Option<Option<u64>> {
        let mut pick = None;
        if ui.selectable_label(current == Some(None), tr("Non planifié")).clicked() {
            pick = Some(None);
        }
        for k in 0..self.project.days.len() {
            let id = self.project.days[k].id;
            if ui.selectable_label(current == Some(Some(id)), self.project.day_title(k, i18n::ui())).clicked() {
                pick = Some(Some(id));
            }
        }
        if ui.selectable_label(false, tr("Nouveau jour")).clicked() {
            pick = Some(Some(self.mutate("", |p| p.add_day(""))));
        }
        pick
    }

    /// Lieu et jour de tournage, dans l'onglet « Plan ».
    pub fn shooting_fields(&mut self, ui: &mut Ui, ids: &[u64]) {
        let of = |id: &u64| self.project.shot(*id).map(|s| s.place.clone()).unwrap_or_default();
        let first = of(&ids[0]);
        let same = ids.iter().all(|id| of(id) == first);
        ui.label(RichText::new(tr("Lieu de tournage")).color(theme::faint()).size(12.0));
        let mut v = if same { first } else { String::new() };
        let places = self.project.places();
        let w = ui.available_width() - 8.0;
        if suggest(ui, egui::Id::unique(("shot-place", ids[0], ids.len())), &mut v, &places, w, if same { "" } else { tr("valeurs multiples") }) {
            let ids = ids.to_vec();
            self.mutate("type:place", |p| p.shots.iter_mut().filter(|s| ids.contains(&s.id)).for_each(|s| s.place = v.clone()));
        }
        let of = |id: &u64| self.project.day_of(*id).map(|k| self.project.days[k].id);
        let first = of(&ids[0]);
        let current = ids.iter().all(|id| of(id) == first).then_some(first);
        let text = match current {
            None => tr("valeurs multiples").to_string(),
            Some(None) => tr("Non planifié").into(),
            Some(Some(_)) => self.project.day_of(ids[0]).map_or(String::new(), |k| self.project.day_title(k, i18n::ui())),
        };
        ui.horizontal(|ui| {
            ui.label(tr("Jour de tournage"));
            let mut pick = None;
            egui::ComboBox::from_id_salt("shot-day").width((ui.available_width() - 12.0).max(80.0)).truncate().selected_text(text).show_ui(ui, |ui| pick = self.day_choices(ui, current));
            if let Some(d) = pick.filter(|d| current != Some(*d)) {
                self.schedule_on(ids, d);
            }
        });
    }

    pub fn schedule_view(&mut self, ui: &mut Ui) {
        let frame = Frame::new().fill(theme::canvas()).inner_margin(Margin { left: 18, right: 6, top: 10, bottom: 0 });
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            let ctx = ui.ctx().clone();
            ui.horizontal(|ui| {
                ui.label(RichText::new(label(&Cmd::ToggleSchedule)).font(theme::semibold(14.0)));
                faint(ui, tr("Glisser un plan vers un jour ou un lieu."));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(14.0);
                    ui.add(egui::Slider::new(&mut self.grid_size, 120.0..=420.0).show_value(false)).on_hover_text(tr("Taille des vignettes"));
                    if ui.button(tr("Imprimer la liste…")).clicked() {
                        self.export_list_dialog();
                    }
                    if ui.button(tr("+ Nouveau jour")).clicked() {
                        self.mutate("", |p| p.add_day(""));
                        ctx.request_repaint();
                    }
                });
            });
            ui.add_space(6.0);
            ScrollArea::vertical().id_salt("schedule").auto_shrink(false).show(ui, |ui| {
                let full = ui.available_width() - 14.0;
                let days: Vec<u64> = self.project.days.iter().map(|d| d.id).collect();
                for (k, id) in days.iter().enumerate() {
                    if self.project.day(*id).is_some() {
                        // Un identifiant par jour : il suit le jour quand la liste bouge.
                        ui.push_id(("day", id), |ui| {
                            self.day_row(ui, k, full);
                            self.day_shots(ui, Some(*id), full);
                        });
                        ui.add_space(10.0);
                    }
                }
                let rest = self.project.unplanned();
                if !rest.is_empty() || days.is_empty() {
                    ui.push_id("rest", |ui| {
                        self.rest_row(ui, &rest, full);
                        self.day_shots(ui, None, full);
                    });
                }
                ui.add_space(30.0);
            });
        });
    }

    /// Bandeau où déposer des plans ; renvoie ceux qu'on y lâche.
    fn drop_band(&mut self, ui: &Ui, resp: &egui::Response, r: egui::Rect) -> Option<Vec<u64>> {
        let h = resp.dnd_hover_payload::<Payload>()?;
        let Payload::Shots(ids) = &*h else { return None };
        ui.painter().rect_stroke(r, 5.0, Stroke::new(2.0, theme::accent()), egui::StrokeKind::Inside);
        resp.dnd_release_payload::<Payload>().map(|_| ids.clone())
    }

    fn day_row(&mut self, ui: &mut Ui, k: usize, w: f32) {
        let Some(day) = self.project.days.get(k).cloned() else { return };
        let (r, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
        ui.painter().rect_filled(r, 6.0, theme::panel());
        let mut x = r.min.x + 10.0;
        for name in [true, false] {
            let value = if name { day.name.clone() } else { day.date.clone() };
            let width = if name { 220.0 } else { 170.0 };
            let f = egui::Rect::from_min_size(egui::pos2(x, r.min.y + 4.0), vec2(width, 24.0));
            x += width + 8.0;
            match self.day_rename.clone() {
                Some((id, n, mut text)) if id == day.id && n == name => {
                    let hint = if name { tr("Nom du jour") } else { tr("Date") };
                    let e = ui.put(f, egui::TextEdit::singleline(&mut text).id(egui::Id::unique(("day-edit", id, n))).hint_text(hint));
                    let done = e.lost_focus();
                    if !e.has_focus() && !done {
                        e.request_focus();
                    }
                    if done {
                        self.day_rename = None;
                        if text.trim() != value && !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            self.mutate("", |p| {
                                if let Some(d) = p.day_mut(id) {
                                    *(if name { &mut d.name } else { &mut d.date }) = text.trim().into();
                                }
                            });
                        }
                    } else {
                        self.day_rename = Some((id, n, text));
                    }
                }
                _ => {
                    let s = ui.interact(f, ui.scope_id().with(("day", day.id, name)), Sense::click());
                    if s.hovered() {
                        ui.painter().rect_filled(f, 4.0, theme::hover());
                    }
                    let (t, c) = match (name, value.trim().is_empty()) {
                        (true, _) => (self.project.day_title(k, i18n::ui()), theme::accent()),
                        (false, true) => (tr("Ajouter une date").into(), theme::disabled()),
                        (false, false) => (value.clone(), theme::muted()),
                    };
                    text_in(ui, f.shrink2(vec2(5.0, 0.0)), &t, if name { 14.0 } else { 12.5 }, c, Align2::LEFT_CENTER);
                    let l = if name { tf!("Nom de {jour}", jour = t) } else { tf!("Date de {jour}", jour = self.project.day_title(k, i18n::ui())) };
                    s.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &l));
                    if s.on_hover_text(tr("Clic pour modifier")).clicked() {
                        self.day_rename = Some((day.id, name, value));
                    }
                }
            }
        }
        let mut at = r.max.x - 18.0;
        let last = self.project.days.len() - 1;
        let mut act = None;
        for (icon, tip, on) in [("trash-2", tr("Supprimer ce jour (ses plans restent)"), true), ("dc-arrow-down", tr("Descendre ce jour"), k < last), ("dc-arrow-up", tr("Monter ce jour"), k > 0)] {
            let b = egui::Rect::from_center_size(egui::pos2(at, r.center().y), vec2(24.0, 24.0));
            at -= 26.0;
            let s = ui.interact(b, ui.scope_id().with(("day-act", day.id, icon)), Sense::click());
            let c = if !on { theme::disabled() } else if s.hovered() { theme::accent() } else { theme::faint() };
            self.icons.paint(ui.painter(), icon, b.center(), 14.0, c);
            let l = format!("{tip} : {}", self.project.day_title(k, i18n::ui()));
            s.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, &l));
            if s.on_hover_text(tip).clicked() && on {
                act = Some(icon);
            }
        }
        let n = day.shots.len();
        let t = self.project.day_seconds(k);
        let done = day.shots.iter().filter_map(|id| self.project.shot(*id)).filter(|s| s.status == Status::Done).count();
        let mut info = tn!(n, "{n} plan", "{n} plans");
        if t > 0.0 {
            info = format!("{info}  ·  {}", format_duration(t, i18n::ui()));
        }
        if done > 0 {
            info = format!("{info}  ·  {}", tn!(done, "{n} tourné", "{n} tournés"));
        }
        let right = egui::Rect::from_min_max(egui::pos2(x, r.min.y), egui::pos2(at - 4.0, r.max.y));
        text_in(ui, right, &info, 12.0, theme::faint(), Align2::RIGHT_CENTER);
        if let Some(ids) = self.drop_band(ui, &resp, r) {
            self.drop_in_day(&ids, Some(day.id), None);
        }
        match act {
            Some("trash-2") => self.mutate("", |p| p.days.retain(|d| d.id != day.id)),
            Some("dc-arrow-up") => self.mutate("", |p| p.days.swap(k, k - 1)),
            Some(_) => self.mutate("", |p| p.days.swap(k, k + 1)),
            None => {}
        }
    }

    fn rest_row(&mut self, ui: &mut Ui, rest: &[u64], w: f32) {
        let (r, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
        ui.painter().rect_filled(r, 6.0, theme::sunken());
        text_in(ui, r.shrink2(vec2(14.0, 0.0)), tr("Non planifiés"), 13.0, theme::muted(), Align2::LEFT_CENTER);
        text_in(ui, r.shrink2(vec2(14.0, 0.0)), &tn!(rest.len(), "{n} plan", "{n} plans"), 12.0, theme::faint(), Align2::RIGHT_CENTER);
        if let Some(ids) = self.drop_band(ui, &resp, r) {
            self.drop_in_day(&ids, None, None);
        }
    }

    /// Plans d'un jour par lieu, ou plans non planifiés dans l'ordre de l'histoire.
    fn day_shots(&mut self, ui: &mut Ui, day: Option<u64>, full: f32) {
        let gap = 10.0;
        let cols = ((full + gap) / (self.grid_size + gap)).floor().max(1.0) as usize;
        let w = ((full - gap * (cols - 1) as f32) / cols as f32).floor();
        let ids = match day {
            Some(d) => self.project.day(d).map(|d| d.shots.clone()).unwrap_or_default(),
            None => self.project.unplanned(),
        };
        if ids.is_empty() && day.is_some() {
            let (r, resp) = ui.allocate_exact_size(vec2(full, 40.0), Sense::hover());
            text_in(ui, r.shrink2(vec2(14.0, 0.0)), tr("Glisse des plans ici."), 12.5, theme::disabled(), Align2::LEFT_CENTER);
            if let Some(ids) = self.drop_band(ui, &resp, r) {
                self.drop_in_day(&ids, day, None);
            }
            return;
        }
        let groups = if day.is_some() { self.project.by_place(&ids) } else { vec![(String::new(), ids)] };
        let named = groups.len() > 1 || groups.iter().any(|g| !g.0.is_empty());
        ui.spacing_mut().item_spacing = vec2(gap, 6.0);
        for (place, ids) in groups {
            ui.push_id(("place", &place), |ui| {
                if named {
                    self.place_row(ui, day, &place, &ids, full);
                }
                for row in ids.chunks(cols) {
                    ui.push_id(row[0], |ui| {
                        ui.horizontal(|ui| {
                            for id in row {
                                if let Some(i) = self.project.shot_index(*id) {
                                    ui.push_id(id, |ui| self.shot_tile(ui, i, w, Tile::Day(day)));
                                }
                            }
                        })
                    });
                }
            });
        }
    }

    fn place_row(&mut self, ui: &mut Ui, day: Option<u64>, place: &str, ids: &[u64], w: f32) {
        let (r, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
        if let Some((who, mut text)) = self.place_rename.clone()
            && who == ids
        {
            let f = egui::Rect::from_min_size(r.min + vec2(8.0, 0.0), vec2(260.0, 24.0));
            let e = ui.put(f, egui::TextEdit::singleline(&mut text).id(egui::Id::unique("place-edit")).hint_text(tr("Lieu de tournage")));
            let done = e.lost_focus();
            if !e.has_focus() && !done {
                e.request_focus();
            }
            if done {
                self.place_rename = None;
                if text.trim() != place && !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.mutate("", |p| p.shots.iter_mut().filter(|s| who.contains(&s.id)).for_each(|s| s.place = text.trim().into()));
                }
            } else {
                self.place_rename = Some((who, text));
            }
            return;
        }
        let t = if place.is_empty() { tr("Sans lieu") } else { place };
        if resp.hovered() {
            ui.painter().rect_filled(r, 4.0, theme::hover());
        }
        text_in(ui, r.shrink2(vec2(14.0, 0.0)), t, 12.5, if place.is_empty() { theme::disabled() } else { theme::text() }, Align2::LEFT_CENTER);
        let y = r.max.y;
        ui.painter().hline(r.x_range(), y, Stroke::new(1.0, theme::divider()));
        let l = tf!("Lieu {nom}", nom = t);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &l));
        if resp.double_clicked() {
            self.place_rename = Some((ids.to_vec(), place.into()));
        }
        if let Some(dropped) = self.drop_band(ui, &resp, r) {
            self.drop_in_place(&dropped, day, place);
        }
        resp.on_hover_text(tr("Double-clic pour renommer le lieu de ces plans"));
    }
}
