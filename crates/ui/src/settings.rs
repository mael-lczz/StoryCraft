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
    Defaults,
    Agents,
}

impl Page {
    const ALL: [Page; 3] = [Page::General, Page::Defaults, Page::Agents];
    fn id(self) -> &'static str {
        match self {
            Page::General => "settings-general",
            Page::Defaults => "settings-defaults",
            Page::Agents => "settings-agents",
        }
    }
    fn label(self) -> (&'static str, &'static str) {
        match self {
            Page::General => ("settings", tr("Général")),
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
        self.settings_field = None;
    }

    fn keep_settings(&mut self) {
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
                        ui.painter().rect_filled(r, 5.0, if *page == p { theme::SELECTED } else { theme::HOVER });
                    }
                    let c = if *page == p { theme::ACCENT } else { theme::MUTED };
                    self.icons.paint(ui.painter(), icon, r.left_center() + vec2(16.0, 0.0), 14.0, c);
                    let t = egui::Rect::from_min_max(r.min + vec2(32.0, 0.0), r.max);
                    text_in(ui, t, name, 13.0, theme::TEXT, egui::Align2::LEFT_CENTER);
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, *page == p, name));
                    if resp.clicked() {
                        *page = p;
                        self.open_settings_page(p);
                    }
                }
            });
            column(ui, page.id(), w, h, |ui| match *page {
                Page::General => self.settings_general(ui),
                Page::Defaults => self.settings_defaults(ui),
                Page::Agents => self.settings_agents(ui),
            });
        });
    }

    fn settings_general(&mut self, ui: &mut Ui) {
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
        section(ui, tr("Enregistrement"));
        let mut on = self.settings.autosave;
        if ui.checkbox(&mut on, label(&Cmd::ToggleAutosave)).changed() {
            self.settings.autosave = on;
            self.keep_settings();
        }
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
            if let Some(c) = self.color_well(ui, tr("Fond"), st.fill, true) {
                st.fill = c;
            }
            ui.label(tr("Fond"));
            ui.add_space(14.0);
            if let Some(c) = self.color_well(ui, tr("Trait"), st.stroke, true) {
                st.stroke = c;
            }
            ui.label(tr("Trait"));
            ui.add_space(14.0);
            ui.label(RichText::new(tr("Épaisseur")).color(theme::FAINT));
            ui.add(DragValue::new(&mut st.width).speed(0.2).range(0.0..=200.0).max_decimals(1));
        });
        if st != self.settings.style {
            self.settings.style = st.clone();
            self.style = st;
            self.keep_settings();
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Taille du texte")).color(theme::FAINT));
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
        ui.label(RichText::new(tr("Suggestions, une par ligne")).color(theme::FAINT));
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
                let (t, c) = if r.was { (tr("connecté"), theme::ACCENT) } else { (tr("pas connecté"), theme::FAINT) };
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
                ui.label(RichText::new(e).color(theme::WARN));
            }
        }
        faint(ui, if self.agents_ready() { tr("Canal local ouvert : les agents connectés peuvent agir dans l'app.") } else { tr("Canal local fermé.") });
        faint(ui, tr("StoryCraft n'envoie rien sur le réseau. Un agent connecté peut transmettre le projet à son service d'IA."));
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
