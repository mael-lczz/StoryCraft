//! Petits états de l'interface.

use egui::TextureHandle;
use storycraft_core::export::ImageKind;
use std::sync::Arc;
use storycraft_core::page::{Page, Slot};
use storycraft_core::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Direct,
    Pen,
    Line,
    Rect,
    Ellipse,
    Polygon,
    Text,
    Eyedropper,
    Hand,
    Zoom,
}

impl Tool {
    /// Nom, icône, conseil de la barre d'aide.
    pub fn info(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Tool::Select => (tr("Sélection"), "dc-selection", tr("**Clic** pour sélectionner | **Glisser** pour déplacer | **Double-clic** pour entrer dans un groupe, un texte ou une image | **Alt+Glisser** pour dupliquer")),
            Tool::Direct => (tr("Sélection directe"), "dc-direct", tr("**Clic** sur un point pour le sélectionner | **Glisser** un point ou une poignée | **Double-clic** pour passer d'angle à courbe")),
            Tool::Pen => (tr("Plume"), "pen-tool", tr("**Clic** pour un angle | **Glisser** pour une courbe | **Clic** sur le premier point pour fermer | **Entrée** ou **Échap** pour terminer")),
            Tool::Line => (tr("Ligne"), "dc-line", tr("**Glisser** pour tracer | **Maj** pour bloquer à 45°")),
            Tool::Rect => (tr("Rectangle"), "dc-rect", tr("**Glisser** pour tracer | **Maj** pour un carré | **Alt** depuis le centre")),
            Tool::Ellipse => (tr("Ellipse"), "dc-ellipse", tr("**Glisser** pour tracer | **Maj** pour un cercle | **Alt** depuis le centre")),
            Tool::Polygon => (tr("Polygone"), "dc-polygon", tr("**Glisser** pour tracer | **Maj** pour un polygone régulier | nombre de côtés dans Propriétés")),
            Tool::Text => (tr("Texte"), "type", tr("**Clic** pour écrire | **Échap** pour valider")),
            Tool::Eyedropper => (tr("Pipette"), "sc-pipette", tr("**Clic** pour prendre une couleur de trait (ou de texte) | **Maj+Clic** pour une couleur de fond")),
            Tool::Hand => (tr("Main"), "hand", tr("**Glisser** pour déplacer la vue | **Espace** pour l'utiliser depuis un autre outil")),
            Tool::Zoom => (tr("Zoom"), "zoom-in", tr("**Clic** pour agrandir | **Alt+Clic** pour réduire")),
        }
    }
    pub const ALL: [Tool; 11] = [
        Tool::Select, Tool::Direct, Tool::Pen, Tool::Line, Tool::Rect, Tool::Ellipse, Tool::Polygon, Tool::Text, Tool::Eyedropper, Tool::Hand, Tool::Zoom,
    ];
    /// Touche d'origine.
    pub fn key(self) -> egui::Key {
        use egui::Key::*;
        match self {
            Tool::Select => V,
            Tool::Direct => A,
            Tool::Pen => P,
            Tool::Line => Backslash,
            Tool::Rect => M,
            Tool::Ellipse => L,
            Tool::Polygon => O,
            Tool::Text => T,
            Tool::Eyedropper => I,
            Tool::Hand => H,
            Tool::Zoom => Z,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Properties,
    Shot,
    Page,
    Fields,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LowerTab {
    Presets,
    Layers,
}

/// Instantané pour annuler et rétablir.
#[derive(Clone)]
pub struct Snapshot {
    pub project: Arc<Project>,
    pub active: Option<u64>,
    pub selection: Vec<NodeId>,
}

#[derive(Default)]
pub struct History {
    pub undo: Vec<Snapshot>,
    pub redo: Vec<Snapshot>,
    pub key: String,
}

/// Page mise en cache : reconstruite seulement si son contenu change.
pub struct PageCache {
    pub key: PageKey,
    pub page: Page,
    pub tex: Option<TextureHandle>,
    pub scale: f64,
}

#[derive(Clone, PartialEq)]
pub struct PageKey {
    pub setup: Setup,
    pub title: String,
    pub shots: Vec<Shot>,
    pub first: usize,
    pub pages: usize,
    pub total: f64,
    pub lang: Lang,
    /// Numéros et séquences dépendent des autres pages.
    pub heads: Vec<(String, Option<String>)>,
    pub hide: Option<Slot>,
    pub hide_node: Option<NodeId>,
}

/// Champ de la page en cours de saisie.
pub struct FieldEdit {
    pub slot: Slot,
    pub text: String,
    /// Le champ vient de s'ouvrir.
    pub focus: bool,
    /// Où le clic qui l'ouvre place le curseur ; `None` : tout le texte est sélectionné.
    pub at: Option<egui::Pos2>,
    pub popup: bool,
}

/// Objet texte en cours de saisie.
pub struct TextEditing {
    pub shot: u64,
    pub node: NodeId,
    pub focus: bool,
    pub at: Option<egui::Pos2>,
    pub created: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnchorPart {
    Point,
    In,
    Out,
}

pub enum Drag {
    Pan,
    /// `tap` : sélection à poser si le bouton est relâché sans avoir bougé.
    Move { start: kurbo::Point, orig: Vec<Node>, moved: bool, clone: bool, tap: Option<Vec<NodeId>> },
    Scale { u: f64, v: f64, obb: Obb, orig: Vec<Node> },
    Rotate { obb: Obb, start: f64, orig: Vec<Node> },
    Marquee { start: kurbo::Point, add: Vec<NodeId> },
    Shape { start: kurbo::Point, node: Option<NodeId> },
    Pen { index: usize },
    Anchor { node: NodeId, sub: usize, idx: usize, part: AnchorPart, start: kurbo::Point, orig: Vec<Node> },
    CropHandle { u: f64, v: f64, orig: Vec<Node> },
    CropPan { start: kurbo::Point, orig: Vec<Node> },
}

/// Gabarit ou plan au sol ouvert à la place des pages.
#[derive(Clone, Debug, PartialEq)]
pub struct Editing {
    pub board: u64,
    /// Plan actif avant, à retrouver en sortant.
    pub back: Option<u64>,
}

/// Tracé en cours à la plume.
#[derive(Clone)]
pub struct PenState {
    pub shot: u64,
    pub anchors: Vec<Anchor>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PresetRef {
    Builtin(usize),
    User(usize),
}

/// Charges utiles du glisser-déposer.
#[derive(Clone, Debug, PartialEq)]
pub enum Payload {
    Preset(PresetRef),
    /// Plans déplacés ensemble, dans l'ordre du projet.
    Shots(Vec<u64>),
    Field(usize),
    Layer(NodeId),
    /// Gabarit à appliquer.
    Master(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum After {
    New(Box<Project>),
    Open,
    OpenPath(std::path::PathBuf),
    /// Ancien état du projet ouvert, à ouvrir comme projet sans nom.
    OpenCopy(Box<Project>),
    /// Fermer l'onglet affiché.
    Close,
    Quit,
    /// Quitter et rouvrir l'app mise à jour.
    Restart,
}

/// Ce que la pipette change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PickTarget {
    Fill,
    Stroke,
}

pub enum Dialog {
    Update,
    Versions(Box<crate::versions::VersionList>),
    Revisions(Box<crate::revisions::RevisionList>),
    Check,
    ImportShots(Box<crate::transfer::ShotPicker>),
    Unsaved(After),
    Name { title: &'static str, text: String, what: NameWhat, focus: bool },
    Message { title: String, text: String },
    About,
    Agents(Vec<crate::agents::Row>),
    Settings(crate::settings::Page),
    Export(ExportArgs),
    Confirm { title: String, text: String, ok: &'static str, what: ConfirmWhat },
    NewProject(Box<crate::newdoc::NewDoc>),
    /// Gabarit utilisé à supprimer : que deviennent ses objets ?
    DeleteMaster(u64),
    /// Fichier d'une version plus récente : message, et proposition de mise à jour.
    Newer(String),
}

#[derive(Clone, Copy, PartialEq)]
pub enum NameWhat {
    Template,
    Preset,
    Sequence,
    /// Durée visée d'une séquence.
    Target(u64),
    /// Dossier de presets à créer ou à renommer, preset à renommer (voir `Presets::target`).
    NewFolder,
    RenameFolder,
    RenamePreset,
    /// Nouveau gabarit : vide, ou à partir des objets sélectionnés.
    NewMaster(bool),
    RenameMaster(u64),
    /// Espace de travail à enregistrer, ou à renommer.
    Workspace,
    RenameWorkspace(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
    Pdf,
    Timeline(timeline::Kind),
    Image(ImageKind),
    Csv,
}

/// Choix de la fenêtre d'export.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportArgs {
    pub format: Format,
    /// Pages du PDF : « 1-3, 5 » ; vide : toutes.
    pub pages: String,
    /// Images des seuls plans sélectionnés.
    pub selected: bool,
    /// Largeur des images, en pixels.
    pub width: u32,
    pub sep: char,
    /// PDF de présentation ; `None` : pages de travail.
    pub present: Option<page::Presentation>,
    /// PDF de la liste de plans.
    pub list: Option<list::Options>,
    /// Révision à envoyer avec ce PDF.
    pub send: Option<Send>,
    pub rate: timeline::Rate,
    /// Durée des plans qui n'en ont pas, en secondes.
    pub fallback: f64,
}

impl ExportArgs {
    pub fn new(p: &Project) -> Self {
        ExportArgs { format: Format::Pdf, pages: String::new(), selected: false, width: 1920, sep: p.lang.csv(), present: None, list: None, send: None, rate: timeline::Rate::DEFAULT, fallback: 3.0 }
    }
}

/// Envoi d'une révision : ce qui s'ajoute aux pages.
#[derive(Clone, Debug, PartialEq)]
pub struct Send {
    pub name: String,
    pub note: String,
    /// Version et date au bas des pages.
    pub label: bool,
    /// Repère sur les plans changés.
    pub marks: bool,
    /// Page « Changements depuis… ».
    pub summary: bool,
}

#[derive(Clone, PartialEq)]
pub enum ConfirmWhat {
    DeleteRevision(u64),
    /// Dossier de presets.
    DeleteFolder(String),
    DeleteFile(std::path::PathBuf),
    DeleteField(usize),
    OverwriteTemplate(String),
    /// Timeline dont des fichiers existent déjà.
    OverwriteTimeline(std::path::PathBuf, ExportArgs),
    Versions,
    Recoveries,
    /// Images à écrire dans un dossier qui en contient déjà de même nom.
    OverwriteImages(std::path::PathBuf, ExportArgs),
}
