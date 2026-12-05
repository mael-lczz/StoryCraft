//! L'application : état, boucle, fichiers, historique.

use crate::commands::{self, Cmd, MenuState};
use crate::icons::Icons;
use crate::state::*;
use crate::theme;
use egui::Context;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use storycraft_core::store::{self, Settings, Template, UserPreset};
use storycraft_core::*;

pub struct StoryApp {
    pub project: Project,
    pub assets: Assets,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub open: bool,
    /// Change à chaque modification du projet.
    pub rev: u64,
    pub history: History,
    pub settings: Settings,

    pub tool: Tool,
    pub style: Style,
    pub text_size: f64,
    pub sides: usize,
    pub active: Option<u64>,
    /// Plans choisis dans la liste ; contient toujours le plan actif, ou rien.
    pub shot_sel: Vec<u64>,
    /// Aligner sur la case même avec plusieurs objets.
    pub align_frame: bool,
    pub selection: Vec<NodeId>,
    /// Points sélectionnés à la sélection directe : (nœud, sous-tracé, index).
    pub anchors: Vec<(NodeId, usize, usize)>,
    pub drag: Option<Drag>,
    pub pen: Option<PenState>,
    pub crop: Option<NodeId>,
    pub field_edit: Option<FieldEdit>,
    pub text_edit: Option<TextEditing>,
    pub clipboard: Vec<Node>,
    /// Images des objets copiés : elles suivent d'un projet à l'autre.
    pub clipboard_assets: Assets,
    /// Plans copiés, sous forme de projet.
    pub shot_clipboard: Option<(Project, Assets)>,
    pub clip: crate::clip::Clip,
    /// Texte posé dans le presse-papiers du système par notre dernière copie.
    pub clip_mark: Option<String>,
    pub paste_count: u32,
    /// Couleur que la pipette doit prendre, et outil à retrouver ensuite.
    pub picking: Option<(PickTarget, Tool)>,
    /// Vue grille, et largeur de ses vignettes.
    pub grid: bool,
    pub grid_size: f32,
    /// Plan de tournage, à la place des pages.
    pub schedule: bool,
    /// Nom de jour (`true`) ou date en cours de saisie, et lieu en cours de saisie.
    pub day_rename: Option<(u64, bool, String)>,
    pub place_rename: Option<(Vec<u64>, String)>,
    pub cache: crate::checks::Cache,
    /// Projet dont l'historique de la 0.3 vient d'être repris : à oublier une fois enregistré.
    pub(crate) legacy: Option<PathBuf>,
    /// Plan à faire apparaître dans la grille.
    pub grid_reveal: Option<u64>,
    pub find: Option<crate::find::FindBar>,
    /// Commande dont on attend le nouveau raccourci.
    pub recording: Option<Cmd>,
    pub keys_query: String,
    pub updates: crate::updates::Updates,

    pub zoom: f32,
    pub pan: egui::Vec2,
    pub fit: bool,
    pub canvas_rect: egui::Rect,
    pub current_page: usize,
    pub layout: Layout,
    /// Mise en page affichée : celle du projet, ou la page d'un gabarit ou d'un plan au sol.
    pub view: Layout,
    /// Gabarit ou plan au sol en cours d'édition.
    pub editing: Option<Editing>,
    /// Ce dont la page du gabarit ou du plan au sol dépend.
    pub board_key: Option<(u64, u64, Option<NodeId>)>,
    pub(crate) layout_setup: Setup,
    pub pages: HashMap<usize, PageCache>,
    pub zoom_changed: Option<Instant>,
    pub marquee: Option<kurbo::Rect>,
    /// Repères de magnétisme du geste en cours.
    pub guides: Vec<crate::snap::Guide>,

    pub icons: Icons,
    pub thumbs: HashMap<String, (Vec<Node>, f64, egui::TextureHandle)>,
    pub tab: Tab,
    pub lower: LowerTab,
    /// Derniers onglets demandés, pour voir les nouvelles demandes.
    pub tab_seen: Tab,
    pub lower_seen: LowerTab,
    /// Panneaux affichés (sinon, la zone de travail seule).
    pub show_panels: bool,
    /// Disposition des panneaux.
    pub dock: egui_dock::DockState<crate::docks::Pane>,
    /// Espaces de travail enregistrés, et celui choisi.
    pub spaces: Vec<crate::docks::UserSpace>,
    pub space: Option<String>,
    /// Disposition telle qu'écrite sur le disque.
    pub layout_saved: String,
    /// La disposition s'enregistre (pas dans les tests).
    pub persist_layout: bool,
    /// Taille de la zone des panneaux à l'image précédente.
    pub dock_size: Option<egui::Rect>,
    pub preset_query: String,
    pub preset_cat: Option<usize>,
    pub preset_color: usize,
    pub user_presets: Vec<(PathBuf, UserPreset)>,
    pub presets: crate::presets_ui::Presets,
    pub templates: Vec<Template>,
    pub user_templates: Vec<(PathBuf, Template)>,
    pub field_open: Option<String>,
    pub layer_rename: Option<(NodeId, String)>,
    pub seq_rename: Option<(u64, String)>,
    pub recents: crate::home::Recents,
    /// Aperçus de la fenêtre « Nouveau projet ».
    pub agent_rows: Vec<crate::agents::Row>,
    /// Liste de suggestions ouverte dans les paramètres : (champ, texte).
    pub settings_field: Option<(String, String)>,
    pub export_args: Option<ExportArgs>,
    pub preview: Option<(Project, egui::Vec2, egui::TextureHandle)>,
    pub dialogs: Vec<Dialog>,
    pub toast: Option<(String, Instant)>,
    pub last_change: Instant,
    pub last_saved_rev: u64,
    pub(crate) recovery_rev: u64,
    pub(crate) recovery_path: PathBuf,
    pub recoveries: Vec<PathBuf>,
    /// Onglets, dans l'ordre ; celui affiché (`front`) n'y garde qu'une place vide.
    pub docs: Vec<crate::tabs::Doc>,
    pub front: Option<usize>,
    /// Appels des agents IA.
    pub agents: crate::agents::Agents,
    quitting: bool,
    title_sent: String,
    /// Événements à rejouer dans egui (menu natif quand un champ a le focus).
    inject: Vec<egui::Event>,
    /// Force la barre de menus dans la fenêtre (Windows, Linux, tests).
    pub window_menu: bool,
    pub last_dt: f32,
    #[cfg(target_os = "macos")]
    native: Option<crate::mac::NativeMenu>,
}

impl StoryApp {
    pub fn new(ctx: &Context, args: Vec<PathBuf>, native_menu: bool) -> Self {
        theme::install(ctx);
        let settings = Settings::load();
        i18n::set_ui(settings.ui_lang());
        theme::set_accent(ctx, settings.accent);
        theme::choose(ctx, settings.theme);
        commands::set_custom(&settings.shortcuts);
        let project = Project::default();
        let layout = storycraft_core::layout(&project.setup);
        let mut app = StoryApp {
            layout_setup: project.setup.clone(),
            view: layout.clone(),
            editing: None,
            board_key: None,
            layout,
            project,
            assets: Assets::default(),
            path: None,
            dirty: false,
            open: false,
            rev: 1,
            history: History::default(),
            style: settings.style.clone(),
            text_size: settings.text_size,
            settings,
            tool: Tool::Select,
            sides: 6,
            active: None,
            shot_sel: Vec::new(),
            align_frame: false,
            selection: Vec::new(),
            anchors: Vec::new(),
            drag: None,
            pen: None,
            crop: None,
            field_edit: None,
            text_edit: None,
            clipboard: Vec::new(),
            clipboard_assets: Assets::default(),
            shot_clipboard: None,
            clip: if native_menu { crate::clip::Clip::System } else { crate::clip::Clip::Memory(Default::default()) },
            clip_mark: None,
            paste_count: 0,
            picking: None,
            grid: false,
            grid_size: 220.0,
            schedule: false,
            day_rename: None,
            place_rename: None,
            cache: Default::default(),
            legacy: None,
            grid_reveal: None,
            find: None,
            recording: None,
            keys_query: String::new(),
            updates: Default::default(),
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            fit: true,
            canvas_rect: egui::Rect::NOTHING,
            current_page: 0,
            pages: HashMap::new(),
            zoom_changed: None,
            marquee: None,
            guides: Vec::new(),
            icons: Icons::default(),
            thumbs: HashMap::new(),
            tab: Tab::Properties,
            lower: LowerTab::Presets,
            tab_seen: Tab::Properties,
            lower_seen: LowerTab::Presets,
            show_panels: true,
            dock: crate::docks::builtin("default"),
            spaces: Vec::new(),
            space: Some("default".into()),
            layout_saved: String::new(),
            persist_layout: native_menu,
            dock_size: None,
            preset_query: String::new(),
            preset_cat: None,
            preset_color: 0,
            user_presets: Vec::new(),
            presets: Default::default(),
            templates: Vec::new(),
            user_templates: Vec::new(),
            field_open: None,
            layer_rename: None,
            seq_rename: None,
            recents: Default::default(),
            agent_rows: Vec::new(),
            settings_field: None,
            export_args: None,
            preview: None,
            dialogs: Vec::new(),
            toast: None,
            last_change: Instant::now(),
            last_saved_rev: 1,
            recovery_rev: 1,
            recovery_path: crate::tabs::Doc::blank().recovery_path,
            recoveries: store::recoveries(),
            docs: Vec::new(),
            front: None,
            agents: Default::default(),
            quitting: false,
            title_sent: String::new(),
            inject: Vec::new(),
            window_menu: !native_menu || !cfg!(target_os = "macos"),
            last_dt: 0.0,
            #[cfg(target_os = "macos")]
            native: native_menu.then(|| crate::mac::NativeMenu::new(ctx)),
        };
        if native_menu {
            app.load_layout();
            // La bibliothèque se lit en arrière-plan : des fichiers Illustrator peuvent être longs à convertir.
            app.presets.root = app.settings.presets_dir.clone().unwrap_or_else(store::default_presets_dir);
            app.reload_templates();
        } else {
            app.reload_libraries();
        }
        if let Some(p) = args.first() {
            app.open_path(p);
        }
        app
    }

    pub fn reload_libraries(&mut self) {
        self.reload_presets();
        self.reload_templates();
    }

    fn reload_templates(&mut self) {
        self.user_templates = store::templates();
        self.templates = store::builtin_templates();
        self.templates.extend(self.user_templates.iter().map(|t| t.1.clone()));
    }

    /// Change la langue de l'interface (`None` : celle du système).
    pub fn set_ui_lang(&mut self, lang: Option<Lang>) {
        self.settings.lang = lang;
        let _ = self.settings.save();
        i18n::set_ui(lang.unwrap_or_else(Lang::system));
        self.reload_libraries();
    }

    // --- Historique ------------------------------------------------------------------------------

    pub fn snapshot(&self) -> Snapshot {
        Snapshot { project: Arc::new(self.project.clone()), active: self.active, selection: self.selection.clone() }
    }

    /// Mémorise l'état avant une modification. Deux modifications de même clé n'en font qu'une.
    pub fn checkpoint(&mut self, key: &str) {
        if key.is_empty() || self.history.key != key {
            let s = self.snapshot();
            self.history.undo.push(s);
            if self.history.undo.len() > 200 {
                self.history.undo.remove(0);
            }
        }
        self.history.redo.clear();
        self.history.key = key.into();
    }

    /// À appeler après toute modification du projet.
    pub fn touch(&mut self) {
        self.rev += 1;
        self.dirty = true;
        self.last_change = Instant::now();
    }

    pub fn mutate<R>(&mut self, key: &str, f: impl FnOnce(&mut Project) -> R) -> R {
        self.checkpoint(key);
        let r = f(&mut self.project);
        self.project.fix_sequences();
        self.touch();
        r
    }

    fn restore(&mut self, s: Snapshot) {
        self.project = (*s.project).clone();
        self.active = s.active.filter(|a| self.project.board(*a).is_some());
        self.selection = s.selection;
        self.anchors.clear();
        self.crop = None;
        self.pen = None;
        self.drag = None;
        self.field_edit = None;
        self.text_edit = None;
        self.history.key.clear();
        self.touch();
        self.prune_selection();
    }

    pub fn undo(&mut self) {
        if self.pen.as_mut().is_some_and(|p| p.anchors.len() > 1) {
            self.pen.as_mut().unwrap().anchors.pop();
            return;
        }
        self.end_text_edit();
        if let Some(s) = self.history.undo.pop() {
            let now = self.snapshot();
            self.history.redo.push(now);
            self.restore(s);
        }
    }

    pub fn redo(&mut self) {
        self.end_text_edit();
        if let Some(s) = self.history.redo.pop() {
            let now = self.snapshot();
            self.history.undo.push(now);
            self.restore(s);
        }
    }

    pub fn prune_selection(&mut self) {
        let project = &self.project;
        self.shot_sel.retain(|id| project.shot(*id).is_some());
        if self.active.is_none_or(|a| !self.shot_sel.contains(&a)) {
            self.shot_sel = self.active.into_iter().collect();
        }
        let items = self.active.and_then(|a| self.project.board(a)).map(|s| &s[..]).unwrap_or(&[]);
        self.selection.retain(|id| storycraft_core::find(items, *id).is_some());
        self.anchors.retain(|a| storycraft_core::find(items, a.0).is_some());
    }

    pub fn toast(&mut self, t: impl Into<String>) {
        self.toast = Some((t.into(), Instant::now()));
    }

    pub fn error(&mut self, title: &str, text: impl Into<String>) {
        self.dialogs.push(Dialog::Message { title: title.into(), text: text.into() });
    }

    // --- Fichiers --------------------------------------------------------------------------------

    /// Ouvre `p` dans un nouvel onglet.
    pub fn set_project(&mut self, p: Project, assets: Assets, path: Option<PathBuf>) {
        self.push_tab();
        self.project = p;
        self.assets = assets;
        for (_, u) in &self.user_presets {
            u.restore_images(&mut self.assets);
        }
        self.path = path;
        self.history = History::default();
        self.selection.clear();
        self.anchors.clear();
        self.crop = None;
        self.pen = None;
        self.drag = None;
        self.field_edit = None;
        self.text_edit = None;
        self.active = self.project.shots.first().map(|s| s.id);
        self.shot_sel = self.active.into_iter().collect();
        self.seq_rename = None;
        self.picking = None;
        self.editing = None;
        self.grid = false;
        self.schedule = false;
        self.day_rename = None;
        self.place_rename = None;
        self.cache = Default::default();
        self.legacy = None;
        if let Some(f) = &mut self.find {
            f.at = 0;
        }
        self.pages.clear();
        self.thumbs.clear();
        self.rev += 1;
        self.dirty = false;
        self.last_saved_rev = self.rev;
        self.recovery_rev = self.rev;
        self.open = true;
        self.fit = true;
        self.current_page = 0;
    }

    /// Projet vide ; les champs de `setup` sont dans la langue des nouveaux projets.
    pub fn new_project(&mut self, setup: Setup) {
        let shots = setup.per_page.min(2) as usize;
        self.start_project(Project::create(setup, self.settings.new_lang(), shots));
    }

    pub fn start_project(&mut self, p: Project) {
        let blank = p.title.is_empty() && p.shots.len() <= 2;
        self.set_project(p, Assets::default(), None);
        if !blank {
            self.touch();
        }
    }

    pub fn open_path(&mut self, path: &Path) {
        // Déjà ouvert : son onglet passe devant.
        if let Some(i) = self.tab_of(path) {
            return self.switch_tab(i);
        }
        match store::load(path) {
            Ok((p, mut a)) => {
                let recovered = path.starts_with(store::recovery_dir());
                let legacy = !recovered && !store::adopt_legacy(path, &mut a, self.settings.versions).is_empty();
                self.set_project(p, a, (!recovered).then(|| path.to_path_buf()));
                if recovered {
                    // Le projet récupéré redevient un projet sans nom, à enregistrer.
                    self.touch();
                    let _ = std::fs::remove_file(path);
                    self.recoveries.retain(|r| r != path);
                    self.write_recovery();
                } else {
                    self.settings.push_recent(path);
                    let _ = self.settings.save();
                    self.keep_version(Duration::ZERO);
                    self.legacy = legacy.then(|| path.to_path_buf());
                }
            }
            Err(e) if store::is_newer(&e) => self.dialogs.push(Dialog::Newer(e.trim_start_matches('\u{2060}').to_string())),
            Err(e) => {
                self.settings.recent.retain(|r| r != path || path.exists());
                self.error(tr("Ouverture impossible"), e);
            }
        }
    }

    /// Enregistre ; `false` si l'utilisateur annule ou en cas d'erreur.
    pub fn save(&mut self) -> bool {
        match self.path.clone() {
            Some(p) => self.save_to(&p),
            None => self.save_as(),
        }
    }

    pub fn save_as(&mut self) -> bool {
        let Some(p) = self.dialog().set_file_name(format!("{}.{}", self.file_stem(), store::EXT)).add_filter(tr("Projet StoryCraft"), &[store::EXT]).save_file()
        else {
            return false;
        };
        let p = if p.extension().is_none_or(|e| e != store::EXT) { p.with_extension(store::EXT) } else { p };
        self.save_to(&p)
    }

    pub fn try_save(&mut self, p: &Path) -> Result<(), String> {
        self.finish_edits();
        self.keep_version(past::GAP_SAVE);
        store::save(p, &self.project, &self.assets)?;
        self.forget_legacy(p);
        self.path = Some(p.to_path_buf());
        self.dirty = false;
        self.history.key.clear();
        self.last_saved_rev = self.rev;
        self.settings.push_recent(p);
        self.remember_dir(p);
        self.clear_recovery();
        Ok(())
    }

    /// Ajoute une version à l'historique du projet, écrit avec lui au prochain enregistrement.
    pub fn keep_version(&mut self, gap: Duration) -> bool {
        self.assets.1.keep(&self.project, gap, self.settings.versions)
    }

    /// L'historique de la 0.3 ne s'efface qu'une fois relu dans le fichier enregistré.
    fn forget_legacy(&mut self, saved: &Path) {
        if let Some(p) = self.legacy.take_if(|p| p == saved)
            && store::load(saved).is_ok_and(|x| x.1.1 == self.assets.1)
        {
            store::clear_legacy(&p);
        }
    }

    pub fn save_to(&mut self, p: &Path) -> bool {
        match self.try_save(p) {
            Ok(()) => {
                self.toast(tr("Projet enregistré."));
                true
            }
            Err(e) => {
                self.error(tr("Enregistrement impossible"), e);
                false
            }
        }
    }

    pub fn file_stem(&self) -> String {
        if let Some(s) = self.path.as_ref().and_then(|p| p.file_stem()) {
            return s.to_string_lossy().into_owned();
        }
        let t: String = self.project.title.trim().chars().map(|c| if "/\\:*?\"<>|".contains(c) { '-' } else { c }).collect();
        if t.is_empty() { "storyboard".into() } else { t }
    }

    pub fn dialog(&self) -> rfd::FileDialog {
        self.dialog_in(&[self.path.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf), self.settings.save_dir.clone(), self.settings.last_dir.clone()])
    }

    /// Dialogue d'export : le dossier choisi dans les paramètres passe en premier.
    pub fn dialog_export(&self) -> rfd::FileDialog {
        self.dialog_in(&[self.settings.export_dir.clone(), self.path.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf), self.settings.last_dir.clone()])
    }

    /// Ouvre sur le premier dossier qui existe.
    fn dialog_in(&self, dirs: &[Option<PathBuf>]) -> rfd::FileDialog {
        let d = rfd::FileDialog::new();
        match dirs.iter().flatten().find(|d| d.is_dir()) {
            Some(dir) => d.set_directory(dir),
            None => d,
        }
    }

    pub fn remember_dir(&mut self, p: &Path) {
        self.settings.last_dir = p.parent().map(Path::to_path_buf);
        let _ = self.settings.save();
    }

    /// Termine les saisies en cours pour que le projet soit complet.
    pub fn finish_edits(&mut self) {
        self.end_text_edit();
        self.end_pen(false);
    }

    /// Passe à `after`, après avoir proposé d'enregistrer les modifications.
    pub fn guard(&mut self, after: After) {
        self.finish_edits();
        // Ouvrir ou créer un projet ne ferme rien : il arrive dans un nouvel onglet.
        let opens = matches!(after, After::New(_) | After::Open | After::OpenPath(_) | After::OpenCopy(_));
        if self.open && self.dirty && !opens {
            if self.path.is_some() && self.settings.autosave {
                if !self.save() {
                    return;
                }
            } else {
                if !self.dialogs.iter().any(|d| matches!(d, Dialog::Unsaved(_))) {
                    self.dialogs.push(Dialog::Unsaved(after));
                }
                return;
            }
        }
        self.go(after);
    }

    pub fn go(&mut self, after: After) {
        match after {
            After::New(p) => self.start_project(*p),
            After::Open => {
                if let Some(p) = self.dialog().add_filter(tr("Projet StoryCraft"), &[store::EXT]).pick_file() {
                    self.remember_dir(&p);
                    self.open_path(&p);
                }
            }
            After::OpenPath(p) => self.open_path(&p),
            After::OpenCopy(p) => {
                let a = self.assets.subset(&p.used_assets());
                self.set_project(*p, a, None);
                self.touch();
            }
            After::Close => self.close_front(),
            After::Quit | After::Restart => {
                // Les onglets modifiés sont proposés à l'enregistrement l'un après l'autre.
                // Un onglet abandonné se ferme : s'il faut s'arrêter, il ne reste pas comme enregistré.
                if self.open && self.dirty {
                    self.close_front();
                }
                if let Some(i) = self.dirty_tab() {
                    self.switch_tab(i);
                    return self.guard(after);
                }
                if after == After::Restart
                    && let Some(app) = (self.updates.net.app)()
                {
                    (self.updates.net.relaunch)(&app);
                }
                self.clear_all_recoveries();
                self.dirty = false;
                self.quitting = true;
            }
        }
    }

    pub(crate) fn clear_recovery(&mut self) {
        let _ = std::fs::remove_file(&self.recovery_path);
    }

    fn write_recovery(&mut self) {
        if !self.settings.recovery {
            return;
        }
        if store::save(&self.recovery_path, &self.project, &self.assets).is_ok() {
            self.recovery_rev = self.rev;
        }
    }

    /// Sauvegarde automatique : dans le fichier s'il existe, sinon dans le dossier de récupération.
    pub fn autosave(&mut self) {
        if !self.open || !self.dirty || self.drag.is_some() {
            return;
        }
        match self.path.clone() {
            Some(p) if self.settings.autosave => {
                if self.last_saved_rev != self.rev {
                    self.keep_version(past::GAP_AUTO);
                    match store::save(&p, &self.project, &self.assets) {
                        Ok(()) => {
                            self.last_saved_rev = self.rev;
                            self.dirty = false;
                            self.history.key.clear();
                            self.clear_recovery();
                            self.forget_legacy(&p);
                        }
                        Err(e) => {
                            self.last_saved_rev = self.rev;
                            self.error(tr("Sauvegarde automatique impossible"), e);
                        }
                    }
                }
            }
            _ => {
                if self.recovery_rev != self.rev {
                    self.write_recovery();
                }
            }
        }
    }

    fn autosave_tick(&mut self, ctx: &Context) {
        let pending = self.open && self.dirty;
        if !pending {
            return;
        }
        let since = self.last_change.elapsed();
        let delay = Duration::from_secs(self.settings.autosave_delay.max(1) as u64);
        if since >= delay {
            self.autosave();
        } else {
            ctx.request_repaint_after(delay - since + Duration::from_millis(30));
        }
    }

    // --- Menus et boucle -------------------------------------------------------------------------

    pub fn menu_state(&self) -> MenuState {
        MenuState {
            recent: self.settings.recent.iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect(),
            templates: self.templates.iter().map(|t| t.name.clone()).collect(),
            autosave: self.settings.autosave,
            scale_strokes: self.settings.scale_strokes,
            orientation: self.project.setup.orientation,
            ratio: self.project.setup.ratio,
            per_page: self.project.setup.per_page,
            panels: self.show_panels,
            panes: crate::docks::Pane::PANELS.into_iter().filter(|p| self.show_panels && self.pane_open(*p)).collect(),
            spaces: self.space_names(),
            space: self.active_space(),
            user_spaces: self.spaces.len(),
            editing: self.editing.is_some(),
            perspective: self.settings.perspective,
            snap: self.settings.snap,
            lang: i18n::ui(),
            page: self.project.setup.page,
            status: self.common_status(),
            guides: self.settings.guides,
            ghost: self.settings.ghost,
            grid: self.grid,
            schedule: self.schedule,
            changes: self.settings.show_changes,
            tabs: (0..self.docs.len()).map(|i| self.tab_name(i)).collect(),
            tab: self.front,
            keys: commands::revision(),
        }
    }

    pub fn refresh_layout(&mut self) {
        if self.layout_setup != self.project.setup {
            self.layout = storycraft_core::layout(&self.project.setup);
            self.layout_setup = self.project.setup.clone();
        }
    }

    fn window_title(&self) -> String {
        if !self.open {
            return "StoryCraft".into();
        }
        let name = match &self.path {
            Some(p) => p.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            None if self.project.title.trim().is_empty() => tr("Sans titre").into(),
            None => self.project.title.trim().into(),
        };
        format!("{name}{} - StoryCraft", if self.dirty { " •" } else { "" })
    }

    fn shortcuts(&mut self, ctx: &Context) {
        if !self.dialogs.is_empty() {
            return;
        }
        let typing = ctx.text_edit_focused();
        // Les plus précis d'abord : egui accepte ⇧⌘S pour ⌘S.
        let mut list: Vec<(Cmd, egui::KeyboardShortcut)> = commands::bindable().into_iter().filter_map(|c| commands::shortcut(&c).map(|s| (c, s))).collect();
        list.sort_by_key(|(_, s)| std::cmp::Reverse(s.modifiers.shift as u8 + s.modifiers.alt as u8 + s.modifiers.command as u8));
        for (cmd, sc) in &list {
            let edit_cmd = matches!(
                cmd,
                Cmd::Cut | Cmd::Copy | Cmd::Paste | Cmd::SelectAll | Cmd::Forward | Cmd::Backward | Cmd::ToFront | Cmd::ToBack
            );
            if typing && edit_cmd {
                continue;
            }
            let simple = !commands::works_while_typing(sc);
            // Une touche seule doit l'être vraiment.
            if simple && (typing || !self.open || ctx.input(|i| i.modifiers.shift != sc.modifiers.shift || i.modifiers.alt != sc.modifiers.alt)) {
                continue;
            }
            let mut hit = ctx.input_mut(|i| i.consume_shortcut(sc));
            if *cmd == Cmd::ZoomIn && commands::default_shortcut(cmd).as_ref() == Some(sc) {
                hit |= ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Equals));
            }
            if hit {
                self.run(ctx, cmd.clone());
            }
        }
        if typing {
            return;
        }
        // egui transforme ⌘C, ⌘X et ⌘V en événements.
        let events = ctx.input(|i| i.events.clone());
        for e in events {
            match e {
                egui::Event::Copy => self.run(ctx, Cmd::Copy),
                egui::Event::Cut => self.run(ctx, Cmd::Cut),
                egui::Event::Paste(_) | egui::Event::PasteImage(_) => self.run(ctx, Cmd::Paste),
                egui::Event::Key { key, pressed: true, modifiers, .. } if !modifiers.command && !modifiers.alt && !modifiers.ctrl => {
                    self.plain_key(ctx, key, modifiers.shift);
                }
                _ => {}
            }
        }
    }

    fn plain_key(&mut self, ctx: &Context, key: egui::Key, shift: bool) {
        use egui::Key::*;
        if !self.open {
            return;
        }
        match key {
            Delete | Backspace => {
                if let Some(p) = &mut self.pen {
                    p.anchors.pop();
                    if p.anchors.is_empty() {
                        self.pen = None;
                    }
                } else if (self.grid || self.schedule) && self.selection.is_empty() {
                    self.run(ctx, Cmd::DeleteShot);
                } else {
                    self.run(ctx, Cmd::Delete);
                }
            }
            Escape => {
                if self.picking.is_some() {
                    self.end_picking();
                } else if self.find.is_some() {
                    self.find = None;
                } else if self.pen.is_some() {
                    self.end_pen(false);
                } else if self.crop.is_some() {
                    self.crop = None;
                } else {
                    self.selection.clear();
                    self.anchors.clear();
                }
            }
            Enter => {
                self.end_pen(false);
                self.crop = None;
            }
            ArrowLeft | ArrowRight | ArrowUp | ArrowDown => {
                let d = if shift { 40.0 } else { 4.0 };
                let v = match key {
                    ArrowLeft => (-d, 0.0),
                    ArrowRight => (d, 0.0),
                    ArrowUp => (0.0, -d),
                    _ => (0.0, d),
                };
                self.nudge(v.into());
            }
            _ => {}
        }
    }

    pub fn set_tool(&mut self, t: Tool) {
        if self.tool != t {
            self.finish_edits();
            self.crop = None;
            self.tool = t;
            self.anchors.clear();
        }
    }

    /// Exécute une commande venue du menu natif : un champ de saisie actif la reçoit d'abord.
    #[cfg(target_os = "macos")]
    fn native_command(&mut self, ctx: &Context, cmd: Cmd) {
        // Le menu prend les touches avant la fenêtre des raccourcis.
        if self.recording.is_some() {
            if let Some(s) = commands::shortcut(&cmd) {
                self.record(s);
            }
            return;
        }
        if ctx.text_edit_focused() {
            let key = |key, shift: bool| {
                let modifiers = egui::Modifiers { command: true, mac_cmd: true, shift, ..Default::default() };
                egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
            };
            let e = match cmd {
                Cmd::Copy => Some(egui::Event::Copy),
                Cmd::Cut => Some(egui::Event::Cut),
                Cmd::Paste | Cmd::PasteInPlace => {
                    Some(egui::Event::Paste(arboard::Clipboard::new().and_then(|mut c| c.get_text()).unwrap_or_default()))
                }
                Cmd::SelectAll => Some(key(egui::Key::A, false)),
                Cmd::Forward => Some(key(egui::Key::ArrowUp, false)),
                Cmd::Backward => Some(key(egui::Key::ArrowDown, false)),
                Cmd::ToFront => Some(key(egui::Key::ArrowUp, true)),
                Cmd::ToBack => Some(key(egui::Key::ArrowDown, true)),
                Cmd::Delete => Some(egui::Event::Key {
                    key: egui::Key::Delete,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Default::default(),
                }),
                _ => None,
            };
            if let Some(e) = e {
                self.inject.push(e);
                ctx.request_repaint();
                return;
            }
        }
        if self.dialogs.is_empty() || cmd == Cmd::Quit {
            self.run(ctx, cmd);
        }
    }

    fn dropped_files(&mut self, ctx: &Context) {
        let (files, pos) = ctx.input(|i| (i.raw.dropped_files.clone(), i.pointer.latest_pos()));
        let mut images = Vec::new();
        let mut packs = Vec::new();
        // Lâchés sur l'onglet des presets, les fichiers rejoignent la bibliothèque.
        if self.open && pos.is_some_and(|p| self.presets.rect.contains(p)) && !files.is_empty() {
            let list: Vec<PathBuf> = files.iter().map(|f| f.path().to_path_buf()).collect();
            return self.import_presets(&list);
        }
        for f in files {
            let p = f.path().to_path_buf();
            let ext = p.extension().unwrap_or_default().to_string_lossy().to_lowercase();
            match ext.as_str() {
                store::EXT => self.guard(After::OpenPath(p)),
                "csv" | "tsv" => self.import_csv_path(&p),
                library::PACK => packs.push(p),
                _ => images.push(p),
            }
        }
        if !packs.is_empty() {
            self.import_presets(&packs);
        }
        match images.as_slice() {
            [] => {}
            [one] if self.open => self.import_image_path(one, pos),
            many if self.open => {
                if let Some((shot, _)) = pos.and_then(|p| self.frame_at(p)) {
                    self.activate(Some(shot));
                }
                self.import_images(many);
            }
            _ => {}
        }
    }
}

impl eframe::App for StoryApp {
    fn raw_input_hook(&mut self, _ctx: &Context, raw: &mut egui::RawInput) {
        raw.events.append(&mut self.inject);
    }

    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        theme::background().to_normalized_gamma_f32()
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }

    /// Appelée aussi quand la fenêtre est masquée.
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.answer_agents(ctx);
        self.autosave_tick(ctx);
        self.updates_tick(ctx);
        self.presets_tick(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let t0 = Instant::now();
        theme::sync(&ctx);
        #[cfg(target_os = "macos")]
        {
            for p in crate::mac::take_opened() {
                self.guard(After::OpenPath(p));
            }
            if let Some(mut n) = self.native.take() {
                n.sync(&self.menu_state());
                for c in n.poll() {
                    self.native_command(&ctx, c);
                }
                self.native = Some(n);
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.guard(After::Quit);
        }
        if self.quitting {
            let _ = self.settings.save();
            self.save_layout();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.dropped_files(&ctx);
        self.shortcuts(&ctx);
        self.refresh_layout();
        self.prune_selection();
        // Un geste terminé ferme le regroupement des modifications (sauf la frappe).
        if ctx.input(|i| i.pointer.any_released()) && !self.history.key.starts_with("type:") {
            self.history.key.clear();
        }

        self.top_bar(ui);
        self.tab_bar(ui);
        if self.open {
            self.status_bar(ui);
            self.hint_bar(ui);
            self.toolbar(ui);
            if self.show_panels {
                self.dock_ui(ui);
            } else {
                self.workspace_view(ui);
            }
            self.find_bar(&ctx);
        } else {
            self.home(ui);
        }
        self.show_dialogs(&ctx);
        self.show_toast(&ctx);

        let title = self.window_title();
        if title != self.title_sent {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title_sent = title;
        }
        self.last_dt = t0.elapsed().as_secs_f32();
    }
}
