//! Agents IA : réponse à leurs appels dans l'app ouverte, et connexion à ceux qui sont installés.

use crate::app::StoryApp;
use crate::state::*;
use egui::Context;
use std::path::{Path, PathBuf};
use std::time::Duration;
use storycraft_core::*;
use storycraft_mcp::channel::{Listener, Request};
use storycraft_mcp::{Host, Reply, connect, host, tools};

#[derive(Default)]
pub struct Agents {
    listener: Option<Listener>,
    /// Appel qui attend la fin d'un geste ou la fermeture d'une boîte de dialogue.
    waiting: Option<Request>,
    /// Modifications d'agent annulables : elles sont les dernières de l'historique.
    steps: usize,
    /// Révision laissée par la dernière d'entre elles.
    rev: u64,
}

/// Ligne de la fenêtre « Agents IA ».
pub struct Row {
    pub agent: connect::Agent,
    pub was: bool,
    pub on: bool,
}

impl StoryApp {
    /// Au lancement de l'app : ouvre le canal et propose, une seule fois, la connexion.
    pub fn start_agents(&mut self, ctx: &Context) {
        let c = ctx.clone();
        match Listener::start(move || c.request_repaint()) {
            Ok(l) => self.agents.listener = Some(l),
            Err(e) => eprintln!("StoryCraft : canal des agents IA indisponible ({e})"),
        }
        connect::repair();
        if !self.settings.agents_asked && connect::exe().is_ok() {
            let rows = rows();
            if rows.iter().any(|r| r.was) {
                self.agents_asked();
            } else if !rows.is_empty() && self.dialogs.is_empty() {
                self.agents_dialog();
            }
        }
    }

    pub fn agents_asked(&mut self) {
        self.settings.agents_asked = true;
        let _ = self.settings.save();
    }

    /// Le canal des agents est ouvert.
    pub fn agents_ready(&self) -> bool {
        self.agents.listener.is_some()
    }

    pub fn agents_dialog(&mut self) {
        self.agents_asked();
        if let Err(e) = connect::exe() {
            return self.error(tr("Agents IA"), e);
        }
        self.dialogs.push(Dialog::Agents(rows()));
    }

    pub fn connect_agents(&mut self, rows: &[Row], list: &[(usize, bool)]) {
        let (mut done, mut failed) = (Vec::new(), Vec::new());
        for (i, on) in list {
            let a = &rows[*i].agent;
            let res = if *on { connect::exe().and_then(|exe| a.connect(&exe)) } else { a.disconnect() };
            match res {
                Ok(()) if *on => done.push(a.name),
                Ok(()) => {}
                Err(e) => failed.push(format!("{} : {e}", a.name)),
            }
        }
        let mut text = Vec::new();
        if !done.is_empty() {
            text.push(tf!("Connecté : {agents}.\nRedémarre ces agents pour qu'ils voient StoryCraft, puis demande-leur par exemple : « Fais-moi un storyboard de 6 plans dans StoryCraft ».", agents = done.join(", ")));
        }
        text.extend(failed);
        if text.is_empty() {
            self.toast(tr("Agents IA déconnectés."));
        } else {
            self.error(tr("Agents IA"), text.join("\n\n"));
        }
    }

    pub fn answer_agents(&mut self, ctx: &Context) {
        while let Some(req) = self.agents.waiting.take().or_else(|| self.agents.listener.as_ref().and_then(Listener::next)) {
            if req.expired() {
                continue;
            }
            // Un geste ou une boîte de dialogue en cours garde des positions dans le projet.
            // Les paramètres n'en gardent pas : ils peuvent rester ouverts.
            let busy = self.dialogs.iter().any(|d| !matches!(d, Dialog::Settings(_)));
            if self.drag.is_some() || busy || egui::DragAndDrop::has_any_payload(ctx) {
                self.agents.waiting = Some(req);
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            }
            let res = self.agent_call(&req.tool, &req.args);
            req.answer(res);
            ctx.request_repaint();
        }
    }

    pub fn agent_call(&mut self, tool: &str, args: &serde_json::Value) -> Result<Reply, String> {
        self.end_text_edit();
        storycraft_mcp::guard(|| tools::call(self, tool, args))
    }

    /// Referme ce qui désignait des éléments que l'agent a changés.
    fn after_agent(&mut self) {
        self.refresh_layout();
        if self.active.is_none_or(|a| self.project.shot(a).is_none()) {
            self.active = self.project.shots.first().map(|s| s.id);
            self.selection.clear();
        }
        self.prune_selection();
        self.anchors.clear();
        self.crop = None;
        if self.pen.as_ref().is_some_and(|p| self.project.shot(p.shot).is_none()) {
            self.pen = None;
        }
        if self.field_edit.as_ref().is_some_and(|e| self.slot_text(&e.slot) != e.text) {
            self.field_edit = None;
        }
        self.agents.rev = self.rev;
    }
}

pub fn rows() -> Vec<Row> {
    let list = connect::agents().into_iter().filter(connect::Agent::detected);
    let mut v: Vec<Row> = list.map(|agent| (agent.command().is_some(), agent)).map(|(was, agent)| Row { agent, was, on: was }).collect();
    // Première fois : tout est coché, un clic suffit.
    if v.iter().all(|r| !r.was) {
        v.iter_mut().for_each(|r| r.on = true);
    }
    v
}

impl Host for StoryApp {
    fn doc(&self) -> Option<(&Project, &Assets)> {
        self.open.then_some((&self.project, &self.assets))
    }
    fn path(&self) -> Option<PathBuf> {
        self.path.clone()
    }
    fn unsaved(&self) -> bool {
        self.dirty
    }
    fn commit(&mut self, project: Project, assets: Assets, label: String) {
        if self.agents.rev != self.rev {
            self.agents.steps = 0;
        }
        self.checkpoint("");
        self.project = project;
        self.assets = assets;
        self.touch();
        self.agents.steps += 1;
        self.after_agent();
        self.toast(tf!("Agent IA : {action}.", action = label));
    }
    fn start(&mut self, project: Project) {
        let blank = project.title.is_empty() && project.shots.iter().all(Shot::is_blank);
        self.set_project(project, Assets::default(), None);
        if !blank {
            self.touch();
        }
        self.agents.steps = 0;
        self.after_agent();
        self.toast(tr("Agent IA : nouveau projet."));
    }
    fn open(&mut self, path: &Path) -> Result<(), String> {
        self.open_path(path);
        self.agents.steps = 0;
        Ok(())
    }
    fn save(&mut self, path: &Path) -> Result<(), String> {
        self.try_save(path)?;
        self.toast(tr("Agent IA : projet enregistré."));
        Ok(())
    }
    fn leave(&mut self) -> Result<(), String> {
        self.finish_edits();
        if !self.open || !self.dirty {
            return Ok(());
        }
        match self.path.clone() {
            // Sans enregistrement automatique, écrire dans le fichier revient à l'utilisateur.
            Some(p) if self.settings.autosave => self.try_save(&p),
            _ => Err(host::not_saved().into()),
        }
    }
    fn undo(&mut self) -> Result<(), String> {
        if self.agents.steps == 0 || self.agents.rev != self.rev {
            return Err(tr("Rien à annuler : la dernière modification n'est pas de l'agent.").into());
        }
        self.pen = None;
        StoryApp::undo(self);
        self.agents.steps -= 1;
        self.after_agent();
        self.toast(tr("Agent IA : modification annulée."));
        Ok(())
    }
}
