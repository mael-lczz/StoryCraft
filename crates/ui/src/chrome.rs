//! Barre d'application, outils, barre d'aide et barre d'état.

use crate::app::StoryApp;
use crate::commands::{self, Cmd, Entry};
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{Align, Align2, Color32, FontId, Frame, Layout, Margin, Panel, RichText, Sense, Stroke, Ui, vec2};
use storycraft_core::*;

fn bar(fill: Color32) -> Frame {
    Frame::new().fill(fill).inner_margin(Margin::symmetric(8, 0))
}

impl StoryApp {
    pub fn top_bar(&mut self, ui: &mut Ui) {
        Panel::top("app-bar").exact_size(38.0).frame(bar(theme::background())).show_separator_line(false).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let brand = self.icons.brand(ui.ctx());
                let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                ui.painter().image(brand, r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                if resp.on_hover_text(tr("À propos de StoryCraft")).clicked() {
                    self.run(&ui.ctx().clone(), Cmd::About);
                }
                if self.icon_button(ui, "house", 15.0, !self.open, tr("Accueil")).clicked() && self.open {
                    self.show_home();
                }
                if self.icon_button(ui, "settings", 15.0, false, commands::label(&Cmd::Settings)).clicked() {
                    self.run(&ui.ctx().clone(), Cmd::Settings);
                }
                if self.window_menu {
                    ui.scope(|ui| self.window_menus(ui));
                }
                if self.open {
                    ui.add_space(4.0);
                    for (icon, cmd, size) in [("file-plus", Cmd::New, 15.0), ("folder-open", Cmd::Open, 15.0), ("save", Cmd::Save, 15.0)] {
                        self.cmd_button(ui, icon, size, cmd);
                    }
                    ui.add_space(2.0);
                    let (u, r) = (!self.history.undo.is_empty(), !self.history.redo.is_empty());
                    ui.add_enabled_ui(u, |ui| self.cmd_button(ui, "undo-2", 15.0, Cmd::Undo));
                    ui.add_enabled_ui(r, |ui| self.cmd_button(ui, "redo-2", 15.0, Cmd::Redo));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !self.open {
                        return;
                    }
                    if ui.add(egui::Button::new(RichText::new(tr("Exporter…")).color(theme::on_accent()).font(theme::semibold(12.5))).fill(theme::accent())).clicked() {
                        self.run(&ui.ctx().clone(), Cmd::Export);
                    }
                    if let Some(v) = self.updates.found.clone()
                        && ui.add(egui::Button::new(RichText::new(tf!("Version {v} disponible", v = v.version)).color(theme::accent()).size(12.0))).on_hover_text(tr("Voir et installer la mise à jour")).clicked()
                    {
                        self.update_dialog();
                    }
                    ui.add_space(6.0);
                    let per = self.project.setup.per_page;
                    let mut pick = None;
                    egui::ComboBox::from_id_salt("per-page").width(78.0).selected_text(commands::cases(per)).show_ui(ui, |ui| {
                        for n in PER_PAGE {
                            if ui.selectable_label(n == per, commands::cases(n)).clicked() {
                                pick = Some(Cmd::PerPage(n));
                            }
                        }
                    });
                    let ratio = self.project.setup.ratio;
                    egui::ComboBox::from_id_salt("ratio").width(78.0).selected_text(ratio.label()).show_ui(ui, |ui| {
                        for (i, r) in Ratio::PRESETS.iter().enumerate() {
                            if ui.selectable_label(*r == ratio, r.label()).clicked() {
                                pick = Some(Cmd::Ratio(i));
                            }
                        }
                        if ui.selectable_label(!ratio.is_preset(), tr("Personnalisé…")).clicked() {
                            pick = Some(Cmd::CustomRatio);
                        }
                    });
                    let o = self.project.setup.orientation;
                    if self.icon_button(ui, "sc-landscape", 17.0, o == Orientation::Landscape, tr("Page paysage")).clicked() {
                        pick = Some(Cmd::Orientation(Orientation::Landscape));
                    }
                    if self.icon_button(ui, "sc-portrait", 17.0, o == Orientation::Portrait, tr("Page portrait")).clicked() {
                        pick = Some(Cmd::Orientation(Orientation::Portrait));
                    }
                    if let Some(c) = pick {
                        self.run(&ui.ctx().clone(), c);
                    }
                    // Nom du document, au milieu de la place restante.
                    let name = match &self.path {
                        Some(p) => p.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                        None if self.project.title.trim().is_empty() => tr("Sans titre").into(),
                        None => self.project.title.trim().into(),
                    };
                    let t = format!("{name} @ {:.0} %{}", self.zoom * 72.0 / 96.0 * 100.0, if self.dirty { " •" } else { "" });
                    let r = ui.available_rect_before_wrap();
                    text_in(ui, r, &t, 12.5, theme::muted(), Align2::CENTER_CENTER);
                });
            });
        });
    }

    fn cmd_button(&mut self, ui: &mut Ui, icon: &str, size: f32, cmd: Cmd) -> egui::Response {
        let sc = commands::shortcut_text(&cmd);
        let tip = if sc.is_empty() { commands::label(&cmd).to_string() } else { format!("{}  ({sc})", commands::label(&cmd)) };
        let r = self.icon_button(ui, icon, size, false, &tip);
        if r.clicked() {
            self.run(&ui.ctx().clone(), cmd);
        }
        r
    }

    fn window_menus(&mut self, ui: &mut Ui) {
        let mut run = None;
        let menus = commands::menus(&self.menu_state());
        ui.spacing_mut().item_spacing.x = 0.0;
        let w = &mut ui.visuals_mut().widgets;
        w.inactive.weak_bg_fill = Color32::TRANSPARENT;
        w.inactive.bg_stroke = Stroke::NONE;
        for (top, title, entries) in &menus {
            ui.menu_button(*title, |ui| {
                ui.set_min_width(230.0);
                menu_entries(ui, entries, &mut run);
                if *top == commands::Top::File {
                    let item = |cmd: Cmd| Entry::Item { label: commands::label(&cmd).into(), cmd, checked: None };
                    ui.separator();
                    menu_entries(ui, &[item(Cmd::Settings), Entry::Sep, item(Cmd::Quit)], &mut run);
                }
            });
        }
        ui.spacing_mut().item_spacing.x = 6.0;
        if let Some(c) = run {
            self.run(&ui.ctx().clone(), c);
        }
    }

    pub fn toolbar(&mut self, ui: &mut Ui) {
        let frame = Frame::new().fill(theme::panel()).inner_margin(Margin::symmetric(5, 8));
        Panel::left("tools").exact_size(46.0).resizable(false).frame(frame).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.vertical_centered(|ui| {
                for t in Tool::ALL {
                    if matches!(t, Tool::Pen | Tool::Hand) {
                        let r = ui.available_rect_before_wrap();
                        ui.painter().hline(r.shrink(7.0).x_range(), ui.cursor().min.y + 3.0, Stroke::new(1.0, theme::divider()));
                        ui.add_space(8.0);
                    }
                    let (name, icon, _) = t.info();
                    let key = commands::shortcut_text(&Cmd::Tool(t));
                    if self.icon_button_at(ui, icon, vec2(34.0, 32.0), 18.0, self.tool == t, &if key.is_empty() { name.to_string() } else { format!("{name} ({key})") }).clicked() {
                        self.set_tool(t);
                    }
                }
                ui.add_space(6.0);
                if self.icon_button_at(ui, "image", vec2(34.0, 32.0), 18.0, false, tr("Importer une image dans la case")).clicked() {
                    self.run(&ui.ctx().clone(), Cmd::ImportImage);
                }
                ui.add_space(10.0);
                // Fond et trait, comme en bas de la barre d'outils de la suite.
                let st = self.shown_style();
                if let Some(c) = self.color_well(ui, tr("Fond"), st.fill, Some(PickTarget::Fill)) {
                    self.set_fill(c);
                }
                if let Some(c) = self.color_well(ui, tr("Trait"), st.stroke, Some(PickTarget::Stroke)) {
                    self.set_stroke(c);
                }
                if self.icon_button_at(ui, "dc-swap", vec2(28.0, 22.0), 14.0, false, tr("Échanger fond et trait")).clicked() {
                    self.swap_paint();
                }
            });
        });
    }

    pub fn hint_bar(&mut self, ui: &mut Ui) {
        Panel::bottom("hints").exact_size(26.0).frame(bar(theme::panel())).show_separator_line(false).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let t = if self.crop.is_some() {
                    tr("**Glisser** les poignées pour recadrer | **Glisser** l'image pour la déplacer sous le cadre | **Entrée** ou **Échap** pour valider")
                } else if self.field_edit.is_some() {
                    tr("**Entrée** pour valider | **Maj+Entrée** pour aller à la ligne | **Tab** pour passer au champ suivant")
                } else {
                    self.tool.info().2
                };
                let (name, icon) = (self.tool.info().0, self.tool.info().1);
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                self.icons.paint(ui.painter(), icon, r.center(), 14.0, theme::faint());
                let mut job = egui::text::LayoutJob::default();
                job.append(name, 0.0, egui::TextFormat::simple(theme::semibold(12.0), theme::faint()));
                job.append("    ", 0.0, Default::default());
                for (i, part) in t.split("**").enumerate() {
                    let f = if i % 2 == 1 { theme::semibold(12.0) } else { FontId::proportional(12.0) };
                    job.append(&part.replace('|', "  |  "), 0.0, egui::TextFormat::simple(f, if i % 2 == 1 { theme::text() } else { theme::muted() }));
                }
                job.wrap.max_rows = 1;
                ui.add(egui::Label::new(job).truncate());
            });
        });
    }

    pub fn status_bar(&mut self, ui: &mut Ui) {
        Panel::bottom("status").exact_size(28.0).frame(bar(theme::background())).show_separator_line(false).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let ctx = ui.ctx().clone();
                let mut pct = self.zoom as f64 * 72.0 / 96.0 * 100.0;
                let d = ui.add(egui::DragValue::new(&mut pct).speed(1.0).range(8.0..=600.0).suffix(" %").max_decimals(0)).on_hover_text(tr("Zoom"));
                if d.changed() {
                    let k = (pct / 100.0 * 96.0 / 72.0) as f32 / self.zoom;
                    self.zoom_by(k, None);
                }
                if self.icon_button(ui, "maximize-2", 13.0, false, tr("Ajuster à la fenêtre")).clicked() {
                    self.run(&ctx, Cmd::ZoomFit);
                }
                ui.add_space(8.0);
                let n = self.view_pages();
                if self.icon_button(ui, "chevron-left", 14.0, false, tr("Page précédente")).clicked() {
                    self.run(&ctx, Cmd::PrevPage);
                }
                ui.label(RichText::new(tf!("Page {n} / {total}", n = self.current_page + 1, total = n)).color(theme::muted()));
                if self.icon_button(ui, "chevron-right", 14.0, false, tr("Page suivante")).clicked() {
                    self.run(&ctx, Cmd::NextPage);
                }
                ui.add_space(8.0);
                let shots = self.project.shots.len();
                faint(ui, &tn!(shots, "{n} plan", "{n} plans"));
                faint(ui, "·");
                let (d, over) = crate::checks::duration_text(self.project.total_seconds(), self.project.target_seconds());
                let d = if d.is_empty() { format_duration(0.0, i18n::ui()) } else { d };
                ui.label(RichText::new(tf!("Durée totale : {d}", d = d)).color(if over { theme::warn() } else { theme::faint() }).size(12.0));
                if let Some(id) = self.active_shot().and_then(|s| s.seq)
                    && let Some(k) = self.project.sequences.iter().position(|s| s.id == id)
                {
                    let (t, over) = crate::checks::duration_text(self.project.sequence_seconds(id), self.project.sequence_target(id));
                    let t = if t.is_empty() { format_duration(0.0, i18n::ui()) } else { t };
                    faint(ui, "·");
                    ui.label(RichText::new(format!("{} ({t})", self.project.sequence_title(k, i18n::ui()))).color(if over { theme::warn() } else { theme::faint() }).size(12.0));
                }
                let (b, t) = self.layout.dropped;
                if b + t > 0 {
                    ui.add_space(8.0);
                    let (r, resp) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                    self.icons.paint(ui.painter(), "sc-warn", r.center(), 13.0, theme::warn());
                    ui.label(RichText::new(tn!(b + t, "{n} champ sans place", "{n} champs sans place")).color(theme::warn()));
                    resp.on_hover_text(tr("Réduis le nombre de cases par page ou masque des champs."));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let on = self.settings.snap;
                    if self.icon_button(ui, "sc-magnet", 13.0, on, commands::label(&Cmd::ToggleSnap)).clicked() {
                        self.run(&ctx, Cmd::ToggleSnap);
                    }
                    let g = self.settings.guides;
                    let on = g.thirds || g.center || g.safe || g.vertical || self.settings.ghost;
                    let b = self.icon_button(ui, "sc-guides", 13.0, on, tr("Repères de composition et calque fantôme"));
                    egui::Popup::menu(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| self.guides_menu(ui));
                    let on = self.settings.perspective;
                    if self.icon_button(ui, "sc-persp", 13.0, on, commands::label(&Cmd::TogglePerspective)).clicked() {
                        self.run(&ctx, Cmd::TogglePerspective);
                    }
                    let b = self.icon_button(ui, "sc-floor", 13.0, self.editing_floor().is_some(), &format!("{} ({})", commands::label(&Cmd::FloorPlan), commands::shortcut_text(&Cmd::FloorPlan)));
                    if b.clicked() {
                        self.run(&ctx, Cmd::FloorPlan);
                    }
                    egui::Popup::context_menu(&b).show(|ui| self.floor_menu(ui));
                    if self.icon_button(ui, "sc-calendar", 13.0, self.schedule, commands::label(&Cmd::ToggleSchedule)).clicked() {
                        self.run(&ctx, Cmd::ToggleSchedule);
                    }
                    if self.icon_button(ui, "layout-grid", 13.0, self.grid, commands::label(&Cmd::ToggleGrid)).clicked() {
                        self.run(&ctx, Cmd::ToggleGrid);
                    }
                    ui.add_space(6.0);
                    let state = if !self.dirty {
                        if self.path.is_some() { tr("Enregistré") } else { tr("Nouveau projet") }
                    } else if self.path.is_some() && self.settings.autosave {
                        tr("Modifié, sauvegarde automatique dans un instant")
                    } else {
                        tr("Modifications non enregistrées")
                    };
                    faint(ui, state);
                });
            });
        });
    }

    /// Barre contextuelle flottante sous la sélection, comme dans VectorCraft.
    pub fn task_bar(&mut self, ui: &mut Ui) {
        if self.selection.is_empty() || self.tool != Tool::Select || self.drag.is_some() || self.text_edit.is_some() || !self.dialogs.is_empty() {
            return;
        }
        let y = self.canvas_rect.max.y - 46.0;
        let group = self.selected_nodes().iter().any(|n| n.is_group());
        let image = self.selected_image().is_some();
        let many = self.selection.len() > 1;
        let width = 246.0 + if group { 30.0 } else { 0.0 } + if image { 60.0 } else { 0.0 } + if many { 30.0 } else { 0.0 };
        let pos = egui::pos2(self.canvas_rect.center().x - width / 2.0, y);
        egui::Area::new(egui::Id::unique("task-bar")).order(egui::Order::Middle).fixed_pos(pos).show(ui.ctx(), |ui| {
            Frame::new()
                .fill(theme::panel())
                .stroke(Stroke::new(1.0, theme::control_edge()))
                .corner_radius(8.0)
                .inner_margin(Margin::symmetric(6, 3))
                .shadow(ui.visuals().popup_shadow)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let mut list = vec![("copy", Cmd::Duplicate), ("flip-vertical-2", Cmd::FlipH), ("flip-horizontal-2", Cmd::FlipV), ("rotate-cw", Cmd::Rotate90)];
                        list.extend([("dc-arrow-up", Cmd::Forward), ("dc-arrow-down", Cmd::Backward)]);
                        if many {
                            list.push(("group", Cmd::Group));
                        }
                        if group {
                            list.push(("ungroup", Cmd::Ungroup));
                        }
                        if image {
                            list.extend([("sc-crop", Cmd::Crop), ("maximize-2", Cmd::FillFrame)]);
                        }
                        list.extend([("star", Cmd::SavePreset), ("trash-2", Cmd::Delete)]);
                        for (icon, cmd) in list {
                            self.cmd_button(ui, icon, 16.0, cmd);
                        }
                    });
                });
        });
    }

    pub fn context_menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(220.0);
        let item = |c: Cmd| Entry::Item { label: commands::label(&c).into(), cmd: c, checked: None };
        let mut v = Vec::new();
        if self.selection.is_empty() {
            v.extend([item(Cmd::Paste), item(Cmd::SelectAll), Entry::Sep, item(Cmd::ImportImage), item(Cmd::ImportImages), Entry::Sep, item(Cmd::AddShot), item(Cmd::DuplicateShot), item(Cmd::DeleteShot)]);
        } else {
            v.extend([item(Cmd::Cut), item(Cmd::Copy), item(Cmd::Paste), item(Cmd::Duplicate), item(Cmd::Delete), Entry::Sep]);
            v.extend([item(Cmd::Group), item(Cmd::Ungroup), Entry::Sep]);
            v.extend([item(Cmd::ToFront), item(Cmd::Forward), item(Cmd::Backward), item(Cmd::ToBack), Entry::Sep]);
            v.extend([item(Cmd::FlipH), item(Cmd::FlipV), Entry::Sep]);
            if self.selected_image().is_some() {
                v.push(item(Cmd::Crop));
            }
            v.extend([item(Cmd::FillFrame), item(Cmd::FitFrame), Entry::Sep, item(Cmd::SavePreset)]);
        }
        let mut run = None;
        menu_entries(ui, &v, &mut run);
        if let Some(c) = run {
            self.run(&ui.ctx().clone(), c);
        }
    }
}

fn menu_entries(ui: &mut Ui, entries: &[Entry], run: &mut Option<Cmd>) {
    for e in entries {
        match e {
            Entry::Sep => {
                ui.separator();
            }
            Entry::Sub(label, sub) => {
                ui.menu_button(label.as_str(), |ui| {
                    ui.set_min_width(200.0);
                    menu_entries(ui, sub, run);
                });
            }
            Entry::Item { label, cmd, checked } => {
                let text = match checked {
                    Some(true) => format!("✓ {label}"),
                    _ => label.clone(),
                };
                if ui.add(egui::Button::new(text).shortcut_text(commands::shortcut_text(cmd)).frame(false).min_size(vec2(ui.available_width(), 22.0))).clicked() {
                    *run = Some(cmd.clone());
                    ui.close();
                }
            }
        }
    }
}
