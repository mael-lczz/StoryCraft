//! Copie de plans d'un projet à un autre, collage depuis le presse-papiers et imports.

use crate::app::StoryApp;
use crate::clip::Data;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{Align2, Color32, RichText, ScrollArea, Sense, Stroke, Ui, pos2, vec2};
use kurbo::{Affine, Rect};
use std::path::{Path, PathBuf};
use storycraft_core::import::{self, Report};
use storycraft_core::*;

pub const IMAGE_EXTS: [&str; 8] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"];

fn is_image(p: &Path) -> bool {
    p.extension().is_some_and(|e| IMAGE_EXTS.contains(&e.to_string_lossy().to_lowercase().as_str()))
}

/// « plan 2 » avant « plan 10 ».
fn natural(p: &Path) -> Vec<(u64, String)> {
    let name = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let mut out = vec![(0, String::new())];
    let mut digits = String::new();
    for c in name.chars().chain([' ']) {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        if !digits.is_empty() {
            out.push((digits.parse().unwrap_or(u64::MAX), String::new()));
            digits.clear();
        }
        out.last_mut().unwrap().1.push(c);
    }
    out
}

/// Choix des plans à reprendre d'un autre projet.
pub struct ShotPicker {
    pub name: String,
    pub project: Project,
    pub assets: Assets,
    pub picked: Vec<bool>,
}

impl StoryApp {
    // --- Presse-papiers --------------------------------------------------------------------------

    /// Signale notre copie au presse-papiers du système : une copie faite ensuite ailleurs l'emporte.
    pub fn mark_clip(&mut self, what: &str) {
        let t = format!("StoryCraft : {what}");
        self.clip.set_text(&t);
        self.clip_mark = Some(t);
    }

    pub fn copy_shots(&mut self) -> bool {
        let ids = self.selected_shots();
        if ids.is_empty() {
            return false;
        }
        let p = import::extract(&self.project, &ids);
        let assets = self.assets.subset(&p.used_assets());
        self.shot_clipboard = Some((p, assets));
        self.clipboard.clear();
        let t = tn!(ids.len(), "{n} plan copié", "{n} plans copiés");
        self.mark_clip(&t);
        self.toast(tf!("{copie}. À coller ici ou dans un autre projet.", copie = t));
        true
    }

    pub fn paste_shots(&mut self) {
        match self.shot_clipboard.clone() {
            Some((p, a)) => self.add_shots_from(&p, &a),
            None => self.toast(tr("Aucun plan copié.")),
        }
    }

    /// Position qui suit les plans sélectionnés.
    fn after_selection(&self) -> usize {
        let ids = self.selected_shots();
        self.project.shots.iter().rposition(|s| ids.contains(&s.id)).map_or(self.project.shots.len(), |i| i + 1)
    }

    pub fn add_shots_from(&mut self, src: &Project, from: &Assets) {
        let at = self.after_selection();
        let mut assets = self.assets.clone();
        let r = self.mutate("", |p| import::paste(p, &mut assets, src, from, at));
        self.assets = assets;
        self.after_import(r);
    }

    fn after_import(&mut self, r: Report) {
        let Some(first) = r.shots.first().copied() else { return };
        self.activate(Some(first));
        self.shot_sel = r.shots.clone();
        self.reveal_shot(first);
        let mut t = tn!(r.shots.len(), "{n} plan ajouté.", "{n} plans ajoutés.");
        if !r.fields.is_empty() {
            t = format!("{t} {}", tn!(r.fields.len(), "Champ créé : {liste}.", "Champs créés : {liste}.", liste = r.fields.join(", ")));
        }
        self.toast(t);
    }

    /// Colle ce que contient le presse-papiers : nos objets ou plans, une image, des fichiers ou du texte.
    pub fn paste(&mut self, offset: bool) {
        match self.clip.get() {
            Data::Empty => self.paste_own(offset),
            Data::Text(t) if self.clip_mark.as_deref() == Some(t.as_str()) => self.paste_own(offset),
            Data::Text(t) => self.paste_text(&t),
            Data::Files(f) => self.paste_files(f),
            Data::Image(w, h, px) => self.paste_image(w, h, &px),
        }
    }

    fn paste_own(&mut self, offset: bool) {
        if self.clipboard.is_empty() {
            if self.shot_clipboard.is_some() {
                self.paste_shots();
            }
            return;
        }
        let mut nodes = self.clipboard.clone();
        for (k, a) in &self.clipboard_assets.0 {
            self.assets.0.entry(k.clone()).or_insert_with(|| a.clone());
        }
        if offset {
            self.paste_count += 1;
            let d = kurbo::Vec2::new(30.0, 30.0) * self.paste_count as f64;
            nodes.iter_mut().for_each(|n| n.translate(d));
        }
        self.insert(nodes);
    }

    fn paste_text(&mut self, t: &str) {
        let f = self.project.frame_rect();
        let size = self.text_size;
        let lines: Vec<String> = t.trim().replace('\r', "").lines().flat_map(|l| fonts::wrap(fonts::FontId::Regular, size, &l.replace('\t', " "), f.width() * 0.86)).take(40).collect();
        let text = lines.join("\n");
        if text.trim().is_empty() {
            return;
        }
        let mut b = TextBody { text, size, bold: false, align: TextAlign::Left, color: self.style.stroke.unwrap_or(Rgba::INK), m: Affine::IDENTITY };
        let (w, h) = b.local_size();
        b.m = Affine::translate(((f.width() - w) / 2.0, ((f.height() - h) / 2.0).max(20.0)));
        self.insert(vec![Node::new(tr("Texte"), Kind::Text(b))]);
    }

    fn paste_files(&mut self, files: Vec<PathBuf>) {
        if let Some(p) = files.iter().find(|p| p.extension().is_some_and(|e| e == "csv")) {
            return self.import_csv_path(&p.clone());
        }
        let images: Vec<PathBuf> = files.into_iter().filter(|p| is_image(p)).collect();
        match images.as_slice() {
            [] => self.toast(tr("Rien à coller : images, textes, CSV ou objets StoryCraft attendus.")),
            [one] => self.import_image_path(one, None),
            many => self.import_images(many),
        }
    }

    fn paste_image(&mut self, w: usize, h: usize, px: &[u8]) {
        let png = raster::encode_rgba(w as u32, h as u32, px);
        match png.and_then(|b| self.assets.import(&b)) {
            Ok(key) => self.insert_image(&key, tr("Image collée")),
            Err(e) => self.error(tr("Import impossible"), e),
        }
    }

    // --- Imports ---------------------------------------------------------------------------------

    /// Une image par plan, à partir du plan actif : d'abord dans les cases vides, puis dans de nouveaux plans.
    pub fn import_images(&mut self, files: &[PathBuf]) {
        let mut files = files.to_vec();
        files.sort_by_key(|p| natural(p));
        let mut assets = self.assets.clone();
        let (mut list, mut errors) = (Vec::new(), Vec::new());
        for f in &files {
            let name = f.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            match std::fs::read(f).map_err(|e| e.to_string()).and_then(|b| assets.import(&b)) {
                Ok(key) => list.push((key, name)),
                Err(e) => errors.push(format!("{} : {e}", f.file_name().unwrap_or_default().to_string_lossy())),
            }
        }
        if !list.is_empty() {
            self.finish_edits();
            let frame = self.project.frame_rect();
            let nodes: Vec<Node> = list.iter().filter_map(|(k, n)| image_node(&assets, k, n, frame)).collect();
            let start = self.active_index().unwrap_or(0);
            let (ids, new) = self.mutate("", |p| {
                let (mut ids, mut new) = (Vec::new(), 0);
                let mut i = start;
                for node in nodes {
                    if p.shots.get(i).is_none_or(|s| !s.items.is_empty()) {
                        i = if ids.is_empty() { (i + 1).min(p.shots.len()) } else { i };
                        p.add_shot(i);
                        new += 1;
                    }
                    let mut v = vec![node];
                    p.refresh_ids(&mut v);
                    p.shots[i].items = v;
                    ids.push(p.shots[i].id);
                    i += 1;
                }
                (ids, new)
            });
            self.assets = assets;
            self.activate(Some(ids[0]));
            self.shot_sel = ids.clone();
            self.reveal_shot(ids[0]);
            let t = tn!(ids.len(), "{n} image importée.", "{n} images importées.");
            self.toast(if new > 0 { format!("{t} {}", tn!(new, "{n} plan ajouté.", "{n} plans ajoutés.")) } else { t });
        }
        if !errors.is_empty() {
            self.error(tr("Import impossible"), errors.join("\n"));
        }
    }

    pub fn import_csv_path(&mut self, path: &Path) {
        let table = std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| import::parse_csv(&b));
        let table = match table {
            Ok(t) => t,
            Err(e) => return self.error(tr("Import impossible"), e),
        };
        if !self.open {
            // Sans projet ouvert, le découpage en ouvre un.
            let lang = self.settings.new_lang();
            let setup = self.settings.setup(&self.templates[self.default_template()].clone(), lang);
            let mut p = Project::create(setup, lang, 0);
            p.title = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let r = import::apply_csv(&mut p, &table, 0);
            self.start_project(p);
            self.touch();
            return self.after_import(r);
        }
        let at = self.after_selection();
        let r = self.mutate("", |p| import::apply_csv(p, &table, at));
        self.after_import(r);
    }

    pub fn pick_shots_from(&mut self, path: &Path) {
        match store::load(path) {
            Ok((project, assets)) => {
                let picked = vec![true; project.shots.len()];
                let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                self.dialogs.push(Dialog::ImportShots(Box::new(ShotPicker { name, project, assets, picked })));
            }
            Err(e) if store::is_newer(&e) => self.dialogs.push(Dialog::Newer(e.trim_start_matches('\u{2060}').to_string())),
            Err(e) => self.error(tr("Ouverture impossible"), e),
        }
    }

    /// (importer, annuler)
    pub fn picker_body(&mut self, ui: &mut Ui, d: &mut ShotPicker, enter: bool) -> (bool, bool) {
        ui.heading(tf!("Plans de « {nom} »", nom = d.name));
        ui.add_space(4.0);
        let n = d.picked.iter().filter(|x| **x).count();
        ui.horizontal(|ui| {
            faint(ui, &tn!(n, "{n} plan choisi", "{n} plans choisis"));
            if ui.button(tr("Tous")).clicked() {
                d.picked.fill(true);
            }
            if ui.button(tr("Aucun")).clicked() {
                d.picked.fill(false);
            }
        });
        ui.add_space(4.0);
        let ratio = d.project.setup.ratio.value() as f32;
        let h = (ui.ctx().content_rect().height() - 260.0).clamp(200.0, 460.0);
        ScrollArea::vertical().id_salt("pick-shots").max_height(h).auto_shrink([false, true]).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for i in 0..d.project.shots.len() {
                    let tw = 148.0_f32;
                    let th = (tw / ratio).min(150.0);
                    let tw = th * ratio;
                    let (r, resp) = ui.allocate_exact_size(vec2(160.0, th + 32.0), Sense::click());
                    let on = d.picked[i];
                    let number = d.project.shot_number(i);
                    if ui.is_rect_visible(r) {
                        let bg = if on { theme::selected() } else if resp.hovered() { theme::hover() } else { theme::sunken() };
                        ui.painter().rect(r, 6.0, bg, Stroke::new(1.0, if on { theme::accent() } else { theme::divider() }), egui::StrokeKind::Inside);
                        let f = egui::Rect::from_min_size(pos2(r.center().x - tw / 2.0, r.min.y + 6.0), vec2(tw, th));
                        ui.painter().rect_filled(f, 2.0, Color32::WHITE);
                        let s = &d.project.shots[i];
                        let m = Affine::scale(tw as f64 / FRAME_W);
                        let drawn = d.project.drawn(s).into_owned();
                        let tex = self.thumb_with(ui.ctx(), format!("pick-{}", s.id), &drawn, m, tw as f64, th as f64, &d.assets);
                        ui.painter().image(tex, f, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        let lr = egui::Rect::from_min_max(pos2(r.min.x + 8.0, f.max.y + 2.0), r.max - vec2(8.0, 3.0));
                        text_in(ui, lr, &tf!("Plan {n}", n = number), 12.0, theme::text(), Align2::LEFT_CENTER);
                        text_in(ui, lr, &display_duration(&s.duree), 11.5, theme::faint(), Align2::RIGHT_CENTER);
                    }
                    let l = tf!("Choisir le plan {n}", n = number);
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, &l));
                    if resp.clicked() {
                        d.picked[i] = !on;
                    }
                }
            });
        });
        ui.add_space(12.0);
        let (mut go, mut cancel) = (false, false);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let b = ui.add_enabled_ui(n > 0, |ui| crate::dialogs::primary(ui, tr("Importer##action"))).inner;
            go = n > 0 && (b || enter);
            cancel = ui.button(tr("Annuler")).clicked();
            ui.label(RichText::new(tr("Dessins, champs et images compris.")).color(theme::faint()).size(12.0));
        });
        (go, cancel)
    }

    pub fn import_picked(&mut self, d: &ShotPicker) {
        let ids: Vec<u64> = d.project.shots.iter().zip(&d.picked).filter(|x| *x.1).map(|x| x.0.id).collect();
        self.thumbs.retain(|k, _| !k.starts_with("pick-"));
        self.add_shots_from(&import::extract(&d.project, &ids), &d.assets);
    }
}

/// Image qui remplit la case.
pub fn image_node(assets: &Assets, key: &str, name: &str, frame: Rect) -> Option<Node> {
    let a = assets.get(key)?;
    let (w, h) = (a.w as f64, a.h as f64);
    let mut body = ImageBody { asset: key.into(), w, h, m: Affine::IDENTITY, crop: Rect::new(0.0, 0.0, w, h) };
    cover(&mut body, frame);
    Some(Node::new(if name.is_empty() { tr("Image") } else { name }, Kind::Image(body)))
}
