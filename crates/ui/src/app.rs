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

const AUTOSAVE_DELAY: Duration = Duration::from_secs(4);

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
    pub paste_count: u32,

    pub zoom: f32,
    pub pan: egui::Vec2,
    pub fit: bool,
    pub canvas_rect: egui::Rect,
    pub current_page: usize,
    pub layout: Layout,
    layout_setup: Setup,
    pub pages: HashMap<usize, PageCache>,
    pub zoom_changed: Option<Instant>,
    pub marquee: Option<kurbo::Rect>,
    /// Repères de magnétisme du geste en cours.
    pub guides: Vec<crate::snap::Guide>,

    pub icons: Icons,
    pub thumbs: HashMap<String, (Vec<Node>, f64, egui::TextureHandle)>,
    pub tab: Tab,
    pub lower: LowerTab,
    pub show_panels: bool,
    pub show_shots: bool,
    pub preset_query: String,
    pub preset_cat: Option<usize>,
    pub preset_color: usize,
    pub user_presets: Vec<(PathBuf, UserPreset)>,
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
    recovery_rev: u64,
    recovery_path: PathBuf,
    pub recoveries: Vec<PathBuf>,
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
        let project = Project::default();
        let layout = storycraft_core::layout(&project.setup);
        let mut app = StoryApp {
            layout_setup: project.setup.clone(),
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
            paste_count: 0,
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
            show_panels: true,
            show_shots: true,
            preset_query: String::new(),
            preset_cat: None,
            preset_color: 0,
            user_presets: Vec::new(),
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
            recovery_path: store::recovery_dir().join(format!("{}-{}.{}", timestamp(), std::process::id(), store::EXT)),
            recoveries: store::recoveries(),
            agents: Default::default(),
            quitting: false,
            title_sent: String::new(),
            inject: Vec::new(),
            window_menu: !native_menu || !cfg!(target_os = "macos"),
            last_dt: 0.0,
            #[cfg(target_os = "macos")]
            native: native_menu.then(|| crate::mac::NativeMenu::new(ctx)),
        };
        app.reload_libraries();
        if let Some(p) = args.first() {
            app.open_path(p);
        }
        app
    }

    pub fn reload_libraries(&mut self) {
        self.user_presets = store::user_presets();
        for (_, p) in &self.user_presets {
            p.restore_images(&mut self.assets);
        }
        self.user_templates = store::templates();
        self.templates = store::builtin_templates();
        self.templates.extend(self.user_templates.iter().map(|t| t.1.clone()));
        self.thumbs.retain(|k, _| !k.starts_with("user"));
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
        self.active = s.active.filter(|a| self.project.shot(*a).is_some());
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
        let items = self.active.and_then(|a| self.project.shot(a)).map(|s| &s.items[..]).unwrap_or(&[]);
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

    pub fn set_project(&mut self, p: Project, assets: Assets, path: Option<PathBuf>) {
        self.clear_recovery();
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
        match store::load(path) {
            Ok((p, a)) => {
                let recovered = path.starts_with(store::recovery_dir());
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
                }
            }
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
        store::save(p, &self.project, &self.assets)?;
        self.path = Some(p.to_path_buf());
        self.dirty = false;
        self.history.key.clear();
        self.last_saved_rev = self.rev;
        self.settings.push_recent(p);
        self.remember_dir(p);
        self.clear_recovery();
        Ok(())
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
        let d = rfd::FileDialog::new();
        match self.path.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf).or_else(|| self.settings.last_dir.clone()) {
            Some(dir) if dir.is_dir() => d.set_directory(dir),
            _ => d,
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
        if self.open && self.dirty {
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
            After::Home => {
                self.clear_recovery();
                self.dirty = false;
                self.open = false;
                self.path = None;
                self.recoveries = store::recoveries();
                self.recents.refresh();
            }
            After::Quit => {
                self.clear_recovery();
                self.dirty = false;
                self.quitting = true;
            }
        }
    }

    fn clear_recovery(&mut self) {
        let _ = std::fs::remove_file(&self.recovery_path);
    }

    fn write_recovery(&mut self) {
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
                    match store::save(&p, &self.project, &self.assets) {
                        Ok(()) => {
                            self.last_saved_rev = self.rev;
                            self.dirty = false;
                            self.history.key.clear();
                            self.clear_recovery();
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
        if since >= AUTOSAVE_DELAY {
            self.autosave();
        } else {
            ctx.request_repaint_after(AUTOSAVE_DELAY - since + Duration::from_millis(30));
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
            shots: self.show_shots,
            snap: self.settings.snap,
            lang: i18n::ui(),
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
        for cmd in commands::WITH_SHORTCUT {
            let Some(sc) = commands::shortcut(cmd) else { continue };
            let edit_cmd = matches!(
                cmd,
                Cmd::Cut | Cmd::Copy | Cmd::Paste | Cmd::SelectAll | Cmd::Forward | Cmd::Backward | Cmd::ToFront | Cmd::ToBack
            );
            if typing && edit_cmd {
                continue;
            }
            let mut hit = ctx.input_mut(|i| i.consume_shortcut(&sc));
            if *cmd == Cmd::ZoomIn {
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
                egui::Event::Paste(_) => self.run(ctx, Cmd::Paste),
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
                } else {
                    self.run(ctx, Cmd::Delete);
                }
            }
            Escape => {
                if self.pen.is_some() {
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
            _ if !shift => {
                if let Some(t) = Tool::from_key(key) {
                    self.set_tool(t);
                }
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
        for f in files {
            let p = f.path().to_path_buf();
            let ext = p.extension().unwrap_or_default().to_string_lossy().to_lowercase();
            if ext == store::EXT {
                self.guard(After::OpenPath(p));
            } else if self.open {
                self.import_image_path(&p, pos);
            }
        }
    }
}

fn timestamp() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
}

impl eframe::App for StoryApp {
    fn raw_input_hook(&mut self, _ctx: &Context, raw: &mut egui::RawInput) {
        raw.events.append(&mut self.inject);
    }

    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        theme::BACKGROUND.to_normalized_gamma_f32()
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }

    /// Appelée aussi quand la fenêtre est masquée.
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.answer_agents(ctx);
        self.autosave_tick(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let t0 = Instant::now();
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
        if self.open {
            self.status_bar(ui);
            self.hint_bar(ui);
            self.toolbar(ui);
            if self.show_shots {
                self.shots_panel(ui);
            }
            if self.show_panels {
                self.right_dock(ui);
            }
            self.canvas(ui);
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
