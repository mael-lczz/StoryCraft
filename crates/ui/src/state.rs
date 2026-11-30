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
    Hand,
    Zoom,
}

impl Tool {
    /// Nom, icône, touche, conseil de la barre d'aide.
    pub fn info(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Tool::Select => (tr("Sélection"), "dc-selection", "V", tr("**Clic** pour sélectionner | **Glisser** pour déplacer | **Double-clic** pour entrer dans un groupe, un texte ou une image | **Alt+Glisser** pour dupliquer")),
            Tool::Direct => (tr("Sélection directe"), "dc-direct", "A", tr("**Clic** sur un point pour le sélectionner | **Glisser** un point ou une poignée | **Double-clic** pour passer d'angle à courbe")),
            Tool::Pen => (tr("Plume"), "pen-tool", "P", tr("**Clic** pour un angle | **Glisser** pour une courbe | **Clic** sur le premier point pour fermer | **Entrée** ou **Échap** pour terminer")),
            Tool::Line => (tr("Ligne"), "dc-line", "\\", tr("**Glisser** pour tracer | **Maj** pour bloquer à 45°")),
            Tool::Rect => (tr("Rectangle"), "dc-rect", "M", tr("**Glisser** pour tracer | **Maj** pour un carré | **Alt** depuis le centre")),
            Tool::Ellipse => (tr("Ellipse"), "dc-ellipse", "L", tr("**Glisser** pour tracer | **Maj** pour un cercle | **Alt** depuis le centre")),
            Tool::Polygon => (tr("Polygone"), "dc-polygon", "O", tr("**Glisser** pour tracer | **Maj** pour un polygone régulier | nombre de côtés dans Propriétés")),
            Tool::Text => (tr("Texte"), "type", "T", tr("**Clic** pour écrire | **Échap** pour valider")),
            Tool::Hand => (tr("Main"), "hand", "H", tr("**Glisser** pour déplacer la vue | **Espace** pour l'utiliser depuis un autre outil")),
            Tool::Zoom => (tr("Zoom"), "zoom-in", "Z", tr("**Clic** pour agrandir | **Alt+Clic** pour réduire")),
        }
    }
    pub const ALL: [Tool; 10] = [
        Tool::Select, Tool::Direct, Tool::Pen, Tool::Line, Tool::Rect, Tool::Ellipse, Tool::Polygon, Tool::Text, Tool::Hand, Tool::Zoom,
    ];
    pub fn from_key(k: egui::Key) -> Option<Tool> {
        use egui::Key::*;
        Some(match k {
            V => Tool::Select,
            A => Tool::Direct,
            P => Tool::Pen,
            Backslash => Tool::Line,
            M => Tool::Rect,
            L => Tool::Ellipse,
            O => Tool::Polygon,
            T => Tool::Text,
            H => Tool::Hand,
            Z => Tool::Zoom,
            _ => return None,
        })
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
    pub focus: bool,
    pub popup: bool,
}

/// Objet texte en cours de saisie.
pub struct TextEditing {
    pub shot: u64,
    pub node: NodeId,
    pub focus: bool,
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
}

#[derive(Clone, Debug, PartialEq)]
pub enum After {
    New(Box<Project>),
    Open,
    OpenPath(std::path::PathBuf),
    Home,
    Quit,
}

pub enum Dialog {
    Unsaved(After),
    Name { title: &'static str, text: String, what: NameWhat, focus: bool },
    Message { title: String, text: String },
    Shortcuts,
    About,
    Agents(Vec<crate::agents::Row>),
    Settings(crate::settings::Page),
    Export(ExportArgs),
    Confirm { title: String, text: String, ok: &'static str, what: ConfirmWhat },
    NewProject(Box<crate::newdoc::NewDoc>),
}

#[derive(Clone, Copy, PartialEq)]
pub enum NameWhat {
    Template,
    Preset,
    Sequence,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
    Pdf,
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
}

#[derive(Clone, PartialEq)]
pub enum ConfirmWhat {
    DeleteFile(std::path::PathBuf),
    DeleteField(usize),
    OverwriteTemplate(String),
    /// Images à écrire dans un dossier qui en contient déjà de même nom.
    OverwriteImages(std::path::PathBuf, ExportArgs),
}
