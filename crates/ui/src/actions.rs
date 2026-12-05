//! Commandes : tout ce qui modifie le projet sans passer par un geste à la souris.

use crate::app::StoryApp;
use crate::commands::Cmd;
use crate::state::*;
use kurbo::{Affine, Point, Rect, Vec2};
use std::path::Path;
use storycraft_core::store;
use storycraft_core::*;

impl StoryApp {
    pub fn run(&mut self, ctx: &egui::Context, cmd: Cmd) {
        let needs_project = !matches!(
            cmd,
            Cmd::New | Cmd::Open | Cmd::OpenRecent(_) | Cmd::ClearRecent | Cmd::ToggleAutosave | Cmd::ToggleSnap | Cmd::Settings | Cmd::Quit | Cmd::Shortcuts | Cmd::Agents | Cmd::About | Cmd::ImportCsv | Cmd::ImportPresets | Cmd::PresetsFolder | Cmd::CheckUpdates | Cmd::Guide(_) | Cmd::ToggleGhost | Cmd::NextTab | Cmd::PrevTab | Cmd::GoTab(_)
        );
        if needs_project && !self.open {
            return;
        }
        match cmd {
            Cmd::New => self.new_dialog(None),
            Cmd::Open => self.guard(After::Open),
            Cmd::OpenRecent(i) => {
                if let Some(p) = self.settings.recent.get(i).cloned() {
                    self.guard(After::OpenPath(p));
                }
            }
            Cmd::ClearRecent => {
                self.settings.recent.clear();
                let _ = self.settings.save();
            }
            Cmd::Close => self.guard(After::Close),
            Cmd::NextTab => self.cycle_tab(1),
            Cmd::PrevTab => self.cycle_tab(-1),
            Cmd::GoTab(i) => self.switch_tab(i),
            Cmd::Save => {
                self.save();
            }
            Cmd::SaveAs => {
                self.save_as();
            }
            Cmd::ToggleAutosave => {
                self.settings.autosave = !self.settings.autosave;
                let _ = self.settings.save();
            }
            Cmd::ImportImage => {
                if let Some(p) = self.dialog().add_filter(tr("Image"), &crate::transfer::IMAGE_EXTS).pick_file() {
                    self.remember_dir(&p);
                    self.import_image_path(&p, None);
                }
            }
            Cmd::ImportImages => {
                if let Some(v) = self.dialog().add_filter(tr("Image"), &crate::transfer::IMAGE_EXTS).pick_files()
                    && let Some(first) = v.first()
                {
                    self.remember_dir(first);
                    self.import_images(&v);
                }
            }
            Cmd::ImportCsv => {
                if let Some(p) = self.dialog().add_filter("CSV", &["csv", "tsv", "txt"]).pick_file() {
                    self.remember_dir(&p);
                    self.import_csv_path(&p);
                }
            }
            Cmd::ImportShots => {
                if let Some(p) = self.dialog().add_filter(tr("Projet StoryCraft"), &[store::EXT]).pick_file() {
                    self.remember_dir(&p);
                    self.pick_shots_from(&p);
                }
            }
            Cmd::ImportPresets => self.import_presets_dialog(),
            Cmd::PresetsFolder => self.open_presets_folder(),
            Cmd::Versions => self.versions_dialog(),
            Cmd::SaveVersion => {
                if self.settings.versions == 0 {
                    self.versions_dialog();
                } else {
                    self.finish_edits();
                    let kept = self.keep_version(std::time::Duration::ZERO);
                    if kept {
                        self.touch();
                    }
                    self.toast(if kept { tr("Version gardée.") } else { tr("Cette version est déjà dans l'historique.") });
                }
            }
            Cmd::Find => self.open_find(),
            Cmd::CopyShots => {
                self.copy_shots();
            }
            Cmd::PasteShots => self.paste_shots(),
            Cmd::Status(s) => self.set_status(s),
            Cmd::PageFormat(f) => {
                if self.project.setup.page != f {
                    self.mutate("", |p| p.setup.page = f);
                    self.fit = true;
                }
            }
            Cmd::Guide(g) => {
                let on = g.of(&mut self.settings.guides);
                *on = !*on;
                let _ = self.settings.save();
            }
            Cmd::ToggleGhost => {
                self.settings.ghost = !self.settings.ghost;
                let _ = self.settings.save();
            }
            Cmd::ToggleGrid => self.toggle_grid(),
            Cmd::ToggleSchedule => self.toggle_schedule(),
            Cmd::Check => self.check_dialog(),
            Cmd::Revisions => self.revisions_dialog(),
            Cmd::SaveClean => self.save_clean(),
            Cmd::ToggleChanges => {
                self.settings.show_changes = !self.settings.show_changes;
                let _ = self.settings.save();
            }
            Cmd::Tool(t) => self.set_tool(t),
            Cmd::CheckUpdates => self.check_updates(ctx, true),
            Cmd::Export => self.export_dialog(),
            Cmd::Settings => self.settings_dialog(crate::settings::Page::General),
            Cmd::Quit => self.guard(After::Quit),
            Cmd::Undo => self.undo(),
            Cmd::Redo => self.redo(),
            Cmd::Cut => {
                if self.copy() {
                    self.delete_selection();
                }
            }
            Cmd::Copy => {
                // Sans objet sélectionné, ce sont les plans qui se copient.
                if !self.copy() {
                    self.copy_shots();
                }
            }
            Cmd::Paste => self.paste(true),
            Cmd::PasteInPlace => self.paste(false),
            Cmd::Duplicate => self.duplicate(),
            Cmd::Delete => {
                if self.tool == Tool::Direct && !self.anchors.is_empty() {
                    self.delete_anchors();
                } else if (self.grid || self.schedule) && self.selection.is_empty() {
                    self.delete_shots();
                } else {
                    self.delete_selection();
                }
            }
            Cmd::SelectAll => {
                if let Some(s) = self.board() {
                    self.selection = s.iter().filter(|n| n.visible && !n.locked).map(|n| n.id).collect();
                }
            }
            Cmd::Deselect => {
                self.selection.clear();
                self.anchors.clear();
                self.crop = None;
            }
            Cmd::Group => self.group(),
            Cmd::Ungroup => self.ungroup(),
            Cmd::ToFront => self.reorder(isize::MAX),
            Cmd::Forward => self.reorder(1),
            Cmd::Backward => self.reorder(-1),
            Cmd::ToBack => self.reorder(isize::MIN),
            Cmd::FlipH => self.flip(true),
            Cmd::FlipV => self.flip(false),
            Cmd::Rotate90 => self.rotate_selection(std::f64::consts::FRAC_PI_2),
            Cmd::RotateMinus90 => self.rotate_selection(-std::f64::consts::FRAC_PI_2),
            Cmd::Crop => match self.selected_image() {
                Some(id) => self.crop = if self.crop == Some(id) { None } else { Some(id) },
                None => self.toast(tr("Sélectionne une image à recadrer.")),
            },
            Cmd::FillFrame => self.place_in_frame(true),
            Cmd::FitFrame => self.place_in_frame(false),
            Cmd::ToggleScaleStrokes => {
                self.settings.scale_strokes = !self.settings.scale_strokes;
                let _ = self.settings.save();
            }
            Cmd::Align(u, v) => self.align(u, v),
            Cmd::Distribute(h) => self.distribute(h),
            Cmd::SavePreset => {
                if self.selection.is_empty() {
                    self.toast(tr("Sélectionne d'abord un ou plusieurs objets."));
                } else {
                    let text = self.selected_nodes().first().map(|n| n.name.clone()).unwrap_or_default();
                    self.dialogs.push(Dialog::Name { title: tr("Enregistrer comme preset"), text, what: NameWhat::Preset, focus: true });
                }
            }
            Cmd::AddShot => {
                let at = self.active_index().map_or(self.project.shots.len(), |i| i + 1);
                self.add_shot(at);
            }
            Cmd::DuplicateShot => self.duplicate_shots(),
            Cmd::DeleteShot => self.delete_shots(),
            Cmd::ShotUp => self.shift_shots(false),
            Cmd::ShotDown => self.shift_shots(true),
            Cmd::SelectAllShots => self.shot_sel = self.project.shots.iter().map(|s| s.id).collect(),
            Cmd::NewSequence => {
                if !self.selected_shots().is_empty() {
                    let title = tr("Nouvelle séquence");
                    self.dialogs.push(Dialog::Name { title, text: String::new(), what: NameWhat::Sequence, focus: true });
                }
            }
            Cmd::DissolveSequence => match self.active_shot().and_then(|s| s.seq) {
                Some(id) => self.mutate("", |p| p.dissolve_sequence(id)),
                None => self.toast(tr("Ce plan n'est dans aucune séquence.")),
            },
            Cmd::AutoNumber => {
                self.mutate("", |p| p.shots.iter_mut().for_each(|s| s.num = None));
                self.toast(tr("Tous les plans sont renumérotés."));
            }
            Cmd::Orientation(o) => {
                if self.project.setup.orientation != o {
                    self.mutate("", |p| p.setup.orientation = o);
                    self.fit = true;
                }
            }
            Cmd::Ratio(i) => {
                let r = Ratio::PRESETS[i];
                if self.project.setup.ratio != r {
                    self.mutate("", |p| p.set_ratio(r));
                }
            }
            Cmd::CustomRatio => {
                self.focus_tab(Tab::Page);
                if self.project.setup.ratio.is_preset() {
                    self.mutate("", |p| p.set_ratio(Ratio { w: 1.85, h: 1.0 }));
                }
            }
            Cmd::PerPage(n) => {
                if self.project.setup.per_page != n {
                    self.mutate("", |p| p.setup.per_page = n);
                }
            }
            Cmd::Template(i) => {
                if let Some(t) = self.templates.get(i).cloned() {
                    self.apply_template(&t);
                }
            }
            Cmd::SaveTemplate => {
                self.dialogs.push(Dialog::Name { title: tr("Enregistrer comme modèle"), text: String::new(), what: NameWhat::Template, focus: true })
            }
            Cmd::Fields => self.focus_tab(Tab::Fields),
            Cmd::ZoomIn => self.zoom_by(1.25, None),
            Cmd::ZoomOut => self.zoom_by(0.8, None),
            Cmd::ZoomFit => self.fit = true,
            Cmd::Zoom100 => {
                let k = 96.0 / 72.0 / self.zoom;
                self.zoom_by(k, None);
            }
            Cmd::PrevPage => self.goto_page(self.current_page.saturating_sub(1)),
            Cmd::NextPage => self.goto_page(self.current_page + 1),
            Cmd::ToggleSnap => {
                self.settings.snap = !self.settings.snap;
                let _ = self.settings.save();
            }
            Cmd::TogglePanels => self.show_panels = !self.show_panels,
            Cmd::ToggleShots => self.toggle_pane(crate::docks::Pane::Shots),
            Cmd::Pane(p) => self.toggle_pane(p),
            Cmd::Workspace(k) => self.choose_space(k),
            Cmd::SaveWorkspace => {
                let name = self.active_space().filter(|k| *k >= crate::docks::BUILTIN.len()).map(|k| self.space_names()[k].clone()).unwrap_or_default();
                self.dialogs.push(Dialog::Name { title: tr("Enregistrer l'espace de travail"), text: name, what: NameWhat::Workspace, focus: true });
            }
            Cmd::RenameWorkspace => {
                if let Some(k) = self.active_space().filter(|k| *k >= crate::docks::BUILTIN.len()) {
                    let name = self.space_names()[k].clone();
                    self.dialogs.push(Dialog::Name { title: tr("Renommer l'espace de travail"), text: name, what: NameWhat::RenameWorkspace(k), focus: true });
                }
            }
            Cmd::DeleteWorkspace => {
                if let Some(k) = self.active_space() {
                    self.delete_workspace(k);
                }
            }
            Cmd::ResetWorkspace => self.reset_space(),
            Cmd::FloorPlan => {
                if self.editing_floor().is_some() {
                    self.leave_board();
                } else {
                    self.open_floor();
                }
            }
            Cmd::LeaveBoard => self.leave_board(),
            Cmd::NewMaster => {
                let sel = !self.selection.is_empty() && self.active_shot().is_some();
                self.dialogs.push(Dialog::Name { title: tr("Nouveau gabarit"), text: String::new(), what: NameWhat::NewMaster(sel), focus: true });
            }
            Cmd::TogglePerspective => {
                self.settings.perspective = !self.settings.perspective;
                let _ = self.settings.save();
            }
            Cmd::Shortcuts => self.settings_dialog(crate::settings::Page::Keys),
            Cmd::Agents => self.settings_dialog(crate::settings::Page::Agents),
            Cmd::About => self.dialogs.push(Dialog::About),
        }
        ctx.request_repaint();
    }

    pub fn apply_template(&mut self, t: &store::Template) {
        let s = self.settings.setup(t, self.project.lang);
        self.mutate("", |p| p.apply_setup(s));
        self.fit = true;
        self.toast(tf!("Modèle « {nom} » appliqué.", nom = t.name));
    }

    // --- Plans -----------------------------------------------------------------------------------

    /// Objets de la surface active : plan, gabarit ou plan au sol en cours d'édition.
    pub fn board(&self) -> Option<&Vec<Node>> {
        self.project.board(self.active?)
    }
    /// Cadre de la surface active.
    pub fn board_rect(&self) -> Rect {
        self.active.map_or(self.project.frame_rect(), |a| self.project.board_rect(a))
    }
    /// Montre un onglet du panneau du haut (Propriétés, Plan, Page, Champs).
    pub fn focus_tab(&mut self, t: Tab) {
        self.tab = t;
        self.show_pane(crate::docks::Pane::Page);
        self.show_pane(match t {
            Tab::Properties => crate::docks::Pane::Properties,
            Tab::Shot => crate::docks::Pane::Shot,
            Tab::Page => crate::docks::Pane::Page,
            Tab::Fields => crate::docks::Pane::Fields,
        });
    }
    pub fn active_shot(&self) -> Option<&Shot> {
        self.project.shot(self.active?)
    }
    pub fn active_index(&self) -> Option<usize> {
        self.project.shot_index(self.active?)
    }
    pub fn activate(&mut self, id: Option<u64>) {
        self.shot_sel = id.into_iter().collect();
        if self.active != id {
            self.active = id;
            self.selection.clear();
            self.anchors.clear();
            self.crop = None;
        }
    }
    pub fn add_shot(&mut self, at: usize) {
        let id = self.mutate("", |p| p.add_shot(at));
        self.activate(Some(id));
        self.reveal_shot(id);
    }
    // --- Sélection -------------------------------------------------------------------------------

    pub fn selected_nodes(&self) -> Vec<&Node> {
        let Some(s) = self.board() else { return Vec::new() };
        self.selection.iter().filter_map(|id| find(s, *id)).collect()
    }

    pub fn selected_image(&self) -> Option<NodeId> {
        self.selected_nodes().iter().find(|n| matches!(n.kind, Kind::Image(_))).map(|n| n.id)
    }

    pub fn selection_box(&self) -> Option<Obb> {
        selection_obb(self.board()?, &self.selection)
    }

    /// Modifie chaque objet sélectionné.
    pub fn edit_selection(&mut self, key: &str, mut f: impl FnMut(&mut Node)) {
        let Some(a) = self.active else { return };
        if self.selection.is_empty() {
            return;
        }
        let sel = self.selection.clone();
        let (v, h) = (self.project.setup.ratio.value(), self.project.frame_h());
        self.mutate(key, |p| {
            let Some(s) = p.board_mut(a) else { return };
            for id in sel {
                if let Some(n) = find_mut(s, id) {
                    f(n);
                    n.walk_mut(&mut |n| fix_end_frame(n, v, h));
                }
            }
        });
    }

    pub fn transform_selection(&mut self, key: &str, a: Affine, rot: RotChange) {
        let sc = self.settings.scale_strokes;
        self.edit_selection(key, |n| n.transform(a, rot, sc));
    }

    pub fn nudge(&mut self, d: Vec2) {
        if self.tool == Tool::Direct && !self.anchors.is_empty() {
            let list = self.anchors.clone();
            self.edit_anchors("nudge", |id, si, ai, a| {
                if list.contains(&(id, si, ai)) {
                    a.p += d;
                    a.hin = a.hin.map(|p| p + d);
                    a.hout = a.hout.map(|p| p + d);
                }
            });
        } else {
            self.transform_selection("nudge", Affine::translate(d), RotChange::Keep);
        }
    }

    pub fn flip(&mut self, horizontal: bool) {
        let Some(o) = self.selection_box() else { return };
        let c = o.center().to_vec2();
        let s = if horizontal { (-1.0, 1.0) } else { (1.0, -1.0) };
        let a = Affine::translate(c) * Affine::scale_non_uniform(s.0, s.1) * Affine::translate(-c);
        self.transform_selection("", a, RotChange::Flip);
    }

    pub fn rotate_selection(&mut self, r: f64) {
        let Some(o) = self.selection_box() else { return };
        let a = Affine::rotate_about(r, o.center());
        self.transform_selection("", a, RotChange::Add(r));
    }

    /// Aligne les objets entre eux s'il y en a plusieurs, sinon dans la case. `u`, `v` de 0 à 1, ou `None`
    /// pour ne pas bouger l'axe.
    pub fn align(&mut self, u: Option<f64>, v: Option<f64>) {
        let boxes = self.selected_boxes();
        let Some(all) = boxes.iter().map(|b| b.1).reduce(|a, b| a.union(b)) else { return };
        let to = if boxes.len() > 1 && !self.align_frame { all } else { self.board_rect() };
        // Dans la case, plusieurs objets se déplacent d'un bloc.
        let block = self.align_frame.then_some(all);
        let moves: Vec<(NodeId, Vec2)> = boxes
            .into_iter()
            .map(|(id, b)| {
                let r = block.unwrap_or(b);
                let d = Vec2::new(
                    u.map_or(0.0, |u| to.x0 + (to.width() - r.width()) * u - r.x0),
                    v.map_or(0.0, |v| to.y0 + (to.height() - r.height()) * v - r.y0),
                );
                (id, d)
            })
            .collect();
        self.move_each(&moves);
    }

    /// Répartit les objets à intervalles égaux entre les deux extrêmes.
    pub fn distribute(&mut self, horizontal: bool) {
        let mut boxes = self.selected_boxes();
        if boxes.len() < 3 {
            return self.toast(tr("Sélectionne au moins trois objets à répartir."));
        }
        let span = |r: &Rect| if horizontal { (r.x0, r.x1) } else { (r.y0, r.y1) };
        boxes.sort_by(|a, b| (span(&a.1).0 + span(&a.1).1).total_cmp(&(span(&b.1).0 + span(&b.1).1)));
        let start = span(&boxes[0].1).0;
        let end = span(&boxes[boxes.len() - 1].1).1;
        let sizes: f64 = boxes.iter().map(|b| span(&b.1).1 - span(&b.1).0).sum();
        let gap = (end - start - sizes) / (boxes.len() - 1) as f64;
        let mut at = start;
        let moves: Vec<(NodeId, Vec2)> = boxes
            .iter()
            .map(|(id, b)| {
                let d = at - span(b).0;
                at += span(b).1 - span(b).0 + gap;
                (*id, if horizontal { Vec2::new(d, 0.0) } else { Vec2::new(0.0, d) })
            })
            .collect();
        self.move_each(&moves);
    }

    /// Objets sélectionnés et leur étendue, sans les descendants d'objets sélectionnés.
    fn selected_boxes(&self) -> Vec<(NodeId, Rect)> {
        self.ordered_selection().iter().filter_map(|n| Some((n.id, n.bounds()?))).collect()
    }

    fn move_each(&mut self, moves: &[(NodeId, Vec2)]) {
        let Some(a) = self.active else { return };
        if moves.iter().all(|m| m.1.hypot() < 1e-6) {
            return;
        }
        self.mutate("", |p| {
            let Some(s) = p.board_mut(a) else { return };
            for (id, d) in moves {
                if let Some(n) = find_mut(s, *id).filter(|n| !n.locked) {
                    n.translate(*d);
                }
            }
        });
    }

    pub fn delete_selection(&mut self) {
        let Some(a) = self.active else { return };
        if self.selection.is_empty() {
            return;
        }
        let sel = std::mem::take(&mut self.selection);
        self.selection = sel.clone();
        self.mutate("", |p| {
            if let Some(s) = p.board_mut(a) {
                for id in sel {
                    remove(s, id);
                }
            }
        });
        self.selection.clear();
        self.anchors.clear();
        self.crop = None;
    }

    /// Sélection dans l'ordre des calques, sans les descendants d'objets déjà sélectionnés.
    pub(crate) fn ordered_selection(&self) -> Vec<Node> {
        let Some(s) = self.board() else { return Vec::new() };
        fn rec(nodes: &[Node], sel: &[NodeId], out: &mut Vec<Node>) {
            for n in nodes {
                if sel.contains(&n.id) {
                    out.push(n.clone());
                } else {
                    rec(n.children(), sel, out);
                }
            }
        }
        let mut out = Vec::new();
        rec(s, &self.selection, &mut out);
        out
    }

    pub fn copy(&mut self) -> bool {
        let v = self.ordered_selection();
        if v.is_empty() {
            return false;
        }
        let mut keys = Vec::new();
        for n in &v {
            n.walk(&mut |n| {
                if let Kind::Image(i) = &n.kind {
                    keys.push(i.asset.clone());
                }
            });
        }
        self.clipboard_assets = self.assets.subset(&keys);
        self.mark_clip(&tn!(v.len(), "{n} objet", "{n} objets"));
        self.clipboard = v;
        self.shot_clipboard = None;
        self.paste_count = 0;
        true
    }

    pub fn duplicate(&mut self) {
        let mut nodes = self.ordered_selection();
        nodes.iter_mut().for_each(|n| n.translate(Vec2::new(30.0, 30.0)));
        if !nodes.is_empty() {
            self.insert(nodes);
        }
    }

    /// Ajoute des objets au plan actif et les sélectionne.
    pub fn insert(&mut self, mut nodes: Vec<Node>) {
        if self.active.is_none() {
            self.active = self.project.shots.first().map(|s| s.id);
        }
        let Some(a) = self.active else { return };
        let ids = self.mutate("", |p| {
            p.refresh_ids(&mut nodes);
            let (v, h) = (p.setup.ratio.value(), p.frame_h());
            for n in &mut nodes {
                n.walk_mut(&mut |n| fix_end_frame(n, v, h));
            }
            let ids: Vec<NodeId> = nodes.iter().map(|n| n.id).collect();
            if let Some(s) = p.board_mut(a) {
                s.extend(nodes);
            }
            ids
        });
        self.selection = ids;
        self.anchors.clear();
        self.crop = None;
        if self.tool != Tool::Direct {
            self.set_tool(Tool::Select);
        }
    }

    pub fn group(&mut self) {
        let Some(a) = self.active else { return };
        let nodes = self.ordered_selection();
        if nodes.len() < 2 {
            self.toast(tr("Sélectionne au moins deux objets à grouper."));
            return;
        }
        let sel = self.selection.clone();
        let gid = self.mutate("", |p| {
            let gid = p.id();
            let s = p.board_mut(a)?;
            // Le groupe prend la place de son objet le plus haut.
            let last = nodes.last()?.id;
            let top = top_of(s, last)?;
            let at = s.iter().position(|n| n.id == top)?;
            let after: Vec<NodeId> = s[at + 1..].iter().map(|n| n.id).collect();
            for id in sel {
                remove(s, id);
            }
            let pos = after.iter().find_map(|id| s.iter().position(|n| n.id == *id)).unwrap_or(s.len());
            let mut g = Node::group(tr("Groupe"), nodes);
            g.id = gid;
            s.insert(pos, g);
            Some(gid)
        });
        self.selection = gid.into_iter().collect();
    }

    pub fn ungroup(&mut self) {
        let Some(a) = self.active else { return };
        if !self.selected_nodes().iter().any(|n| n.is_group()) {
            return;
        }
        let sel = self.selection.clone();
        self.selection = self.mutate("", |p| {
            let mut out = Vec::new();
            let Some(s) = p.board_mut(a) else { return out };
            for id in sel {
                let Some((list, i)) = parent_list(s, id) else { continue };
                if !list[i].is_group() {
                    out.push(id);
                    continue;
                }
                let Kind::Group { children } = list.remove(i).kind else { continue };
                out.extend(children.iter().map(|c| c.id));
                for (k, c) in children.into_iter().enumerate() {
                    list.insert(i + k, c);
                }
            }
            out
        });
    }

    /// Déplace les objets sélectionnés dans l'ordre des calques.
    pub fn reorder(&mut self, by: isize) {
        let Some(a) = self.active else { return };
        if self.selection.is_empty() {
            return;
        }
        let mut sel: Vec<NodeId> = self.ordered_selection().iter().map(|n| n.id).collect();
        if by > 0 && by != isize::MAX || by == isize::MIN {
            sel.reverse();
        }
        self.mutate("", |p| {
            let Some(s) = p.board_mut(a) else { return };
            let all = sel.clone();
            for id in sel {
                let Some((list, i)) = parent_list(s, id) else { continue };
                let last = list.len() - 1;
                let to = match by {
                    isize::MAX => last,
                    isize::MIN => 0,
                    _ => (i as isize + by).clamp(0, last as isize) as usize,
                };
                // Deux objets sélectionnés ne se croisent pas en butée.
                if (by == 1 || by == -1) && to != i && all.contains(&list[to].id) {
                    continue;
                }
                let n = list.remove(i);
                list.insert(to, n);
            }
        });
    }

    pub fn delete_anchors(&mut self) {
        let Some(a) = self.active else { return };
        let mut list = std::mem::take(&mut self.anchors);
        list.sort_by(|x, y| y.cmp(x));
        self.mutate("", |p| {
            let Some(s) = p.board_mut(a) else { return };
            let ids: Vec<NodeId> = list.iter().map(|l| l.0).collect();
            for (id, si, ai) in list {
                if let Some(Node { kind: Kind::Path { paths, .. }, .. }) = find_mut(s, id)
                    && let Some(sp) = paths.get_mut(si)
                    && ai < sp.anchors.len()
                {
                    sp.anchors.remove(ai);
                }
            }
            for id in ids {
                if let Some(Node { kind: Kind::Path { paths, .. }, .. }) = find_mut(s, id) {
                    paths.retain(|s| s.anchors.len() >= 2);
                    if paths.is_empty() {
                        remove(s, id);
                    }
                }
            }
        });
    }

    pub fn edit_anchors(&mut self, key: &str, mut f: impl FnMut(NodeId, usize, usize, &mut Anchor)) {
        let Some(a) = self.active else { return };
        let ids: Vec<NodeId> = self.anchors.iter().map(|x| x.0).collect();
        self.mutate(key, |p| {
            let Some(s) = p.board_mut(a) else { return };
            for id in ids.iter().collect::<std::collections::BTreeSet<_>>() {
                if let Some(Node { kind: Kind::Path { paths, .. }, .. }) = find_mut(s, *id) {
                    for (si, sp) in paths.iter_mut().enumerate() {
                        for (ai, an) in sp.anchors.iter_mut().enumerate() {
                            f(*id, si, ai, an);
                        }
                    }
                }
            }
        });
    }

    // --- Style -----------------------------------------------------------------------------------

    pub fn set_stroke(&mut self, c: Option<Rgba>) {
        self.style.stroke = c;
        self.edit_selection("prop:stroke", |n| paint::set_stroke(n, c));
    }
    pub fn set_fill(&mut self, c: Option<Rgba>) {
        self.style.fill = c;
        self.edit_selection("prop:fill", |n| paint::set_fill(n, c));
    }
    pub fn set_width(&mut self, w: f64) {
        self.style.width = w;
        self.edit_selection("prop:width", |n| paint::set_width(n, w));
    }
    pub fn set_dash(&mut self, key: &str, d: Option<[f64; 2]>) {
        self.style.dash = d;
        self.edit_selection(key, |n| paint::set_dash(n, d));
    }
    pub fn set_heads(&mut self, start: Option<bool>, end: Option<bool>) {
        self.style.head_start = start.unwrap_or(self.style.head_start);
        self.style.head_end = end.unwrap_or(self.style.head_end);
        self.edit_selection("", |n| paint::set_heads(n, start, end));
    }
    /// Opacité commune à la sélection, sinon celle du premier objet.
    pub fn shown_opacity(&self) -> Option<f64> {
        self.selected_nodes().first().map(|n| n.opacity)
    }
    pub fn set_opacity(&mut self, v: f64) {
        self.edit_selection("prop:opacity", |n| n.opacity = v.clamp(0.0, 1.0));
    }

    // --- Pipette et palette ----------------------------------------------------------------------

    /// Une seule prise de couleur, depuis une palette : l'outil courant revient ensuite.
    pub fn start_picking(&mut self, t: PickTarget) {
        let back = self.picking.map_or(self.tool, |p| p.1);
        self.set_tool(Tool::Eyedropper);
        self.picking = Some((t, back));
    }
    pub fn end_picking(&mut self) {
        if let Some((_, back)) = self.picking.take() {
            self.set_tool(back);
        }
    }
    /// Prend la couleur du dessin sous `at` (repère de la case).
    pub fn pick_color(&mut self, shot: u64, at: Point, fill: bool) {
        let Some(c) = export::board_color_at(&self.project, &self.assets, shot, at) else { return };
        let target = self.picking.map(|p| p.0).unwrap_or(if fill { PickTarget::Fill } else { PickTarget::Stroke });
        // Un texte n'a qu'une couleur.
        let text = self.shown_look().is_some_and(|l| !l.has_path);
        match target {
            PickTarget::Stroke if !text => self.set_stroke(Some(c)),
            _ => self.set_fill(Some(c)),
        }
        self.toast(tf!("Couleur prise : {c}", c = c.hex()));
        self.end_picking();
    }
    pub fn add_to_palette(&mut self, c: Rgba) {
        if !self.project.palette.contains(&c) {
            self.mutate("", |p| p.palette.push(c));
        }
    }
    pub fn remove_from_palette(&mut self, c: Rgba) {
        self.mutate("", |p| p.palette.retain(|x| *x != c));
    }

    /// Échange fond et trait, objet par objet.
    pub fn swap_paint(&mut self) {
        std::mem::swap(&mut self.style.fill, &mut self.style.stroke);
        self.edit_selection("", |n| {
            if let Some(l) = paint::look(n).filter(|l| l.has_path) {
                paint::set_fill(n, l.style.stroke);
                paint::set_stroke(n, l.style.fill);
            }
        });
    }

    /// Apparence du premier objet réglable de la sélection ; `None` s'il n'y en a pas.
    pub fn shown_look(&self) -> Option<paint::Look> {
        let mut v: Vec<paint::Look> = self.selected_nodes().into_iter().filter_map(paint::look).collect();
        let heads = v.iter().any(|l| l.heads);
        let i = v.iter().position(|l| l.has_path).unwrap_or(0);
        (i < v.len()).then(|| paint::Look { heads, ..v.swap_remove(i) })
    }
    /// Style représentatif de la sélection, ou style courant.
    pub fn shown_style(&self) -> Style {
        self.shown_look().map_or_else(|| self.style.clone(), |l| l.style)
    }

    // --- Images ----------------------------------------------------------------------------------

    pub fn import_image_path(&mut self, p: &Path, pos: Option<egui::Pos2>) {
        let res = std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| self.assets.import(&b));
        let key = match res {
            Ok(k) => k,
            Err(e) => return self.error(tr("Import impossible"), e),
        };
        if let Some((shot, _)) = pos.and_then(|p| self.frame_at(p)) {
            self.activate(Some(shot));
        }
        let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        self.insert_image(&key, &name);
    }

    pub fn insert_image(&mut self, key: &str, name: &str) {
        let Some(n) = crate::transfer::image_node(&self.assets, key, name, self.board_rect()) else { return };
        self.insert(vec![n]);
        // Une image de fond passe sous les dessins déjà présents.
        let id = self.selection.clone();
        if let Some(s) = self.active.and_then(|a| self.project.board_mut(a))
            && let Some(n) = id.first().and_then(|id| remove(s, *id))
        {
            s.insert(0, n);
        }
        self.touch();
    }

    pub fn place_in_frame(&mut self, fill: bool) {
        let f = self.project.frame_rect();
        if self.selection.is_empty() {
            return;
        }
        self.edit_selection("", |n| {
            if let Kind::Image(i) = &mut n.kind {
                n.rot = 0.0;
                if fill {
                    cover(i, f);
                } else {
                    i.crop = Rect::new(0.0, 0.0, i.w, i.h);
                    let k = (f.width() / i.w).min(f.height() / i.h);
                    i.m = Affine::translate((f.center() - Point::new(i.w * k / 2.0, i.h * k / 2.0)).to_point().to_vec2()) * Affine::scale(k);
                }
            } else if let Some(r) = n.bounds() {
                let (sx, sy) = (f.width() / r.width().max(1.0), f.height() / r.height().max(1.0));
                let k = if fill { sx.max(sy) } else { sx.min(sy) };
                let a = Affine::translate(f.center().to_vec2()) * Affine::scale(k) * Affine::translate(-r.center().to_vec2());
                n.transform(a, RotChange::Keep, true);
            }
        });
    }

    // --- Presets ---------------------------------------------------------------------------------

    pub fn preset_nodes(&self, r: &PresetRef) -> Option<(String, Vec<Node>)> {
        match r {
            PresetRef::Builtin(i) => presets::library().get(*i).map(|p| (p.label(i18n::ui()).to_string(), p.nodes_in(i18n::ui(), self.project.lang))),
            PresetRef::User(i) => self.user_presets.get(*i).map(|p| (p.1.name.clone(), p.1.nodes.clone())),
        }
    }

    /// Dépose un preset, centré sur `at` (repère de la case).
    pub fn drop_preset(&mut self, r: &PresetRef, shot: u64, at: Point) {
        let Some((_, mut nodes)) = self.preset_nodes(r) else { return };
        let Some(b) = nodes.iter().filter_map(Node::bounds).reduce(|a, b| a.union(b)) else { return };
        let f = self.project.board_rect(shot);
        // Réduit ce qui dépasserait d'une case peu haute.
        let k = (f.height() * 0.92 / b.height().max(1.0)).min(f.width() * 0.96 / b.width().max(1.0)).min(1.0);
        let a = Affine::translate(at.to_vec2()) * Affine::scale(k) * Affine::translate(-b.center().to_vec2());
        for n in &mut nodes {
            n.transform(a, RotChange::Keep, true);
        }
        self.finish_edits();
        self.activate(Some(shot));
        self.insert(nodes);
        // Une caméra déposée sur un plan au sol est reconnue comme telle (même étape d'annulation).
        let camera = matches!(r, PresetRef::Builtin(i) if presets::library().get(*i).is_some_and(|p| presets::is_camera(&p.name)));
        if camera
            && let (Some(f), Some(id)) = (self.project.floor_mut(shot), self.selection.first().copied())
        {
            f.cameras.insert(id, None);
            self.touch();
        }
    }

    pub fn save_preset(&mut self, name: String) {
        let mut nodes = self.ordered_selection();
        let Some(b) = nodes.iter().filter_map(Node::bounds).reduce(|a, b| a.union(b)) else { return };
        for n in &mut nodes {
            n.translate(-b.center().to_vec2());
            n.walk_mut(&mut |n| n.id = 0);
        }
        let name = if name.trim().is_empty() { tr("Sans nom").to_string() } else { name.trim().to_string() };
        let folder = self.presets.folder.clone().unwrap_or_default();
        match library::save(&self.presets.root, &folder, &store::UserPreset::new(name.clone(), nodes, &self.assets)) {
            Ok(_) => {
                self.reload_libraries();
                self.preset_cat = Some(presets::CATEGORIES.len());
                self.lower = LowerTab::Presets;
                self.toast(tf!("Preset « {nom} » enregistré.", nom = name));
            }
            Err(e) => self.error(tr("Enregistrement impossible"), e),
        }
    }

    // --- Plume et texte --------------------------------------------------------------------------

    pub fn end_pen(&mut self, closed: bool) {
        let Some(p) = self.pen.take() else { return };
        if p.anchors.len() < 2 {
            return;
        }
        let mut style = self.style.clone();
        if style.stroke.is_none() && style.fill.is_none() {
            style.stroke = Some(Rgba::INK);
        }
        self.activate(Some(p.shot));
        let tool = self.tool;
        self.insert(vec![Node::path(tr("Tracé"), vec![SubPath { anchors: p.anchors, closed }], style)]);
        self.tool = tool;
    }

    pub fn end_text_edit(&mut self) {
        let Some(t) = self.text_edit.take() else { return };
        self.history.key.clear();
        let empty = self
            .project
            .board(t.shot)
            .and_then(|s| find(s, t.node))
            .is_some_and(|n| matches!(&n.kind, Kind::Text(b) if b.text.trim().is_empty()));
        if empty {
            if let Some(s) = self.project.board_mut(t.shot) {
                remove(s, t.node);
            }
            self.selection.retain(|id| *id != t.node);
            if t.created {
                self.history.undo.pop();
            }
            self.touch();
        }
    }
}
