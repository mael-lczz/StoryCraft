//! Presets personnels : dossiers, import, partage et réglages.

use crate::app::StoryApp;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{Align2, RichText, Sense, Stroke, Ui, vec2};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use storycraft_core::library::{self, Library, Report};
use storycraft_core::*;

/// État de la bibliothèque personnelle.
pub struct Presets {
    pub root: PathBuf,
    pub folders: Vec<String>,
    pub errors: Vec<(PathBuf, String)>,
    pub flattened: Vec<PathBuf>,
    /// Dossier affiché ; `None` : tous.
    pub folder: Option<String>,
    /// Place de l'onglet, où lâcher des fichiers.
    pub rect: egui::Rect,
    /// Dossier ou preset que vise la fenêtre de nom.
    pub target: PathBuf,
    signature: u64,
    scan: Option<Receiver<(u64, Library)>>,
    focused: bool,
}

impl Default for Presets {
    fn default() -> Self {
        Presets {
            root: PathBuf::new(),
            folders: Vec::new(),
            errors: Vec::new(),
            flattened: Vec::new(),
            folder: None,
            rect: egui::Rect::NOTHING,
            target: PathBuf::new(),
            signature: 0,
            scan: None,
            focused: false,
        }
    }
}

impl Presets {
    /// Ce fichier est-il dans le dossier affiché ?
    pub fn shows(&self, f: &Path) -> bool {
        let Some(cur) = &self.folder else { return true };
        let dir = library::folder_of(&self.root, f);
        dir == *cur || dir.starts_with(&format!("{cur}/"))
    }
}

impl StoryApp {
    /// Relit la bibliothèque tout de suite.
    pub fn reload_presets(&mut self) {
        self.presets.root = self.settings.presets_dir.clone().unwrap_or_else(store::default_presets_dir);
        let sig = library::signature(&self.presets.root);
        let lib = library::scan(&self.presets.root);
        self.set_library(sig, lib);
        self.presets.scan = None;
    }

    fn set_library(&mut self, signature: u64, lib: Library) {
        for (_, p) in &lib.presets {
            p.restore_images(&mut self.assets);
        }
        self.user_presets = lib.presets;
        self.presets.folders = lib.folders;
        self.presets.errors = lib.errors;
        self.presets.flattened = lib.flattened;
        self.presets.signature = signature;
        if self.presets.folder.as_ref().is_some_and(|f| !self.presets.folders.contains(f)) {
            self.presets.folder = None;
        }
        self.thumbs.retain(|k, _| !k.starts_with("user"));
    }

    /// Au retour dans la fenêtre, reprend ce qui a changé dans le Finder, sans bloquer l'app.
    pub fn presets_tick(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.focused);
        let back = focused && !self.presets.focused;
        self.presets.focused = focused;
        if back && self.presets.scan.is_none() {
            let (tx, rx) = channel();
            let (root, known, ctx) = (self.presets.root.clone(), self.presets.signature, ctx.clone());
            self.presets.scan = Some(rx);
            std::thread::spawn(move || {
                let sig = library::signature(&root);
                if sig != known {
                    let _ = tx.send((sig, library::scan(&root)));
                    ctx.request_repaint();
                }
            });
        }
        // Un glisser en cours désigne les presets par leur rang.
        if egui::DragAndDrop::has_any_payload(ctx) {
            return;
        }
        match self.presets.scan.as_ref().map(Receiver::try_recv) {
            Some(Ok((sig, lib))) => {
                self.presets.scan = None;
                self.set_library(sig, lib);
            }
            Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => self.presets.scan = None,
            _ => {}
        }
    }

    pub fn open_presets_folder(&mut self) {
        let dir = self.presets.folder.as_ref().and_then(|f| library::folder_path(&self.presets.root, f)).unwrap_or_else(|| self.presets.root.clone());
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return self.error(tr("Dossier des presets"), e.to_string());
        }
        crate::home::open_dir(&dir);
    }

    fn presets_dialog(&self) -> rfd::FileDialog {
        let d = rfd::FileDialog::new();
        match self.settings.last_dir.as_ref().filter(|d| d.is_dir()) {
            Some(dir) => d.set_directory(dir),
            None => d,
        }
    }

    pub fn import_presets_dialog(&mut self) {
        if let Some(v) = self.presets_dialog().add_filter(tr("Presets"), &library::import_exts()).pick_files()
            && let Some(first) = v.first()
        {
            self.remember_dir(first);
            self.import_presets(&v);
        }
    }

    pub fn import_presets(&mut self, files: &[PathBuf]) {
        let folder = self.presets.folder.clone().unwrap_or_default();
        let r: Report = library::import(&self.presets.root, &folder, files);
        self.reload_presets();
        if !r.added.is_empty() {
            self.preset_cat = Some(presets::CATEGORIES.len());
            self.preset_query.clear();
            self.lower = LowerTab::Presets;
            self.show_pane(crate::docks::Pane::Presets);
            let n = r.added.len();
            let t = tn!(n, "{n} preset importé.", "{n} presets importés.");
            self.toast(if r.flattened > 0 { format!("{t} {}", tn!(r.flattened, "{n} contient une image (dégradés, flous, découpes).", "{n} contiennent une image (dégradés, flous, découpes).")) } else { t });
        }
        if !r.errors.is_empty() {
            self.error(tr("Import impossible"), r.errors.join("\n"));
        }
    }

    /// Presets d'un dossier et de ses sous-dossiers ; `None` : tous.
    fn presets_in(&self, folder: Option<&str>) -> Vec<PathBuf> {
        let inside = |f: &Path| folder.is_none_or(|c| {
            let d = library::folder_of(&self.presets.root, f);
            d == c || d.starts_with(&format!("{c}/"))
        });
        self.user_presets.iter().map(|p| p.0.clone()).filter(|f| inside(f)).collect()
    }

    /// Demande où écrire un paquet ; `base` : dossier à partir duquel les sous-dossiers sont gardés.
    fn export_presets(&mut self, name: &str, base: &Path, files: &[PathBuf]) {
        if files.is_empty() {
            return self.toast(tr("Aucun preset à exporter."));
        }
        let name: String = name.chars().map(|c| if "/\\:*?\"<>|".contains(c) { '-' } else { c }).collect();
        let Some(p) = self.presets_dialog().set_file_name(format!("{name}.{}", library::PACK)).add_filter(tr("Paquet de presets"), &[library::PACK]).save_file() else { return };
        let p = if p.extension().is_some_and(|e| e == library::PACK) { p } else { PathBuf::from(format!("{}.{}", p.display(), library::PACK)) };
        self.export_presets_to(&p, base, files);
    }

    pub fn export_presets_to(&mut self, p: &Path, base: &Path, files: &[PathBuf]) -> bool {
        match library::pack(base, files).and_then(|b| store::write_atomic(p, &b)) {
            Ok(()) => {
                self.remember_dir(p);
                self.toast(tn!(files.len(), "{n} preset exporté.", "{n} presets exportés."));
                true
            }
            Err(e) => {
                self.error(tr("Export impossible"), e);
                false
            }
        }
    }

    pub fn export_all_presets(&mut self) {
        let (root, files) = (self.presets.root.clone(), self.presets_in(None));
        self.export_presets(tr("Mes presets"), &root, &files);
    }

    fn export_folder(&mut self, folder: &str) {
        let files = self.presets_in(Some(folder));
        // Le dossier lui-même est dans le paquet.
        let parent = folder.rsplit_once('/').map_or("", |x| x.0).to_string();
        let base = library::folder_path(&self.presets.root, &parent).unwrap_or_else(|| self.presets.root.clone());
        self.export_presets(folder.rsplit('/').next().unwrap_or(folder), &base, &files);
    }

    fn ask_name(&mut self, what: NameWhat, title: &'static str, text: String, target: PathBuf) {
        self.presets.target = target;
        self.dialogs.push(Dialog::Name { title, text, what, focus: true });
    }

    /// Suite de la fenêtre de nom.
    pub fn name_in_library(&mut self, what: NameWhat, name: &str) {
        let root = self.presets.root.clone();
        let target = self.presets.target.clone();
        let res = match what {
            NameWhat::NewFolder => {
                let folder = match target.to_string_lossy().as_ref() {
                    "" => name.to_string(),
                    parent => format!("{parent}/{name}"),
                };
                if name.contains('/') { Err(tr("Nom de dossier impossible.").into()) } else { library::create_folder(&root, &folder).map(|_| self.presets.folder = Some(folder)) }
            }
            NameWhat::RenameFolder => library::rename_folder(&root, &target.to_string_lossy(), name).map(|f| self.presets.folder = Some(f)),
            _ => library::rename(&target, name).map(|_| ()),
        };
        self.preset_cat = Some(presets::CATEGORIES.len());
        // Le dossier affiché existe avant que la liste ne le vérifie.
        self.reload_presets();
        if let Err(e) = res {
            self.error(tr("Presets"), e);
        }
    }

    pub fn delete_preset_folder(&mut self, folder: &str) {
        match library::delete_folder(&self.presets.root, folder) {
            Ok(0) => {}
            Ok(n) => self.toast(tn!(n, "{n} autre fichier est resté dans ce dossier.", "{n} autres fichiers sont restés dans ce dossier.")),
            Err(e) => self.error(tr("Presets"), e),
        }
        self.reload_presets();
    }

    /// Dossiers et actions, en tête de « Mes presets ».
    pub fn library_bar(&mut self, ui: &mut Ui) {
        let cur = self.presets.folder.clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            faint(ui, tr("Dossiers"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let b = self.icon_button(ui, "menu", 14.0, false, tr("Autres actions"));
                egui::Popup::menu(&b).show(|ui| {
                    ui.set_min_width(210.0);
                    if ui.button(tr("Importer…")).clicked() {
                        self.import_presets_dialog();
                    }
                    if ui.button(tr("Exporter tous mes presets…")).clicked() {
                        self.export_all_presets();
                    }
                    if let Some(f) = &cur {
                        if ui.button(tr("Exporter ce dossier…")).clicked() {
                            self.export_folder(f);
                        }
                        ui.separator();
                        if ui.button(tr("Renommer ce dossier…")).clicked() {
                            let name = f.rsplit('/').next().unwrap_or(f).to_string();
                            self.ask_name(NameWhat::RenameFolder, tr("Renommer le dossier"), name, PathBuf::from(f));
                        }
                        if ui.button(tr("Supprimer ce dossier…")).clicked() {
                            let n = self.presets_in(Some(f)).len();
                            self.dialogs.push(Dialog::Confirm {
                                title: tf!("Supprimer le dossier « {nom} » ?", nom = f),
                                text: tn!(n, "{n} preset sera définitivement supprimé. Les autres fichiers du dossier restent.", "{n} presets seront définitivement supprimés. Les autres fichiers du dossier restent."),
                                ok: tr("Supprimer"),
                                what: ConfirmWhat::DeleteFolder(f.clone()),
                            });
                        }
                    }
                    ui.separator();
                    if ui.button(tr("Réglages des presets…")).clicked() {
                        self.settings_dialog(crate::settings::Page::Presets);
                    }
                });
                if self.icon_button(ui, "folder-open", 14.0, false, crate::commands::label(&crate::commands::Cmd::PresetsFolder)).clicked() {
                    self.open_presets_folder();
                }
                if self.icon_button(ui, "plus", 14.0, false, tr("Nouveau dossier")).clicked() {
                    self.ask_name(NameWhat::NewFolder, tr("Nouveau dossier"), String::new(), PathBuf::from(cur.clone().unwrap_or_default()));
                }
            });
        });
        let mut pick = None;
        let mut moved = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            let all = std::iter::once(None).chain(self.presets.folders.iter().cloned().map(Some));
            for f in all.collect::<Vec<_>>() {
                let label = f.clone().map_or(tr("Tous les dossiers").to_string(), |f| f.replace('/', " › "));
                let r = ui.add(egui::Button::selectable(cur == f, RichText::new(&label).size(12.0)));
                if r.clicked() {
                    pick = Some(f.clone());
                }
                // Déposer un preset le range dans le dossier (à la racine pour « Tous »).
                if let Some(h) = r.dnd_hover_payload::<Payload>()
                    && matches!(&*h, Payload::Preset(PresetRef::User(_)))
                {
                    ui.painter().rect_stroke(r.rect, 4.0, Stroke::new(2.0, theme::accent()), egui::StrokeKind::Inside);
                    if let Some(p) = r.dnd_release_payload::<Payload>()
                        && let Payload::Preset(PresetRef::User(i)) = &*p
                    {
                        moved = Some((*i, f.clone().unwrap_or_default()));
                    }
                }
            }
        });
        ui.add_space(2.0);
        if let Some(f) = pick {
            self.presets.folder = f;
        }
        if let Some((i, f)) = moved {
            self.move_preset(i, &f);
        }
    }

    pub fn move_preset(&mut self, i: usize, folder: &str) {
        let Some(file) = self.user_presets.get(i).map(|p| p.0.clone()) else { return };
        if let Err(e) = library::move_to(&self.presets.root, &file, folder) {
            self.error(tr("Presets"), e);
        }
        self.reload_presets();
    }

    pub fn preset_tip(&self, i: usize) -> Option<String> {
        let f = &self.user_presets.get(i)?.0;
        let dir = library::folder_of(&self.presets.root, f);
        let mut t = if dir.is_empty() { String::new() } else { dir.replace('/', " › ") };
        if self.presets.flattened.contains(f) {
            t = format!("{t}\n{}", tr("Une partie est devenue une image."));
        }
        (!t.trim().is_empty()).then(|| t.trim().to_string())
    }

    pub fn user_preset_menu(&mut self, ui: &mut Ui, i: usize) {
        let Some((path, name)) = self.user_presets.get(i).map(|p| (p.0.clone(), p.1.name.clone())) else { return };
        ui.separator();
        if ui.button(tr("Renommer…")).clicked() {
            self.ask_name(NameWhat::RenamePreset, tr("Renommer le preset"), name.clone(), path.clone());
            ui.close();
        }
        ui.menu_button(tr("Ranger dans"), |ui| {
            let here = library::folder_of(&self.presets.root, &path);
            for f in std::iter::once(String::new()).chain(self.presets.folders.clone()) {
                let label = if f.is_empty() { tr("Hors dossier").to_string() } else { f.replace('/', " › ") };
                if ui.selectable_label(here == f, label).clicked() {
                    self.move_preset(i, &f);
                    ui.close();
                }
            }
        });
        if ui.button(tr("Exporter…")).clicked() {
            let base = path.parent().unwrap_or(&self.presets.root).to_path_buf();
            self.export_presets(&name, &base, std::slice::from_ref(&path));
            ui.close();
        }
        if ui.button(tr("Montrer le fichier")).clicked() {
            crate::home::reveal(&path);
            ui.close();
        }
        ui.separator();
        if ui.button(tr("Supprimer ce preset…")).clicked() {
            self.dialogs.push(Dialog::Confirm {
                title: tr("Supprimer ce preset ?").into(),
                text: tf!("Le preset « {nom} » sera définitivement supprimé de ta bibliothèque.", nom = name),
                ok: tr("Supprimer"),
                what: ConfirmWhat::DeleteFile(path),
            });
            ui.close();
        }
    }

    // --- Paramètres ------------------------------------------------------------------------------

    /// Change de dossier ; `None` : celui de l'app. Les fichiers ne bougent pas.
    pub fn set_presets_dir(&mut self, dir: Option<PathBuf>) {
        self.settings.presets_dir = dir;
        self.presets.folder = None;
        self.keep_settings();
        self.reload_presets();
    }

    pub fn settings_presets(&mut self, ui: &mut Ui) {
        section(ui, tr("Dossier des presets"));
        let root = self.presets.root.clone();
        let text = root.display().to_string();
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
        text_in(ui, r, &text, 13.0, theme::text(), Align2::LEFT_CENTER);
        resp.on_hover_text(text);
        ui.horizontal(|ui| {
            if ui.button(tr("Ouvrir dans le Finder")).clicked() {
                self.presets.folder = None;
                self.open_presets_folder();
            }
            if ui.button(tr("Choisir un autre dossier…")).clicked()
                && let Some(p) = self.presets_dialog().pick_folder()
            {
                self.set_presets_dir(Some(p));
            }
            if self.settings.presets_dir.is_some() && ui.button(tr("Dossier d'origine")).clicked() {
                self.set_presets_dir(None);
            }
        });
        faint(ui, tr("Ce que tu y déposes, retires ou ranges apparaît dans l'onglet Presets au retour dans l'app. Les sous-dossiers sont les dossiers de presets."));
        divider(ui);
        section(ui, tr("Importer et partager"));
        ui.horizontal(|ui| {
            if ui.button(tr("Importer…")).clicked() {
                self.import_presets_dialog();
            }
            if ui.button(tr("Exporter tous mes presets…")).clicked() {
                self.export_all_presets();
            }
        });
        faint(ui, tr("SVG, AI et PDF (première page) deviennent des tracés modifiables quand c'est possible ; PNG, JPG, WebP, GIF, BMP et TIFF restent des images. Un paquet « .storypresets » réunit tout en un seul fichier à envoyer."));
        faint(ui, tr("Un fichier Illustrator doit être enregistré avec la compatibilité PDF. Le SVG donne le meilleur résultat."));
        divider(ui);
        let (n, f) = (self.user_presets.len(), self.presets.folders.len());
        section(ui, &format!("{}  ·  {}", tn!(n, "{n} preset", "{n} presets"), tn!(f, "{n} dossier", "{n} dossiers")));
        if !self.presets.flattened.is_empty() {
            faint(ui, &tn!(self.presets.flattened.len(), "{n} preset contient une image à la place de dégradés, de flous ou de découpes.", "{n} presets contiennent une image à la place de dégradés, de flous ou de découpes."));
        }
        if self.presets.errors.is_empty() {
            faint(ui, tr("Tous les fichiers sont lisibles."));
        }
        for (f, e) in self.presets.errors.clone() {
            let name = f.strip_prefix(&root).unwrap_or(&f).display().to_string();
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(name).color(theme::warn()));
                ui.label(RichText::new(e).color(theme::faint()).size(12.0));
            });
        }
    }
}
