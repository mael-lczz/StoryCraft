//! Commandes, libellés, raccourcis et arbre des menus (partagé par le menu natif et la fenêtre).

use crate::state::Tool;
use egui::{Key, KeyboardShortcut, Modifiers};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use storycraft_core::store::Guides;
use storycraft_core::{Lang, Orientation, PER_PAGE, PageFormat, Ratio, Status, tn, tr};

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    New,
    Open,
    OpenRecent(usize),
    ClearRecent,
    Close,
    Save,
    SaveAs,
    ToggleAutosave,
    ImportImage,
    ImportImages,
    ImportCsv,
    ImportShots,
    ImportPresets,
    PresetsFolder,
    Versions,
    SaveVersion,
    Export,
    Settings,
    Quit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    PasteInPlace,
    Duplicate,
    Delete,
    SelectAll,
    Deselect,
    Find,
    Group,
    Ungroup,
    ToFront,
    Forward,
    Backward,
    ToBack,
    FlipH,
    FlipV,
    Rotate90,
    RotateMinus90,
    Crop,
    FillFrame,
    FitFrame,
    ToggleScaleStrokes,
    /// Bord ou centre : `u`, `v` de 0 à 1 sur l'axe à aligner.
    Align(Option<f64>, Option<f64>),
    /// `true` : horizontalement.
    Distribute(bool),
    SavePreset,
    AddShot,
    DuplicateShot,
    DeleteShot,
    ShotUp,
    ShotDown,
    SelectAllShots,
    NewSequence,
    DissolveSequence,
    AutoNumber,
    CopyShots,
    PasteShots,
    Status(Status),
    PageFormat(PageFormat),
    Orientation(Orientation),
    Ratio(usize),
    CustomRatio,
    PerPage(u8),
    Template(usize),
    SaveTemplate,
    Fields,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    Zoom100,
    PrevPage,
    NextPage,
    ToggleSnap,
    Guide(Guide),
    ToggleGhost,
    ToggleGrid,
    ToggleSchedule,
    ToggleChanges,
    Check,
    Revisions,
    SaveClean,
    TogglePanels,
    ToggleShots,
    /// Panneau à ouvrir ou fermer.
    Pane(crate::docks::Pane),
    /// Espace de travail (fournis d'abord).
    Workspace(usize),
    SaveWorkspace,
    RenameWorkspace,
    DeleteWorkspace,
    ResetWorkspace,
    NextTab,
    PrevTab,
    /// Onglet à afficher.
    GoTab(usize),
    /// Plan au sol de la séquence du plan actif.
    FloorPlan,
    /// Retour aux pages depuis un gabarit ou un plan au sol.
    LeaveBoard,
    NewMaster,
    TogglePerspective,
    Tool(Tool),
    CheckUpdates,
    Shortcuts,
    Agents,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Guide {
    Thirds,
    Center,
    Safe,
    Vertical,
}

impl Guide {
    pub const ALL: [Guide; 4] = [Guide::Thirds, Guide::Center, Guide::Safe, Guide::Vertical];
    pub fn of(self, g: &mut Guides) -> &mut bool {
        match self {
            Guide::Thirds => &mut g.thirds,
            Guide::Center => &mut g.center,
            Guide::Safe => &mut g.safe,
            Guide::Vertical => &mut g.vertical,
        }
    }
    pub fn on(self, mut g: Guides) -> bool {
        *self.of(&mut g)
    }
}

pub enum Entry {
    Item { label: String, cmd: Cmd, checked: Option<bool> },
    Sub(String, Vec<Entry>),
    Sep,
}

const CMD: Modifiers = Modifiers::COMMAND;
const CMD_SHIFT: Modifiers = Modifiers { alt: false, ctrl: false, shift: true, mac_cmd: false, command: true };
const CMD_ALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: true };

thread_local! {
    /// Raccourcis modifiés par l'utilisateur (fil de l'interface).
    static CUSTOM: RefCell<HashMap<String, Option<KeyboardShortcut>>> = RefCell::default();
    static REVISION: Cell<u64> = const { Cell::new(0) };
}

/// Nom stable d'une commande dans les réglages.
pub fn id(cmd: &Cmd) -> String {
    format!("{cmd:?}")
}

pub fn set_custom(list: &BTreeMap<String, String>) {
    CUSTOM.with_borrow_mut(|c| *c = list.iter().map(|(k, v)| (k.clone(), read_shortcut(v))).collect());
    REVISION.set(REVISION.get() + 1);
}

/// « Cmd+Shift+S ».
pub fn write_shortcut(s: &KeyboardShortcut) -> String {
    let m = s.modifiers;
    format!("{}{}{}{}", if m.command { "Cmd+" } else { "" }, if m.alt { "Alt+" } else { "" }, if m.shift { "Shift+" } else { "" }, s.logical_key.name())
}

pub fn read_shortcut(t: &str) -> Option<KeyboardShortcut> {
    let mut m = Modifiers::NONE;
    let mut rest = t;
    loop {
        rest = if let Some(r) = rest.strip_prefix("Cmd+") {
            m.command = true;
            r
        } else if let Some(r) = rest.strip_prefix("Alt+") {
            m.alt = true;
            r
        } else if let Some(r) = rest.strip_prefix("Shift+") {
            m.shift = true;
            r
        } else {
            return Key::from_name(rest).map(|k| KeyboardShortcut::new(m, k));
        };
    }
}

/// Touches que l'interface garde pour elle.
pub fn reserved(s: &KeyboardShortcut) -> bool {
    use Key::*;
    let plain = !s.modifiers.command && !s.modifiers.alt;
    let k = s.logical_key;
    plain && matches!(k, Escape | Enter | Tab | Space | Delete | Backspace | ArrowUp | ArrowDown | ArrowLeft | ArrowRight)
        || s.modifiers.command && !s.modifiers.alt && (matches!(k, C | X) || k == V && !s.modifiers.shift)
        || s.modifiers.command && matches!(k, Enter | Tab | Escape | Space)
}

/// Utilisable pendant la saisie d'un texte.
pub fn works_while_typing(s: &KeyboardShortcut) -> bool {
    s.modifiers.command || matches!(s.logical_key.name().strip_prefix('F'), Some(n) if n.parse::<u8>().is_ok())
}

/// Raccourci en vigueur.
pub fn shortcut(cmd: &Cmd) -> Option<KeyboardShortcut> {
    CUSTOM.with_borrow(|c| if c.is_empty() { None } else { c.get(&id(cmd)).copied() }).unwrap_or_else(|| default_shortcut(cmd))
}

/// Commande, autre que `but`, qui utilise ce raccourci.
pub fn owner(s: &KeyboardShortcut, but: &Cmd) -> Option<Cmd> {
    bindable().into_iter().find(|c| c != but && shortcut(c).as_ref() == Some(s))
}

/// Raccourcis de la suite. Les raccourcis de calque utilisent les flèches : les crochets sont
/// inaccessibles avec ⌘ sur un clavier AZERTY.
pub fn default_shortcut(cmd: &Cmd) -> Option<KeyboardShortcut> {
    let (m, k) = match cmd {
        Cmd::New => (CMD, Key::N),
        Cmd::Open => (CMD, Key::O),
        Cmd::Close => (CMD, Key::W),
        Cmd::Save => (CMD, Key::S),
        Cmd::SaveAs => (CMD_SHIFT, Key::S),
        Cmd::ImportImage => (CMD_SHIFT, Key::P),
        Cmd::Export => (CMD, Key::E),
        Cmd::Settings => (CMD, Key::Comma),
        Cmd::Quit => (CMD, Key::Q),
        Cmd::Undo => (CMD, Key::Z),
        Cmd::Redo => (CMD_SHIFT, Key::Z),
        Cmd::Cut => (CMD, Key::X),
        Cmd::Copy => (CMD, Key::C),
        Cmd::Paste => (CMD, Key::V),
        Cmd::PasteInPlace => (CMD_SHIFT, Key::V),
        Cmd::Duplicate => (CMD, Key::D),
        Cmd::SelectAll => (CMD, Key::A),
        Cmd::Deselect => (CMD_SHIFT, Key::A),
        Cmd::Group => (CMD, Key::G),
        Cmd::Ungroup => (CMD_SHIFT, Key::G),
        Cmd::ToFront => (CMD_SHIFT, Key::ArrowUp),
        Cmd::Forward => (CMD, Key::ArrowUp),
        Cmd::Backward => (CMD, Key::ArrowDown),
        Cmd::ToBack => (CMD_SHIFT, Key::ArrowDown),
        Cmd::FlipH => (CMD_ALT, Key::H),
        Cmd::FlipV => (CMD_ALT, Key::V),
        Cmd::Rotate90 => (CMD, Key::R),
        Cmd::RotateMinus90 => (CMD_SHIFT, Key::R),
        Cmd::SavePreset => (CMD_ALT, Key::S),
        Cmd::AddShot => (CMD_SHIFT, Key::N),
        Cmd::DuplicateShot => (CMD_SHIFT, Key::D),
        Cmd::NewSequence => (CMD_ALT, Key::N),
        Cmd::ToggleSnap => (CMD_SHIFT, Key::M),
        Cmd::ZoomIn => (CMD, Key::Plus),
        Cmd::ZoomOut => (CMD, Key::Minus),
        Cmd::ZoomFit => (CMD, Key::Num0),
        Cmd::Zoom100 => (CMD, Key::Num1),
        Cmd::PrevPage => (CMD_ALT, Key::ArrowUp),
        Cmd::NextPage => (CMD_ALT, Key::ArrowDown),
        Cmd::NextTab => (CMD_ALT, Key::ArrowRight),
        Cmd::PrevTab => (CMD_ALT, Key::ArrowLeft),
        Cmd::Find => (CMD, Key::F),
        Cmd::CopyShots => (CMD, Key::K),
        Cmd::PasteShots => (CMD_SHIFT, Key::K),
        Cmd::ImportImages => (CMD_ALT, Key::I),
        Cmd::ToggleGrid => (CMD_ALT, Key::G),
        Cmd::ToggleSchedule => (CMD_ALT, Key::P),
        Cmd::ToggleGhost => (CMD_ALT, Key::F),
        Cmd::Guide(Guide::Thirds) => (CMD_ALT, Key::T),
        Cmd::Workspace(k @ 0..=3) => (CMD_ALT, [Key::Num1, Key::Num2, Key::Num3, Key::Num4][*k]),
        Cmd::FloorPlan => (CMD_ALT, Key::B),
        Cmd::TogglePerspective => (CMD_ALT, Key::R),
        Cmd::Tool(t) => (Modifiers::NONE, t.key()),
        _ => return None,
    };
    Some(KeyboardShortcut::new(m, k))
}

pub fn shortcut_text(cmd: &Cmd) -> String {
    shortcut(cmd).map(|s| keys_text(&s)).unwrap_or_default()
}

pub fn keys_text(s: &KeyboardShortcut) -> String {
    let mac = cfg!(target_os = "macos");
    let m = s.modifiers;
    let key = match s.logical_key {
        Key::ArrowUp => "↑",
        Key::ArrowDown => "↓",
        Key::Plus => "+",
        Key::Minus => "-",
        Key::Comma => ",",
        Key::Backslash => "\\",
        k => k.name(),
    };
    if mac {
        format!("{}{}{}{key}", if m.alt { "⌥" } else { "" }, if m.shift { "⇧" } else { "" }, if m.command { "⌘" } else { "" })
    } else {
        format!("{}{}{}{key}", if m.command { "Ctrl+" } else { "" }, if m.alt { "Alt+" } else { "" }, if m.shift { tr("Maj+") } else { "" })
    }
}

/// Toutes les commandes auxquelles on peut donner un raccourci.
pub fn bindable() -> Vec<Cmd> {
    let mut v: Vec<Cmd> = Tool::ALL.into_iter().map(Cmd::Tool).collect();
    v.extend(WITH_SHORTCUT.iter().cloned());
    v.extend(ALIGN);
    v.extend([Cmd::Distribute(true), Cmd::Distribute(false)]);
    v.extend(Status::ALL.map(Cmd::Status));
    v.extend(Guide::ALL.into_iter().skip(1).map(Cmd::Guide));
    v.extend(PageFormat::ALL.map(Cmd::PageFormat));
    v.extend([
        Cmd::ImportCsv, Cmd::ImportShots, Cmd::ImportPresets, Cmd::PresetsFolder, Cmd::Check, Cmd::Revisions, Cmd::SaveClean, Cmd::ToggleChanges, Cmd::Versions, Cmd::SaveVersion, Cmd::ToggleAutosave, Cmd::Crop, Cmd::FillFrame, Cmd::FitFrame,
        Cmd::DeleteShot, Cmd::ShotUp, Cmd::ShotDown, Cmd::SelectAllShots, Cmd::DissolveSequence, Cmd::AutoNumber, Cmd::Fields, Cmd::SaveTemplate,
        Cmd::TogglePanels, Cmd::ToggleShots, Cmd::Shortcuts, Cmd::Agents,
        Cmd::SaveWorkspace, Cmd::ResetWorkspace, Cmd::NewMaster, Cmd::LeaveBoard,
    ]);
    v.extend(crate::docks::Pane::PANELS.into_iter().map(Cmd::Pane));
    v.extend((0..9).map(Cmd::Workspace));
    v
}

/// Toutes les commandes à raccourci d'origine.
pub const WITH_SHORTCUT: &[Cmd] = &[
    Cmd::New, Cmd::Open, Cmd::Close, Cmd::SaveAs, Cmd::Save, Cmd::ImportImage, Cmd::Export, Cmd::Settings, Cmd::Quit, Cmd::Redo, Cmd::Undo,
    Cmd::PasteInPlace, Cmd::Duplicate, Cmd::Deselect, Cmd::SelectAll, Cmd::Ungroup, Cmd::Group, Cmd::PrevPage, Cmd::NextPage,
    Cmd::ToFront, Cmd::Forward, Cmd::ToBack, Cmd::Backward, Cmd::FlipH, Cmd::FlipV, Cmd::RotateMinus90, Cmd::Rotate90,
    Cmd::SavePreset, Cmd::AddShot, Cmd::DuplicateShot, Cmd::NewSequence, Cmd::CopyShots, Cmd::PasteShots, Cmd::ImportImages, Cmd::Find,
    Cmd::ToggleGrid, Cmd::ToggleSchedule, Cmd::ToggleGhost, Cmd::Guide(Guide::Thirds), Cmd::ToggleSnap, Cmd::ZoomIn, Cmd::ZoomOut, Cmd::ZoomFit, Cmd::Zoom100,
    Cmd::FloorPlan, Cmd::TogglePerspective, Cmd::NextTab, Cmd::PrevTab,
];

pub fn label(cmd: &Cmd) -> &'static str {
    match cmd {
        Cmd::New => tr("Nouveau…"),
        Cmd::Open => tr("Ouvrir…"),
        Cmd::OpenRecent(_) => tr("Projet récent"),
        Cmd::ClearRecent => tr("Effacer la liste"),
        Cmd::Close => tr("Fermer le projet"),
        Cmd::Save => tr("Enregistrer"),
        Cmd::SaveAs => tr("Enregistrer sous…"),
        Cmd::ToggleAutosave => tr("Enregistrement automatique"),
        Cmd::ImportImage => tr("Importer une image…"),
        Cmd::ImportImages => tr("Plusieurs images, une par plan…"),
        Cmd::ImportCsv => tr("Découpage technique (CSV)…"),
        Cmd::ImportShots => tr("Plans d'un autre projet…"),
        Cmd::ImportPresets => tr("Presets (SVG, AI, images, paquets)…"),
        Cmd::PresetsFolder => tr("Ouvrir le dossier des presets"),
        Cmd::Versions => tr("Historique des versions…"),
        Cmd::SaveVersion => tr("Garder une version maintenant"),
        Cmd::Find => tr("Rechercher et remplacer…"),
        Cmd::CopyShots => tr("Copier les plans"),
        Cmd::PasteShots => tr("Coller les plans"),
        Cmd::Status(s) => s.label(storycraft_core::i18n::ui()),
        Cmd::PageFormat(f) => f.label(),
        Cmd::Guide(Guide::Thirds) => tr("Tiers"),
        Cmd::Guide(Guide::Center) => tr("Centre"),
        Cmd::Guide(Guide::Safe) => tr("Zones sûres (action et titre)"),
        Cmd::Guide(Guide::Vertical) => tr("Zone sûre 9:16 (réseaux sociaux)"),
        Cmd::ToggleGhost => tr("Calque fantôme du plan précédent"),
        Cmd::ToggleGrid => tr("Vue grille"),
        Cmd::ToggleSchedule => tr("Plan de tournage"),
        Cmd::ToggleChanges => tr("Marques des plans changés"),
        Cmd::Check => tr("Vérifier le projet…"),
        Cmd::Revisions => tr("Révisions…"),
        Cmd::SaveClean => tr("Copie à envoyer, sans historique…"),
        Cmd::Tool(t) => t.info().0,
        Cmd::CheckUpdates => tr("Rechercher les mises à jour…"),
        Cmd::Export => tr("Exporter…"),
        Cmd::Settings => tr("Paramètres…"),
        Cmd::Quit => tr("Quitter StoryCraft"),
        Cmd::Undo => tr("Annuler##défaire"),
        Cmd::Redo => tr("Rétablir"),
        Cmd::Cut => tr("Couper"),
        Cmd::Copy => tr("Copier"),
        Cmd::Paste => tr("Coller"),
        Cmd::PasteInPlace => tr("Coller sur place"),
        Cmd::Duplicate => tr("Dupliquer"),
        Cmd::Delete => tr("Supprimer"),
        Cmd::SelectAll => tr("Tout sélectionner"),
        Cmd::Deselect => tr("Désélectionner"),
        Cmd::Group => tr("Grouper"),
        Cmd::Ungroup => tr("Dégrouper"),
        Cmd::ToFront => tr("Premier plan"),
        Cmd::Forward => tr("Avancer d'un niveau"),
        Cmd::Backward => tr("Reculer d'un niveau"),
        Cmd::ToBack => tr("Arrière-plan"),
        Cmd::FlipH => tr("Retourner horizontalement"),
        Cmd::FlipV => tr("Retourner verticalement"),
        Cmd::Rotate90 => tr("Pivoter de 90° à droite"),
        Cmd::RotateMinus90 => tr("Pivoter de 90° à gauche"),
        Cmd::Crop => tr("Recadrer l'image"),
        Cmd::FillFrame => tr("Remplir la case"),
        Cmd::FitFrame => tr("Ajuster à la case"),
        Cmd::ToggleScaleStrokes => tr("Adapter l'épaisseur des traits"),
        Cmd::Align(Some(0.0), _) => tr("Aligner à gauche"),
        Cmd::Align(Some(1.0), _) => tr("Aligner à droite"),
        Cmd::Align(Some(_), _) => tr("Centrer horizontalement"),
        Cmd::Align(_, Some(0.0)) => tr("Aligner en haut"),
        Cmd::Align(_, Some(1.0)) => tr("Aligner en bas"),
        Cmd::Align(..) => tr("Centrer verticalement"),
        Cmd::Distribute(true) => tr("Répartir horizontalement"),
        Cmd::Distribute(false) => tr("Répartir verticalement"),
        Cmd::SavePreset => tr("Enregistrer comme preset…"),
        Cmd::AddShot => tr("Ajouter un plan"),
        Cmd::DuplicateShot => tr("Dupliquer le plan"),
        Cmd::DeleteShot => tr("Supprimer le plan"),
        Cmd::ShotUp => tr("Monter le plan"),
        Cmd::ShotDown => tr("Descendre le plan"),
        Cmd::SelectAllShots => tr("Sélectionner tous les plans"),
        Cmd::NewSequence => tr("Nouvelle séquence…"),
        Cmd::DissolveSequence => tr("Retirer la séquence"),
        Cmd::AutoNumber => tr("Numérotation automatique"),
        Cmd::Orientation(Orientation::Portrait) => tr("Portrait"),
        Cmd::Orientation(Orientation::Landscape) => tr("Paysage"),
        Cmd::Ratio(_) => tr("Ratio"),
        Cmd::CustomRatio => tr("Personnalisé…"),
        Cmd::PerPage(_) => tr("Cases par page"),
        Cmd::Template(_) => tr("Modèle"),
        Cmd::SaveTemplate => tr("Enregistrer comme modèle…"),
        Cmd::Fields => tr("Champs…"),
        Cmd::ZoomIn => tr("Zoom avant"),
        Cmd::ZoomOut => tr("Zoom arrière"),
        Cmd::ZoomFit => tr("Ajuster à la fenêtre"),
        Cmd::Zoom100 => tr("Taille réelle"),
        Cmd::PrevPage => tr("Page précédente"),
        Cmd::NextPage => tr("Page suivante"),
        Cmd::ToggleSnap => tr("Magnétisme"),
        Cmd::TogglePanels => tr("Panneaux"),
        Cmd::ToggleShots => tr("Liste des plans"),
        Cmd::Pane(p) => p.title(),
        Cmd::Workspace(k) => numbered(&storycraft_core::tf!("Espace de travail {n}", n = k + 1)),
        Cmd::SaveWorkspace => tr("Enregistrer l'espace de travail…"),
        Cmd::RenameWorkspace => tr("Renommer l'espace de travail…"),
        Cmd::DeleteWorkspace => tr("Supprimer l'espace de travail"),
        Cmd::ResetWorkspace => tr("Rétablir l'espace de travail"),
        Cmd::NextTab => tr("Onglet suivant"),
        Cmd::PrevTab => tr("Onglet précédent"),
        Cmd::GoTab(_) => tr("Projet ouvert"),
        Cmd::FloorPlan => tr("Plan au sol"),
        Cmd::LeaveBoard => tr("Revenir aux pages"),
        Cmd::NewMaster => tr("Nouveau gabarit…"),
        Cmd::TogglePerspective => tr("Grilles de perspective"),
        Cmd::Shortcuts => tr("Raccourcis clavier…"),
        Cmd::Agents => tr("Agents IA…"),
        Cmd::About => tr("À propos de StoryCraft"),
    }
}

/// Ce dont les menus dépendent ; le menu natif est reconstruit quand cela change.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuState {
    pub recent: Vec<String>,
    pub templates: Vec<String>,
    pub autosave: bool,
    pub scale_strokes: bool,
    pub orientation: Orientation,
    pub ratio: Ratio,
    pub per_page: u8,
    pub panels: bool,
    /// Panneaux ouverts.
    pub panes: Vec<crate::docks::Pane>,
    /// Espaces de travail, celui choisi, et combien sont enregistrés par l'utilisateur.
    pub spaces: Vec<String>,
    pub space: Option<usize>,
    pub user_spaces: usize,
    /// Un gabarit ou un plan au sol est ouvert.
    pub editing: bool,
    pub perspective: bool,
    pub snap: bool,
    pub lang: Lang,
    pub page: PageFormat,
    /// Statut commun aux plans sélectionnés.
    pub status: Option<Status>,
    pub guides: Guides,
    pub ghost: bool,
    pub grid: bool,
    pub schedule: bool,
    pub changes: bool,
    /// Projets ouverts, et celui affiché.
    pub tabs: Vec<String>,
    pub tab: Option<usize>,
    /// Change avec les raccourcis.
    pub keys: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Top {
    File,
    Edit,
    Object,
    Shot,
    Page,
    View,
    Window,
    Help,
}

pub const ALIGN: [Cmd; 6] = [
    Cmd::Align(Some(0.0), None),
    Cmd::Align(Some(0.5), None),
    Cmd::Align(Some(1.0), None),
    Cmd::Align(None, Some(0.0)),
    Cmd::Align(None, Some(0.5)),
    Cmd::Align(None, Some(1.0)),
];

/// Libellé fabriqué, gardé pour toute la durée de l'app (une fois par texte).
fn numbered(t: &str) -> &'static str {
    static SEEN: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = seen.iter().find(|s| **s == t) {
        return s;
    }
    let s: &'static str = Box::leak(t.to_string().into_boxed_str());
    seen.push(s);
    s
}

pub fn cases(n: u8) -> String {
    tn!(n as usize, "{n} case", "{n} cases")
}

pub fn revision() -> u64 {
    REVISION.get()
}

pub fn menus(st: &MenuState) -> Vec<(Top, &'static str, Vec<Entry>)> {
    use Entry::Sep;
    let i = |cmd: Cmd| Entry::Item { label: label(&cmd).into(), cmd, checked: None };
    let chk = |cmd: Cmd, on: bool| Entry::Item { label: label(&cmd).into(), cmd, checked: Some(on) };
    let named = |label: String, cmd: Cmd, checked: Option<bool>| Entry::Item { label, cmd, checked };
    let mut recent: Vec<Entry> = st.recent.iter().enumerate().map(|(k, r)| named(r.clone(), Cmd::OpenRecent(k), None)).collect();
    if !recent.is_empty() {
        recent.push(Sep);
    }
    recent.push(i(Cmd::ClearRecent));
    let mut ratios: Vec<Entry> =
        Ratio::PRESETS.iter().enumerate().map(|(k, r)| named(r.label(), Cmd::Ratio(k), Some(*r == st.ratio))).collect();
    ratios.push(chk(Cmd::CustomRatio, !st.ratio.is_preset()));
    let per = PER_PAGE
        .iter()
        .map(|n| named(cases(*n), Cmd::PerPage(*n), Some(*n == st.per_page)))
        .collect();
    let mut templates: Vec<Entry> = st.templates.iter().enumerate().map(|(k, t)| named(t.clone(), Cmd::Template(k), None)).collect();
    templates.push(Sep);
    templates.push(i(Cmd::SaveTemplate));
    vec![
        (
            Top::File,
            tr("Fichier"),
            vec![
                i(Cmd::New),
                i(Cmd::Open),
                Entry::Sub(tr("Projets récents").into(), recent),
                Sep,
                i(Cmd::Close),
                i(Cmd::Save),
                i(Cmd::SaveAs),
                chk(Cmd::ToggleAutosave, st.autosave),
                Sep,
                i(Cmd::ImportImage),
                Entry::Sub(tr("Importer").into(), vec![i(Cmd::ImportImages), i(Cmd::ImportCsv), i(Cmd::ImportShots), i(Cmd::ImportPresets)]),
                Sep,
                i(Cmd::Versions),
                i(Cmd::SaveVersion),
                i(Cmd::Revisions),
                Sep,
                i(Cmd::Check),
                i(Cmd::Export),
                i(Cmd::SaveClean),
            ],
        ),
        (
            Top::Edit,
            tr("Édition"),
            vec![
                i(Cmd::Undo),
                i(Cmd::Redo),
                Sep,
                i(Cmd::Cut),
                i(Cmd::Copy),
                i(Cmd::Paste),
                i(Cmd::PasteInPlace),
                i(Cmd::Duplicate),
                i(Cmd::Delete),
                Sep,
                i(Cmd::SelectAll),
                i(Cmd::Deselect),
                Sep,
                i(Cmd::Find),
            ],
        ),
        (
            Top::Object,
            tr("Objet"),
            vec![
                i(Cmd::Group),
                i(Cmd::Ungroup),
                Sep,
                i(Cmd::ToFront),
                i(Cmd::Forward),
                i(Cmd::Backward),
                i(Cmd::ToBack),
                Sep,
                Entry::Sub(tr("Aligner").into(), ALIGN.into_iter().map(i).collect()),
                Entry::Sub(tr("Répartir").into(), vec![i(Cmd::Distribute(true)), i(Cmd::Distribute(false))]),
                Sep,
                i(Cmd::FlipH),
                i(Cmd::FlipV),
                i(Cmd::Rotate90),
                i(Cmd::RotateMinus90),
                chk(Cmd::ToggleScaleStrokes, st.scale_strokes),
                Sep,
                i(Cmd::Crop),
                i(Cmd::FillFrame),
                i(Cmd::FitFrame),
                Sep,
                i(Cmd::SavePreset),
                i(Cmd::PresetsFolder),
                Sep,
                i(Cmd::NewMaster),
            ],
        ),
        (
            Top::Shot,
            tr("Plan"),
            vec![
                i(Cmd::AddShot),
                i(Cmd::DuplicateShot),
                i(Cmd::DeleteShot),
                Sep,
                i(Cmd::CopyShots),
                i(Cmd::PasteShots),
                Sep,
                i(Cmd::ShotUp),
                i(Cmd::ShotDown),
                Sep,
                Entry::Sub(tr("Statut").into(), Status::ALL.into_iter().map(|s| chk(Cmd::Status(s), st.status == Some(s))).collect()),
                Sep,
                i(Cmd::SelectAllShots),
                i(Cmd::NewSequence),
                i(Cmd::DissolveSequence),
                Sep,
                i(Cmd::AutoNumber),
            ],
        ),
        (
            Top::Page,
            tr("Page"),
            vec![
                Entry::Sub(tr("Format de page").into(), PageFormat::ALL.into_iter().map(|f| chk(Cmd::PageFormat(f), st.page == f)).collect()),
                chk(Cmd::Orientation(Orientation::Portrait), st.orientation == Orientation::Portrait),
                chk(Cmd::Orientation(Orientation::Landscape), st.orientation == Orientation::Landscape),
                Sep,
                Entry::Sub(tr("Ratio de l'image").into(), ratios),
                Entry::Sub(tr("Cases par page").into(), per),
                i(Cmd::Fields),
                Sep,
                Entry::Sub(tr("Modèles").into(), templates),
            ],
        ),
        (
            Top::View,
            tr("Affichage"),
            vec![
                i(Cmd::ZoomIn),
                i(Cmd::ZoomOut),
                i(Cmd::ZoomFit),
                i(Cmd::Zoom100),
                Sep,
                i(Cmd::PrevPage),
                i(Cmd::NextPage),
                Sep,
                chk(Cmd::ToggleGrid, st.grid),
                chk(Cmd::ToggleSchedule, st.schedule),
                chk(Cmd::ToggleChanges, st.changes),
                Sep,
                Entry::Sub(tr("Repères de composition").into(), Guide::ALL.into_iter().map(|g| chk(Cmd::Guide(g), g.on(st.guides))).collect()),
                chk(Cmd::ToggleGhost, st.ghost),
                chk(Cmd::TogglePerspective, st.perspective),
                chk(Cmd::ToggleSnap, st.snap),
                Sep,
                i(Cmd::FloorPlan),
                i(Cmd::LeaveBoard),
            ],
        ),
        (Top::Window, tr("Fenêtre"), {
            let mut v: Vec<Entry> = crate::docks::Pane::PANELS.into_iter().map(|p| chk(Cmd::Pane(p), st.panes.contains(&p))).collect();
            v.push(chk(Cmd::TogglePanels, st.panels));
            v.push(Sep);
            let mut spaces: Vec<Entry> = st.spaces.iter().enumerate().map(|(k, n)| named(n.clone(), Cmd::Workspace(k), Some(st.space == Some(k)))).collect();
            spaces.push(Sep);
            spaces.push(i(Cmd::SaveWorkspace));
            if st.space.is_some_and(|k| k >= st.spaces.len() - st.user_spaces) {
                spaces.push(i(Cmd::RenameWorkspace));
                spaces.push(i(Cmd::DeleteWorkspace));
            }
            spaces.push(i(Cmd::ResetWorkspace));
            v.push(Entry::Sub(tr("Espaces de travail").into(), spaces));
            // Les projets ouverts, comme dans les autres apps du Mac.
            if !st.tabs.is_empty() {
                v.push(Sep);
                v.push(i(Cmd::NextTab));
                v.push(i(Cmd::PrevTab));
                v.push(Sep);
                v.extend(st.tabs.iter().enumerate().map(|(k, t)| named(t.clone(), Cmd::GoTab(k), Some(st.tab == Some(k)))));
            }
            v
        }),
        (Top::Help, tr("Aide"), vec![i(Cmd::Agents), Sep, i(Cmd::Shortcuts), i(Cmd::CheckUpdates), i(Cmd::About)]),
    ]
}
