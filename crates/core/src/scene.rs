//! Liste d'affichage : la seule description du dessin, partagée par l'aperçu et l'export PDF.

use crate::color::Rgba;
use crate::fonts::FontId;
use kurbo::{Affine, BezPath, Rect};

#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub color: Rgba,
    pub width: f64,
    pub dash: Option<[f64; 2]>,
    pub round: bool,
}

#[derive(Clone, Debug)]
pub enum Op {
    Path { path: BezPath, fill: Option<Rgba>, stroke: Option<Stroke> },
    /// `m` place l'origine de la ligne de base ; `size` est la taille avant transformation.
    Text { text: String, font: FontId, size: f64, color: Rgba, m: Affine },
    /// `m` va des pixels de l'image vers la page.
    Image { asset: String, m: Affine },
    PushClip(BezPath),
    PopClip,
    /// Ce qui suit, jusqu'à `PopLayer`, est dessiné d'un bloc puis estompé. `bounds` : son étendue sur la page.
    PushLayer { opacity: f64, bounds: Rect },
    PopLayer,
}

#[derive(Clone, Debug, Default)]
pub struct Scene {
    pub w: f64,
    pub h: f64,
    pub ops: Vec<Op>,
}

impl Scene {
    pub fn fill(&mut self, path: impl Into<BezPath>, color: Rgba) {
        self.ops.push(Op::Path { path: path.into(), fill: Some(color), stroke: None });
    }
    pub fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, width: f64, color: Rgba) {
        let mut p = BezPath::new();
        p.move_to((x1, y1));
        p.line_to((x2, y2));
        self.ops.push(Op::Path { path: p, fill: None, stroke: Some(Stroke { color, width, dash: None, round: false }) });
    }
    pub fn text(&mut self, x: f64, y: f64, size: f64, font: FontId, color: Rgba, text: impl Into<String>) {
        let text = text.into();
        if !text.is_empty() {
            self.ops.push(Op::Text { text, font, size, color, m: Affine::translate((x, y)) });
        }
    }
}
