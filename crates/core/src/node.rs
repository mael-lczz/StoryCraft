//! Objets dessinés dans une case. La géométrie est « cuite » : pas de transformation stockée sur les
//! tracés ; `rot` garde l'orientation de la boîte pour la sélection.

use crate::assets::Assets;
use crate::color::Rgba;
use crate::fonts::{self, FontId};
use crate::paint::Roles;
use crate::scene::{Op, Scene, Stroke};
use kurbo::{Affine, BezPath, ParamCurveNearest, Point, Rect, Shape, Vec2};
use serde::{Deserialize, Serialize};

pub type NodeId = u64;

fn yes() -> bool {
    true
}
fn is_true(b: &bool) -> bool {
    *b
}
fn is_false(b: &bool) -> bool {
    !*b
}
fn one() -> f64 {
    1.0
}
fn is_one(v: &f64) -> bool {
    *v == 1.0
}
fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Anchor {
    pub p: Point,
    #[serde(default, rename = "in", skip_serializing_if = "Option::is_none")]
    pub hin: Option<Point>,
    #[serde(default, rename = "out", skip_serializing_if = "Option::is_none")]
    pub hout: Option<Point>,
}

impl Anchor {
    pub fn corner(x: f64, y: f64) -> Self {
        Anchor { p: Point::new(x, y), hin: None, hout: None }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SubPath {
    pub anchors: Vec<Anchor>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub closed: bool,
}

impl SubPath {
    pub fn to_bez(&self, out: &mut BezPath) {
        let Some(first) = self.anchors.first() else { return };
        out.move_to(first.p);
        let mut seg = |a: &Anchor, b: &Anchor| match (a.hout, b.hin) {
            (None, None) => out.line_to(b.p),
            (o, i) => out.curve_to(o.unwrap_or(a.p), i.unwrap_or(b.p), b.p),
        };
        for w in self.anchors.windows(2) {
            seg(&w[0], &w[1]);
        }
        if self.closed && self.anchors.len() > 1 {
            seg(self.anchors.last().unwrap(), first);
            out.close_path();
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Style {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<Rgba>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Rgba>,
    pub width: f64,
    /// Longueurs tiret/espace ; `None` = trait plein.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dash: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub head_start: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub head_end: bool,
}

impl Default for Style {
    fn default() -> Self {
        Style { stroke: Some(Rgba::INK), fill: None, width: 7.0, dash: None, head_start: false, head_end: false }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextBody {
    pub text: String,
    pub size: f64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    #[serde(default)]
    pub align: TextAlign,
    pub color: Rgba,
    /// Repère local (coin haut gauche du bloc) → case.
    pub m: Affine,
}

impl TextBody {
    pub fn font(&self) -> FontId {
        if self.bold { FontId::SemiBold } else { FontId::Regular }
    }
    pub fn line_height(&self) -> f64 {
        self.size * 1.2
    }
    pub fn local_size(&self) -> (f64, f64) {
        let w = self.text.split('\n').map(|l| fonts::width(self.font(), self.size, l)).fold(0.0, f64::max);
        (w.max(self.size * 0.3), self.text.split('\n').count().max(1) as f64 * self.line_height())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImageBody {
    pub asset: String,
    pub w: f64,
    pub h: f64,
    /// Pixels de l'image → case.
    pub m: Affine,
    /// Partie visible, en pixels de l'image.
    pub crop: Rect,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Kind {
    Path { paths: Vec<SubPath>, style: Style },
    Text(TextBody),
    Image(ImageBody),
    Group { children: Vec<Node> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    #[serde(default)]
    pub id: NodeId,
    pub name: String,
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub visible: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    /// Rotation de la boîte, en radians.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rot: f64,
    /// De 0 (invisible) à 1 ; un groupe est traité d'un bloc.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub opacity: f64,
    /// Cadre de fin : garde toujours le ratio du projet.
    #[serde(default, skip_serializing_if = "is_false")]
    pub end_frame: bool,
    /// Dans un groupe : ce que suivent le fond et le trait (voir `paint`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roles: Option<Roles>,
    #[serde(flatten)]
    pub kind: Kind,
}

/// Effet d'une transformation sur l'orientation de la boîte.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RotChange {
    Keep,
    Add(f64),
    Flip,
}

/// Boîte orientée : `to_frame` va du repère de la boîte (centré, non tourné) vers la case.
#[derive(Clone, Copy, Debug)]
pub struct Obb {
    pub rect: Rect,
    pub rot: f64,
}

impl Obb {
    pub fn to_frame(&self) -> Affine {
        Affine::rotate(self.rot)
    }
    pub fn center(&self) -> Point {
        self.to_frame() * self.rect.center()
    }
    /// Coin ou milieu de côté : `u`, `v` de 0 à 1.
    pub fn at(&self, u: f64, v: f64) -> Point {
        let r = self.rect;
        self.to_frame() * Point::new(r.x0 + r.width() * u, r.y0 + r.height() * v)
    }
    pub fn contains(&self, p: Point, tol: f64) -> bool {
        self.rect.inflate(tol, tol).contains(self.to_frame().inverse() * p)
    }
    /// Redimensionne autour du point (u, v) de la boîte.
    pub fn scale_about(&self, u: f64, v: f64, sx: f64, sy: f64) -> Affine {
        let o = self.at(u, v).to_vec2();
        Affine::translate(o) * Affine::rotate(self.rot) * Affine::scale_non_uniform(sx, sy) * Affine::rotate(-self.rot) * Affine::translate(-o)
    }
}

impl Node {
    pub fn new(name: impl Into<String>, kind: Kind) -> Node {
        Node { id: 0, name: name.into(), visible: true, locked: false, rot: 0.0, opacity: 1.0, end_frame: false, roles: None, kind }
    }
    pub fn path(name: impl Into<String>, paths: Vec<SubPath>, style: Style) -> Node {
        Node::new(name, Kind::Path { paths, style })
    }
    pub fn group(name: impl Into<String>, children: Vec<Node>) -> Node {
        Node::new(name, Kind::Group { children })
    }
    pub fn is_group(&self) -> bool {
        matches!(self.kind, Kind::Group { .. })
    }
    pub fn children(&self) -> &[Node] {
        if let Kind::Group { children } = &self.kind { children } else { &[] }
    }

    /// Visite ce nœud et tous ses descendants.
    pub fn walk(&self, f: &mut dyn FnMut(&Node)) {
        f(self);
        for c in self.children() {
            c.walk(f);
        }
    }
    pub fn walk_mut(&mut self, f: &mut dyn FnMut(&mut Node)) {
        f(self);
        if let Kind::Group { children } = &mut self.kind {
            for c in children {
                c.walk_mut(f);
            }
        }
    }

    pub fn transform(&mut self, a: Affine, rot: RotChange, scale_strokes: bool) {
        match rot {
            RotChange::Keep => {}
            RotChange::Add(r) => self.rot = normalize_angle(self.rot + r),
            RotChange::Flip => self.rot = normalize_angle(-self.rot),
        }
        let k = a.determinant().abs().sqrt();
        match &mut self.kind {
            Kind::Path { paths, style } => {
                for an in paths.iter_mut().flat_map(|s| &mut s.anchors) {
                    an.p = a * an.p;
                    an.hin = an.hin.map(|p| a * p);
                    an.hout = an.hout.map(|p| a * p);
                }
                if scale_strokes && (k - 1.0).abs() > 1e-9 {
                    style.width *= k;
                    style.dash = style.dash.map(|d| [d[0] * k, d[1] * k]);
                }
            }
            Kind::Text(t) => t.m = a * t.m,
            Kind::Image(i) => i.m = a * i.m,
            Kind::Group { children } => {
                for c in children {
                    c.transform(a, rot, scale_strokes);
                }
            }
        }
    }

    pub fn translate(&mut self, d: Vec2) {
        self.transform(Affine::translate(d), RotChange::Keep, false);
    }

    /// Étendue de la géométrie après application de `a` (sans l'épaisseur du trait).
    pub fn bounds_in(&self, a: Affine) -> Option<Rect> {
        let quad = |m: Affine, r: Rect| {
            let m = a * m;
            let mut b = Rect::from_points(m * Point::new(r.x0, r.y0), m * Point::new(r.x1, r.y1));
            b = b.union_pt(m * Point::new(r.x1, r.y0)).union_pt(m * Point::new(r.x0, r.y1));
            b
        };
        match &self.kind {
            Kind::Path { .. } => {
                let p = a * self.bez();
                if p.elements().is_empty() { None } else { Some(p.bounding_box()) }
            }
            Kind::Text(t) => {
                let (w, h) = t.local_size();
                Some(quad(t.m, Rect::new(0.0, 0.0, w, h)))
            }
            Kind::Image(i) => Some(quad(i.m, i.crop)),
            Kind::Group { children } => children.iter().filter_map(|c| c.bounds_in(a)).reduce(|a, b| a.union(b)),
        }
    }
    pub fn bounds(&self) -> Option<Rect> {
        self.bounds_in(Affine::IDENTITY)
    }
    pub fn obb(&self) -> Option<Obb> {
        Some(Obb { rect: self.bounds_in(Affine::rotate(-self.rot))?, rot: self.rot })
    }

    pub fn bez(&self) -> BezPath {
        let mut b = BezPath::new();
        if let Kind::Path { paths, .. } = &self.kind {
            for s in paths {
                s.to_bez(&mut b);
            }
        }
        b
    }

    /// Identifiant de la feuille touchée, du dessus vers le dessous.
    pub fn hit(&self, p: Point, tol: f64) -> Option<NodeId> {
        if !self.visible || self.locked {
            return None;
        }
        let inside = |m: Affine, r: Rect| m.determinant().abs() > 1e-12 && r.inflate(0.01, 0.01).contains(m.inverse() * p);
        let hit = match &self.kind {
            Kind::Path { style, .. } => {
                let b = self.bez();
                let tol = tol + style.width * 0.5;
                style.fill.is_some_and(|c| c.0[3] > 0) && self.inside(p, true)
                    || self.with_heads().1.contains(p)
                    || b.bounding_box().inflate(tol, tol).contains(p) && b.segments().any(|s| s.nearest(p, 0.5).distance_sq <= tol * tol)
            }
            Kind::Text(t) => {
                let (w, h) = t.local_size();
                inside(t.m, Rect::new(0.0, 0.0, w, h))
            }
            Kind::Image(i) => inside(i.m, i.crop),
            Kind::Group { children } => return children.iter().rev().find_map(|c| c.hit(p, tol)),
        };
        hit.then_some(self.id)
    }

    /// `p` est dans un sous-tracé fermé (ou refermé d'office, comme le fait le remplissage).
    fn inside(&self, p: Point, open: bool) -> bool {
        let Kind::Path { paths, .. } = &self.kind else { return false };
        let mut b = BezPath::new();
        for s in paths.iter().filter(|s| s.anchors.len() > 1 && (open || s.closed)) {
            s.to_bez(&mut b);
            if !s.closed {
                b.close_path();
            }
        }
        b.contains(p)
    }

    /// Prise large, quand rien n'est dessiné sous `p` : intérieur d'une forme fermée sans fond, ou boîte
    /// d'un groupe. Rend l'étendue et l'objet le plus petit. Les cadres de fin et ce qui dépasse
    /// `max_area` ne se prennent que par leur trait, pour laisser passer le cadre de sélection.
    pub fn hit_loose(&self, p: Point, tol: f64, max_area: f64) -> Option<(f64, NodeId)> {
        if !self.visible || self.locked || self.end_frame {
            return None;
        }
        let own = match &self.kind {
            Kind::Path { .. } => self.inside(p, false),
            Kind::Group { children } => {
                let mut framed = false;
                self.walk(&mut |n| framed |= n.end_frame);
                let inner = children.iter().rev().filter_map(|c| c.hit_loose(p, tol, max_area)).min_by(|a, b| a.0.total_cmp(&b.0));
                if inner.is_some() {
                    return inner;
                }
                !framed && self.obb().is_some_and(|o| o.contains(p, tol))
            }
            _ => false,
        };
        let area = self.bounds()?.area();
        (own && area <= max_area).then_some((area, self.id))
    }

    /// Ajoute le dessin du nœud à la scène. `m` va de la case vers la page.
    pub fn draw(&self, m: Affine, scene: &mut Scene, assets: &Assets) {
        let alpha = self.opacity.clamp(0.0, 1.0);
        if !self.visible || alpha <= 0.0 {
            return;
        }
        // Un objet fait de plusieurs tracés s'estompe d'un bloc : sinon ils se verraient l'un sous l'autre.
        if alpha < 1.0 && !self.single_paint() {
            let Some(b) = self.bounds() else { return };
            let start = scene.ops.len();
            let mut reach = 0.0_f64;
            self.walk(&mut |n| {
                if let Kind::Path { style, .. } = &n.kind {
                    reach = reach.max(style.width * 3.0);
                }
            });
            let bounds = m.transform_rect_bbox(b.inflate(reach + 2.0, reach + 2.0));
            scene.ops.push(Op::PushLayer { opacity: alpha, bounds });
            self.draw_solid(m, scene, assets, 1.0);
            if scene.ops.len() == start + 1 {
                scene.ops.pop();
            } else {
                scene.ops.push(Op::PopLayer);
            }
            return;
        }
        self.draw_solid(m, scene, assets, alpha);
    }

    /// Un seul tracé de couleur : l'opacité se multiplie à celle de la couleur.
    fn single_paint(&self) -> bool {
        match &self.kind {
            Kind::Path { style, .. } => {
                let stroke = style.stroke.is_some() && style.width > 0.0;
                !(stroke && (style.fill.is_some() || style.head_start || style.head_end))
            }
            Kind::Text(_) => true,
            _ => false,
        }
    }

    fn draw_solid(&self, m: Affine, scene: &mut Scene, assets: &Assets, alpha: f64) {
        let fade = |c: Rgba| Rgba([c.0[0], c.0[1], c.0[2], (c.0[3] as f64 * alpha).round() as u8]);
        let k = m.determinant().abs().sqrt();
        match &self.kind {
            Kind::Path { style, .. } => {
                let mut style = style.clone();
                (style.fill, style.stroke) = (style.fill.map(fade), style.stroke.map(fade));
                let (path, heads) = self.with_heads();
                let stroke = style.stroke.filter(|_| style.width > 0.0).map(|color| Stroke {
                    color,
                    width: style.width * k,
                    dash: style.dash.map(|d| [d[0] * k, d[1] * k]),
                    round: true,
                });
                if style.fill.is_some() && !heads.elements().is_empty() {
                    scene.ops.push(Op::Path { path: m * self.bez(), fill: style.fill, stroke: None });
                    scene.ops.push(Op::Path { path: m * path, fill: None, stroke });
                } else {
                    scene.ops.push(Op::Path { path: m * path, fill: style.fill, stroke });
                }
                if !heads.elements().is_empty() {
                    scene.ops.push(Op::Path { path: m * heads, fill: style.stroke, stroke: None });
                }
            }
            Kind::Text(t) => {
                let (w, _) = t.local_size();
                let f = fonts::font(t.font());
                let lh = t.line_height();
                let base = (lh - (f.ascent + f.descent) * t.size) / 2.0 + f.ascent * t.size;
                for (i, line) in t.text.split('\n').enumerate() {
                    if line.is_empty() {
                        continue;
                    }
                    let lw = fonts::width(t.font(), t.size, line);
                    let x = match t.align {
                        TextAlign::Left => 0.0,
                        TextAlign::Center => (w - lw) / 2.0,
                        TextAlign::Right => w - lw,
                    };
                    let place = m * t.m * Affine::translate((x, i as f64 * lh + base));
                    scene.ops.push(Op::Text { text: line.into(), font: t.font(), size: t.size, color: fade(t.color), m: place });
                }
            }
            Kind::Image(i) => {
                if assets.get(&i.asset).is_none() {
                    return;
                }
                scene.ops.push(Op::PushClip(m * i.m * i.crop.to_path(0.1)));
                scene.ops.push(Op::Image { asset: i.asset.clone(), m: m * i.m });
                scene.ops.push(Op::PopClip);
            }
            Kind::Group { children } => {
                for c in children {
                    c.draw(m, scene, assets);
                }
            }
        }
    }

    /// Tracé raccourci et pointes de flèche pleines.
    fn with_heads(&self) -> (BezPath, BezPath) {
        let Kind::Path { paths, style } = &self.kind else { return Default::default() };
        let mut heads = BezPath::new();
        if !(style.head_start || style.head_end) || style.stroke.is_none() {
            return (self.bez(), heads);
        }
        let mut body = BezPath::new();
        for s in paths {
            let mut one = BezPath::new();
            s.to_bez(&mut one);
            if s.closed || s.anchors.len() < 2 {
                body.extend(one.elements().iter().copied());
                continue;
            }
            let total = one.perimeter(0.5);
            let len = (style.width * 4.2).min(total * if style.head_start && style.head_end { 0.45 } else { 0.9 });
            let poly = flatten(&one);
            let (mut a, mut b) = (0.0, total);
            if style.head_end {
                head(&mut heads, &poly, total, len, style.width);
                b -= len * 0.6;
            }
            if style.head_start {
                let rev: Vec<Point> = poly.iter().rev().copied().collect();
                head(&mut heads, &rev, total, len, style.width);
                a += len * 0.6;
            }
            trim(&mut body, &one, a, b);
        }
        (body, heads)
    }
}

pub fn normalize_angle(a: f64) -> f64 {
    let t = std::f64::consts::TAU;
    let r = (a + t / 2.0).rem_euclid(t) - t / 2.0;
    if r.abs() < 1e-9 { 0.0 } else { r }
}

fn flatten(b: &BezPath) -> Vec<Point> {
    let mut v: Vec<Point> = Vec::new();
    kurbo::flatten(b.elements().iter().copied(), 0.2, |el| {
        if let kurbo::PathEl::MoveTo(p) | kurbo::PathEl::LineTo(p) = el
            && v.last().is_none_or(|q| q.distance(p) > 1e-6)
        {
            v.push(p);
        }
    });
    v
}

fn along(poly: &[Point], mut d: f64) -> Point {
    for w in poly.windows(2) {
        let l = w[0].distance(w[1]);
        if d <= l && l > 0.0 {
            return w[0].lerp(w[1], d / l);
        }
        d -= l;
    }
    *poly.last().unwrap()
}

fn head(out: &mut BezPath, poly: &[Point], total: f64, len: f64, width: f64) {
    if poly.len() < 2 || len <= 0.0 {
        return;
    }
    let tip = *poly.last().unwrap();
    let back = along(poly, (total - len).max(0.0));
    let dir = (tip - back).normalize();
    if !dir.is_finite() {
        return;
    }
    let n = Vec2::new(-dir.y, dir.x) * (len * 0.48).max(width * 0.9);
    let base = tip - dir * len;
    out.move_to(tip);
    out.line_to(base + n);
    out.line_to(base - n);
    out.close_path();
}

/// Garde la portion du tracé entre les longueurs `a` et `b`.
fn trim(out: &mut BezPath, path: &BezPath, a: f64, b: f64) {
    use kurbo::{ParamCurve, ParamCurveArclen};
    let mut pos = 0.0;
    let mut started = false;
    for seg in path.segments() {
        let l = seg.arclen(0.1);
        let (s0, s1) = (pos, pos + l);
        pos = s1;
        if s1 <= a || s0 >= b || l <= 0.0 {
            continue;
        }
        let t0 = if s0 < a { seg.inv_arclen(a - s0, 0.1) } else { 0.0 };
        let t1 = if s1 > b { seg.inv_arclen(b - s0, 0.1) } else { 1.0 };
        let part = seg.subsegment(t0..t1);
        if !started {
            out.move_to(part.start());
            started = true;
        }
        out.push(part.as_path_el());
    }
}

// --- Listes de nœuds ---------------------------------------------------------------------------

pub fn find(nodes: &[Node], id: NodeId) -> Option<&Node> {
    nodes.iter().find_map(|n| if n.id == id { Some(n) } else { find(n.children(), id) })
}

pub fn find_mut(nodes: &mut [Node], id: NodeId) -> Option<&mut Node> {
    for n in nodes {
        if n.id == id {
            return Some(n);
        }
        if let Kind::Group { children } = &mut n.kind
            && let Some(f) = find_mut(children, id)
        {
            return Some(f);
        }
    }
    None
}

/// Ancêtre de premier niveau qui contient `id`.
pub fn top_of(nodes: &[Node], id: NodeId) -> Option<NodeId> {
    nodes.iter().find(|n| n.id == id || find(n.children(), id).is_some()).map(|n| n.id)
}

/// Liste (niveau) qui contient directement `id`, et sa position.
pub fn parent_list(nodes: &mut Vec<Node>, id: NodeId) -> Option<(&mut Vec<Node>, usize)> {
    if let Some(i) = nodes.iter().position(|n| n.id == id) {
        return Some((nodes, i));
    }
    for n in nodes.iter_mut() {
        if let Kind::Group { children } = &mut n.kind
            && find(children, id).is_some()
        {
            return parent_list(children, id);
        }
    }
    None
}

pub fn remove(nodes: &mut Vec<Node>, id: NodeId) -> Option<Node> {
    let (list, i) = parent_list(nodes, id)?;
    let n = list.remove(i);
    prune_empty(nodes);
    Some(n)
}

fn prune_empty(nodes: &mut Vec<Node>) {
    nodes.retain_mut(|n| {
        if let Kind::Group { children } = &mut n.kind {
            prune_empty(children);
            return !children.is_empty();
        }
        true
    });
}

/// Boîte d'une sélection : orientée pour un seul objet, droite pour plusieurs.
pub fn selection_obb(nodes: &[Node], ids: &[NodeId]) -> Option<Obb> {
    if let [id] = ids {
        return find(nodes, *id)?.obb();
    }
    let rect = ids.iter().filter_map(|id| find(nodes, *id)?.bounds()).reduce(|a, b| a.union(b))?;
    Some(Obb { rect, rot: 0.0 })
}

// --- Formes ------------------------------------------------------------------------------------

pub fn line_path(a: Point, b: Point) -> Vec<SubPath> {
    vec![SubPath { anchors: vec![Anchor { p: a, hin: None, hout: None }, Anchor { p: b, hin: None, hout: None }], closed: false }]
}

pub fn rect_path(r: Rect) -> Vec<SubPath> {
    let c = |x, y| Anchor::corner(x, y);
    vec![SubPath { anchors: vec![c(r.x0, r.y0), c(r.x1, r.y0), c(r.x1, r.y1), c(r.x0, r.y1)], closed: true }]
}

pub fn rounded_rect_path(r: Rect, rad: f64) -> Vec<SubPath> {
    const K: f64 = 0.5522847498;
    let k = rad * (1.0 - K);
    let mut v = Vec::new();
    let corners = [(r.x0, r.y0, 1.0, 1.0), (r.x1, r.y0, -1.0, 1.0), (r.x1, r.y1, -1.0, -1.0), (r.x0, r.y1, 1.0, -1.0)];
    for (i, (x, y, dx, dy)) in corners.into_iter().enumerate() {
        let on_v = Anchor { p: Point::new(x, y + dy * rad), hin: None, hout: None };
        let on_h = Anchor { p: Point::new(x + dx * rad, y), hin: None, hout: None };
        let (hv, hh) = (Point::new(x, y + dy * k), Point::new(x + dx * k, y));
        if i % 2 == 0 {
            v.push(Anchor { hout: Some(hv), ..on_v });
            v.push(Anchor { hin: Some(hh), ..on_h });
        } else {
            v.push(Anchor { hout: Some(hh), ..on_h });
            v.push(Anchor { hin: Some(hv), ..on_v });
        }
    }
    vec![SubPath { anchors: v, closed: true }]
}

pub fn ellipse_path(r: Rect) -> Vec<SubPath> {
    const K: f64 = 0.5522847498;
    let (c, rx, ry) = (r.center(), r.width() / 2.0, r.height() / 2.0);
    let a = |dx: f64, dy: f64, tx: f64, ty: f64| Anchor {
        p: c + Vec2::new(dx * rx, dy * ry),
        hin: Some(c + Vec2::new(dx * rx - tx * rx * K, dy * ry - ty * ry * K)),
        hout: Some(c + Vec2::new(dx * rx + tx * rx * K, dy * ry + ty * ry * K)),
    };
    vec![SubPath { anchors: vec![a(0.0, -1.0, 1.0, 0.0), a(1.0, 0.0, 0.0, 1.0), a(0.0, 1.0, -1.0, 0.0), a(-1.0, 0.0, 0.0, -1.0)], closed: true }]
}

pub fn polygon_path(r: Rect, sides: usize) -> Vec<SubPath> {
    let n = sides.max(3);
    // Points du polygone régulier, ajustés à la boîte tracée.
    let pts: Vec<Point> = (0..n)
        .map(|i| {
            let a = -std::f64::consts::FRAC_PI_2 + i as f64 * std::f64::consts::TAU / n as f64;
            Point::new(a.cos(), a.sin())
        })
        .collect();
    let b = pts.iter().fold(Rect::from_points(pts[0], pts[0]), |b, p| b.union_pt(*p));
    let anchors = pts
        .iter()
        .map(|p| Anchor::corner(r.x0 + (p.x - b.x0) / b.width() * r.width(), r.y0 + (p.y - b.y0) / b.height() * r.height()))
        .collect();
    vec![SubPath { anchors, closed: true }]
}

// --- Images --------------------------------------------------------------------------------------

/// Recadre et place l'image pour couvrir exactement `f`.
pub fn cover(i: &mut ImageBody, f: Rect) {
    let k = (f.width() / i.w).max(f.height() / i.h);
    let (cw, ch) = (f.width() / k, f.height() / k);
    i.crop = Rect::from_center_size((i.w / 2.0, i.h / 2.0), (cw, ch));
    i.m = Affine::translate((f.x0 - i.crop.x0 * k, f.y0 - i.crop.y0 * k)) * Affine::scale(k);
}
