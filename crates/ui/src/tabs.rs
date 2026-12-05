//! Onglets : plusieurs projets ouverts en même temps.
//!
//! Le projet de l'onglet affiché vit dans les champs de `StoryApp`, comme avant ; les autres
//! attendent dans `docs`, avec leur historique, leur sélection et leur vue. Changer d'onglet
//! échange ces champs avec ceux de l'onglet choisi.

use crate::app::StoryApp;
use crate::commands::Cmd;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{Align2, Frame, Margin, Panel, Sense, Ui, vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
use storycraft_core::store;
use storycraft_core::*;

/// État propre à un projet ouvert.
pub struct Doc {
    pub project: Project,
    pub assets: Assets,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    /// Écrit dans son fichier, ou dans sa copie de récupération, tel qu'il est.
    saved: bool,
    recovered: bool,
    history: History,
    active: Option<u64>,
    shot_sel: Vec<u64>,
    selection: Vec<NodeId>,
    anchors: Vec<(NodeId, usize, usize)>,
    grid: bool,
    schedule: bool,
    cache: crate::checks::Cache,
    legacy: Option<PathBuf>,
    zoom: f32,
    pan: egui::Vec2,
    fit: bool,
    current_page: usize,
    layout: Layout,
    view: Layout,
    editing: Option<Editing>,
    board_key: Option<(u64, u64, Option<NodeId>)>,
    layout_setup: Setup,
    pages: HashMap<usize, PageCache>,
    last_change: Instant,
    pub recovery_path: PathBuf,
}

impl Doc {
    /// Onglet vide, avec sa propre copie de récupération.
    pub fn blank() -> Self {
        static N: AtomicU64 = AtomicU64::new(0);
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let project = Project::default();
        let layout = storycraft_core::layout(&project.setup);
        Doc {
            layout_setup: project.setup.clone(),
            view: layout.clone(),
            layout,
            project,
            assets: Assets::default(),
            path: None,
            dirty: false,
            saved: true,
            recovered: true,
            history: History::default(),
            active: None,
            shot_sel: Vec::new(),
            selection: Vec::new(),
            anchors: Vec::new(),
            grid: false,
            schedule: false,
            cache: Default::default(),
            legacy: None,
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            fit: true,
            current_page: 0,
            editing: None,
            board_key: None,
            pages: HashMap::new(),
            last_change: Instant::now(),
            recovery_path: store::recovery_dir().join(format!("{stamp}-{}-{n}.{}", std::process::id(), store::EXT)),
        }
    }

    /// Nom de l'onglet : le fichier, sinon le titre.
    pub fn name(&self) -> String {
        name(self.path.as_deref(), &self.project)
    }
}

fn name(path: Option<&Path>, p: &Project) -> String {
    match path.and_then(Path::file_stem) {
        Some(s) => s.to_string_lossy().into_owned(),
        None if p.title.trim().is_empty() => tr("Sans titre").into(),
        None => p.title.trim().into(),
    }
}

/// Même fichier, même écrit autrement.
fn same_file(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

impl StoryApp {
    /// Échange le projet affiché et `d`.
    fn exchange(&mut self, d: &mut Doc) {
        macro_rules! swap {
            ($($f:ident),*) => { $(std::mem::swap(&mut self.$f, &mut d.$f);)* };
        }
        swap!(project, assets, path, dirty, history, active, shot_sel, selection, anchors, grid, schedule, cache, legacy, zoom, pan, fit, current_page, layout, view, editing, board_key, layout_setup, pages, last_change, recovery_path);
        // `rev` ne fait que croître : les caches d'un onglet ne servent pas à un autre.
        let (saved, recovered) = (self.last_saved_rev == self.rev, self.recovery_rev == self.rev);
        self.rev += 1;
        self.last_saved_rev = if d.saved { self.rev } else { 0 };
        self.recovery_rev = if d.recovered { self.rev } else { 0 };
        (d.saved, d.recovered) = (saved, recovered);
    }

    /// Nom de l'onglet `i`.
    pub fn tab_name(&self, i: usize) -> String {
        if self.front == Some(i) { name(self.path.as_deref(), &self.project) } else { self.docs[i].name() }
    }

    fn tab_dirty(&self, i: usize) -> bool {
        if self.front == Some(i) { self.dirty } else { self.docs[i].dirty }
    }

    /// Met de côté le projet affiché, écrit sur le disque s'il a changé ; l'accueil s'affiche.
    pub fn leave_front(&mut self) {
        let Some(f) = self.front else { return };
        self.finish_edits();
        self.end_picking();
        self.drag = None;
        if self.dirty {
            // Rien ne reste seulement en mémoire : le fichier, ou la copie de récupération.
            self.autosave();
        }
        self.field_edit = None;
        self.text_edit = None;
        self.crop = None;
        self.marquee = None;
        self.guides.clear();
        self.seq_rename = None;
        self.layer_rename = None;
        self.day_rename = None;
        self.place_rename = None;
        self.grid_reveal = None;
        let mut d = Doc::blank();
        self.exchange(&mut d);
        self.docs[f] = d;
        self.front = None;
        self.open = false;
    }

    /// Affiche l'onglet `i`.
    pub fn switch_tab(&mut self, i: usize) {
        if i >= self.docs.len() || self.front == Some(i) {
            return;
        }
        self.leave_front();
        let mut d = std::mem::replace(&mut self.docs[i], Doc::blank());
        self.exchange(&mut d);
        self.front = Some(i);
        self.open = true;
        if let Some(f) = &mut self.find {
            f.at = 0;
        }
        self.prune_selection();
    }

    /// Onglet suivant (`1`) ou précédent (`-1`), en boucle.
    pub fn cycle_tab(&mut self, step: isize) {
        let n = self.docs.len() as isize;
        if n == 0 {
            return;
        }
        let from = self.front.map_or(if step > 0 { -1 } else { n }, |f| f as isize);
        self.switch_tab((from + step).rem_euclid(n) as usize);
    }

    /// Ouvre un onglet vide, juste après celui affiché, pour y mettre un projet.
    pub fn push_tab(&mut self) {
        let at = self.front.map_or(self.docs.len(), |f| f + 1);
        self.leave_front();
        self.docs.insert(at, Doc::blank());
        // L'onglet vide prend la place de l'accueil.
        let mut d = std::mem::replace(&mut self.docs[at], Doc::blank());
        self.exchange(&mut d);
        self.front = Some(at);
        self.open = true;
    }

    /// Onglet du fichier `path`, s'il est déjà ouvert.
    pub fn tab_of(&self, path: &Path) -> Option<usize> {
        (0..self.docs.len()).find(|i| {
            let p = if self.front == Some(*i) { self.path.as_deref() } else { self.docs[*i].path.as_deref() };
            p.is_some_and(|p| same_file(p, path))
        })
    }

    /// Ferme l'onglet affiché sans rien demander ; l'onglet voisin le remplace.
    pub fn close_front(&mut self) {
        let Some(f) = self.front else { return };
        self.finish_edits();
        self.drag = None;
        self.clear_recovery();
        self.dirty = false;
        self.leave_front();
        self.docs.remove(f);
        if self.docs.is_empty() {
            self.show_home();
        } else {
            self.switch_tab(f.min(self.docs.len() - 1));
        }
    }

    /// Ferme l'onglet `i` : celui affiché, ou un autre, après avoir proposé d'enregistrer.
    pub fn close_tab(&mut self, i: usize) {
        if i >= self.docs.len() {
            return;
        }
        if self.front != Some(i) && !self.docs[i].dirty {
            let d = self.docs.remove(i);
            let _ = std::fs::remove_file(&d.recovery_path);
            if let Some(f) = &mut self.front
                && *f > i
            {
                *f -= 1;
            }
            return;
        }
        self.switch_tab(i);
        self.guard(After::Close);
    }

    /// L'accueil, sans fermer les projets ouverts.
    pub fn show_home(&mut self) {
        self.leave_front();
        self.recoveries = self.other_recoveries();
        self.recents.refresh();
    }

    /// Copies de récupération qui ne sont pas celles des onglets ouverts.
    pub fn other_recoveries(&self) -> Vec<PathBuf> {
        let mine: Vec<&PathBuf> = self.docs.iter().map(|d| &d.recovery_path).chain([&self.recovery_path]).collect();
        store::recoveries().into_iter().filter(|r| !mine.contains(&r)).collect()
    }

    /// Prochain onglet modifié à proposer d'enregistrer avant de quitter.
    pub fn dirty_tab(&self) -> Option<usize> {
        (0..self.docs.len()).find(|i| self.tab_dirty(*i))
    }

    /// Supprime les copies de récupération des onglets ouverts (l'app quitte, tout est enregistré).
    pub fn clear_all_recoveries(&mut self) {
        self.clear_recovery();
        for d in &self.docs {
            let _ = std::fs::remove_file(&d.recovery_path);
        }
    }

    // --- Barre d'onglets ---------------------------------------------------------------------------

    /// La barre d'onglets se montre dès qu'il y a de quoi choisir : deux projets, ou l'accueil
    /// devant un projet ouvert. Avec un seul projet, la place reste au travail.
    pub fn tabs_shown(&self) -> bool {
        self.docs.len() > 1 || (!self.open && !self.docs.is_empty())
    }

    pub fn tab_bar(&mut self, ui: &mut Ui) {
        if !self.tabs_shown() {
            return;
        }
        let frame = Frame::new().fill(theme::background()).inner_margin(Margin { left: 8, right: 8, top: 0, bottom: 0 });
        let mut act: Option<(usize, bool)> = None;
        let mut new = false;
        Panel::top("doc-tabs").exact_size(30.0).frame(frame).show_separator_line(false).show(ui, |ui| {
            let bar = ui.max_rect();
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let n = self.docs.len();
                // Les onglets se serrent quand ils sont nombreux.
                let room = (ui.available_width() - 32.0) / n as f32;
                let w = room.clamp(70.0, 210.0);
                for i in 0..n {
                    let label = self.tab_name(i);
                    let dirty = self.tab_dirty(i);
                    let on = self.front == Some(i);
                    let (r, resp) = ui.allocate_exact_size(vec2(w, bar.height() - 4.0), Sense::click());
                    let r = r.translate(vec2(0.0, 2.0));
                    let close = egui::Rect::from_center_size(egui::pos2(r.max.x - 13.0, r.center().y), vec2(18.0, 18.0));
                    let over_close = resp.hover_pos().is_some_and(|p| close.contains(p));
                    let p = ui.painter();
                    let fill = if on {
                        theme::panel()
                    } else if resp.hovered() {
                        theme::hover()
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    p.rect_filled(r, egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, fill);
                    if on {
                        p.hline(r.x_range().shrink(6.0), r.min.y + 1.0, egui::Stroke::new(2.0, theme::accent()));
                    }
                    let text = egui::Rect::from_min_max(r.min + vec2(10.0, 0.0), egui::pos2(close.min.x - 2.0, r.max.y));
                    text_in(ui, text, &label, 12.5, if on { theme::text() } else { theme::muted() }, Align2::LEFT_CENTER);
                    // Point des modifications ; la croix le remplace au survol.
                    if resp.hovered() || (on && !dirty) {
                        if over_close {
                            p.rect_filled(close, 4.0, theme::hover());
                        }
                        self.icons.paint(ui.painter(), "x", close.center(), 12.0, if over_close { theme::text() } else { theme::muted() });
                    } else if dirty {
                        ui.painter().circle_filled(close.center(), 3.5, theme::muted());
                    }
                    let tip = match (if on { self.path.clone() } else { self.docs[i].path.clone() }, dirty) {
                        (Some(p), false) => p.display().to_string(),
                        (Some(p), true) => format!("{}\n{}", p.display(), tr("Modifications non enregistrées")),
                        (None, _) => tr("Projet sans fichier").to_string(),
                    };
                    let resp = resp.on_hover_text(tip);
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, &label));
                    if resp.middle_clicked() || (resp.clicked() && over_close) {
                        act = Some((i, true));
                    } else if resp.clicked() {
                        act = Some((i, false));
                    }
                }
                ui.add_space(4.0);
                if self.icon_button(ui, "plus", 14.0, false, crate::commands::label(&Cmd::New)).clicked() {
                    new = true;
                }
            });
        });
        // Une boîte de dialogue ouverte parle de l'onglet affiché : on y reste.
        if !self.dialogs.is_empty() {
            return;
        }
        match act {
            Some((i, true)) => self.close_tab(i),
            Some((i, false)) => self.switch_tab(i),
            None if new => self.run(&ui.ctx().clone(), Cmd::New),
            None => {}
        }
    }
}
