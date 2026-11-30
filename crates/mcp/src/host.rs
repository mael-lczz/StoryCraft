//! Ce que les outils pilotent : l'app, ou une session sans fenêtre.

use std::path::{Path, PathBuf};
use storycraft_core::{Assets, Project, store, tr};

pub fn not_saved() -> &'static str {
    tr("Le projet ouvert a des modifications qui ne sont pas enregistrées : demande à l'utilisateur quoi en faire (save_project) avant d'en ouvrir un autre.")
}

pub trait Host {
    /// Le projet ouvert, s'il y en a un.
    fn doc(&self) -> Option<(&Project, &Assets)>;
    fn path(&self) -> Option<PathBuf>;
    /// Modifications absentes de tout fichier de projet.
    fn unsaved(&self) -> bool;
    /// Remplace l'état du projet, en une étape d'historique.
    fn commit(&mut self, project: Project, assets: Assets, label: String);
    /// Démarre un projet sans fichier.
    fn start(&mut self, project: Project);
    fn open(&mut self, path: &Path) -> Result<(), String>;
    fn save(&mut self, path: &Path) -> Result<(), String>;
    /// Prépare l'ouverture d'un autre projet : le travail en cours ne doit pas disparaître.
    fn leave(&mut self) -> Result<(), String> {
        match self.path() {
            _ if self.doc().is_none() || !self.unsaved() => Ok(()),
            Some(p) => self.save(&p),
            None => Err(not_saved().into()),
        }
    }
    /// Annule la dernière modification de l'agent, si rien n'a changé depuis.
    fn undo(&mut self) -> Result<(), String>;
}

/// Projet en mémoire, sans interface.
#[derive(Default)]
pub struct Session {
    doc: Option<(Project, Assets)>,
    path: Option<PathBuf>,
    dirty: bool,
    undo: Vec<(Project, Assets)>,
}

impl Host for Session {
    fn doc(&self) -> Option<(&Project, &Assets)> {
        self.doc.as_ref().map(|d| (&d.0, &d.1))
    }
    fn path(&self) -> Option<PathBuf> {
        self.path.clone()
    }
    fn unsaved(&self) -> bool {
        self.dirty
    }
    fn commit(&mut self, project: Project, assets: Assets, _label: String) {
        self.undo.extend(self.doc.replace((project, assets)));
        self.dirty = true;
    }
    fn start(&mut self, project: Project) {
        *self = Session { doc: Some((project, Assets::default())), dirty: true, ..Default::default() };
    }
    fn open(&mut self, path: &Path) -> Result<(), String> {
        *self = Session { doc: Some(store::load(path)?), path: Some(path.into()), ..Default::default() };
        Ok(())
    }
    fn save(&mut self, path: &Path) -> Result<(), String> {
        let (p, a) = self.doc.as_ref().ok_or(tr("aucun projet ouvert"))?;
        store::save(path, p, a)?;
        self.path = Some(path.into());
        self.dirty = false;
        Ok(())
    }
    fn undo(&mut self) -> Result<(), String> {
        self.doc = Some(self.undo.pop().ok_or(tr("rien à annuler"))?);
        self.dirty = true;
        Ok(())
    }
}
