//! Interface modulable : panneaux à déplacer, regrouper en onglets, empiler, redimensionner, replier,
//! fermer ou détacher en fenêtre flottante (glissée vers un bord ou un panneau, elle s'y raccroche,
//! avec un aperçu). Espaces de travail enregistrés ; la disposition est gardée d'un lancement à l'autre.

use crate::app::StoryApp;
use crate::state::*;
use crate::theme;
use egui::{Frame, Margin, Rect, ScrollArea, Ui, WidgetText};
use egui_dock::{DockArea, DockState, Node, NodeIndex, SurfaceIndex, TabStyle, TabViewer};
use serde::{Deserialize, Serialize};
use storycraft_core::{store, tf, tr};

/// Ce qu'un onglet montre. `Workspace` est la zone de travail (pages, grille, plan de tournage) : elle
/// reste au centre, sans onglet, et ne se ferme pas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Pane {
    Workspace,
    Properties,
    Shot,
    Page,
    Fields,
    Presets,
    Layers,
    Shots,
    Masters,
}

impl Pane {
    pub const PANELS: [Pane; 8] = [Pane::Shots, Pane::Properties, Pane::Shot, Pane::Page, Pane::Fields, Pane::Presets, Pane::Layers, Pane::Masters];

    pub fn title(self) -> &'static str {
        match self {
            Pane::Workspace => tr("Pages"),
            Pane::Properties => tr("Propriétés"),
            Pane::Shot => tr("Plan"),
            Pane::Page => tr("Page"),
            Pane::Fields => tr("Champs"),
            Pane::Presets => tr("Presets"),
            Pane::Layers => tr("Calques"),
            Pane::Shots => tr("Liste des plans"),
            Pane::Masters => tr("Gabarits"),
        }
    }
    fn of_tab(t: Tab) -> Pane {
        match t {
            Tab::Properties => Pane::Properties,
            Tab::Shot => Pane::Shot,
            Tab::Page => Pane::Page,
            Tab::Fields => Pane::Fields,
        }
    }
    fn of_lower(t: LowerTab) -> Pane {
        match t {
            LowerTab::Presets => Pane::Presets,
            LowerTab::Layers => Pane::Layers,
        }
    }
}

/// Version de la disposition enregistrée : une autre revient à celle par défaut.
const LAYOUT_VERSION: u32 = 1;

/// Espaces de travail fournis : identifiant et nom.
pub const BUILTIN: [(&str, &str); 4] = [("default", "Par défaut##espace"), ("drawing", "Dessin"), ("breakdown", "Découpage"), ("shooting", "Tournage")];

#[derive(Clone, Serialize, Deserialize)]
pub struct UserSpace {
    pub name: String,
    pub dock: DockState<Pane>,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    version: u32,
    current: DockState<Pane>,
    /// Espace choisi : identifiant d'origine, ou « user:Nom ».
    #[serde(default)]
    active: Option<String>,
    #[serde(default)]
    user: Vec<UserSpace>,
}

fn layout_path() -> std::path::PathBuf {
    store::data_dir().join("layout.json")
}

/// Disposition d'un espace de travail fourni. Les largeurs sont celles d'une fenêtre de 1440 points.
pub fn builtin(id: &str) -> DockState<Pane> {
    // Zone des panneaux : 1440 moins la barre d'outils (46).
    let total = 1394.0_f32;
    let (left, right) = (172.0_f32, 306.0_f32);
    let mut d = DockState::new(vec![Pane::Workspace]);
    let t = d.main_surface_mut();
    let (left_tabs, top, bottom, split): (Vec<Pane>, Vec<Pane>, Vec<Pane>, f32) = match id {
        "drawing" => (vec![Pane::Layers], vec![Pane::Properties], vec![Pane::Presets, Pane::Masters], 0.45),
        "breakdown" => (vec![Pane::Shots], vec![Pane::Shot, Pane::Fields, Pane::Page], vec![Pane::Masters], 0.66),
        "shooting" => (vec![Pane::Shots], vec![Pane::Shot], vec![Pane::Page, Pane::Fields], 0.62),
        _ => (vec![Pane::Shots], vec![Pane::Properties, Pane::Shot, Pane::Page, Pane::Fields], vec![Pane::Presets, Pane::Layers, Pane::Masters], 0.5),
    };
    let left = if id == "breakdown" { 236.0 } else { left };
    // La part donnée est celle de l'enfant de gauche (ou du haut).
    let [ws, _] = t.split_left(NodeIndex::root(), left / total, left_tabs);
    let [_, r] = t.split_right(ws, 1.0 - right / (total - left), top);
    t.split_below(r, split, bottom);
    d
}

/// Copie à écrire : le JSON ne sait pas écrire l'infini des zones pas encore mesurées.
pub fn clean(d: &DockState<Pane>) -> DockState<Pane> {
    let mut d = d.clone();
    let fix = |r: &mut Rect| {
        if !(r.min.x.is_finite() && r.min.y.is_finite() && r.max.x.is_finite() && r.max.y.is_finite()) {
            *r = Rect::ZERO;
        }
    };
    for (_, n) in d.iter_all_nodes_mut() {
        match n {
            Node::Leaf(l) => {
                fix(&mut l.rect);
                fix(&mut l.viewport);
            }
            Node::Vertical(s) | Node::Horizontal(s) => fix(&mut s.rect),
            Node::Empty => {}
        }
    }
    d
}

/// Une disposition est utilisable : une seule zone de travail, sur la fenêtre principale, et chaque
/// panneau une fois au plus.
fn valid(d: &DockState<Pane>) -> bool {
    let tabs: Vec<Pane> = d.iter_all_tabs().map(|(_, t)| *t).collect();
    let mut seen = std::collections::HashSet::new();
    let unique = tabs.iter().all(|t| seen.insert(*t));
    let ws = d.find_tab(&Pane::Workspace).is_some_and(|p| p.surface == SurfaceIndex::main());
    unique && ws && d.iter_surfaces().count() < 32
}

impl StoryApp {
    // --- Disposition enregistrée -----------------------------------------------------------------

    /// Relit la disposition et les espaces de travail ; une disposition abîmée revient à celle par défaut.
    pub fn load_layout(&mut self) {
        let saved: Option<Saved> = std::fs::read(layout_path()).ok().and_then(|b| serde_json::from_slice(&b).ok());
        match saved.filter(|s| s.version == LAYOUT_VERSION) {
            Some(s) => {
                self.dock = if valid(&s.current) { s.current } else { builtin("default") };
                self.spaces = s.user.into_iter().filter(|u| valid(&u.dock) && !u.name.trim().is_empty()).collect();
                self.space = s.active.filter(|a| self.space_index(a).is_some());
            }
            None => {
                self.dock = builtin("default");
                self.space = Some("default".into());
            }
        }
        self.layout_saved = self.layout_json();
    }

    fn layout_json(&self) -> String {
        let user = self.spaces.iter().map(|u| UserSpace { name: u.name.clone(), dock: clean(&u.dock) }).collect();
        let s = Saved { version: LAYOUT_VERSION, current: clean(&self.dock), active: self.space.clone(), user };
        serde_json::to_string(&s).unwrap_or_default()
    }

    /// Écrit la disposition si elle a changé.
    pub fn save_layout(&mut self) {
        if !self.persist_layout {
            return;
        }
        let json = self.layout_json();
        if json != self.layout_saved && store::write_atomic(&layout_path(), json.as_bytes()).is_ok() {
            self.layout_saved = json;
        }
    }

    // --- Espaces de travail ----------------------------------------------------------------------

    /// Noms de tous les espaces, fournis d'abord.
    pub fn space_names(&self) -> Vec<String> {
        BUILTIN.iter().map(|b| tr(b.1).to_string()).chain(self.spaces.iter().map(|s| s.name.clone())).collect()
    }
    fn space_id(&self, k: usize) -> Option<String> {
        match BUILTIN.get(k) {
            Some(b) => Some(b.0.into()),
            None => self.spaces.get(k - BUILTIN.len()).map(|s| format!("user:{}", s.name)),
        }
    }
    fn space_index(&self, id: &str) -> Option<usize> {
        match id.strip_prefix("user:") {
            Some(n) => self.spaces.iter().position(|s| s.name == n).map(|i| i + BUILTIN.len()),
            None => BUILTIN.iter().position(|b| b.0 == id),
        }
    }
    pub fn active_space(&self) -> Option<usize> {
        self.space.as_deref().and_then(|s| self.space_index(s))
    }
    fn space_dock(&self, k: usize) -> Option<DockState<Pane>> {
        match BUILTIN.get(k) {
            Some(b) => Some(builtin(b.0)),
            None => self.spaces.get(k - BUILTIN.len()).map(|s| s.dock.clone()),
        }
    }

    /// Choisit un espace de travail.
    pub fn choose_space(&mut self, k: usize) {
        let (Some(d), Some(id)) = (self.space_dock(k), self.space_id(k)) else { return };
        self.dock = d;
        self.space = Some(id);
        self.show_panels = true;
        self.dock_size = None;
        self.save_layout();
    }

    /// Rétablit l'espace choisi tel qu'il a été enregistré.
    pub fn reset_space(&mut self) {
        let k = self.active_space().unwrap_or(0);
        self.choose_space(k);
        self.toast(tf!("Espace « {nom} » rétabli.", nom = self.space_names()[k]));
    }

    pub fn save_workspace(&mut self, name: String) {
        let name = name.trim().to_string();
        if name.is_empty() {
            return;
        }
        match self.spaces.iter_mut().find(|s| s.name == name) {
            Some(s) => s.dock = self.dock.clone(),
            None => self.spaces.push(UserSpace { name: name.clone(), dock: self.dock.clone() }),
        }
        self.space = Some(format!("user:{name}"));
        self.save_layout();
        self.toast(tf!("Espace de travail « {nom} » enregistré.", nom = name));
    }

    pub fn rename_workspace(&mut self, k: usize, name: String) {
        let name = name.trim().to_string();
        let Some(i) = k.checked_sub(BUILTIN.len()) else { return };
        if name.is_empty() || self.spaces.iter().enumerate().any(|(j, s)| j != i && s.name == name) {
            return;
        }
        if let Some(s) = self.spaces.get_mut(i) {
            s.name = name.clone();
            self.space = Some(format!("user:{name}"));
            self.save_layout();
        }
    }

    pub fn delete_workspace(&mut self, k: usize) {
        let Some(i) = k.checked_sub(BUILTIN.len()).filter(|i| *i < self.spaces.len()) else { return };
        let s = self.spaces.remove(i);
        if self.space.as_deref() == Some(&format!("user:{}", s.name)) {
            self.space = None;
        }
        self.save_layout();
        self.toast(tf!("Espace de travail « {nom} » supprimé.", nom = s.name));
    }

    // --- Panneaux --------------------------------------------------------------------------------

    pub fn pane_open(&self, p: Pane) -> bool {
        self.dock.find_tab(&p).is_some()
    }

    /// Ouvre un panneau fermé (à sa place habituelle) et le montre.
    pub fn show_pane(&mut self, p: Pane) {
        self.show_panels = true;
        if self.dock.find_tab(&p).is_none() {
            let ws = self.dock.main_surface().find_tab(&Pane::Workspace).map(|x| x.0).unwrap_or(NodeIndex::root());
            let other = self.dock.main_surface().iter().enumerate().find_map(|(i, n)| {
                let tabs = n.tabs()?;
                (!tabs.contains(&Pane::Workspace) && !tabs.is_empty() && (p == Pane::Shots) == tabs.contains(&Pane::Shots)).then_some(NodeIndex(i))
            });
            let t = self.dock.main_surface_mut();
            match other {
                Some(n) => {
                    if let Node::Leaf(l) = &mut t[n] {
                        l.tabs.push(p);
                    }
                }
                None if p == Pane::Shots => {
                    t.split_left(ws, 0.14, vec![p]);
                }
                None => {
                    t.split_right(ws, 0.78, vec![p]);
                }
            }
        }
        if let Some(path) = self.dock.find_tab(&p) {
            let _ = self.dock.set_active_tab(path);
        }
    }

    pub fn close_pane(&mut self, p: Pane) {
        if p != Pane::Workspace
            && let Some(path) = self.dock.find_tab(&p)
        {
            self.dock.remove_tab(path);
        }
    }

    pub fn toggle_pane(&mut self, p: Pane) {
        if self.pane_open(p) && self.show_panels { self.close_pane(p) } else { self.show_pane(p) }
        self.save_layout();
    }

    /// Onglet actif de la pile qui contient `p`.
    fn active_in(&self, p: Pane) -> Option<Pane> {
        let path = self.dock.find_tab(&p)?;
        let leaf = self.dock.leaf(path.node_path()).ok()?;
        leaf.tabs.get(leaf.active.0).copied()
    }

    /// Les demandes de `tab` et `lower` (tests, commandes) montrent leur panneau ; l'onglet choisi à la
    /// souris s'y reflète ensuite.
    fn sync_tabs(&mut self, before: bool) {
        if before {
            if self.tab != self.tab_seen {
                self.show_pane(Pane::of_tab(self.tab));
            }
            if self.lower != self.lower_seen {
                self.show_pane(Pane::of_lower(self.lower));
            }
        } else {
            let upper = [Tab::Properties, Tab::Shot, Tab::Page, Tab::Fields];
            if let Some(t) = upper.into_iter().find(|t| self.active_in(Pane::of_tab(*t)) == Some(Pane::of_tab(*t)) && self.active_in(Pane::of_tab(self.tab)) != Some(Pane::of_tab(self.tab))) {
                self.tab = t;
            }
            for t in [LowerTab::Presets, LowerTab::Layers] {
                if self.active_in(Pane::of_lower(t)) == Some(Pane::of_lower(t)) && self.active_in(Pane::of_lower(self.lower)) != Some(Pane::of_lower(self.lower)) {
                    self.lower = t;
                }
            }
        }
        (self.tab_seen, self.lower_seen) = (self.tab, self.lower);
    }

    /// Garde la largeur (ou la hauteur) des colonnes de panneaux quand la fenêtre change de taille :
    /// seule la zone de travail grandit.
    fn keep_sizes(&mut self, now: Rect) {
        let Some(before) = self.dock_size.replace(now) else { return };
        let (dw, dh) = (now.width() - before.width(), now.height() - before.height());
        if dw.abs() < 0.5 && dh.abs() < 0.5 {
            return;
        }
        let t = self.dock.main_surface_mut();
        let Some((leaf, _)) = t.find_tab(&Pane::Workspace) else { return };
        let mut child = leaf;
        while let Some(parent) = child.parent() {
            let ws_left = child.is_left();
            let horizontal = t[parent].is_horizontal();
            if let Node::Horizontal(s) | Node::Vertical(s) = &mut t[parent] {
                let (len, d) = if horizontal { (s.rect.width(), dw) } else { (s.rect.height(), dh) };
                if len > 1.0 {
                    let first = len * s.fraction;
                    let new = len + d;
                    let f = if ws_left { (first + d) / new } else { first / new };
                    s.fraction = f.clamp(0.05, 0.95);
                }
            }
            child = parent;
        }
    }

    /// La zone de travail reste seule au centre : ce qui y est déposé va à côté, à droite.
    fn normalize_dock(&mut self) {
        if !valid(&self.dock) {
            self.dock = builtin("default");
            return;
        }
        let t = self.dock.main_surface_mut();
        let Some((ws, _)) = t.find_tab(&Pane::Workspace) else { return };
        let mut extra = Vec::new();
        if let Node::Leaf(l) = &mut t[ws] {
            if l.tabs.len() > 1 {
                extra = l.tabs.iter().copied().filter(|p| *p != Pane::Workspace).collect();
                l.tabs = vec![Pane::Workspace];
                l.active = egui_dock::TabIndex(0);
            }
            l.tab_bar_hidden = true;
        }
        if !extra.is_empty() {
            t.split_right(ws, 0.78, extra);
        }
        for (_, n) in self.dock.iter_all_nodes_mut() {
            if let Node::Leaf(l) = n
                && !l.tabs.contains(&Pane::Workspace)
            {
                l.tab_bar_hidden = false;
            }
        }
    }

    fn dock_style(&self, ui: &Ui) -> egui_dock::Style {
        let mut s = egui_dock::Style::from_egui(ui.style());
        s.dock_area_padding = None;
        s.main_surface_border_stroke = egui::Stroke::NONE;
        s.separator.width = 1.0;
        s.separator.extra = 6.0;
        s.separator.color_idle = theme::border();
        s.separator.color_hovered = theme::accent();
        s.separator.color_dragged = theme::accent();
        s.tab_bar.bg_fill = theme::panel();
        s.tab_bar.height = 26.0;
        s.tab_bar.hline_color = theme::divider();
        s.tab.tab_body.bg_fill = theme::panel();
        s.tab.tab_body.inner_margin = Margin::symmetric(10, 6);
        s.tab.tab_body.stroke = egui::Stroke::NONE;
        s.tab.hline_below_active_tab_name = false;
        s.tab.active.bg_fill = theme::control();
        s.tab.active.text_color = theme::text();
        s.tab.focused.bg_fill = theme::control();
        s.tab.focused.text_color = theme::text();
        s.tab.inactive.bg_fill = theme::panel();
        s.tab.inactive.text_color = theme::faint();
        s.tab.hovered.bg_fill = theme::hover();
        s.tab.hovered.text_color = theme::text();
        s.buttons.show_tab_bar_size = 0.0;
        s.overlay.selection_color = theme::accent().gamma_multiply(0.35);
        s.overlay.button_color = theme::control();
        s.overlay.button_border_stroke = egui::Stroke::new(1.0, theme::accent());
        s
    }

    fn translations() -> egui_dock::Translations {
        let mut t = egui_dock::Translations::english();
        t.tab_context_menu.close_button = tr("Fermer").into();
        t.tab_context_menu.eject_button = tr("Détacher en fenêtre").into();
        t.tab_context_menu.hide_tab_bar_button = tr("Masquer les onglets").into();
        t.tab_context_menu.show_tab_bar_button = tr("Afficher les onglets").into();
        t.leaf.close_button_disabled_tooltip = tr("Cette pile contient la zone de travail, qui ne se ferme pas.").into();
        t.leaf.close_all_button = tr("Fermer la pile").into();
        t.leaf.minimize_button = tr("Replier").into();
        t.leaf.close_all_button_menu_hint = tr("Clic droit pour fermer la pile.").into();
        t.leaf.close_all_button_modifier_hint = tr("Maintiens Maj pour fermer la pile.").into();
        t.leaf.close_all_button_modifier_menu_hint = tr("Maintiens Maj ou clic droit pour fermer la pile.").into();
        t.leaf.close_all_button_disabled_tooltip = tr("Cette pile contient la zone de travail, qui ne se ferme pas.").into();
        t.leaf.minimize_button_menu_hint = tr("Clic droit pour replier.").into();
        t.leaf.minimize_button_modifier_hint = tr("Maintiens Maj pour replier.").into();
        t.leaf.minimize_button_modifier_menu_hint = tr("Maintiens Maj ou clic droit pour replier.").into();
        t
    }

    /// Panneaux et zone de travail.
    pub fn dock_ui(&mut self, ui: &mut Ui) {
        self.sync_tabs(true);
        self.presets.rect = egui::Rect::NOTHING;
        let area = ui.available_rect_before_wrap();
        self.keep_sizes(area);
        self.normalize_dock();
        let style = self.dock_style(ui);
        let mut dock = std::mem::replace(&mut self.dock, DockState::new(Vec::new()));
        dock.translations = Self::translations();
        egui::CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
            DockArea::new(&mut dock)
                .id(egui::Id::unique("dock"))
                .style(style)
                .show_close_buttons(false)
                .show_leaf_close_all_buttons(false)
                .show_leaf_collapse_buttons(true)
                .hidable_tab_bars(true)
                .tab_context_menus(true)
                .window_bounds(area)
                .show_inside(ui, &mut Viewer { app: self });
        });
        self.dock = dock;
        self.normalize_dock();
        self.sync_tabs(false);
        if ui.input(|i| i.pointer.any_released()) {
            self.save_layout();
        }
    }

    /// Zone de travail : plan de tournage, grille ou pages.
    pub fn workspace_view(&mut self, ui: &mut Ui) {
        if self.schedule {
            self.schedule_view(ui);
        } else if self.grid {
            self.grid_view(ui);
        } else {
            self.canvas(ui);
        }
    }

    fn pane_ui(&mut self, ui: &mut Ui, p: Pane) {
        match p {
            Pane::Workspace => self.workspace_view(ui),
            Pane::Properties | Pane::Shot | Pane::Page | Pane::Fields => {
                ScrollArea::vertical().id_salt(("pane", p as u8)).auto_shrink(false).show(ui, |ui| {
                    ui.set_width(ui.available_width() - 4.0);
                    match p {
                        Pane::Properties => self.properties(ui),
                        Pane::Shot => self.shot_panel(ui),
                        Pane::Page => self.page_panel(ui),
                        _ => self.fields_panel(ui),
                    }
                    ui.add_space(10.0);
                });
            }
            Pane::Presets => self.presets_panel(ui),
            Pane::Layers => self.layers_panel(ui),
            Pane::Shots => self.shots_list(ui),
            Pane::Masters => self.masters_panel(ui),
        }
    }
}

struct Viewer<'a> {
    app: &'a mut StoryApp,
}

impl TabViewer for Viewer<'_> {
    type Tab = Pane;

    fn id(&mut self, tab: &mut Pane) -> egui::Id {
        egui::Id::unique(("pane", *tab as u8))
    }
    fn title(&mut self, tab: &mut Pane) -> WidgetText {
        tab.title().into()
    }
    fn ui(&mut self, ui: &mut Ui, tab: &mut Pane) {
        self.app.pane_ui(ui, *tab);
    }
    fn is_closeable(&self, tab: &Pane) -> bool {
        *tab != Pane::Workspace
    }
    fn allowed_in_windows(&self, tab: &mut Pane) -> bool {
        *tab != Pane::Workspace
    }
    fn clear_background(&self, tab: &Pane) -> bool {
        *tab != Pane::Workspace
    }
    fn scroll_bars(&self, _tab: &Pane) -> [bool; 2] {
        [false, false]
    }
    fn tab_style_override(&self, tab: &Pane, global: &TabStyle) -> Option<TabStyle> {
        (*tab == Pane::Workspace).then(|| {
            let mut s = global.clone();
            s.tab_body.inner_margin = Margin::ZERO;
            s.tab_body.bg_fill = theme::canvas();
            s.tab_body.hidden_tab_bar_drag_height = Some(0.0);
            s
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn espaces_fournis_valides() {
        for (id, _) in BUILTIN {
            let d = builtin(id);
            assert!(valid(&d), "{id}");
            let json = serde_json::to_string(&clean(&d)).unwrap();
            let back: DockState<Pane> = serde_json::from_str(&json).unwrap();
            assert!(valid(&back), "{id} relu");
        }
        // Une disposition sans zone de travail, ou avec un panneau en double, est refusée.
        assert!(!valid(&DockState::new(vec![Pane::Properties])));
        assert!(!valid(&DockState::new(vec![Pane::Workspace, Pane::Layers, Pane::Layers])));
    }
}
