//! Commandes, libellés, raccourcis et arbre des menus (partagé par le menu natif et la fenêtre).

use egui::{Key, KeyboardShortcut, Modifiers};
use storycraft_core::{Lang, Orientation, PER_PAGE, Ratio, tn, tr};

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
        Key::Comma => ",",
        k => k.name(),
    };
    if mac {
        format!("{}{}{}{key}", if m.alt { "⌥" } else { "" }, if m.shift { "⇧" } else { "" }, if m.command { "⌘" } else { "" })
    } else {
        format!("{}{}{}{key}", if m.command { "Ctrl+" } else { "" }, if m.alt { "Alt+" } else { "" }, if m.shift { tr("Maj+") } else { "" })
    }
}

/// Toutes les commandes à raccourci, pour le clavier et l'aide.
pub const WITH_SHORTCUT: &[Cmd] = &[
    Cmd::New, Cmd::Open, Cmd::Close, Cmd::SaveAs, Cmd::Save, Cmd::ImportImage, Cmd::Export, Cmd::Settings, Cmd::Quit, Cmd::Redo, Cmd::Undo,
    Cmd::PasteInPlace, Cmd::Duplicate, Cmd::Deselect, Cmd::SelectAll, Cmd::Ungroup, Cmd::Group, Cmd::PrevPage, Cmd::NextPage,
    Cmd::ToFront, Cmd::Forward, Cmd::ToBack, Cmd::Backward, Cmd::FlipH, Cmd::FlipV, Cmd::RotateMinus90, Cmd::Rotate90,
    Cmd::SavePreset, Cmd::AddShot, Cmd::DuplicateShot, Cmd::NewSequence, Cmd::ToggleSnap, Cmd::ZoomIn, Cmd::ZoomOut, Cmd::ZoomFit, Cmd::Zoom100,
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
        Cmd::Shortcuts => tr("Raccourcis clavier"),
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
    pub shots: bool,
    pub snap: bool,
    pub lang: Lang,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Top {
    File,
    Edit,
    Object,
    Shot,
    Page,
    View,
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

pub fn cases(n: u8) -> String {
    tn!(n as usize, "{n} case", "{n} cases")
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
                Sep,
                i(Cmd::Export),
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
                i(Cmd::ShotUp),
                i(Cmd::ShotDown),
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
                chk(Cmd::ToggleSnap, st.snap),
                Sep,
                chk(Cmd::ToggleShots, st.shots),
                chk(Cmd::TogglePanels, st.panels),
            ],
        ),
        (Top::Help, tr("Aide"), vec![i(Cmd::Agents), Sep, i(Cmd::Shortcuts), i(Cmd::About)]),
    ]
}
