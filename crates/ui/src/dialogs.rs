//! Boîtes de dialogue et messages.

use crate::app::StoryApp;
use crate::commands;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{Align, Color32, Frame, Key, Layout, Margin, Modal, Modifiers, RichText, Stroke, Ui, vec2};
use std::time::Duration;
use storycraft_core::store::{self, Template};

enum Act {
    Close,
    Save(After),
    Discard(After),
    Name(NameWhat, String),
    Confirm(ConfirmWhat),
    New(usize),
    Agents(Vec<(usize, bool)>),
}

fn primary(ui: &mut Ui, label: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(label).color(Color32::from_gray(20)).font(theme::semibold(13.0))).fill(theme::ACCENT)).clicked()
}

impl StoryApp {
    pub fn show_dialogs(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dialogs.pop() else { return };
        let mut act = None;
        let frame = Frame::new().fill(theme::PANEL).stroke(Stroke::new(1.0, theme::CONTROL_EDGE)).corner_radius(10.0).inner_margin(Margin::same(18));
        let (enter, esc) = ctx.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::Enter), i.consume_key(Modifiers::NONE, Key::Escape)));
        Modal::new(egui::Id::unique("dialog")).frame(frame).show(ctx, |ui| {
            ui.set_width(420.0);
            let buttons = |ui: &mut Ui, f: &mut dyn FnMut(&mut Ui)| {
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| f(ui));
            };
            match &mut d {
                Dialog::Unsaved(after) => {
                    ui.heading("Enregistrer les modifications ?");
                    ui.label("Le projet a des modifications qui ne sont pas enregistrées.");
                    buttons(ui, &mut |ui| {
                        if primary(ui, "Enregistrer") || enter {
                            act = Some(Act::Save(after.clone()));
                        }
                        if ui.button("Annuler").clicked() {
                            act = Some(Act::Close);
                        }
                        if ui.button("Ne pas enregistrer").clicked() {
                            act = Some(Act::Discard(after.clone()));
                        }
                    });
                }
                Dialog::Name { title, text, what, focus } => {
                    ui.heading(*title);
                    ui.add_space(4.0);
                    let e = ui.add(egui::TextEdit::singleline(text).hint_text("Nom").desired_width(f32::INFINITY));
                    if *focus {
                        *focus = false;
                        e.request_focus();
                    }
                    buttons(ui, &mut |ui| {
                        let ok = !text.trim().is_empty();
                        let clicked = ui.add_enabled_ui(ok, |ui| primary(ui, "Enregistrer")).inner;
                        if ok && (clicked || enter) {
                            act = Some(Act::Name(*what, text.trim().to_string()));
                        }
                        if ui.button("Annuler").clicked() {
                            act = Some(Act::Close);
                        }
                    });
                }
                Dialog::Message { title, text } => {
                    ui.heading(title.as_str());
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| ui.label(text.as_str()));
                    buttons(ui, &mut |ui| {
                        if primary(ui, "OK") || enter {
                            act = Some(Act::Close);
                        }
                    });
                }
                Dialog::Confirm { title, text, ok, what } => {
                    ui.heading(title.as_str());
                    ui.label(text.as_str());
                    buttons(ui, &mut |ui| {
                        if primary(ui, ok) || enter {
                            act = Some(Act::Confirm(what.clone()));
                        }
                        if ui.button("Annuler").clicked() {
                            act = Some(Act::Close);
                        }
                    });
                }
                Dialog::NewProject { template } => {
                    ui.heading("Nouveau projet");
                    faint(ui, "Choisis une mise en page. Tout reste modifiable ensuite.");
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
                        for (i, t) in self.templates.iter().enumerate() {
                            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), egui::Sense::click());
                            let on = *template == i;
                            if on || resp.hovered() {
                                ui.painter().rect_filled(r, 6.0, if on { theme::SELECTED } else { theme::HOVER });
                            }
                            crate::home::page_icon(ui, egui::Rect::from_min_size(r.min + vec2(8.0, 4.0), vec2(38.0, 38.0)), &t.setup);
                            text_in(ui, egui::Rect::from_min_max(r.min + vec2(58.0, 0.0), r.max - vec2(8.0, 0.0)), &t.name, 13.0, theme::TEXT, egui::Align2::LEFT_CENTER);
                            let name = format!("Modèle {}", t.name);
                            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioButton, true, &name));
                            if resp.clicked() {
                                *template = i;
                            }
                            if resp.double_clicked() {
                                act = Some(Act::New(i));
                            }
                        }
                    });
                    buttons(ui, &mut |ui| {
                        if primary(ui, "Créer") || enter {
                            act = Some(Act::New(*template));
                        }
                        if ui.button("Annuler").clicked() {
                            act = Some(Act::Close);
                        }
                    });
                }
                Dialog::Shortcuts => {
                    ui.heading("Raccourcis clavier");
                    egui::ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
                        egui::Grid::new("sc").num_columns(2).spacing(vec2(24.0, 3.0)).min_col_width(120.0).show(ui, |ui| {
                            for t in Tool::ALL {
                                let (name, _, key, _) = t.info();
                                ui.label(name);
                                ui.label(RichText::new(key).color(theme::ACCENT));
                                ui.end_row();
                            }
                            for c in commands::WITH_SHORTCUT {
                                ui.label(commands::label(c));
                                ui.label(RichText::new(commands::shortcut_text(c)).color(theme::ACCENT));
                                ui.end_row();
                            }
                            for (n, k) in [("Déplacer la vue", "Espace + glisser"), ("Déplacer finement", "Flèches (Maj : ×10)"), ("Zoom", "⌘ + molette, pincement")] {
                                ui.label(n);
                                ui.label(RichText::new(k).color(theme::ACCENT));
                                ui.end_row();
                            }
                        });
                    });
                    buttons(ui, &mut |ui| {
                        if primary(ui, "OK") || enter {
                            act = Some(Act::Close);
                        }
                    });
                }
                Dialog::Agents(rows) => {
                    ui.heading("Agents IA");
                    ui.label("Claude, Codex et d'autres agents peuvent créer, dessiner et exporter tes storyboards dans StoryCraft. Un agent connecté lit le projet ouvert quand tu le lui demandes.");
                    ui.add_space(8.0);
                    for r in rows.iter_mut() {
                        ui.checkbox(&mut r.on, r.agent.name);
                    }
                    if rows.is_empty() {
                        faint(ui, "Aucun agent connu n'est installé sur cet ordinateur.");
                    }
                    ui.add_space(6.0);
                    if ui.button("Copier la configuration").on_hover_text("Pour un agent absent de la liste : à coller dans ses réglages MCP.").clicked() {
                        match storycraft_mcp::connect::exe() {
                            Ok(exe) => {
                                ui.ctx().copy_text(storycraft_mcp::connect::snippet(&exe));
                                self.toast("Configuration copiée.");
                            }
                            Err(e) => self.toast(e),
                        }
                    }
                    let first = !rows.is_empty() && rows.iter().all(|r| !r.was);
                    buttons(ui, &mut |ui| {
                        if rows.is_empty() {
                            if primary(ui, "OK") || enter {
                                act = Some(Act::Close);
                            }
                            return;
                        }
                        if primary(ui, if first { "Connecter" } else { "Appliquer" }) || enter {
                            act = Some(Act::Agents(rows.iter().enumerate().filter(|(_, r)| r.on || r.was).map(|(i, r)| (i, r.on)).collect()));
                        }
                        if ui.button(if first { "Plus tard" } else { "Annuler" }).clicked() {
                            act = Some(Act::Close);
                        }
                    });
                }
                Dialog::About => {
                    ui.vertical_centered(|ui| {
                        let brand = self.icons.brand(ui.ctx());
                        ui.add(egui::Image::new((brand, vec2(96.0, 96.0))));
                        ui.label(RichText::new("StoryCraft").font(theme::semibold(20.0)));
                        faint(ui, concat!("Version ", env!("CARGO_PKG_VERSION")));
                        ui.add_space(6.0);
                        ui.label("Storyboards vectoriels, hors ligne, écrits en Rust.");
                        faint(ui, "Interface dans les conventions de la suite ArtCraft (projet indépendant).\nPolice Inter (OFL), icônes Lucide (ISC) et VectorCraft (MIT/Apache-2.0).");
                    });
                    buttons(ui, &mut |ui| {
                        if primary(ui, "OK") || enter {
                            act = Some(Act::Close);
                        }
                    });
                }
            }
        });
        if esc && act.is_none() {
            act = Some(Act::Close);
        }
        match act {
            None => self.dialogs.push(d),
            Some(Act::Close) => {}
            Some(Act::Agents(list)) => {
                if let Dialog::Agents(rows) = d {
                    self.connect_agents(&rows, &list);
                }
            }
            Some(Act::Save(after)) => {
                if self.save() {
                    self.go(after);
                }
            }
            Some(Act::Discard(after)) => self.go(after),
            Some(Act::Name(NameWhat::Preset, n)) => self.save_preset(n),
            Some(Act::Name(NameWhat::Template, n)) => {
                if self.user_templates.iter().any(|t| t.1.name == n) {
                    self.dialogs.push(Dialog::Confirm {
                        title: "Remplacer ce modèle ?".into(),
                        text: format!("Un modèle « {n} » existe déjà."),
                        ok: "Remplacer",
                        what: ConfirmWhat::OverwriteTemplate(n),
                    });
                } else {
                    self.save_template(n);
                }
            }
            Some(Act::Confirm(ConfirmWhat::OverwriteTemplate(n))) => self.save_template(n),
            Some(Act::Confirm(ConfirmWhat::DeleteFile(p))) => {
                let _ = std::fs::remove_file(&p);
                self.recoveries.retain(|r| *r != p);
                self.reload_libraries();
            }
            Some(Act::Confirm(ConfirmWhat::DeleteField(i))) => {
                self.mutate("", |p| {
                    let f = p.setup.fields.remove(i);
                    for s in &mut p.shots {
                        s.values.remove(&f.id);
                    }
                });
            }
            Some(Act::New(i)) => {
                let setup = self.templates.get(i).map(|t| t.setup.clone()).unwrap_or_default();
                self.guard(After::New(Box::new(setup)));
            }
        }
    }

    pub fn save_template(&mut self, name: String) {
        match store::save_template(&Template { name: name.clone(), setup: self.project.setup.clone() }) {
            Ok(_) => {
                self.reload_libraries();
                self.toast(format!("Modèle « {name} » enregistré."));
            }
            Err(e) => self.error("Enregistrement impossible", e),
        }
    }

    pub fn show_toast(&mut self, ctx: &egui::Context) {
        let Some((t, at)) = &self.toast else { return };
        let left = Duration::from_millis(3200).checked_sub(at.elapsed());
        let Some(left) = left else {
            self.toast = None;
            return;
        };
        ctx.request_repaint_after(left);
        egui::Area::new(egui::Id::unique("toast")).order(egui::Order::Tooltip).interactable(false).anchor(egui::Align2::CENTER_TOP, vec2(0.0, 50.0)).show(ctx, |ui| {
            Frame::new().fill(theme::CONTROL).corner_radius(6.0).inner_margin(Margin::symmetric(14, 8)).stroke(Stroke::new(1.0, theme::OUTLINE)).show(ui, |ui| {
                ui.label(t.as_str());
            });
        });
    }
}
