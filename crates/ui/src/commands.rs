//! Commandes, libellés, raccourcis et arbre des menus (partagé par le menu natif et la fenêtre).

use egui::{Key, KeyboardShortcut, Modifiers};
use storycraft_core::{Orientation, PER_PAGE, Ratio};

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
    ExportPdf,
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
    SavePreset,
    AddShot,
    DuplicateShot,
    DeleteShot,
    ShotUp,
    ShotDown,
    AutoNumber,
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
    TogglePanels,
    ToggleShots,
    Shortcuts,
    Agents,
    About,
}

pub enum Entry {
    Item { label: String, cmd: Cmd, checked: Option<bool> },
    Sub(String, Vec<Entry>),
    Sep,
}

const CMD: Modifiers = Modifiers::COMMAND;
const CMD_SHIFT: Modifiers = Modifiers { alt: false, ctrl: false, shift: true, mac_cmd: false, command: true };
const CMD_ALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: true };

/// Raccourcis de la suite. Les raccourcis de calque utilisent les flèches : les crochets sont
/// inaccessibles avec ⌘ sur un clavier AZERTY.
pub fn shortcut(cmd: &Cmd) -> Option<KeyboardShortcut> {
    let (m, k) = match cmd {
        Cmd::New => (CMD, Key::N),
        Cmd::Open => (CMD, Key::O),
        Cmd::Close => (CMD, Key::W),
        Cmd::Save => (CMD, Key::S),
        Cmd::SaveAs => (CMD_SHIFT, Key::S),
        Cmd::ImportImage => (CMD_SHIFT, Key::P),
        Cmd::ExportPdf => (CMD, Key::E),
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
        Cmd::ZoomIn => (CMD, Key::Plus),
        Cmd::ZoomOut => (CMD, Key::Minus),
        Cmd::ZoomFit => (CMD, Key::Num0),
        Cmd::Zoom100 => (CMD, Key::Num1),
        Cmd::PrevPage => (CMD_ALT, Key::ArrowUp),
        Cmd::NextPage => (CMD_ALT, Key::ArrowDown),
        _ => return None,
    };
    Some(KeyboardShortcut::new(m, k))
}

pub fn shortcut_text(cmd: &Cmd) -> String {
    let Some(s) = shortcut(cmd) else { return String::new() };
    let mac = cfg!(target_os = "macos");
    let m = s.modifiers;
    let key = match s.logical_key {
        Key::ArrowUp => "↑",
        Key::ArrowDown => "↓",
        Key::Plus => "+",
        Key::Minus => "-",
        k => k.name(),
    };
    if mac {
        format!("{}{}{}{key}", if m.alt { "⌥" } else { "" }, if m.shift { "⇧" } else { "" }, if m.command { "⌘" } else { "" })
    } else {
        format!("{}{}{}{key}", if m.command { "Ctrl+" } else { "" }, if m.alt { "Alt+" } else { "" }, if m.shift { "Maj+" } else { "" })
    }
}

/// Toutes les commandes à raccourci, pour le clavier et l'aide.
pub const WITH_SHORTCUT: &[Cmd] = &[
    Cmd::New, Cmd::Open, Cmd::Close, Cmd::SaveAs, Cmd::Save, Cmd::ImportImage, Cmd::ExportPdf, Cmd::Quit, Cmd::Redo, Cmd::Undo,
    Cmd::PasteInPlace, Cmd::Duplicate, Cmd::Deselect, Cmd::SelectAll, Cmd::Ungroup, Cmd::Group, Cmd::PrevPage, Cmd::NextPage,
    Cmd::ToFront, Cmd::Forward, Cmd::ToBack, Cmd::Backward, Cmd::FlipH, Cmd::FlipV, Cmd::RotateMinus90, Cmd::Rotate90,
    Cmd::SavePreset, Cmd::AddShot, Cmd::DuplicateShot, Cmd::ZoomIn, Cmd::ZoomOut, Cmd::ZoomFit, Cmd::Zoom100,
];

pub fn label(cmd: &Cmd) -> &'static str {
    match cmd {
        Cmd::New => "Nouveau…",
        Cmd::Open => "Ouvrir…",
        Cmd::OpenRecent(_) => "Projet récent",
        Cmd::ClearRecent => "Effacer la liste",
        Cmd::Close => "Fermer le projet",
        Cmd::Save => "Enregistrer",
        Cmd::SaveAs => "Enregistrer sous…",
        Cmd::ToggleAutosave => "Enregistrement automatique",
        Cmd::ImportImage => "Importer une image…",
        Cmd::ExportPdf => "Exporter en PDF…",
        Cmd::Quit => "Quitter StoryCraft",
        Cmd::Undo => "Annuler",
        Cmd::Redo => "Rétablir",
        Cmd::Cut => "Couper",
        Cmd::Copy => "Copier",
        Cmd::Paste => "Coller",
        Cmd::PasteInPlace => "Coller sur place",
        Cmd::Duplicate => "Dupliquer",
        Cmd::Delete => "Supprimer",
        Cmd::SelectAll => "Tout sélectionner",
        Cmd::Deselect => "Désélectionner",
        Cmd::Group => "Grouper",
        Cmd::Ungroup => "Dégrouper",
        Cmd::ToFront => "Premier plan",
        Cmd::Forward => "Avancer d'un niveau",
        Cmd::Backward => "Reculer d'un niveau",
        Cmd::ToBack => "Arrière-plan",
        Cmd::FlipH => "Retourner horizontalement",
        Cmd::FlipV => "Retourner verticalement",
        Cmd::Rotate90 => "Pivoter de 90° à droite",
        Cmd::RotateMinus90 => "Pivoter de 90° à gauche",
        Cmd::Crop => "Recadrer l'image",
        Cmd::FillFrame => "Remplir la case",
        Cmd::FitFrame => "Ajuster à la case",
        Cmd::ToggleScaleStrokes => "Adapter l'épaisseur des traits",
        Cmd::SavePreset => "Enregistrer comme preset…",
        Cmd::AddShot => "Ajouter un plan",
        Cmd::DuplicateShot => "Dupliquer le plan",
        Cmd::DeleteShot => "Supprimer le plan",
        Cmd::ShotUp => "Monter le plan",
        Cmd::ShotDown => "Descendre le plan",
        Cmd::AutoNumber => "Numérotation automatique",
        Cmd::Orientation(Orientation::Portrait) => "Portrait",
        Cmd::Orientation(Orientation::Landscape) => "Paysage",
        Cmd::Ratio(_) => "Ratio",
        Cmd::CustomRatio => "Personnalisé…",
        Cmd::PerPage(_) => "Cases par page",
        Cmd::Template(_) => "Modèle",
        Cmd::SaveTemplate => "Enregistrer comme modèle…",
        Cmd::Fields => "Champs…",
        Cmd::ZoomIn => "Zoom avant",
        Cmd::ZoomOut => "Zoom arrière",
        Cmd::ZoomFit => "Ajuster à la fenêtre",
        Cmd::Zoom100 => "Taille réelle",
        Cmd::PrevPage => "Page précédente",
        Cmd::NextPage => "Page suivante",
        Cmd::TogglePanels => "Panneaux",
        Cmd::ToggleShots => "Liste des plans",
        Cmd::Shortcuts => "Raccourcis clavier",
        Cmd::Agents => "Agents IA…",
        Cmd::About => "À propos de StoryCraft",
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
    pub shots: bool,
}

pub fn menus(st: &MenuState) -> Vec<(&'static str, Vec<Entry>)> {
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
        .map(|n| named(format!("{n} case{}", if *n > 1 { "s" } else { "" }), Cmd::PerPage(*n), Some(*n == st.per_page)))
        .collect();
    let mut templates: Vec<Entry> = st.templates.iter().enumerate().map(|(k, t)| named(t.clone(), Cmd::Template(k), None)).collect();
    templates.push(Sep);
    templates.push(i(Cmd::SaveTemplate));
    vec![
        (
            "Fichier",
            vec![
                i(Cmd::New),
                i(Cmd::Open),
                Entry::Sub("Projets récents".into(), recent),
                Sep,
                i(Cmd::Close),
                i(Cmd::Save),
                i(Cmd::SaveAs),
                chk(Cmd::ToggleAutosave, st.autosave),
                Sep,
                i(Cmd::ImportImage),
                Sep,
                i(Cmd::ExportPdf),
            ],
        ),
        (
            "Édition",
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
            ],
        ),
        (
            "Objet",
            vec![
                i(Cmd::Group),
                i(Cmd::Ungroup),
                Sep,
                i(Cmd::ToFront),
                i(Cmd::Forward),
                i(Cmd::Backward),
                i(Cmd::ToBack),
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
            ],
        ),
        (
            "Plan",
            vec![
                i(Cmd::AddShot),
                i(Cmd::DuplicateShot),
                i(Cmd::DeleteShot),
                Sep,
                i(Cmd::ShotUp),
                i(Cmd::ShotDown),
                Sep,
                i(Cmd::AutoNumber),
            ],
        ),
        (
            "Page",
            vec![
                chk(Cmd::Orientation(Orientation::Portrait), st.orientation == Orientation::Portrait),
                chk(Cmd::Orientation(Orientation::Landscape), st.orientation == Orientation::Landscape),
                Sep,
                Entry::Sub("Ratio de l'image".into(), ratios),
                Entry::Sub("Cases par page".into(), per),
                i(Cmd::Fields),
                Sep,
                Entry::Sub("Modèles".into(), templates),
            ],
        ),
        (
            "Affichage",
            vec![
                i(Cmd::ZoomIn),
                i(Cmd::ZoomOut),
                i(Cmd::ZoomFit),
                i(Cmd::Zoom100),
                Sep,
                i(Cmd::PrevPage),
                i(Cmd::NextPage),
                Sep,
                chk(Cmd::ToggleShots, st.shots),
                chk(Cmd::TogglePanels, st.panels),
            ],
        ),
        ("Aide", vec![i(Cmd::Agents), Sep, i(Cmd::Shortcuts), i(Cmd::About)]),
    ]
}
