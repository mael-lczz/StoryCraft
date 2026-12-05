//! Boîtes de dialogue et messages.

use crate::app::StoryApp;
use crate::state::*;
use crate::theme;
use crate::versions::VersionAct;
use crate::widgets::*;
use egui::{Align, Frame, Key, Layout, Margin, Modal, Modifiers, RichText, Stroke, Ui, vec2};
use std::time::Duration;
use storycraft_core::store::{self, Template};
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
    Version(VersionAct),
    Revision(crate::revisions::RevisionAct),
    GoTo(storycraft_core::check::Issue),
    ImportShots,
    DeleteMaster(u64, storycraft_core::Unlink),
    CheckUpdates,
}

pub fn primary(ui: &mut Ui, label: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(label).color(theme::on_accent()).font(theme::semibold(13.0))).fill(theme::accent())).clicked()
}

impl StoryApp {
    pub fn show_dialogs(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dialogs.pop() else { return };
        let mut act = None;
        let frame = Frame::new().fill(theme::panel()).stroke(Stroke::new(1.0, theme::control_edge())).corner_radius(10.0).inner_margin(Margin::same(18));
        // La page des raccourcis reçoit toutes les touches.
        let (enter, esc) = if self.recording.is_some() {
            (false, false)
        } else {
            ctx.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::Enter), i.consume_key(Modifiers::NONE, Key::Escape)))
        };
        // Les dialogues ouverts pendant l'affichage passent au-dessus de celui-ci.
        let depth = self.dialogs.len();
        let max = ctx.content_rect().width() - 60.0;
        let width = match d {
            Dialog::NewProject(_) => max.min(1080.0),
            Dialog::Settings(_) | Dialog::ImportShots(_) => max.min(760.0),
            Dialog::Versions(_) => max.min(820.0),
            Dialog::Revisions(_) => max.min(980.0),
            Dialog::Check => 520.0,
            Dialog::Export(_) | Dialog::Update => 480.0,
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
                    // Avec plusieurs onglets, dire lequel.
                    match self.front.filter(|_| self.docs.len() > 1) {
                        Some(i) => ui.label(tf!("« {nom} » a des modifications qui ne sont pas enregistrées.", nom = self.tab_name(i))),
                        None => ui.label(tr("Le projet a des modifications qui ne sont pas enregistrées.")),
                    };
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
                    let hint = if matches!(what, NameWhat::Target(_)) { tr("ex. 30 s, 1:20 ; vide : aucune") } else { tr("Nom") };
                    let e = ui.add(egui::TextEdit::singleline(text).hint_text(hint).desired_width(f32::INFINITY));
                    if *focus {
                        *focus = false;
                        e.request_focus();
                    }
                    buttons(ui, &mut |ui| {
                        // Une séquence peut rester sans nom.
                        let ok = match what {
                            NameWhat::Sequence => true,
                            NameWhat::Target(_) => text.trim().is_empty() || storycraft_core::parse_duration(text).is_some(),
                            _ => !text.trim().is_empty(),
                        };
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
                Dialog::Update => {
                    if self.update_body(ui) {
                        act = Some(Act::Close);
                    }
                }
                Dialog::Versions(list) => {
                    act = self.versions_body(ui, list).map(Act::Version);
                }
                Dialog::Revisions(list) => {
                    act = self.revisions_body(ui, list).map(Act::Revision);
                }
                Dialog::Check => {
                    let (pick, close) = self.check_body(ui);
                    act = pick.map(Act::GoTo).or(close.then_some(Act::Close));
                    if enter {
                        act = Some(Act::Close);
                    }
                }
                Dialog::ImportShots(picker) => {
                    let (go, cancel) = self.picker_body(ui, picker, enter);
                    if go {
                        act = Some(Act::ImportShots);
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
                Dialog::DeleteMaster(id) => {
                    let id = *id;
                    let name = self.project.master(id).map(|m| m.name.clone()).unwrap_or_default();
                    let n = self.project.master_users(id).len();
                    ui.heading(tf!("Supprimer le gabarit « {nom} » ?", nom = name));
                    ui.label(storycraft_core::tn!(n, "{n} plan l'utilise. Ses objets peuvent quitter ce plan, ou y rester comme objets ordinaires.", "{n} plans l'utilisent. Ses objets peuvent quitter ces plans, ou y rester comme objets ordinaires."));
                    if self.project.masters.iter().any(|m| m.base == Some(id)) {
                        faint(ui, tr("Les gabarits basés sur lui suivent le même choix."));
                    }
                    buttons(ui, &mut |ui| {
                        if primary(ui, tr("Laisser les objets")) || enter {
                            act = Some(Act::DeleteMaster(id, storycraft_core::Unlink::Detach));
                        }
                        if ui.button(tr("Retirer les objets")).clicked() {
                            act = Some(Act::DeleteMaster(id, storycraft_core::Unlink::Remove));
                        }
                        if ui.button(tr("Annuler")).clicked() {
                            act = Some(Act::Close);
                        }
                    });
                }
                Dialog::Newer(text) => {
                    ui.heading(tr("Projet d'une version plus récente"));
                    ui.label(text.as_str());
                    ui.add_space(4.0);
                    faint(ui, &tf!("Cette app est la version {v}. La mise à jour ne change rien à tes projets.", v = env!("CARGO_PKG_VERSION")));
                    buttons(ui, &mut |ui| {
                        if primary(ui, tr("Rechercher la mise à jour")) || enter {
                            act = Some(Act::CheckUpdates);
                        }
                        if ui.button(tr("Fermer")).clicked() {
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
        if matches!(d, Dialog::Settings(_)) && act.is_some() {
            self.recording = None;
        }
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
            Some(Act::Version(v)) => {
                if let Dialog::Versions(list) = d {
                    match v {
                        VersionAct::Close => {}
                        VersionAct::Restore => self.restore_version(*list),
                        VersionAct::Copy => self.copy_version(*list),
                        VersionAct::Keep => {
                            if self.keep_version(Duration::ZERO) {
                                self.touch();
                            }
                            self.versions_dialog();
                        }
                        VersionAct::Clear => {
                            self.dialogs.push(Dialog::Confirm {
                                title: tr("Effacer l'historique de ce projet ?").into(),
                                text: tr("Toutes ses versions seront définitivement perdues. Le projet lui-même ne change pas.").into(),
                                ok: tr("Effacer"),
                                what: ConfirmWhat::Versions,
                            });
                        }
                    }
                }
            }
            Some(Act::Revision(v)) => {
                if let Dialog::Revisions(list) = d {
                    self.revision_act(*list, v);
                }
            }
            Some(Act::GoTo(i)) => {
                // Un contrôle ouvert depuis l'export referme aussi l'export.
                self.dialogs.clear();
                self.go_to_issue(&i);
            }
            Some(Act::ImportShots) => {
                if let Dialog::ImportShots(p) = d {
                    self.import_picked(&p);
                }
            }
            Some(Act::Save(after)) => {
                if self.save() {
                    self.go(after);
                }
            }
            Some(Act::Discard(after)) => self.go(after),
            Some(Act::Name(NameWhat::Preset, n)) => self.save_preset(n),
            Some(Act::Name(w @ (NameWhat::NewFolder | NameWhat::RenameFolder | NameWhat::RenamePreset), n)) => self.name_in_library(w, &n),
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
                self.show_pane(crate::docks::Pane::Shots);
            }
            Some(Act::Name(NameWhat::Target(id), t)) => self.mutate("", |p| p.sequence_mut(id).into_iter().for_each(|s| s.target = t.clone())),
            Some(Act::Confirm(ConfirmWhat::DeleteFolder(f))) => self.delete_preset_folder(&f),
            Some(Act::Confirm(ConfirmWhat::DeleteRevision(id))) => {
                self.assets.1.revisions.retain(|r| r.id != id);
                self.cache = Default::default();
                self.touch();
                self.revisions_dialog();
            }
            Some(Act::Confirm(ConfirmWhat::OverwriteTemplate(n))) => self.save_template(n),
            Some(Act::Confirm(ConfirmWhat::OverwriteImages(dir, a))) => {
                self.export_images_to(&dir, &a);
            }
            Some(Act::Confirm(ConfirmWhat::OverwriteTimeline(p, a))) => {
                self.export_timeline_to(&p, &a);
            }
            Some(Act::Confirm(ConfirmWhat::Versions)) => {
                self.assets.1.versions.clear();
                if let Some(p) = &self.path {
                    store::clear_legacy(p);
                }
                self.touch();
            }
            Some(Act::Confirm(ConfirmWhat::Recoveries)) => {
                for p in std::mem::take(&mut self.recoveries) {
                    let _ = std::fs::remove_file(p);
                }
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
            Some(Act::DeleteMaster(id, how)) => self.delete_master(id, how),
            Some(Act::CheckUpdates) => self.check_updates(ctx, true),
            Some(Act::Name(NameWhat::NewMaster(sel), n)) => self.new_master(n, sel),
            Some(Act::Name(NameWhat::RenameMaster(id), n)) => self.mutate("", |p| p.master_mut(id).into_iter().for_each(|m| m.name = n.clone())),
            Some(Act::Name(NameWhat::Workspace, n)) => self.save_workspace(n),
            Some(Act::Name(NameWhat::RenameWorkspace(i), n)) => self.rename_workspace(i, n),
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
        // Chaque message a sa zone : elle garderait sinon la largeur du précédent.
        let max = (ctx.content_rect().width() - 80.0).min(760.0);
        egui::Area::new(egui::Id::unique(("toast", t))).order(egui::Order::Tooltip).interactable(false).anchor(egui::Align2::CENTER_TOP, vec2(0.0, if self.editing.is_some() { 96.0 } else { 50.0 })).show(ctx, |ui| {
            Frame::new().fill(theme::control()).corner_radius(6.0).inner_margin(Margin::symmetric(14, 8)).stroke(Stroke::new(1.0, theme::outline())).show(ui, |ui| {
                let w = ui.painter().layout_no_wrap(t.clone(), egui::TextStyle::Body.resolve(ui.style()), theme::text()).size().x;
                ui.set_max_width(w.min(max).ceil() + 1.0);
                ui.label(t.as_str());
            });
        });
    }
}
