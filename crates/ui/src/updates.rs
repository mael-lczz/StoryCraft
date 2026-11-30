//! Vérification des mises à jour : à la demande, ou une fois par jour si l'utilisateur l'active.

use crate::app::StoryApp;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, SystemTime};
use storycraft_core::{tf, tr, update};

type Fetch = fn() -> Result<Vec<u8>, String>;

pub struct Updates {
    /// Version plus récente trouvée.
    pub found: Option<String>,
    rx: Option<Receiver<Result<Vec<u8>, String>>>,
    /// Demandée par l'utilisateur : le résultat s'affiche toujours.
    manual: bool,
    checked: bool,
    pub fetch: Fetch,
}

impl Default for Updates {
    fn default() -> Self {
        Updates { found: None, rx: None, manual: false, checked: false, fetch: update::fetch }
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
        let (fetch, ctx) = (self.updates.fetch, ctx.clone());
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
        let Some(rx) = &self.updates.rx else { return };
        let Ok(res) = rx.try_recv() else {
            ctx.request_repaint_after(Duration::from_millis(200));
            return;
        };
        self.updates.rx = None;
        let manual = std::mem::take(&mut self.updates.manual);
        match res.and_then(|b| update::newer(&b, env!("CARGO_PKG_VERSION"))) {
            Ok(found) => {
                self.settings.last_check = now();
                let _ = self.settings.save();
                self.updates.found = found;
                match &self.updates.found {
                    Some(v) => self.toast(tf!("StoryCraft {v} est disponible.", v = v)),
                    None if manual => self.toast(tr("StoryCraft est à jour.")),
                    None => {}
                }
            }
            Err(e) if manual => self.error(tr("Vérification impossible"), e),
            Err(_) => {}
        }
    }
}
