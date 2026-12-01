//! Fenêtre « Paramètres ».

use crate::agents::{Row, rows};
use crate::app::StoryApp;
use crate::commands::{Cmd, label};
use crate::newdoc::column;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{DragValue, RichText, Ui, vec2};
use storycraft_core::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    General,
    Files,
    Presets,
    Keys,
    Defaults,
    Agents,
}

impl Page {
    const ALL: [Page; 6] = [Page::General, Page::Files, Page::Presets, Page::Keys, Page::Defaults, Page::Agents];
    fn id(self) -> &'static str {
        match self {
            Page::General => "settings-general",
            Page::Files => "settings-files",
            Page::Presets => "settings-presets",
            Page::Keys => "settings-keys",
            Page::Defaults => "settings-defaults",
            Page::Agents => "settings-agents",
        }
    }
    fn label(self) -> (&'static str, &'static str) {
        match self {
            Page::General => ("settings", tr("Général")),
            Page::Files => ("save", tr("Enregistrement")),
            Page::Presets => ("library", tr("Presets")),
            Page::Keys => ("sc-keys", tr("Raccourcis clavier")),
            Page::Defaults => ("file-plus", tr("Valeurs par défaut")),
            Page::Agents => ("star", tr("Agents IA (MCP)")),
        }
    }
}

impl StoryApp {
    pub fn settings_dialog(&mut self, page: Page) {
        self.open_settings_page(page);
        self.dialogs.push(Dialog::Settings(page));
    }

    fn open_settings_page(&mut self, page: Page) {
        if page == Page::Agents {
            self.agents_asked();
            self.agent_rows = rows();
        }
        if page == Page::Files {
            self.recoveries = store::recoveries();
        }
        if page == Page::Presets {
            self.reload_presets();
        }
        self.recording = None;
        self.settings_field = None;
    }

    pub fn keep_settings(&mut self) {
        if let Err(e) = self.settings.save() {
            self.error(tr("Enregistrement impossible"), e);
        }
    }

    pub fn settings_body(&mut self, ui: &mut Ui, page: &mut Page) {
        ui.heading(tr("Paramètres"));
        ui.add_space(6.0);
        let h = (ui.ctx().content_rect().height() - 190.0).clamp(260.0, 440.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            let w = ui.available_width() - 190.0;
            column(ui, "settings-pages", 176.0, h, |ui| {
                for p in Page::ALL {
                    let (icon, name) = p.label();
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), egui::Sense::click());
                    if *page == p || resp.hovered() {
                        ui.painter().rect_filled(r, 5.0, if *page == p { theme::selected() } else { theme::hover() });
                    }
                    let c = if *page == p { theme::accent() } else { theme::muted() };
                    self.icons.paint(ui.painter(), icon, r.left_center() + vec2(16.0, 0.0), 14.0, c);
                    let t = egui::Rect::from_min_max(r.min + vec2(32.0, 0.0), r.max);
                    text_in(ui, t, name, 13.0, theme::text(), egui::Align2::LEFT_CENTER);
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, *page == p, name));
                    if resp.clicked() {
                        *page = p;
                        self.open_settings_page(p);
                    }
                }
            });
            column(ui, page.id(), w, h, |ui| match *page {
                Page::General => self.settings_general(ui),
                Page::Files => self.settings_files(ui),
                Page::Presets => self.settings_presets(ui),
                Page::Keys => self.settings_keys(ui),
                Page::Defaults => self.settings_defaults(ui),
                Page::Agents => self.settings_agents(ui),
            });
        });
    }

    fn settings_general(&mut self, ui: &mut Ui) {
        section(ui, tr("Thème"));
        ui.horizontal(|ui| {
            for (t, l) in [(store::Theme::Dark, tr("Sombre")), (store::Theme::Light, tr("Clair")), (store::Theme::System, tr("Comme le système"))] {
                if ui.selectable_label(self.settings.theme == t, l).clicked() && self.settings.theme != t {
                    self.settings.theme = t;
                    theme::choose(ui.ctx(), t);
                    self.keep_settings();
                }
            }
        });
        section(ui, tr("Couleur d'accentuation"));
        ui.horizontal(|ui| {
            let now = self.settings.accent;
            let shown = now.unwrap_or(storycraft_core::Rgba::rgb(0xff, 0x8f, 0x3f));
            let mut new = self.accent_well(ui, shown);
            if ui.add_enabled(now.is_some(), egui::Button::new(tr("Rétablir l'orange"))).clicked() {
                new = Some(None);
            }
            if let Some(c) = new.filter(|c| *c != now) {
                self.settings.accent = c;
                theme::set_accent(ui.ctx(), c);
                self.keep_settings();
            }
        });
        faint(ui, tr("Éclaircie ou assombrie si elle se confond avec le fond."));
        section(ui, tr("Langue de l'interface"));
        let system = tf!("Langue du système ({langue})", langue = Lang::system().name());
        if let Some(l) = optional_lang(ui, "ui-lang", self.settings.lang, &system) {
            self.set_ui_lang(l);
        }
        section(ui, tr("Langue des nouveaux projets"));
        let same = tf!("Comme l'interface ({langue})", langue = i18n::ui().name());
        if let Some(l) = optional_lang(ui, "new-lang", self.settings.project_lang, &same) {
            self.settings.project_lang = l;
            self.settings_field = None;
            self.keep_settings();
        }
        faint(ui, tr("La langue d'un projet règle ses pages et ses champs. Celle du projet ouvert se change dans l'onglet « Page »."));
        divider(ui);
        section(ui, tr("Dessin"));
        let mut on = self.settings.snap;
        if ui.checkbox(&mut on, tr("Magnétisme : bords, centres et objets")).changed() {
            self.settings.snap = on;
            self.keep_settings();
        }
        faint(ui, tr("Cmd (Ctrl) pendant le geste le suspend."));
        let mut on = self.settings.scale_strokes;
        if ui.checkbox(&mut on, tr("Adapter l'épaisseur des traits au redimensionnement")).changed() {
            self.settings.scale_strokes = on;
            self.keep_settings();
        }
        divider(ui);
        self.settings_updates(ui);
    }

    fn settings_updates(&mut self, ui: &mut Ui) {
        section(ui, tr("Mises à jour"));
        let mut on = self.settings.check_updates;
        if ui.checkbox(&mut on, tr("Rechercher une nouvelle version une fois par jour")).changed() {
            self.settings.check_updates = on;
            self.settings.updates_asked = true;
            self.keep_settings();
        }
        faint(ui, tr("Désactivé par défaut. C'est le seul accès au réseau de StoryCraft : il demande à GitHub la dernière version, et la télécharge si tu choisis de l'installer, sans rien transmettre de tes projets ni de toi."));
        ui.horizontal(|ui| {
            let ready = !self.checking();
            if ui.add_enabled(ready, egui::Button::new(tr("Vérifier maintenant"))).clicked() {
                self.check_updates(&ui.ctx().clone(), true);
            }
            faint(ui, &tf!("Version {v}", v = env!("CARGO_PKG_VERSION")));
            if let Some(v) = self.updates.found.clone()
                && ui.button(tf!("Installer {v}…", v = v.version)).clicked()
            {
                self.update_dialog();
            }
        });
    }

    fn settings_files(&mut self, ui: &mut Ui) {
        let before = self.settings.clone();
        section(ui, tr("Sauvegarde automatique"));
        ui.checkbox(&mut self.settings.autosave, label(&Cmd::ToggleAutosave));
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Délai après la dernière modification")).color(theme::faint()));
            ui.add(DragValue::new(&mut self.settings.autosave_delay).range(1..=600).suffix(" s")).on_hover_text(tr("Glisser pour changer, ou cliquer pour taper"));
        });
        divider(ui);
        section(ui, tr("Dossiers par défaut"));
        for export in [false, true] {
            let title = if export { tr("Exporter dans") } else { tr("Enregistrer dans") };
            let dir = if export { self.settings.export_dir.clone() } else { self.settings.save_dir.clone() };
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(110.0, 22.0), egui::Sense::hover());
                text_in(ui, r, title, 13.0, theme::faint(), egui::Align2::LEFT_CENTER);
                let text = dir.as_ref().map_or(tr("Dernier dossier utilisé").to_string(), |d| d.display().to_string());
                let w = ui.available_width() - 150.0;
                let (r, resp) = ui.allocate_exact_size(vec2(w, 22.0), egui::Sense::hover());
                text_in(ui, r, &text, 13.0, theme::text(), egui::Align2::LEFT_CENTER);
                resp.on_hover_text(text);
                let mut new = dir.clone();
                if ui.button(tr("Choisir…")).clicked() {
                    let d = rfd::FileDialog::new();
                    let d = if let Some(p) = dir.as_ref().filter(|p| p.is_dir()) { d.set_directory(p) } else { d };
                    if let Some(p) = d.pick_folder() {
                        new = Some(p);
                    }
                }
                if dir.is_some() && self.icon_button(ui, "x", 12.0, false, tr("Dernier dossier utilisé")).clicked() {
                    new = None;
                }
                if export { self.settings.export_dir = new } else { self.settings.save_dir = new }
            });
        }
        faint(ui, tr("Pour un nouveau projet et pour les exports. Un projet déjà enregistré garde son dossier."));
        divider(ui);
        section(ui, tr("Historique des versions"));
        ui.horizontal(|ui| {
            let mut on = self.settings.versions > 0;
            if ui.checkbox(&mut on, tr("Garder des versions de chaque projet")).changed() {
                self.settings.versions = if on { 40 } else { 0 };
            }
            if on {
                ui.add(DragValue::new(&mut self.settings.versions).range(2..=500));
                ui.label(RichText::new(tr("au plus")).color(theme::faint()));
            }
        });
        faint(ui, tr("Une version est gardée à l'enregistrement, puis toutes les dix minutes de travail. L'historique est dans le fichier du projet ; les images n'y sont qu'une fois."));
        divider(ui);
        section(ui, tr("Récupération"));
        ui.checkbox(&mut self.settings.recovery, tr("Garder une copie des projets jamais enregistrés"));
        let list = self.recoveries.clone();
        if list.is_empty() {
            faint(ui, tr("Aucun projet à récupérer."));
        }
        let mut open = None;
        for p in &list {
            ui.horizontal(|ui| {
                let when = p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map_or(String::new(), crate::home::ago);
                let size = p.metadata().map(|m| m.len()).unwrap_or(0);
                ui.label(format!("{when}  ·  {}", tf!("{n} Ko", n = size.div_ceil(1024))));
                if ui.button(tr("Récupérer")).clicked() {
                    open = Some(p.clone());
                }
                if ui.button(tr("Supprimer")).clicked() {
                    self.dialogs.push(Dialog::Confirm {
                        title: tr("Supprimer cette récupération ?").into(),
                        text: tr("Le projet non enregistré sera définitivement perdu.").into(),
                        ok: tr("Supprimer"),
                        what: ConfirmWhat::DeleteFile(p.clone()),
                    });
                }
            });
        }
        ui.horizontal(|ui| {
            if ui.button(tr("Afficher le dossier")).clicked() {
                let dir = store::recovery_dir();
                let _ = std::fs::create_dir_all(&dir);
                crate::home::open_dir(&dir);
            }
            if list.len() > 1 && ui.button(tr("Tout supprimer…")).clicked() {
                self.dialogs.push(Dialog::Confirm {
                    title: tr("Supprimer toutes les récupérations ?").into(),
                    text: tr("Ces projets non enregistrés seront définitivement perdus.").into(),
                    ok: tr("Supprimer"),
                    what: ConfirmWhat::Recoveries,
                });
            }
        });
        if let Some(p) = open {
            self.guard(After::OpenPath(p));
        }
        if self.settings != before {
            self.keep_settings();
        }
    }

    fn settings_defaults(&mut self, ui: &mut Ui) {
        section(ui, tr("Modèle des nouveaux projets"));
        let cur = self.default_template();
        let mut pick = None;
        egui::ComboBox::from_id_salt("def-template").width(260.0).selected_text(self.templates[cur].name.replace('\u{a0}', " ")).show_ui(ui, |ui| {
            for (i, t) in self.templates.iter().enumerate() {
                if ui.selectable_label(i == cur, t.name.replace('\u{a0}', " ")).clicked() {
                    pick = Some(t.id.clone());
                }
            }
        });
        if let Some(id) = pick {
            self.settings.template = id;
            self.keep_settings();
        }
        section(ui, tr("Style de départ"));
        let mut st = self.settings.style.clone();
        ui.horizontal(|ui| {
            if let Some(c) = self.color_well(ui, tr("Fond"), st.fill, None) {
                st.fill = c;
            }
            ui.label(tr("Fond"));
            ui.add_space(14.0);
            if let Some(c) = self.color_well(ui, tr("Trait"), st.stroke, None) {
                st.stroke = c;
            }
            ui.label(tr("Trait"));
            ui.add_space(14.0);
            ui.label(RichText::new(tr("Épaisseur")).color(theme::faint()));
            ui.add(DragValue::new(&mut st.width).speed(0.2).range(0.0..=200.0).max_decimals(1));
        });
        if st != self.settings.style {
            self.settings.style = st.clone();
            self.style = st;
            self.keep_settings();
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Taille du texte")).color(theme::faint()));
            if ui.add(DragValue::new(&mut self.settings.text_size).range(8.0..=400.0)).changed() {
                self.text_size = self.settings.text_size;
                self.keep_settings();
            }
        });
        divider(ui);
        section(ui, tr("Suggestions des champs"));
        let lang = self.settings.new_lang();
        faint(ui, &tf!("Proposées dans les nouveaux projets en {langue}. Les projets existants ne changent pas.", langue = lang.name().to_lowercase()));
        let base = Setup::new(lang);
        let open = self.settings_field.as_ref().map(|f| f.0.clone());
        let mut choose = None;
        ui.horizontal_wrapped(|ui| {
            for f in base.fields.iter().filter(|f| f.kind == FieldKind::List) {
                if ui.selectable_label(open.as_ref() == Some(&f.id), &f.label).clicked() {
                    choose = Some(f.clone());
                }
            }
        });
        let mine = |app: &Self, id: &str| app.settings.suggestions.get(lang.code()).and_then(|m| m.get(id)).cloned();
        if let Some(f) = choose {
            let list = mine(self, &f.id).unwrap_or(f.options);
            self.settings_field = Some((f.id, list.join("\n")));
        }
        let Some((id, mut text)) = self.settings_field.clone() else {
            faint(ui, tr("Choisis un champ pour voir sa liste."));
            return;
        };
        ui.label(RichText::new(tr("Suggestions, une par ligne")).color(theme::faint()));
        let e = egui::TextEdit::multiline(&mut text).id(egui::Id::unique("settings-options")).desired_rows(7).desired_width(f32::INFINITY).return_key(Some(egui::KeyboardShortcut::new(egui::Modifiers::NONE, egui::Key::Enter)));
        let changed = ui.add(e).changed();
        let original = base.fields.iter().find(|f| f.id == id).map(|f| f.options.clone()).unwrap_or_default();
        if changed {
            let list: Vec<String> = text.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
            let map = self.settings.suggestions.entry(lang.code().into()).or_default();
            if list == original {
                map.remove(&id);
            } else {
                map.insert(id.clone(), list);
            }
            self.settings_field = Some((id.clone(), text));
            self.keep_settings();
        }
        if mine(self, &id).is_some() && ui.button(tr("Rétablir la liste d'origine")).clicked() {
            if let Some(m) = self.settings.suggestions.get_mut(lang.code()) {
                m.remove(&id);
            }
            self.settings_field = Some((id, original.join("\n")));
            self.keep_settings();
        }
    }

    fn settings_agents(&mut self, ui: &mut Ui) {
        ui.label(tr("Claude, Codex et d'autres agents peuvent créer, dessiner et exporter tes storyboards dans StoryCraft. Un agent connecté lit le projet ouvert quand tu le lui demandes."));
        section(ui, tr("Agents installés"));
        let mut list = std::mem::take(&mut self.agent_rows);
        for r in &mut list {
            ui.horizontal(|ui| {
                ui.checkbox(&mut r.on, r.agent.name);
                let (t, c) = if r.was { (tr("connecté"), theme::accent()) } else { (tr("pas connecté"), theme::faint()) };
                ui.label(RichText::new(t).size(11.5).color(c));
            });
        }
        if list.is_empty() {
            faint(ui, tr("Aucun agent connu n'est installé sur cet ordinateur."));
        }
        let changes: Vec<(usize, bool)> = list.iter().enumerate().filter(|(_, r)| r.on != r.was).map(|(i, r)| (i, r.on)).collect();
        ui.add_space(4.0);
        let apply = ui.add_enabled(!changes.is_empty(), egui::Button::new(tr("Appliquer"))).clicked();
        if apply {
            self.connect_agents(&list, &changes);
            list = rows_as_they_are();
        }
        self.agent_rows = list;
        divider(ui);
        section(ui, tr("Autre agent"));
        faint(ui, tr("Pour un agent absent de la liste : à coller dans ses réglages MCP."));
        self.copy_config_button(ui);
        divider(ui);
        section(ui, tr("Connexion"));
        match storycraft_mcp::connect::exe() {
            Ok(p) => faint(ui, &tf!("Application : {chemin}", chemin = p.display())),
            Err(e) => {
                ui.label(RichText::new(e).color(theme::warn()));
            }
        }
        faint(ui, if self.agents_ready() { tr("Canal local ouvert : les agents connectés peuvent agir dans l'app.") } else { tr("Canal local fermé.") });
        faint(ui, tr("StoryCraft n'envoie rien de tes projets sur le réseau. Un agent connecté peut transmettre le projet à son service d'IA."));
    }

    pub fn copy_config_button(&mut self, ui: &mut Ui) {
        if ui.button(tr("Copier la configuration")).clicked() {
            match storycraft_mcp::connect::exe() {
                Ok(exe) => {
                    ui.ctx().copy_text(storycraft_mcp::connect::snippet(&exe));
                    self.toast(tr("Configuration copiée."));
                }
                Err(e) => self.toast(e),
            }
        }
    }

    /// Rang du modèle proposé pour un nouveau projet.
    pub fn default_template(&self) -> usize {
        self.templates.iter().position(|t| t.id == self.settings.template).unwrap_or(0)
    }
}

/// Après un changement, l'état réel de chaque agent.
fn rows_as_they_are() -> Vec<Row> {
    let mut v = rows();
    v.iter_mut().for_each(|r| r.on = r.was);
    v
}

/// Choix d'une langue, ou `none` ; renvoie le nouveau choix.
fn optional_lang(ui: &mut Ui, id: &str, current: Option<Lang>, none: &str) -> Option<Option<Lang>> {
    let mut pick = None;
    egui::ComboBox::from_id_salt(id).width(260.0).selected_text(current.map_or(none, |l| l.name()).to_string()).show_ui(ui, |ui| {
        if ui.selectable_label(current.is_none(), none.to_string()).clicked() {
            pick = Some(None);
        }
        for l in Lang::all() {
            if ui.selectable_label(current == Some(l), l.name()).clicked() {
                pick = Some(Some(l));
            }
        }
    });
    pick.filter(|p| *p != current)
}
