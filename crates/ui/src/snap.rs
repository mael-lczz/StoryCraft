//! Magnétisme : bords et centre de la case et des autres objets.

use kurbo::{Point, Rect, Vec2};
use storycraft_core::{Node, NodeId, find};

/// Distance d'accroche, en points d'écran.
pub const REACH: f64 = 6.0;

/// Ligne d'alignement à montrer, dans le repère de la case.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    pub vertical: bool,
    pub at: f64,
    pub from: f64,
    pub to: f64,
}

#[derive(Clone, Copy)]
struct Line {
    at: f64,
    from: f64,
    to: f64,
}

/// Lignes sur lesquelles s'accrocher.
#[derive(Default)]
pub struct Targets {
    xs: Vec<Line>,
    ys: Vec<Line>,
}

impl Targets {
    /// Tout ce qui est visible, sauf les objets `moving` eux-mêmes.
    pub fn new(frame: Rect, items: &[Node], moving: &[NodeId]) -> Self {
        let mut t = Targets::default();
        t.add(frame);
        t.walk(items, moving);
        t
    }

    fn add(&mut self, r: Rect) {
        let c = r.center();
        self.xs.extend([r.x0, c.x, r.x1].map(|at| Line { at, from: r.y0, to: r.y1 }));
        self.ys.extend([r.y0, c.y, r.y1].map(|at| Line { at, from: r.x0, to: r.x1 }));
    }

    fn walk(&mut self, items: &[Node], moving: &[NodeId]) {
        for n in items.iter().filter(|n| n.visible && !moving.contains(&n.id)) {
            // Dans un groupe dont une partie bouge, on s'accroche aux autres parties.
            if moving.iter().any(|id| find(n.children(), *id).is_some()) {
                self.walk(n.children(), moving);
            } else if let Some(b) = n.bounds() {
                self.add(b);
            }
        }
    }

    /// Décalage qui accroche un des `values` à la ligne la plus proche.
    fn nearest(lines: &[Line], values: &[f64], reach: f64) -> Option<(f64, Line)> {
        let all = lines.iter().flat_map(|l| values.iter().map(move |v| (l.at - v, *l)));
        all.filter(|x| x.0.abs() <= reach).min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
    }

    /// Déplacement à ajouter pour accrocher la boîte `r`, sur les axes permis.
    pub fn rect(&self, r: Rect, reach: f64, axes: (bool, bool)) -> Vec2 {
        let c = r.center();
        let x = if axes.0 { Self::nearest(&self.xs, &[r.x0, c.x, r.x1], reach) } else { None };
        let y = if axes.1 { Self::nearest(&self.ys, &[r.y0, c.y, r.y1], reach) } else { None };
        Vec2::new(x.map_or(0.0, |x| x.0), y.map_or(0.0, |y| y.0))
    }

    pub fn point(&self, p: Point, reach: f64, axes: (bool, bool)) -> Point {
        p + self.rect(Rect::from_points(p, p), reach, axes)
    }

    /// Repères que la boîte `r` touche vraiment.
    pub fn guides(&self, r: Rect) -> Vec<Guide> {
        let c = r.center();
        let mut out: Vec<Guide> = Vec::new();
        for (vertical, lines, values, (lo, hi)) in [(true, &self.xs, [r.x0, c.x, r.x1], (r.y0, r.y1)), (false, &self.ys, [r.y0, c.y, r.y1], (r.x0, r.x1))] {
            for l in lines.iter().filter(|l| values.iter().any(|v| (v - l.at).abs() < 0.01)) {
                let g = Guide { vertical, at: l.at, from: l.from.min(lo), to: l.to.max(hi) };
                // Une seule ligne par position, aussi longue que nécessaire.
                match out.iter_mut().find(|o| o.vertical == vertical && (o.at - g.at).abs() < 0.01) {
                    Some(o) => (o.from, o.to) = (o.from.min(g.from), o.to.max(g.to)),
                    None => out.push(g),
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use storycraft_core::{Style, rect_path};

    fn node(id: u64, r: Rect) -> Node {
        let mut n = Node::path("r", rect_path(r), Style::default());
        n.id = id;
        n
    }

    #[test]
    fn accroche_aux_bords_et_aux_centres() {
        let frame = Rect::new(0.0, 0.0, 1600.0, 900.0);
        let items = [node(1, Rect::new(200.0, 100.0, 400.0, 300.0)), node(2, Rect::new(1000.0, 500.0, 1100.0, 600.0))];
        let t = Targets::new(frame, &items, &[2]);
        // Bord gauche sur le bord droit du premier objet, centre vertical sur celui de la case.
        let r = Rect::new(405.0, 395.0, 505.0, 495.0);
        let d = t.rect(r, 10.0, (true, true));
        assert_eq!((d.x, d.y), (-5.0, 5.0));
        let g = t.guides(r + d);
        assert!(g.contains(&Guide { vertical: true, at: 400.0, from: 100.0, to: 500.0 }), "{g:?}");
        assert!(g.contains(&Guide { vertical: false, at: 450.0, from: 0.0, to: 1600.0 }), "{g:?}");
        // Hors de portée, ou axe interdit : rien ne bouge.
        assert_eq!(t.rect(r, 2.0, (true, true)), Vec2::ZERO);
        assert_eq!(t.rect(r, 10.0, (false, false)), Vec2::ZERO);
        // L'objet déplacé ne s'accroche pas à lui-même.
        assert_eq!(t.point(Point::new(1003.0, 700.0), 10.0, (true, true)), Point::new(1003.0, 700.0));
    }
}
