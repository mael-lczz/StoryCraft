//! Grille de perspective d'un plan : un à trois points de fuite et leurs fuyantes. Elle aide à
//! dessiner (magnétisme) et ne s'imprime jamais : seul le canevas la montre.

use kurbo::{Line, ParamCurve, ParamCurveNearest, Point, Rect, Vec2};
use serde::{Deserialize, Serialize};

fn density() -> u32 {
    Perspective::DENSITY
}
fn opacity() -> f64 {
    0.45
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Perspective {
    /// Points de fuite, en unités de case ; ils peuvent sortir de la case.
    pub points: Vec<Point>,
    /// Fuyantes par point de fuite.
    #[serde(default = "density")]
    pub density: u32,
    /// De 0 à 1.
    #[serde(default = "opacity")]
    pub opacity: f64,
}

impl Perspective {
    pub const DENSITY: u32 = 24;
    pub const MAX_POINTS: usize = 3;

    /// Grille à `n` points (1 à 3), placés pour une case `frame`.
    pub fn new(n: usize, frame: Rect) -> Self {
        let mut p = Perspective { points: Vec::new(), density: Self::DENSITY, opacity: opacity() };
        p.set_count(n, frame);
        p
    }

    /// Change le nombre de points : ceux déjà placés restent.
    pub fn set_count(&mut self, n: usize, frame: Rect) {
        let n = n.clamp(1, Self::MAX_POINTS);
        let (w, h) = (frame.width(), frame.height());
        let horizon = frame.y0 + h * 0.42;
        let spots = match n {
            1 => vec![Point::new(frame.x0 + w * 0.5, horizon)],
            _ => vec![Point::new(frame.x0 - w * 0.35, horizon), Point::new(frame.x1 + w * 0.35, horizon), Point::new(frame.x0 + w * 0.5, frame.y1 + h * 1.6)],
        };
        if self.points.len() > n {
            self.points.truncate(n);
        } else if n == 1 || self.points.is_empty() {
            self.points = spots[..n].to_vec();
        } else {
            // Un point devient deux : le premier reste et le second se place en face, sur l'horizon.
            if self.points.len() == 1 {
                let a = self.points[0];
                let b = if a.x < frame.center().x { Point::new(frame.x1 + w * 0.35, a.y) } else { Point::new(frame.x0 - w * 0.35, a.y) };
                self.points.push(b);
            }
            if n == 3 && self.points.len() == 2 {
                self.points.push(spots[2]);
            }
        }
    }

    pub fn is_finite(&self) -> bool {
        self.points.iter().all(|p| p.is_finite()) && self.opacity.is_finite()
    }

    /// Répare ce qu'un fichier retouché pourrait casser.
    pub fn sanitize(&mut self, frame: Rect) {
        self.points.retain(|p| p.is_finite());
        if self.points.is_empty() || self.points.len() > Self::MAX_POINTS {
            *self = Perspective::new(1, frame);
        }
        self.density = self.density.clamp(4, 96);
        self.opacity = if self.opacity.is_finite() { self.opacity.clamp(0.05, 1.0) } else { opacity() };
    }

    /// Fuyantes à dessiner, coupées à `area` : pour chaque point, `density` demi-droites réparties sur
    /// ce que le point voit de la zone ; et l'horizon.
    pub fn lines(&self, area: Rect) -> Vec<(usize, Point, Point)> {
        let mut out = Vec::new();
        let corners = [Point::new(area.x0, area.y0), Point::new(area.x1, area.y0), Point::new(area.x1, area.y1), Point::new(area.x0, area.y1)];
        for (k, v) in self.points.iter().enumerate() {
            let n = self.density.max(2) as usize;
            let inside = area.contains(*v);
            let (lo, hi) = if inside {
                (0.0, std::f64::consts::TAU * (1.0 - 1.0 / n as f64))
            } else {
                // Angle des coins vus du point, ramenés autour de celui du centre.
                let mid = (area.center() - *v).atan2();
                let a: Vec<f64> = corners.iter().map(|c| wrap((*c - *v).atan2() - mid)).collect();
                let (lo, hi) = a.iter().fold((f64::MAX, f64::MIN), |r, x| (r.0.min(*x), r.1.max(*x)));
                (mid + lo, mid + hi)
            };
            for i in 0..n {
                let t = lo + (hi - lo) * i as f64 / (n - 1) as f64;
                if let Some(seg) = clip_ray(*v, Vec2::from_angle(t), area) {
                    out.push((k, seg.0, seg.1));
                }
            }
        }
        if let Some(h) = self.horizon() {
            let d = h.p1 - h.p0;
            if let Some((a, b)) = clip_line(h.p0, d, area) {
                out.push((usize::MAX, a, b));
            }
        }
        out
    }

    /// Horizon : par les deux premiers points, ou horizontal par le seul point.
    pub fn horizon(&self) -> Option<Line> {
        match self.points.as_slice() {
            [] => None,
            [a] => Some(Line::new(*a, *a + Vec2::new(1.0, 0.0))),
            [a, b, ..] if (*b - *a).hypot() > 1e-6 => Some(Line::new(*a, *b)),
            [a, ..] => Some(Line::new(*a, *a + Vec2::new(1.0, 0.0))),
        }
    }

    /// Directions des fuyantes qui passent par `a` : vers chaque point, plus l'horizontale et la
    /// verticale selon le nombre de points (elles ne fuient pas en perspective à un ou deux points).
    pub fn directions(&self, a: Point) -> Vec<Vec2> {
        let mut v: Vec<Vec2> = self.points.iter().map(|p| (*p - a).normalize()).filter(|d| d.is_finite()).collect();
        if self.points.len() <= 2 {
            v.push(Vec2::new(0.0, 1.0));
        }
        if self.points.len() == 1 {
            v.push(Vec2::new(1.0, 0.0));
        }
        v
    }

    /// `p` ramené sur la fuyante issue de `a` la plus proche, à moins de `reach`.
    pub fn snap_dir(&self, a: Point, p: Point, reach: f64) -> Option<Point> {
        if (p - a).hypot() < 1e-6 {
            return None;
        }
        self.directions(a)
            .into_iter()
            .map(|d| {
                let t = (p - a).dot(d);
                let q = a + d * t;
                ((q - p).hypot(), q)
            })
            .filter(|(d, _)| *d < reach)
            .min_by(|x, y| x.0.total_cmp(&y.0))
            .map(|x| x.1)
    }

    /// `p` ramené sur une fuyante dessinée (ou sur la croisée de deux), à moins de `reach`.
    pub fn snap_point(&self, p: Point, area: Rect, reach: f64) -> Option<Point> {
        let lines = self.lines(area);
        let mut near: Vec<(f64, usize, Line)> = lines
            .iter()
            .map(|(k, a, b)| {
                let l = Line::new(*a, *b);
                let q = l.eval(l.nearest(p, 1e-6).t);
                ((q - p).hypot(), *k, l)
            })
            .filter(|x| x.0 < reach)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Une croisée de deux familles attire plus qu'une fuyante seule.
        for (i, a) in near.iter().enumerate() {
            for b in near[i + 1..].iter().filter(|b| b.1 != a.1) {
                if let Some(x) = intersect(a.2, b.2).filter(|x| (*x - p).hypot() < reach) {
                    return Some(x);
                }
            }
        }
        near.first().map(|x| x.2.eval(x.2.nearest(p, 1e-6).t))
    }
}

/// Angle ramené entre -π et π.
fn wrap(a: f64) -> f64 {
    let t = std::f64::consts::TAU;
    let a = a.rem_euclid(t);
    if a > t / 2.0 { a - t } else { a }
}

fn intersect(a: Line, b: Line) -> Option<Point> {
    let (d1, d2) = (a.p1 - a.p0, b.p1 - b.p0);
    let den = d1.cross(d2);
    if den.abs() < 1e-9 {
        return None;
    }
    let t = (b.p0 - a.p0).cross(d2) / den;
    Some(a.p0 + d1 * t)
}

/// Partie de la demi-droite `o + t·d` (t ≥ 0) dans `r`.
fn clip_ray(o: Point, d: Vec2, r: Rect) -> Option<(Point, Point)> {
    clip(o, d, r, 0.0)
}

/// Partie de la droite `o + t·d` dans `r`.
fn clip_line(o: Point, d: Vec2, r: Rect) -> Option<(Point, Point)> {
    clip(o, d, r, f64::NEG_INFINITY)
}

fn clip(o: Point, d: Vec2, r: Rect, t0: f64) -> Option<(Point, Point)> {
    let (mut lo, mut hi) = (t0, f64::INFINITY);
    for (p, q0, q1) in [(d.x, o.x - r.x0, r.x1 - o.x), (d.y, o.y - r.y0, r.y1 - o.y)] {
        if p.abs() < 1e-12 {
            if q0 < 0.0 || q1 < 0.0 {
                return None;
            }
            continue;
        }
        let (a, b) = ((-q0) / p, q1 / p);
        let (a, b) = if a < b { (a, b) } else { (b, a) };
        lo = lo.max(a);
        hi = hi.min(b);
    }
    (lo < hi && hi.is_finite() && lo.is_finite()).then(|| (o + d * lo, o + d * hi))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Rect {
        Rect::new(0.0, 0.0, 1600.0, 900.0)
    }

    #[test]
    fn points_et_fuyantes() {
        let mut g = Perspective::new(1, frame());
        assert_eq!(g.points.len(), 1);
        let l = g.lines(frame());
        // Point dans la case : des fuyantes tout autour, plus l'horizon.
        assert_eq!(l.len(), Perspective::DENSITY as usize + 1);
        assert!(l.iter().all(|(_, a, b)| frame().inflate(1e-6, 1e-6).contains(*a) && frame().inflate(1e-6, 1e-6).contains(*b)));
        g.set_count(2, frame());
        assert_eq!(g.points[0], Perspective::new(1, frame()).points[0], "le premier point reste");
        assert_eq!(g.points[1].y, g.points[0].y);
        g.set_count(3, frame());
        assert_eq!(g.points.len(), 3);
        g.set_count(2, frame());
        assert_eq!(g.points.len(), 2);
        // Points hors de la case : toutes les fuyantes la traversent.
        let g = Perspective::new(2, frame());
        let l = g.lines(frame());
        assert!(l.len() >= 2 * Perspective::DENSITY as usize - 2, "{}", l.len());
    }

    #[test]
    fn magnetisme() {
        let g = Perspective { points: vec![Point::new(800.0, 400.0)], density: 24, opacity: 0.5 };
        // Presque vers le point de fuite : ramené sur la fuyante.
        let a = Point::new(0.0, 800.0);
        let q = g.snap_dir(a, Point::new(400.0, 610.0), 20.0).unwrap();
        assert!((q - a).cross(Point::new(800.0, 400.0) - a).abs() < 1e-6);
        // Presque horizontal : ramené à l'horizontale.
        assert_eq!(g.snap_dir(a, Point::new(500.0, 805.0), 20.0), Some(Point::new(500.0, 800.0)));
        assert_eq!(g.snap_dir(a, Point::new(500.0, 1000.0), 20.0), None);
        // Un point près d'une fuyante dessinée s'y pose.
        let p = Point::new(1500.0, 400.0 + 3.0);
        let s = g.snap_point(p, frame(), 10.0).unwrap();
        assert!((s - p).hypot() < 10.0);
        assert!((s.y - 400.0).abs() < 1e-6, "l'horizon");
    }

    #[test]
    fn reparer() {
        let mut g = Perspective { points: vec![Point::new(f64::NAN, 0.0)], density: 0, opacity: 9.0 };
        g.sanitize(frame());
        assert_eq!(g.points.len(), 1);
        assert!(g.is_finite());
        assert_eq!((g.density, g.opacity), (Perspective::DENSITY, 0.45));
        let mut g = Perspective { points: vec![Point::ZERO; 5], density: 1000, opacity: 0.0 };
        g.sanitize(frame());
        assert_eq!((g.points.len(), g.density, g.opacity), (1, Perspective::DENSITY, 0.45));
    }
}
