//! Mises à jour : recherche à la demande ou une fois par jour si l'utilisateur l'active, installation sur demande.

use crate::app::StoryApp;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{RichText, Ui};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, SystemTime};
use storycraft_core::update::{self, Asset, Release};
use storycraft_core::{tf, tr};

/// Accès à l'extérieur, remplaçables dans les tests.
#[derive(Clone, Copy)]
pub struct Net {
    pub fetch: fn() -> Result<Vec<u8>, String>,
    pub app: fn() -> Option<PathBuf>,
    pub install: fn(&Path, &str, &Asset) -> Result<(), String>,
    pub relaunch: fn(&Path),
}

pub struct Updates {
    /// Version plus récente trouvée.
    pub found: Option<Release>,
    rx: Option<Receiver<Result<Vec<u8>, String>>>,
    installing: Option<Receiver<Result<(), String>>>,
    /// Version installée, en attente du redémarrage.
    pub ready: Option<String>,
    /// Échec de l'installation, montré dans la fenêtre.
    pub failed: Option<String>,
    /// Demandée par l'utilisateur : le résultat s'affiche toujours.
    manual: bool,
    checked: bool,
    pub net: Net,
}

impl Default for Updates {
    fn default() -> Self {
        let net = Net { fetch: update::fetch, app: update::installed_app, install: update::install, relaunch: update::relaunch };
        Updates { found: None, rx: None, installing: None, ready: None, failed: None, manual: false, checked: false, net }
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl StoryApp {
    pub fn checking(&self) -> bool {
        self.updates.rx.is_some()
    }

    pub fn check_updates(&mut self, ctx: &egui::Context, manual: bool) {
        self.updates.manual |= manual;
        if self.checking() {
            return;
        }
        let (tx, rx) = channel();
        self.updates.rx = Some(rx);
        let (fetch, ctx) = (self.updates.net.fetch, ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(fetch());
            ctx.request_repaint();
        });
    }

    pub fn updates_tick(&mut self, ctx: &egui::Context) {
        // Une fois par lancement et par jour, seulement si l'utilisateur l'a demandé.
        if self.settings.check_updates && !self.updates.checked {
            self.updates.checked = true;
            if now().saturating_sub(self.settings.last_check) > 86_400 {
                self.check_updates(ctx, false);
            }
        }
        if let Some(res) = self.updates.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.updates.rx = None;
            self.checked_updates(res);
        }
        if let Some(res) = self.updates.installing.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.updates.installing = None;
            match res {
                Ok(()) => {
                    self.updates.ready = self.updates.found.as_ref().map(|r| r.version.clone());
                    self.restart();
                }
                Err(e) => self.updates.failed = Some(e),
            }
        }
        if self.updates.rx.is_some() || self.updates.installing.is_some() {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
    }

    fn checked_updates(&mut self, res: Result<Vec<u8>, String>) {
        let manual = std::mem::take(&mut self.updates.manual);
        match res.and_then(|b| update::newer(&b, env!("CARGO_PKG_VERSION"))) {
            Ok(found) => {
                self.settings.last_check = now();
                let _ = self.settings.save();
                self.updates.found = found;
                match &self.updates.found {
                    Some(_) if manual => self.update_dialog(),
                    Some(r) => self.toast(tf!("StoryCraft {v} est disponible.", v = r.version)),
                    None if manual => self.toast(tr("StoryCraft est à jour.")),
                    None => {}
                }
            }
            Err(e) if manual => self.error(tr("Vérification impossible"), e),
            Err(_) => {}
        }
    }

    /// Proposée une fois sur l'accueil : sans accord, l'app ne va jamais sur le réseau.
    pub fn updates_offer(&mut self, ui: &mut Ui) {
        if self.settings.updates_asked || self.settings.check_updates {
            return;
        }
        ui.add_space(16.0);
        let frame = egui::Frame::new().fill(theme::panel()).stroke(egui::Stroke::new(1.0, theme::divider())).corner_radius(8.0).inner_margin(egui::Margin::symmetric(14, 10));
        let mut answer = None;
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Être prévenu des nouvelles versions ?"));
                if ui.button(tr("Oui, me prévenir")).clicked() {
                    answer = Some(true);
                }
                if ui.button(tr("Non merci")).clicked() {
                    answer = Some(false);
                }
            });
            faint(ui, tr("Une fois par jour, StoryCraft demande à GitHub la dernière version, sans rien transmettre. Il prévient, mais n'installe jamais rien sans te le demander."));
        });
        if let Some(on) = answer {
            (self.settings.check_updates, self.settings.updates_asked) = (on, true);
            let _ = self.settings.save();
        }
    }

    pub fn update_dialog(&mut self) {
        if !self.dialogs.iter().any(|d| matches!(d, Dialog::Update)) {
            self.dialogs.push(Dialog::Update);
        }
    }

    pub fn start_install(&mut self, ctx: &egui::Context) {
        let net = self.updates.net;
        let Some((r, asset, app)) = self.updates.found.clone().and_then(|r| Some((r.clone(), r.asset?, (net.app)()?))) else { return };
        if self.updates.installing.is_some() {
            return;
        }
        self.updates.failed = None;
        let (tx, rx) = channel();
        self.updates.installing = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send((net.install)(&app, &r.version, &asset));
            ctx.request_repaint();
        });
    }

    /// Quitte et rouvre l'app, après avoir proposé d'enregistrer le projet.
    fn restart(&mut self) {
        self.dialogs.retain(|d| !matches!(d, Dialog::Update));
        self.guard(After::Restart);
    }

    /// `true` : fermer la fenêtre.
    pub fn update_body(&mut self, ui: &mut Ui) -> bool {
        let Some(r) = self.updates.found.clone() else { return true };
        let mut close = false;
        ui.heading(tf!("StoryCraft {v} est disponible", v = r.version));
        faint(ui, &tf!("Version installée : {v}", v = env!("CARGO_PKG_VERSION")));
        let notes = plain(&r.notes);
        if !notes.is_empty() {
            ui.add_space(6.0);
            egui::ScrollArea::vertical().id_salt("notes").max_height(220.0).auto_shrink([false, true]).show(ui, |ui| ui.label(notes));
        }
        ui.add_space(6.0);
        let app = (self.updates.net.app)();
        let can = r.asset.is_some() && app.is_some();
        let busy = self.updates.installing.is_some();
        if let (true, Some(a), Some(app)) = (busy, &r.asset, &app) {
            let got = std::fs::metadata(update::download_path(app)).map(|m| m.len()).unwrap_or(0);
            let k = (got as f32 / a.size.max(1) as f32).min(1.0);
            let text = if k >= 1.0 { tr("Contrôle et installation…").to_string() } else { tf!("Téléchargement : {n} %", n = (k * 100.0) as u32) };
            ui.add(egui::ProgressBar::new(k).text(text).desired_height(20.0));
        } else if let Some(e) = &self.updates.failed {
            ui.label(RichText::new(e).color(theme::warn()));
        } else if self.updates.ready.is_some() {
            ui.label(tr("La mise à jour est installée. Elle prend effet au redémarrage."));
        } else if can {
            faint(ui, tr("Téléchargée depuis GitHub et contrôlée avant de remplacer l'app. Tes projets et réglages ne changent pas."));
        } else {
            faint(ui, tr("Cette version s'installe à la main, depuis la page de téléchargement."));
        }
        ui.add_space(12.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if self.updates.ready.is_some() {
                if crate::dialogs::primary(ui, tr("Redémarrer")) {
                    self.restart();
                }
            } else if can {
                if ui.add_enabled_ui(!busy, |ui| crate::dialogs::primary(ui, tr("Installer et redémarrer"))).inner && !busy {
                    self.start_install(&ui.ctx().clone());
                }
            } else if crate::dialogs::primary(ui, tr("Ouvrir la page de téléchargement")) {
                ui.ctx().open_url(egui::OpenUrl::new_tab(update::PAGE));
                close = true;
            }
            if ui.button(if busy { tr("Continuer en arrière-plan") } else { tr("Plus tard") }).clicked() {
                close = true;
            }
        });
        close
    }
}

/// Notes de version sans leur mise en forme Markdown.
fn plain(md: &str) -> String {
    let lines: Vec<String> = md
        .replace('\r', "")
        .lines()
        .filter(|l| !l.trim().starts_with("---"))
        .map(|l| {
            let l = l.trim_start_matches('#').trim_start().replace("**", "").replace('`', "");
            match l.strip_prefix("- ") {
                Some(t) => format!("• {t}"),
                None => l,
            }
        })
        .collect();
    lines.join("\n").trim().to_string()
}

#[cfg(test)]
#[test]
fn notes_sans_markdown() {
    assert_eq!(plain("## Titre\r\n\r\n- **Un** `deux`\n---\nfin\n"), "Titre\n\n• Un deux\nfin");
}
