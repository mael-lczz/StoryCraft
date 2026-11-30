//! Boîtes de dialogue et messages.

use crate::app::StoryApp;
use crate::commands;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{Align, Color32, Frame, Key, Layout, Margin, Modal, Modifiers, RichText, Stroke, Ui, vec2};
use std::time::Duration;
use storycraft_core::store::Template;
use storycraft_core::{Project, tf, tr};

enum Act {
    Close,
    Save(After),
    Discard(After),
    Name(NameWhat, String),
    Confirm(ConfirmWhat),
    New(Box<Project>),
    Export(ExportArgs),
    Agents(Vec<(usize, bool)>),
}

pub fn primary(ui: &mut Ui, label: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(label).color(Color32::from_gray(20)).font(theme::semibold(13.0))).fill(theme::ACCENT)).clicked()
}

impl StoryApp {
    pub fn show_dialogs(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dialogs.pop() else { return };
        let mut act = None;
        let frame = Frame::new().fill(theme::PANEL).stroke(Stroke::new(1.0, theme::CONTROL_EDGE)).corner_radius(10.0).inner_margin(Margin::same(18));
        let (enter, esc) = ctx.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::Enter), i.consume_key(Modifiers::NONE, Key::Escape)));
        // Les dialogues ouverts pendant l'affichage passent au-dessus de celui-ci.
        let depth = self.dialogs.len();
        let max = ctx.content_rect().width() - 60.0;
        let width = match d {
            Dialog::NewProject(_) => max.min(1080.0),
            Dialog::Settings(_) => max.min(760.0),
            _ => 420.0,
        };
        // Un identifiant par sorte de dialogue : chacun garde sa propre taille.
        Modal::new(egui::Id::unique(("dialog", std::mem::discriminant(&d)))).frame(frame).show(ctx, |ui| {
            ui.set_width(width);
            let buttons = |ui: &mut Ui, f: &mut dyn FnMut(&mut Ui)| {
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| f(ui));
            };
            match &mut d {
                Dialog::Unsaved(after) => {
                    ui.heading(tr("Enregistrer les modifications ?"));
                    ui.label(tr("Le projet a des modifications qui ne sont pas enregistrées."));
                    buttons(ui, &mut |ui| {
                        if primary(ui, tr("Enregistrer")) || enter {
                            act = Some(Act::Save(after.clone()));
                        }
                        if ui.button(tr("Annuler")).clicked() {
                            act = Some(Act::Close);
                        }
                        if ui.button(tr("Ne pas enregistrer")).clicked() {
                            act = Some(Act::Discard(after.clone()));
                        }
                    });
                }
                Dialog::Name { title, text, what, focus } => {
                    ui.heading(*title);
                    ui.add_space(4.0);
                    let e = ui.add(egui::TextEdit::singleline(text).hint_text(tr("Nom")).desired_width(f32::INFINITY));
                    if *focus {
                        *focus = false;
                        e.request_focus();
                    }
                    buttons(ui, &mut |ui| {
                        // Une séquence peut rester sans nom.
                        let ok = !text.trim().is_empty() || *what == NameWhat::Sequence;
                        let clicked = ui.add_enabled_ui(ok, |ui| primary(ui, tr("Enregistrer"))).inner;
                        if ok && (clicked || enter) {
                            act = Some(Act::Name(*what, text.trim().to_string()));
                        }
                        if ui.button(tr("Annuler")).clicked() {
                            act = Some(Act::Close);
                        }
                    });
                }
                Dialog::Message { title, text } => {
                    ui.heading(title.as_str());
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| ui.label(text.as_str()));
                    buttons(ui, &mut |ui| {
                        if primary(ui, tr("OK")) || enter {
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
                        if ui.button(tr("Annuler")).clicked() {
                            act = Some(Act::Close);
                        }
                    });
                }
                Dialog::NewProject(new) => {
                    let (create, cancel) = self.newdoc_body(ui, new, enter);
                    if create {
                        act = Some(Act::New(Box::new(new.project())));
                    } else if cancel {
                        act = Some(Act::Close);
                    }
                }
                Dialog::Settings(page) => {
                    self.settings_body(ui, page);
                    buttons(ui, &mut |ui| {
                        if primary(ui, tr("Fermer")) {
                            act = Some(Act::Close);
                        }
                    });
                }
                Dialog::Export(args) => {
                    let (go, cancel) = self.export_body(ui, args, enter);
                    if go {
                        act = Some(Act::Export(args.clone()));
                    } else if cancel {
                        act = Some(Act::Close);
                    }
                }
                Dialog::Shortcuts => {
                    ui.heading(tr("Raccourcis clavier"));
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
                            for (n, k) in [(tr("Déplacer la vue"), tr("Espace + glisser")), (tr("Déplacer finement"), tr("Flèches (Maj : ×10)")), (tr("Zoom"), tr("⌘ + molette, pincement"))] {
                                ui.label(n);
                                ui.label(RichText::new(k).color(theme::ACCENT));
                                ui.end_row();
                            }
                        });
                    });
                    buttons(ui, &mut |ui| {
                        if primary(ui, tr("OK")) || enter {
                            act = Some(Act::Close);
                        }
                    });
                }
                Dialog::Agents(rows) => {
                    ui.heading(tr("Agents IA"));
                    ui.label(tr("Claude, Codex et d'autres agents peuvent créer, dessiner et exporter tes storyboards dans StoryCraft. Un agent connecté lit le projet ouvert quand tu le lui demandes."));
                    ui.add_space(8.0);
                    for r in rows.iter_mut() {
                        ui.checkbox(&mut r.on, r.agent.name);
                    }
                    if rows.is_empty() {
                        faint(ui, tr("Aucun agent connu n'est installé sur cet ordinateur."));
                    }
                    ui.add_space(6.0);
                    faint(ui, tr("Pour un agent absent de la liste : à coller dans ses réglages MCP."));
                    self.copy_config_button(ui);
                    let first = !rows.is_empty() && rows.iter().all(|r| !r.was);
                    buttons(ui, &mut |ui| {
                        if rows.is_empty() {
                            if primary(ui, tr("OK")) || enter {
                                act = Some(Act::Close);
                            }
                            return;
                        }
                        if primary(ui, if first { tr("Connecter") } else { tr("Appliquer") }) || enter {
                            act = Some(Act::Agents(rows.iter().enumerate().filter(|(_, r)| r.on || r.was).map(|(i, r)| (i, r.on)).collect()));
                        }
                        if ui.button(if first { tr("Plus tard") } else { tr("Annuler") }).clicked() {
                            act = Some(Act::Close);
                        }
                    });
                }
                Dialog::About => {
                    ui.vertical_centered(|ui| {
                        let brand = self.icons.brand(ui.ctx());
                        ui.add(egui::Image::new((brand, vec2(96.0, 96.0))));
                        ui.label(RichText::new("StoryCraft").font(theme::semibold(20.0)));
                        faint(ui, &tf!("Version {v}", v = env!("CARGO_PKG_VERSION")));
                        ui.add_space(6.0);
                        ui.label(tr("Storyboards vectoriels, hors ligne, écrits en Rust."));
                        faint(ui, tr("Interface dans les conventions de la suite ArtCraft (projet indépendant).\nPolice Inter (OFL), icônes Lucide (ISC) et VectorCraft (MIT/Apache-2.0)."));
                    });
                    buttons(ui, &mut |ui| {
                        if primary(ui, tr("OK")) || enter {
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
            None => self.dialogs.insert(depth, d),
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
                        title: tr("Remplacer ce modèle ?").into(),
                        text: tf!("Un modèle « {nom} » existe déjà.", nom = n),
                        ok: tr("Remplacer"),
                        what: ConfirmWhat::OverwriteTemplate(n),
                    });
                } else {
                    self.save_template(n);
                }
            }
            Some(Act::Name(NameWhat::Sequence, n)) => {
                let ids = self.selected_shots();
                self.mutate("", |p| p.make_sequence(&ids, &n));
                self.show_shots = true;
            }
            Some(Act::Confirm(ConfirmWhat::OverwriteTemplate(n))) => self.save_template(n),
            Some(Act::Confirm(ConfirmWhat::OverwriteImages(dir, a))) => {
                self.export_images_to(&dir, &a);
            }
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
            Some(Act::New(p)) => self.guard(After::New(p)),
            Some(Act::Export(a)) => self.export_ask(a),
        }
    }

    pub fn save_template(&mut self, name: String) {
        self.store_template(Template { name, setup: self.project.setup.clone(), lang: self.project.lang, id: String::new() });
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
