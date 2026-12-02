//! Bibliothèque de presets : personnages, flèches, cadres et décor, entièrement vectoriels.

use crate::color::Rgba;
use crate::i18n::{self, Lang};
use crate::node::*;
use crate::paint::{self, Roles, Tint};
use kurbo::{Affine, BezPath, PathEl, Point, Rect, Vec2};
use crate::tf;
use std::sync::OnceLock;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub const CATEGORIES: [&str; 5] = ["Personnages", "Flèches", "Cadres", "Décor", "Vue de dessus"];

/// Un preset prêt à déposer, en français (`label` et `nodes_in` traduisent). `nodes` contient une seule racine centrée sur (0, 0), en unités de case (1600 de large).
#[derive(Clone, Debug)]
pub struct Preset {
    pub name: String,
    pub category: &'static str,
    /// Mots-clés de recherche (sans accents, minuscules).
    pub tags: String,
    /// Couleur de la variante, pour les presets déclinés en plusieurs couleurs.
    pub color: Option<Rgba>,
    pub nodes: Vec<Node>,
}

impl Preset {
    /// Nom dans la langue `lang`.
    pub fn label(&self, lang: Lang) -> &str {
        lang.tr(&self.name)
    }
    /// Objets à déposer : calques nommés dans la langue de l'interface, textes dans celle du projet.
    pub fn nodes_in(&self, ui: Lang, project: Lang) -> Vec<Node> {
        let mut v = self.nodes.clone();
        for n in &mut v {
            n.walk_mut(&mut |n| {
                n.name = part_name(ui, &n.name);
                if let Kind::Text(t) = &mut n.kind
                    && let Some(text) = project.find(&t.text)
                {
                    let (w0, h0) = t.local_size();
                    t.text = text.into();
                    let (w1, h1) = t.local_size();
                    t.m *= Affine::translate(((w0 - w1) / 2.0, (h0 - h1) / 2.0));
                }
            });
        }
        v
    }
}

/// Nom d'une partie ; « Fenêtre 2.1 » se traduit sans son rang.
fn part_name(lang: Lang, name: &str) -> String {
    match name.rsplit_once(' ') {
        Some((head, rank)) if rank.starts_with(|c: char| c.is_ascii_digit()) => format!("{} {rank}", lang.tr(head)),
        _ => lang.tr(name).into(),
    }
}

/// Mots de recherche de chaque preset, par langue.
fn all_tags(lang: Lang) -> &'static [String] {
    static T: OnceLock<Vec<(Lang, Vec<String>)>> = OnceLock::new();
    let all = T.get_or_init(|| {
        let of = |l: Lang| library().iter().map(move |p| if l == Lang::FR { p.tags.clone() } else { fold(&format!("{} {}", p.label(l), l.preset_tags(&p.name))) });
        Lang::all().map(|l| (l, of(l).collect())).collect()
    });
    &all.iter().find(|t| t.0 == lang).unwrap_or(&all[0]).1
}

/// Preset nommé ainsi, dans n'importe quelle langue.
pub fn by_name(name: &str) -> Option<&'static Preset> {
    let same = |a: &str| words(&fold(a)).eq(words(&fold(name)));
    library().iter().find(|p| Lang::all().any(|l| same(p.label(l))))
}

/// Catégorie nommée ainsi, dans n'importe quelle langue.
pub fn category(name: &str) -> Option<&'static str> {
    CATEGORIES.into_iter().find(|c| Lang::all().any(|l| fold(l.tr(c)) == fold(name)))
}

pub fn library() -> &'static [Preset] {
    static L: OnceLock<Vec<Preset>> = OnceLock::new();
    L.get_or_init(|| {
        let mut v = Vec::new();
        characters(&mut v);
        arrows(&mut v);
        frames(&mut v);
        props(&mut v);
        top_view(&mut v);
        v
    })
}

/// Minuscules sans accents.
pub fn fold(s: &str) -> String {
    s.nfkd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).collect::<String>().replace('œ', "oe").replace('æ', "ae")
}

fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty())
}

/// Indices dans `library()` des presets dont les mots-clés contiennent tous les mots cherchés (début de mot
/// accepté) : dans la langue de l'interface, sinon dans une autre. `category` est une clé de `CATEGORIES`.
pub fn search(query: &str, category: Option<&str>) -> Vec<usize> {
    let q = fold(query);
    let q: Vec<&str> = words(&q).collect();
    let within = |l: Lang| -> Vec<usize> {
        let tags = all_tags(l);
        let found = |i: usize| q.iter().all(|w| words(&tags[i]).any(|t| t.starts_with(w)));
        library().iter().enumerate().filter(|(i, p)| category.is_none_or(|c| p.category == c) && found(*i)).map(|(i, _)| i).collect()
    };
    let ui = i18n::ui();
    std::iter::once(ui).chain(Lang::all().filter(|l| *l != ui)).map(within).find(|v| !v.is_empty()).unwrap_or_default()
}

fn add(out: &mut Vec<Preset>, category: &'static str, name: impl Into<String>, synonyms: &str, color: Option<Rgba>, root: Node) {
    let name = name.into();
    let mut root = root;
    root.name = name.clone();
    if let Some(b) = root.bounds() {
        root.translate(-b.center().to_vec2());
    }
    paint::assign_roles(&mut root);
    let tags = fold(&format!("{name} {synonyms}"));
    out.push(Preset { name, category, tags, color, nodes: vec![root] });
}

// --- Tracés ------------------------------------------------------------------------------------

const W: f64 = 9.0;

fn svg(d: &str) -> Vec<SubPath> {
    svg_paths(d).unwrap_or_else(|e| panic!("{e} : {d}"))
}

/// Sous-tracés éditables à partir d'un chemin SVG.
pub fn svg_paths(d: &str) -> Result<Vec<SubPath>, String> {
    let path = BezPath::from_svg(d).map_err(|e| tf!("chemin SVG invalide ({e})", e = e))?;
    Ok(sub_paths(&path))
}

/// Sous-tracés éditables d'un chemin.
pub fn sub_paths(path: &BezPath) -> Vec<SubPath> {
    let mut out: Vec<SubPath> = Vec::new();
    let curve = |out: &mut Vec<SubPath>, a: Point, b: Point, p: Point| {
        let s = out.last_mut().unwrap();
        s.anchors.last_mut().unwrap().hout = Some(a);
        s.anchors.push(Anchor { p, hin: Some(b), hout: None });
    };
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => out.push(SubPath { anchors: vec![Anchor::corner(p.x, p.y)], closed: false }),
            // Après une fermeture, un tracé peut reprendre de son point de départ.
            _ if el != &PathEl::ClosePath && out.last().is_none_or(|s| s.closed) => {
                let from = out.last().map_or(Point::ZERO, |s| s.anchors[0].p);
                out.push(SubPath { anchors: vec![Anchor { p: from, hin: None, hout: None }], closed: false });
                match *el {
                    PathEl::LineTo(p) => out.last_mut().unwrap().anchors.push(Anchor::corner(p.x, p.y)),
                    PathEl::QuadTo(c, p) => curve(&mut out, from.lerp(c, 2.0 / 3.0), p.lerp(c, 2.0 / 3.0), p),
                    PathEl::CurveTo(a, b, p) => curve(&mut out, a, b, p),
                    _ => {}
                }
            }
            PathEl::LineTo(p) => out.last_mut().unwrap().anchors.push(Anchor::corner(p.x, p.y)),
            PathEl::QuadTo(c, p) => {
                let from = out.last().unwrap().anchors.last().unwrap().p;
                curve(&mut out, from.lerp(c, 2.0 / 3.0), p.lerp(c, 2.0 / 3.0), p);
            }
            PathEl::CurveTo(a, b, p) => curve(&mut out, a, b, p),
            PathEl::ClosePath => {
                let s = out.last_mut().unwrap();
                s.closed = true;
                let (first, last) = (s.anchors[0].p, *s.anchors.last().unwrap());
                if s.anchors.len() > 2 && first.distance(last.p) < 1e-6 {
                    s.anchors.pop();
                    s.anchors[0].hin = last.hin;
                }
            }
        }
    }
    out
}

fn styled(fill: Option<Rgba>, width: f64) -> Style {
    Style { fill, width, ..Style::default() }
}
fn ink(name: &str, d: &str) -> Node {
    thin(name, d, W)
}
/// Trait d'encre d'épaisseur choisie.
fn thin(name: &str, d: &str, w: f64) -> Node {
    Node::path(name, svg(d), styled(None, w))
}
/// Trait blanc, pour les mèches sur fond d'encre.
fn strand(name: &str, d: &str, w: f64) -> Node {
    let mut n = Node::path(name, svg(d), Style { stroke: Some(Rgba::WHITE), ..styled(None, w) });
    n.roles = Some(Roles { stroke: Some(Tint::Paper), ..Default::default() });
    n
}
/// Forme à fond blanc.
fn shape(name: &str, d: &str) -> Node {
    Node::path(name, svg(d), styled(Some(Rgba::WHITE), W))
}
/// Forme pleine à l'encre.
fn solid(name: &str, d: &str) -> Node {
    Node::path(name, svg(d), styled(Some(Rgba::INK), 4.0))
}
fn centered(x: f64, y: f64, rx: f64, ry: f64) -> Rect {
    Rect::new(x - rx, y - ry, x + rx, y + ry)
}
fn oval(name: &str, x: f64, y: f64, rx: f64, ry: f64) -> Node {
    Node::path(name, ellipse_path(centered(x, y, rx, ry)), styled(Some(Rgba::WHITE), W))
}
fn dot(name: &str, x: f64, y: f64, rx: f64, ry: f64) -> Node {
    Node::path(name, ellipse_path(centered(x, y, rx, ry)), Style { stroke: None, ..styled(Some(Rgba::INK), 0.0) })
}
fn block(name: &str, x0: f64, y0: f64, x1: f64, y1: f64, rad: f64) -> Node {
    let r = Rect::new(x0, y0, x1, y1);
    let p = if rad > 0.0 { rounded_rect_path(r, rad) } else { rect_path(r) };
    Node::path(name, p, styled(Some(Rgba::WHITE), W))
}
fn panel(name: &str, x0: f64, y0: f64, x1: f64, y1: f64, rad: f64) -> Node {
    let mut n = block(name, x0, y0, x1, y1, rad);
    if let Kind::Path { style, .. } = &mut n.kind {
        style.width = 5.0;
    }
    n
}
fn text(name: &str, t: &str, size: f64, bold: bool, color: Rgba, x: f64, y: f64) -> Node {
    let mut b = TextBody { text: t.into(), size, bold, align: TextAlign::Center, color, m: Affine::IDENTITY };
    let (w, h) = b.local_size();
    b.m = Affine::translate((x - w / 2.0, y - h / 2.0));
    Node::new(name, Kind::Text(b))
}
fn place(mut n: Node, a: Affine) -> Node {
    n.transform(a, RotChange::Keep, false);
    n
}

/// Membre : articulations reliées, légèrement arrondies.
fn limb(name: &str, pts: &[(f64, f64)]) -> Node {
    let p: Vec<Point> = pts.iter().map(|&p| p.into()).collect();
    let mut anchors = vec![Anchor { p: p[0], hin: None, hout: None }];
    for w in p.windows(3) {
        let (a, j, b) = (w[0], w[1], w[2]);
        let r = (a.distance(j).min(j.distance(b)) * 0.4).min(24.0);
        let (s, e) = (j.lerp(a, r / a.distance(j)), j.lerp(b, r / j.distance(b)));
        anchors.push(Anchor { p: s, hin: None, hout: Some(s.lerp(j, 0.6)) });
        anchors.push(Anchor { p: e, hin: Some(e.lerp(j, 0.6)), hout: None });
    }
    anchors.push(Anchor { p: p[p.len() - 1], hin: None, hout: None });
    Node::path(name, vec![SubPath { anchors, closed: false }], styled(None, W))
}

// --- Personnages -------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum View {
    Front,
    Side,
    Back,
}
#[derive(Clone, Copy, PartialEq)]
enum Pose {
    Stand,
    Sit,
    Walk,
    Run,
}

const VIEWS: [(View, &str, &str); 3] = [
    (View::Front, "de face", "avant"),
    (View::Side, "de profil", "cote droite lateral"),
    (View::Back, "de dos", "arriere derriere"),
];

fn characters(out: &mut Vec<Preset>) {
    let poses = [
        (Pose::Stand, "debout", "debout", "immobile attente pose"),
        (Pose::Sit, "assise", "assis", "assis assise siege"),
        (Pose::Walk, "marche", "marche", "marcher marchant pas avance"),
        (Pose::Run, "course", "course", "courir court courant cours fuite sprint"),
    ];
    for fem in [true, false] {
        let (sex, syn) = if fem { ("Femme", "fille dame elle actrice") } else { ("Homme", "garcon monsieur lui acteur") };
        let syn = format!("{syn} personnage bonhomme baton personne silhouette");
        for (pose, f, m, psyn) in poses {
            for (view, label, vsyn) in VIEWS {
                let name = format!("{sex} {}, {label}", if fem { f } else { m });
                let g = Node::group("", figure(fem, pose, view));
                add(out, CATEGORIES[0], name, &format!("{syn} {psyn} {vsyn}"), None, g);
            }
        }
        for (view, label, vsyn) in VIEWS {
            let name = format!("{sex} gros plan, {label}");
            let g = Node::group("", close_up(fem, view));
            add(out, CATEGORIES[0], name, &format!("{syn} {vsyn} visage tete portrait buste plan rapproche"), None, g);
        }
    }
}

type Pts = &'static [(f64, f64)];

/// Squelette : `near`/`far` désignent le côté proche/lointain de profil, la droite/gauche du dessin sinon.
struct Skeleton {
    head: (f64, f64),
    tilt: f64,
    neck: (f64, f64),
    hip: (f64, f64),
    arm_far: Pts,
    arm_near: Pts,
    leg_far: Pts,
    leg_near: Pts,
    dress: &'static str,
    /// Plis de la robe.
    folds: &'static str,
}

fn skeleton(fem: bool, pose: Pose, side: bool) -> Skeleton {
    match (pose, side) {
        (Pose::Stand, false) => Skeleton {
            head: (0.0, -166.0),
            tilt: 0.0,
            neck: (0.0, -100.0),
            hip: (0.0, 26.0),
            arm_far: &[(0.0, -98.0), (-30.0, -92.0), (-48.0, -30.0), (-60.0, 32.0)],
            arm_near: &[(0.0, -98.0), (30.0, -92.0), (48.0, -30.0), (60.0, 32.0)],
            leg_far: &[(0.0, 26.0), (-20.0, 116.0), (-26.0, 206.0), (-50.0, 210.0)],
            leg_near: &[(0.0, 26.0), (20.0, 116.0), (26.0, 206.0), (50.0, 210.0)],
            dress: "M -24,-100 Q 0,-86 24,-100 C 26,-74 18,-54 20,-36 C 30,4 52,60 66,100 Q 0,118 -66,100 C -52,60 -30,4 -20,-36 C -18,-54 -26,-74 -24,-100 Z",
            folds: "M -14,60 L -20,88 M 18,48 L 28,86",
        },
        (Pose::Stand, true) => Skeleton {
            head: (6.0, -166.0),
            tilt: 0.0,
            neck: (0.0, -100.0),
            hip: (-2.0, 26.0),
            arm_far: &[(0.0, -94.0), (20.0, -32.0), (44.0, 22.0)],
            arm_near: if fem { &[(4.0, -86.0), (-6.0, -26.0), (8.0, 30.0)] } else { &[(0.0, -94.0), (-24.0, -34.0), (-16.0, 28.0)] },
            leg_far: &[(-2.0, 26.0), (20.0, 112.0), (22.0, 200.0), (52.0, 202.0)],
            leg_near: &[(-2.0, 26.0), (-4.0, 116.0), (-16.0, 206.0), (16.0, 210.0)],
            dress: "M -14,-100 Q 2,-92 16,-99 C 30,-76 24,-56 16,-36 C 26,10 40,60 50,98 Q 2,114 -48,100 C -42,60 -32,10 -18,-34 C -24,-60 -20,-80 -14,-100 Z",
            folds: "M 16,50 L 24,84",
        },
        (Pose::Walk, false) => Skeleton {
            head: (0.0, -166.0),
            tilt: 0.0,
            neck: (0.0, -100.0),
            hip: (0.0, 24.0),
            arm_far: &[(0.0, -98.0), (-30.0, -94.0), (-50.0, -36.0), (-30.0, 14.0)],
            arm_near: &[(0.0, -98.0), (30.0, -90.0), (52.0, -32.0), (64.0, 22.0)],
            leg_far: &[(0.0, 24.0), (-22.0, 108.0), (-28.0, 170.0), (-38.0, 190.0)],
            leg_near: &[(0.0, 24.0), (26.0, 118.0), (24.0, 206.0), (42.0, 220.0)],
            dress: "M -24,-100 Q 0,-86 24,-100 C 26,-74 18,-54 20,-36 C 34,4 60,56 74,96 Q 10,122 -60,94 C -48,56 -28,4 -20,-36 C -18,-54 -26,-74 -24,-100 Z",
            folds: "M -10,56 L -14,86 M 24,46 L 38,86",
        },
        (Pose::Walk, true) => Skeleton {
            head: (20.0, -164.0),
            tilt: 0.04,
            neck: (10.0, -100.0),
            hip: (0.0, 24.0),
            arm_far: &[(10.0, -94.0), (32.0, -36.0), (74.0, 2.0)],
            arm_near: &[(10.0, -94.0), (-34.0, -46.0), (-58.0, 10.0)],
            leg_far: &[(0.0, 24.0), (-10.0, 114.0), (-66.0, 178.0), (-48.0, 206.0)],
            leg_near: &[(0.0, 24.0), (46.0, 102.0), (74.0, 188.0), (106.0, 180.0)],
            dress: "M -6,-100 Q 10,-92 26,-98 C 38,-76 32,-56 22,-36 C 38,6 58,56 72,92 Q 10,118 -54,92 C -42,50 -28,4 -14,-36 C -18,-60 -12,-80 -6,-100 Z",
            folds: "M 22,50 L 34,82 M -14,56 L -22,84",
        },
        (Pose::Run, false) => Skeleton {
            head: (10.0, -160.0),
            tilt: 0.08,
            neck: (4.0, -96.0),
            hip: (0.0, 24.0),
            arm_far: &[(4.0, -94.0), (-28.0, -92.0), (-66.0, -50.0), (-58.0, 4.0)],
            arm_near: &[(4.0, -94.0), (34.0, -88.0), (72.0, -36.0), (16.0, -32.0)],
            leg_far: &[(0.0, 24.0), (-16.0, 112.0), (-28.0, 198.0), (-46.0, 212.0)],
            leg_near: &[(0.0, 24.0), (48.0, 78.0), (34.0, 148.0), (46.0, 170.0)],
            dress: "M -20,-98 Q 4,-82 28,-96 C 30,-72 22,-54 22,-36 C 36,-4 66,40 84,74 Q 60,96 30,92 Q -10,116 -62,96 C -48,56 -28,4 -18,-36 C -16,-54 -22,-74 -20,-98 Z",
            folds: "M 20,42 L 30,90 M -18,60 L -24,90",
        },
        (Pose::Run, true) => Skeleton {
            head: (56.0, -156.0),
            tilt: 0.14,
            neck: (34.0, -94.0),
            hip: (-6.0, 28.0),
            arm_far: &[(34.0, -86.0), (80.0, -44.0), (120.0, -88.0)],
            arm_near: &[(32.0, -86.0), (-32.0, -62.0), (-12.0, 0.0)],
            leg_far: &[(-6.0, 28.0), (-34.0, 112.0), (-92.0, 182.0), (-76.0, 210.0)],
            leg_near: &[(-6.0, 28.0), (78.0, 46.0), (58.0, 130.0), (90.0, 138.0)],
            dress: "M 16,-96 Q 34,-84 52,-88 C 60,-62 48,-44 34,-26 C 34,-10 46,0 60,8 C 64,28 58,50 48,68 Q 22,70 0,92 Q -38,82 -74,98 C -62,50 -34,10 -10,-30 C -8,-56 4,-76 16,-96 Z",
            folds: "M 8,32 Q 18,46 18,66 M -26,46 L -48,78",
        },
        (Pose::Sit, false) => Skeleton {
            head: (0.0, -152.0),
            tilt: 0.0,
            neck: (0.0, -86.0),
            hip: (0.0, 38.0),
            arm_far: if fem {
                &[(0.0, -84.0), (-30.0, -78.0), (-58.0, -14.0), (-8.0, 14.0)]
            } else {
                &[(0.0, -84.0), (-30.0, -78.0), (-54.0, -20.0), (-46.0, 36.0)]
            },
            arm_near: if fem {
                &[(0.0, -84.0), (30.0, -78.0), (58.0, -14.0), (8.0, 18.0)]
            } else {
                &[(0.0, -84.0), (30.0, -78.0), (54.0, -20.0), (46.0, 36.0)]
            },
            leg_far: if fem {
                &[(0.0, 38.0), (-26.0, 50.0), (-20.0, 134.0), (-32.0, 148.0)]
            } else {
                &[(0.0, 38.0), (-56.0, 46.0), (-52.0, 134.0), (-72.0, 144.0)]
            },
            leg_near: if fem {
                &[(0.0, 38.0), (26.0, 50.0), (20.0, 134.0), (32.0, 148.0)]
            } else {
                &[(0.0, 38.0), (56.0, 46.0), (52.0, 134.0), (72.0, 144.0)]
            },
            dress: "M -24,-86 Q 0,-72 24,-86 C 26,-60 18,-42 20,-22 C 24,0 46,10 52,34 C 56,50 58,66 60,82 Q 0,94 -60,82 C -58,66 -56,50 -52,34 C -46,10 -24,0 -20,-22 C -18,-42 -26,-60 -24,-86 Z",
            folds: "M -40,54 Q -25,38 -8,52 M 40,54 Q 25,38 8,52 M 0,58 L 0,78",
        },
        (Pose::Sit, true) => Skeleton {
            head: (-18.0, -152.0),
            tilt: 0.0,
            neck: (-26.0, -86.0),
            hip: (-30.0, 40.0),
            arm_far: &[(-26.0, -80.0), (10.0, -30.0), (64.0, 10.0)],
            arm_near: if fem { &[(-24.0, -74.0), (-28.0, -12.0), (30.0, 20.0)] } else { &[(-26.0, -80.0), (-14.0, -16.0), (42.0, 22.0)] },
            leg_far: &[(-30.0, 40.0), (70.0, 40.0), (80.0, 126.0), (112.0, 130.0)],
            leg_near: &[(-30.0, 40.0), (58.0, 40.0), (56.0, 132.0), (90.0, 136.0)],
            dress: "M -40,-86 Q -26,-78 -10,-85 C 2,-62 0,-42 -8,-20 C 0,10 40,18 68,28 C 74,44 72,62 70,76 Q 48,84 26,74 C 4,60 -36,68 -52,54 C -60,36 -54,4 -42,-22 C -48,-46 -46,-66 -40,-86 Z",
            folds: "M -22,24 Q -6,38 16,40",
        },
    }
}

fn figure(fem: bool, pose: Pose, view: View) -> Vec<Node> {
    let s = skeleton(fem, pose, view == View::Side);
    let side = view == View::Side;
    // De face, la droite du dessin est la gauche du personnage.
    // De dos, la pose est vue en miroir : c'est la même jambe qui avance.
    let (far, near) = if side { ("gauche", "droit") } else { ("droit", "gauche") };
    let leg = |k: &str| if k == "droit" { "Jambe droite" } else { "Jambe gauche" };
    // Avec une robe, le bras part de l'emmanchure et non du cou.
    let arm = |k: &str, pts: Pts| {
        let mut pts = pts.to_vec();
        if fem && !side {
            let (a, b) = (pts[0], pts[1]);
            pts[0] = (a.0 + (b.0 - a.0) * 0.8, a.1 + (b.1 - a.1) * 0.8);
        }
        limb(&format!("Bras {k}"), &pts)
    };
    let (arm_far, arm_near) = (arm(far, s.arm_far), arm(near, s.arm_near));
    let (leg_far, leg_near) = (limb(leg(far), s.leg_far), limb(leg(near), s.leg_near));
    let body = if fem {
        let mut parts = vec![shape("Forme", s.dress)];
        if !(pose == Pose::Sit && view == View::Back) {
            parts.push(thin("Plis", s.folds, 5.0));
        }
        Node::group("Robe", parts)
    } else {
        // De profil, le dos est légèrement cambré.
        let (n, h) = (Point::from(s.neck), Point::from(s.hip));
        let c = n.midpoint(h) + if side { (h - n).turn_90() * 0.12 } else { Vec2::ZERO };
        ink("Buste", &format!("M {},{} Q {},{} {},{}", n.x, n.y, c.x, c.y, h.x, h.y))
    };
    let chin = {
        let p = Affine::translate(s.head) * Affine::rotate(s.tilt) * Point::new(if side { -4.0 } else { 0.0 }, 38.0);
        (p.x, p.y)
    };
    let neck = limb("Cou", &[chin, s.neck]);
    let at = Affine::translate(s.head) * Affine::rotate(s.tilt);
    let (behind, head) = small_head(fem, view);
    let mut v = Vec::new();
    v.extend(behind.map(|n| place(n, at)));
    match (view, fem) {
        (View::Side, _) => v.extend([arm_far, leg_far, leg_near, neck, body, arm_near]),
        // De face, les bras passent devant la robe.
        (View::Front, true) => v.extend([leg_far, leg_near, neck, body, arm_far, arm_near]),
        _ => v.extend([leg_far, leg_near, arm_far, arm_near, neck, body]),
    }
    v.push(place(head, at));
    if view == View::Back {
        v = v.into_iter().map(|n| place(n, Affine::scale_non_uniform(-1.0, 1.0))).collect();
    }
    v
}

/// Tête centrée sur (0, 0), menton vers y = 44 ; le premier nœud se place derrière le corps.
fn small_head(fem: bool, view: View) -> (Option<Node>, Node) {
    let mut behind = None;
    let mut v = Vec::new();
    match view {
        View::Front => {
            if fem {
                behind = Some(solid("Cheveux longs", "M 0,-54 C 40,-54 52,-24 48,8 C 46,34 48,54 54,76 Q 38,82 28,62 L 24,24 L -24,24 L -28,62 Q -38,82 -54,76 C -48,54 -46,34 -48,8 C -52,-24 -40,-54 0,-54 Z"));
            } else {
                v.push(small_ear("Oreille droite", -39.0));
                v.push(small_ear("Oreille gauche", 39.0));
            }
            v.push(oval("Visage", 0.0, 0.0, 38.0, 44.0));
            v.push(if fem {
                solid("Cheveux", "M 8,-38 C -4,-16 -22,-6 -39,4 C -48,-30 -30,-54 0,-54 C 30,-54 48,-30 39,4 C 26,-6 14,-18 8,-38 Z")
            } else {
                solid("Cheveux", "M -40,0 C -46,-36 -28,-56 2,-55 C 32,-55 46,-34 40,0 C 35,-8 32,-16 28,-24 C 8,-16 -12,-20 -24,-32 C -28,-20 -36,-12 -40,0 Z")
            });
            v.push(Node::group("Yeux", vec![dot("Œil droit", -14.0, 6.0, 4.5, 6.0), dot("Œil gauche", 14.0, 6.0, 4.5, 6.0)]));
            v.push(thin("Bouche", "M -11,24 Q 0,33 11,24", 5.0));
        }
        View::Side => {
            let face = "M -2,-44 C 22,-44 34,-28 35,-8 C 38,-4 46,8 48,13 C 46,18 40,18 35,18 C 37,30 30,44 14,44 C -18,44 -40,24 -40,-4 C -40,-28 -24,-44 -2,-44 Z";
            if fem {
                v.push(shape("Visage", face));
                v.push(solid("Cheveux longs", "M 30,-26 C 12,-30 0,-18 0,0 C 0,24 -4,44 -14,60 C -20,72 -34,84 -56,84 C -50,60 -54,40 -54,10 C -56,-28 -32,-56 0,-55 C 18,-54 34,-42 36,-18 Q 34,-24 30,-26 Z"));
            } else {
                v.push(shape("Visage", face));
                v.push(solid("Cheveux", "M 37,-20 C 26,-26 18,-28 8,-26 C 10,-14 2,-4 -4,-8 C -14,-12 -18,2 -10,8 C -14,18 -22,26 -32,26 C -44,16 -46,-6 -42,-22 C -36,-46 -18,-56 4,-55 C 26,-55 40,-40 37,-20 Z"));
            }
            v.push(dot("Œil", 22.0, 0.0, 4.5, 6.0));
            v.push(thin("Bouche", "M 33,28 Q 26,31 20,28", 5.0));
        }
        View::Back => {
            if fem {
                v.push(solid("Cheveux longs", "M 0,-54 C 40,-54 52,-24 48,8 C 46,34 46,54 50,76 Q 26,90 0,82 Q -26,90 -50,76 C -46,54 -46,34 -48,8 C -52,-24 -40,-54 0,-54 Z"));
                v.push(strand("Mèches", "M 2,-46 C -2,-26 2,-6 -2,14 M -22,6 C -26,28 -22,46 -26,64 M 22,8 C 26,30 22,46 26,62", 4.0));
            } else {
                v.push(small_ear("Oreille gauche", -39.0));
                v.push(small_ear("Oreille droite", 39.0));
                v.push(oval("Crâne", 0.0, 0.0, 38.0, 44.0));
                v.push(solid("Cheveux", "M -39,-2 C -46,-36 -30,-56 0,-55 C 30,-56 46,-36 39,-2 C 40,26 24,45 0,45 C -24,45 -40,26 -39,-2 Z"));
                v.push(strand("Épi", "M -8,-22 Q -2,-36 12,-32 M -18,-4 Q -14,-14 -6,-12", 4.0));
            }
        }
    }
    (behind, Node::group("Tête", v))
}

fn small_ear(name: &str, x: f64) -> Node {
    Node::path(name, ellipse_path(centered(x, 4.0, 7.0, 10.0)), styled(Some(Rgba::WHITE), 7.0))
}

fn close_up(fem: bool, view: View) -> Vec<Node> {
    let mut v = Vec::new();
    let face_m = "M 0,-240 C 80,-240 120,-185 118,-100 C 118,-40 100,10 72,36 C 46,60 24,66 0,66 C -24,66 -46,60 -72,36 C -100,10 -118,-40 -118,-100 C -120,-185 -80,-240 0,-240 Z";
    let face_f = "M 0,-236 C 76,-236 114,-180 112,-100 C 110,-36 74,26 36,52 Q 0,74 -36,52 C -74,26 -110,-36 -112,-100 C -114,-180 -76,-236 0,-236 Z";
    let bust_m = "M -250,290 C -246,220 -232,182 -196,164 C -140,142 -70,140 -56,100 L -54,20 L 54,20 L 56,100 C 70,140 140,142 196,164 C 232,182 246,220 250,290";
    let bust_f = "M -206,290 C -206,220 -194,186 -164,170 C -110,148 -48,146 -38,106 L -36,20 L 36,20 L 38,106 C 48,146 110,148 164,170 C 194,186 206,220 206,290";
    match (view, fem) {
        (View::Front, false) => {
            v.push(shape("Cou et épaules", bust_m));
            v.push(ink("Encolure", "M -74,138 Q 0,208 74,138 M -164,232 L -158,290 M 164,232 L 158,290"));
            v.push(thin("Ombre du cou", "M -52,78 Q 0,104 52,78", 5.0));
            for (n, k) in [("Oreille droite", -1.0), ("Oreille gauche", 1.0)] {
                let ear = Node::group(n, vec![oval("Pavillon", 122.0, -84.0, 22.0, 36.0), thin("Creux", "M 134,-102 Q 124,-90 130,-70", 5.0)]);
                v.push(place(ear, Affine::scale_non_uniform(k, 1.0)));
            }
            v.push(shape("Visage", face_m));
            v.push(solid("Cheveux", "M -120,-92 C -152,-200 -112,-268 -6,-272 C 102,-274 150,-196 120,-92 C 112,-112 106,-136 98,-158 C 40,-146 -36,-156 -74,-204 C -80,-168 -108,-140 -120,-92 Z"));
            v.push(strand("Mèches", "M -60,-228 C -20,-200 40,-190 90,-196 M -10,-250 C 30,-232 66,-230 98,-222", 5.0));
            v.push(thin("Sourcils", "M -82,-114 Q -54,-132 -26,-116 M 82,-114 Q 54,-132 26,-116", 12.0));
            v.push(eyes(false));
            v.push(thin("Nez", "M 8,-76 C 8,-54 22,-36 18,-26 Q 4,-16 -12,-24", 6.0));
            v.push(thin("Bouche", "M -36,16 Q 0,32 36,16 M -14,38 Q 0,43 14,38", 7.0));
        }
        (View::Front, true) => {
            v.push(solid("Cheveux longs", "M 0,-266 C 104,-266 148,-196 140,-100 C 134,-20 164,60 160,180 Q 120,214 70,200 L -70,200 Q -120,214 -160,180 C -164,60 -134,-20 -140,-100 C -148,-196 -104,-266 0,-266 Z"));
            v.push(shape("Cou et épaules", bust_f));
            v.push(ink("Encolure", "M -112,154 C -96,212 -50,244 0,250 C 50,244 96,212 112,154 M -146,236 L -140,290 M 146,236 L 140,290"));
            v.push(thin("Clavicules", "M -70,168 Q -44,168 -22,182 M 70,168 Q 44,168 22,182", 5.0));
            v.push(thin("Ombre du cou", "M -34,82 Q 0,98 34,82", 5.0));
            v.push(shape("Visage", face_f));
            v.push(solid("Cheveux", "M 24,-222 C 0,-176 -84,-172 -108,-96 C -112,-20 -118,50 -104,120 C -96,164 -108,200 -128,222 C -168,160 -158,60 -142,-40 C -152,-190 -104,-268 0,-270 C 104,-268 152,-190 142,-40 C 158,60 168,160 128,222 C 108,200 96,164 104,120 C 118,50 112,-20 108,-96 C 92,-146 50,-170 24,-222 Z"));
            v.push(strand("Mèches", "M 34,-244 C 62,-196 116,-166 126,-84 M 10,-246 C -30,-196 -108,-186 -126,-84 M -126,20 C -134,80 -120,130 -130,180 M 126,20 C 134,80 120,130 130,180", 5.0));
            v.push(thin("Sourcils", "M -78,-112 Q -54,-128 -28,-118 M 78,-112 Q 54,-128 28,-118", 7.0));
            v.push(eyes(true));
            v.push(thin("Nez", "M -10,-22 Q 2,-14 14,-22", 6.0));
            v.push(solid("Lèvres", "M -34,9 Q -14,4 0,10 Q 14,4 34,9 Q 0,46 -34,9 Z"));
            v.push(strand("Sourire", "M -24,13 Q 0,24 24,13", 4.0));
        }
        (View::Side, _) => {
            let (bust, collar) = if fem {
                ("M -158,290 C -156,228 -140,190 -106,160 C -80,134 -74,80 -72,0 L 28,20 C 24,80 30,112 50,140 C 92,164 122,210 134,290", "M -88,146 C -30,200 40,214 90,178 M -40,232 C -50,252 -52,270 -50,290")
            } else {
                ("M -196,290 C -192,216 -168,172 -116,142 C -88,122 -84,70 -88,-60 L 40,-60 C 38,80 42,112 60,136 C 112,158 144,206 152,290", "M -108,134 C -50,188 30,190 72,140 M -56,226 C -66,250 -68,270 -66,290")
            };
            v.push(shape("Cou et épaules", bust));
            v.push(ink("Encolure", collar));
            let face = if fem {
                "M 4,-236 C 62,-238 96,-206 100,-156 C 101,-136 96,-124 98,-112 C 104,-92 120,-72 128,-56 C 130,-46 120,-40 106,-38 C 110,-30 118,-22 114,-12 L 104,-6 C 116,0 114,14 104,18 C 100,28 106,36 98,46 C 88,60 68,60 44,52 C 14,42 -16,20 -32,-10 L -80,-10 C -126,-60 -122,-236 4,-236 Z"
            } else {
                "M 4,-240 C 70,-242 104,-206 108,-156 C 110,-138 104,-128 107,-114 C 114,-92 134,-70 144,-54 C 148,-42 134,-34 116,-32 C 120,-24 126,-18 122,-8 L 112,-2 C 122,4 120,16 112,20 C 108,30 120,38 112,54 C 102,72 76,72 48,62 C 16,52 -14,24 -24,-44 L -30,-76 L -84,-76 C -130,-96 -126,-240 4,-240 Z"
            };
            v.push(shape("Visage", face));
            let ear = || Node::group("Oreille", vec![oval("Pavillon", -24.0, -76.0, 20.0, 33.0), thin("Creux", "M -16,-92 Q -34,-86 -26,-64", 5.0)]);
            if fem {
                v.push(solid("Cheveux longs", "M 98,-168 C 60,-176 14,-160 2,-104 C -4,-60 -14,-10 -24,40 C -36,110 -36,160 -60,206 C -96,220 -140,210 -164,184 C -142,120 -152,60 -150,-20 C -166,-190 -90,-272 10,-268 C 70,-266 104,-226 101,-165 Q 100,-167 98,-168 Z"));
                v.push(strand("Mèches", "M 70,-210 C 10,-210 -50,-170 -56,-90 C -62,-20 -50,40 -76,130 M 20,-240 C -60,-240 -116,-180 -114,-90 C -112,0 -96,60 -120,150", 5.0));
            } else {
                v.push(solid("Cheveux", "M 110,-160 C 80,-176 60,-180 34,-178 C 36,-150 22,-130 4,-132 L -2,-84 C -6,-112 -42,-114 -46,-80 C -48,-54 -38,-40 -40,-14 C -50,6 -66,22 -88,22 C -112,-14 -134,-70 -130,-126 C -126,-220 -70,-272 12,-270 C 88,-268 126,-220 110,-160 Z"));
                v.push(strand("Mèches", "M 88,-200 C 30,-212 -40,-200 -80,-140 M 40,-240 C -20,-246 -80,-210 -100,-150", 5.0));
                v.push(ear());
            }
            v.push(thin("Sourcil", if fem { "M 36,-116 Q 56,-132 80,-122" } else { "M 40,-114 Q 64,-132 90,-118" }, if fem { 7.0 } else { 12.0 }));
            v.push(Node::group("Œil", vec![
                thin("Contour", "M 42,-84 Q 62,-106 84,-94 M 46,-80 Q 62,-72 76,-77", if fem { 8.0 } else { 6.0 }),
                dot("Iris", 73.0, -86.0, 7.0, 11.0),
            ]));
            let (dx, dy) = if fem { (-14.0, -4.0) } else { (0.0, 0.0) };
            v.push(place(thin("Aile du nez", "M 108,-62 Q 92,-50 104,-38", 5.0), Affine::translate((dx, dy))));
            v.push(place(thin("Bouche", "M 112,-2 Q 96,8 80,2", 7.0), Affine::translate((dx / 2.0, dy))));
        }
        (View::Back, false) => {
            v.push(shape("Cou et épaules", bust_m));
            v.push(ink("Encolure", "M -74,138 Q 0,166 74,138 M -164,232 L -158,290 M 164,232 L 158,290"));
            for (n, k) in [("Oreille gauche", -1.0), ("Oreille droite", 1.0)] {
                v.push(place(oval(n, 122.0, -84.0, 20.0, 34.0), Affine::scale_non_uniform(k, 1.0)));
            }
            v.push(solid("Cheveux", "M -120,-88 C -152,-200 -110,-270 0,-271 C 110,-270 152,-200 120,-88 C 116,-40 98,-4 66,24 Q 34,44 0,34 Q -34,44 -66,24 C -98,-4 -116,-40 -120,-88 Z"));
            v.push(strand("Épi", "M -22,-176 Q -4,-206 30,-196 M -44,-146 Q -34,-170 -20,-166 M -80,-190 C -96,-150 -96,-110 -88,-70 M 84,-190 C 98,-150 98,-110 90,-70 M 30,-100 C 36,-70 34,-40 26,-12 M -36,-90 C -40,-64 -38,-40 -30,-14", 5.0));
        }
        (View::Back, true) => {
            v.push(shape("Cou et épaules", bust_f));
            v.push(ink("Encolure", "M -112,156 C -60,240 60,240 112,156 M -146,236 L -140,290 M 146,236 L 140,290"));
            v.push(solid("Cheveux longs", "M 0,-270 C 104,-270 152,-190 142,-80 C 136,0 158,80 148,196 Q 74,236 0,216 Q -74,236 -148,196 C -158,80 -136,0 -142,-80 C -152,-190 -104,-270 0,-270 Z"));
            v.push(strand("Mèches", "M 4,-244 C -4,-180 6,-120 0,-60 M -30,-236 C -100,-190 -110,-110 -100,-30 C -92,50 -116,110 -106,176 M 34,-236 C 102,-190 110,-110 100,-30 C 92,50 116,110 106,176 M -44,-20 C -36,60 -58,120 -48,190 M 48,-20 C 40,60 58,120 46,188", 5.0));
        }
    }
    v
}

fn eyes(fem: bool) -> Node {
    let one = |name: &str, k: f64| {
        let mut v = vec![
            Node::path("Contour", svg("M -80,-84 Q -54,-112 -28,-84 Q -54,-68 -80,-84 Z"), styled(Some(Rgba::WHITE), 6.0)),
            dot("Iris", -54.0, -88.0, 11.0, 12.0),
            Node::path("Reflet", ellipse_path(centered(-50.0, -92.0, 3.5, 3.5)), Style { stroke: None, ..styled(Some(Rgba::WHITE), 0.0) }),
        ];
        if fem {
            v.push(thin("Cils", "M -80,-84 Q -54,-112 -28,-84 M -79,-86 L -93,-95", 8.0));
        }
        let mut n = place(Node::group(name, v), Affine::scale_non_uniform(k, 1.0));
        // Le reflet reste du même côté sur les deux yeux.
        if k < 0.0
            && let Kind::Group { children } = &mut n.kind
        {
            children[2].translate((8.0, 0.0).into());
        }
        n
    };
    Node::group("Yeux", vec![one("Œil droit", 1.0), one("Œil gauche", -1.0)])
}

// --- Flèches -----------------------------------------------------------------------------------

const ARROW_COLORS: [(&str, Rgba, &str); 6] = [
    ("rouge", Rgba::RED, "red vermillon"),
    ("bleu", Rgba::rgb(0x25, 0x63, 0xeb), "bleue blue"),
    ("vert", Rgba::rgb(0x16, 0x95, 0x5a), "verte green"),
    ("orange", Rgba::rgb(0xf0, 0x8c, 0x00), "jaune"),
    ("noir", Rgba::INK, "noire encre black"),
    ("violet", Rgba::rgb(0x71, 0x46, 0xdc), "violette mauve purple"),
];

fn arrows(out: &mut Vec<Preset>) {
    const COMMON: &str = "fleches mouvement direction indication";
    let arcs = "M -62,-92 A 111,111 0 1 1 -111,12";
    for (cname, color, csyn) in ARROW_COLORS {
        let stroke = |name: &str, d: &str, both: bool| {
            let style = Style { stroke: Some(color), width: 14.0, head_end: true, head_start: both, ..Style::default() };
            Node::path(name, svg(d), style)
        };
        // Une flèche dans chaque angle, vers le centre ou vers l'extérieur.
        let zoom = |inward: bool| {
            let mut v = Vec::new();
            let frame = Rect::new(-80.0, -45.0, 80.0, 45.0);
            v.push(Node::path("Petit cadre", rect_path(frame), Style { stroke: Some(color), width: 9.0, ..Style::default() }));
            for (n, kx, ky) in [("haut gauche", -1.0, -1.0), ("haut droite", 1.0, -1.0), ("bas droite", 1.0, 1.0), ("bas gauche", -1.0, 1.0)] {
                let (o, i) = ((kx * 264.0, ky * 148.5), (kx * 116.0, ky * 65.25));
                let (a, b) = if inward { (o, i) } else { (i, o) };
                v.push(stroke(&format!("Flèche {n}"), &format!("M {},{} L {},{}", a.0, a.1, b.0, b.1), false));
            }
            Node::group("", v)
        };
        let block = Style { stroke: Some(color), fill: Some(color), width: 10.0, ..Style::default() };
        let items = [
            ("Flèche droite", "droit simple ligne travelling deplacement", stroke("", "M -170,0 L 170,0", false)),
            ("Flèche double sens", "deux sens aller retour bidirectionnelle", stroke("", "M -180,0 L 180,0", true)),
            ("Flèche courbe", "arc courbee trajectoire", stroke("", "M -170,60 C -120,-60 60,-100 170,50", false)),
            ("Flèche courbe en S", "serpentin ondulee zigzag trajectoire", stroke("", "M -190,50 C -150,-90 -50,-110 0,0 C 50,110 140,100 190,-60", false)),
            ("Flèche demi-tour", "retour u revenir", stroke("", "M -80,120 L -80,-30 C -80,-140 80,-140 80,-30 L 80,120", false)),
            ("Flèche rotation horaire", "tourner pivot panoramique roulis cercle rotations", stroke("", arcs, false)),
            (
                "Flèche rotation antihoraire",
                "tourner pivot panoramique roulis cercle contraire rotations",
                place(stroke("", arcs, false), Affine::scale_non_uniform(-1.0, 1.0)),
            ),
            ("Flèche zoom avant", "zoomer rapprocher travelling in entree", zoom(true)),
            ("Flèche zoom arrière", "dezoomer eloigner travelling out sortie recul", zoom(false)),
            ("Flèche pleine", "bloc large epaisse grosse", Node::path("", svg("M -180,-42 L 40,-42 L 40,-104 L 180,0 L 40,104 L 40,42 L -180,42 Z"), block)),
        ];
        for (name, syn, node) in items {
            add(out, CATEGORIES[1], format!("{name}, {cname}"), &format!("{syn} {csyn} {COMMON}"), Some(color), node);
        }
    }
}

// --- Cadres ------------------------------------------------------------------------------------

fn dashed(name: &str, paths: Vec<SubPath>, color: Rgba) -> Node {
    Node::path(name, paths, Style { stroke: Some(color), width: 7.0, dash: Some([28.0, 20.0]), ..Style::default() })
}

fn end_frame(name: &str, w: f64, color: Rgba) -> Node {
    let mut n = dashed(name, rect_path(centered(0.0, 0.0, w / 2.0, w * 9.0 / 32.0)), color);
    n.end_frame = true;
    n
}

fn frames(out: &mut Vec<Preset>) {
    let cat = CATEGORIES[2];
    for (cname, color, csyn) in [("encre", Rgba::INK, "noir noire"), ("rouge", Rgba::RED, "red"), ("bleu", ARROW_COLORS[1].1, "bleue blue")] {
        let name = format!("Cadre de fin, {cname}");
        add(out, cat, name, &format!("{csyn} pointille zoom arrivee end frame recadrage rectangle"), Some(color), end_frame("", 960.0, color));
    }
    let free = dashed("", rect_path(centered(0.0, 0.0, 300.0, 220.0)), Rgba::INK);
    add(out, cat, "Cadre libre pointillé", "rectangle pointilles zone selection recadrage", None, free);
    let ell = dashed("", ellipse_path(centered(0.0, 0.0, 300.0, 200.0)), Rgba::INK);
    add(out, cat, "Ellipse pointillée", "cercle rond ovale pointilles zone entourer cadre", None, ell);

    let gray = Rgba::rgb(0x9a, 0x9a, 0x9a);
    let third = |name: &str, d: &str| {
        let mut n = dashed(name, svg(d), gray);
        if let Kind::Path { style, .. } = &mut n.kind {
            style.width = 5.0;
        }
        n
    };
    let x = 800.0 / 3.0;
    let grid = vec![
        third("Contour", "M -800,-450 L 800,-450 L 800,450 L -800,450 Z"),
        third("Verticale gauche", &format!("M {},-450 L {},450", -x, -x)),
        third("Verticale droite", &format!("M {x},-450 L {x},450")),
        third("Horizontale haute", "M -800,-150 L 800,-150"),
        third("Horizontale basse", "M -800,150 L 800,150"),
    ];
    add(out, cat, "Repère de tiers", "regle des tiers grille composition cadre reperes", None, Node::group("", grid));

    let mut v = vec![end_frame("Cadre de début", 1280.0, Rgba::INK), end_frame("Cadre de fin", 640.0, Rgba::RED)];
    for (n, kx, ky) in [("haut gauche", -1.0, -1.0), ("haut droite", 1.0, -1.0), ("bas droite", 1.0, 1.0), ("bas gauche", -1.0, 1.0)] {
        let d = format!("M {},{} L {},{}", kx * 608.0, ky * 342.0, kx * 344.0, ky * 193.5);
        v.push(Node::path(format!("Flèche {n}"), svg(&d), Style { head_end: true, ..Style::default() }));
    }
    v.push(text("Lettre A", "A", 72.0, true, Rgba::INK, 0.0, -300.0));
    v.push(text("Lettre B", "B", 72.0, true, Rgba::RED, 0.0, -120.0));
    add(out, cat, "Cadre de début + fin", "depart arrivee zoom avant travelling pointille a b end frame", None, Node::group("", v));
}

// --- Décor -------------------------------------------------------------------------------------

fn props(out: &mut Vec<Preset>) {
    let mut p = |name: &str, syn: &str, v: Vec<Node>| add(out, CATEGORIES[3], name, &format!("{syn} decor objet accessoire"), None, Node::group("", v));

    p("Table", "bureau meuble", vec![
        shape("Pieds arrière", "M -152,-40 L -152,50 L -136,50 L -134,-40 Z M 152,-40 L 152,50 L 136,50 L 134,-40 Z"),
        shape("Pieds avant", "M -206,-30 L -200,96 L -180,96 L -178,-30 Z M 206,-30 L 200,96 L 180,96 L 178,-30 Z"),
        shape("Plateau", "M -168,-90 L 168,-90 L 224,-44 L -224,-44 Z"),
        shape("Chant", "M -224,-44 L 224,-44 L 224,-20 L -224,-20 Z"),
    ]);
    p("Chaise", "siege assise meuble profil", vec![
        shape("Pied arrière", "M -58,10 L -74,122 L -58,122 L -38,10 Z"),
        shape("Pied avant", "M 40,10 L 48,122 L 64,122 L 60,10 Z"),
        ink("Barreau", "M -56,66 L 50,66"),
        shape("Dossier", "M -64,0 C -66,-50 -76,-90 -90,-130 Q -84,-146 -70,-138 C -56,-96 -46,-50 -44,0 Z"),
        shape("Assise", "M -62,-8 L 62,-10 Q 74,-8 72,4 Q 70,14 60,14 L -60,14 Q -70,12 -70,2 Q -70,-8 -62,-8 Z"),
    ]);
    p("Canapé", "sofa divan banquette salon meuble", vec![
        shape("Pieds", "M -196,86 L -190,114 L -176,114 L -170,86 Z M 196,86 L 190,114 L 176,114 L 170,86 Z"),
        block("Dossier", -196.0, -106.0, 196.0, 60.0, 34.0),
        ink("Couture", "M 0,-104 L 0,0"),
        block("Coussin gauche", -176.0, -8.0, 0.0, 46.0, 16.0),
        block("Coussin droit", 0.0, -8.0, 176.0, 46.0, 16.0),
        shape("Socle", "M -190,46 L 190,46 L 190,88 L -190,88 Z"),
        shape("Accoudoir gauche", "M -238,-20 C -238,-58 -176,-58 -176,-20 L -176,80 Q -176,88 -184,88 L -224,88 Q -234,88 -234,78 Z"),
        shape("Accoudoir droit", "M 238,-20 C 238,-58 176,-58 176,-20 L 176,80 Q 176,88 184,88 L 224,88 Q 234,88 234,78 Z"),
    ]);
    p("Lit", "chambre matelas dormir couchage meuble", vec![
        block("Pied de lit gauche", -270.0, 70.0, -250.0, 124.0, 0.0),
        block("Pied de lit droit", 250.0, 70.0, 270.0, 124.0, 0.0),
        block("Tête de lit", -296.0, -130.0, -264.0, 110.0, 12.0),
        block("Matelas", -268.0, 0.0, 272.0, 56.0, 18.0),
        block("Sommier", -272.0, 52.0, 276.0, 92.0, 6.0),
        shape("Oreiller", "M -250,2 C -266,-30 -250,-56 -222,-50 C -190,-58 -160,-54 -136,-44 C -116,-30 -124,0 -140,4 Z"),
        shape("Couverture", "M -120,-12 C -60,-40 180,-28 258,-16 Q 288,-8 286,20 L 284,64 Q 180,78 90,66 Q 0,80 -100,66 C -122,50 -100,20 -120,-12 Z"),
        thin("Pli", "M -84,-18 C -70,10 -78,36 -70,58 M 120,-20 Q 180,-14 206,10", 5.0),
        block("Bout de lit", 270.0, -46.0, 298.0, 110.0, 12.0),
    ]);
    p("Porte", "entree sortie battant piece", vec![
        block("Encadrement", -126.0, -240.0, 126.0, 240.0, 0.0),
        block("Battant", -102.0, -216.0, 102.0, 240.0, 0.0),
        panel("Panneau haut", -70.0, -184.0, 70.0, -20.0, 4.0),
        panel("Panneau bas", -70.0, 40.0, 70.0, 204.0, 4.0),
        oval("Poignée", 78.0, 10.0, 10.0, 10.0),
    ]);
    p("Fenêtre", "vitre carreau croisee jour", vec![
        block("Cadre", -150.0, -180.0, 150.0, 170.0, 0.0),
        block("Vitre", -124.0, -154.0, 124.0, 170.0, 0.0),
        ink("Croisillons", "M 0,-154 L 0,170 M -124,-20 L 124,-20"),
        thin("Reflets", "M -96,-62 L -44,-124 M -72,-56 L -34,-100 M 30,104 L 82,42", 5.0),
        block("Appui", -176.0, 166.0, 176.0, 194.0, 6.0),
    ]);
    p("Voiture", "auto automobile vehicule bagnole profil", vec![
        shape("Carrosserie", "M -372,60 C -384,20 -378,-16 -350,-30 L -262,-44 C -220,-100 -190,-132 -120,-138 C -40,-144 40,-142 84,-126 C 130,-106 166,-72 196,-42 C 270,-36 346,-24 366,10 C 378,32 380,52 372,66 L 300,78 L -300,78 Z"),
        Node::group("Vitres", vec![
            shape("Vitre arrière", "M -230,-46 C -196,-92 -170,-112 -112,-114 L -64,-116 L -64,-44 Z"),
            shape("Vitre avant", "M -40,-116 C 20,-118 50,-116 72,-106 C 104,-92 130,-68 152,-44 L -40,-44 Z"),
        ]),
        thin("Portières", "M -52,-40 L -52,72 M -218,-40 C -206,10 -190,20 -172,30 M 160,-40 C 170,0 166,40 150,72 M -40,-8 L -8,-8 M -206,-8 L -176,-8", 6.0),
        ink("Bas de caisse", "M -130,58 L 130,58"),
        shape("Phare", "M 330,-14 C 346,-8 360,2 364,16 L 336,14 Q 326,2 330,-14 Z"),
        shape("Feu arrière", "M -352,-28 L -336,-32 L -338,0 L -374,0 Q -372,-20 -352,-28 Z"),
        wheel("Roue arrière", -216.0),
        wheel("Roue avant", 222.0),
    ]);
    p("Téléphone", "portable smartphone mobile ecran appel", vec![
        block("Coque", -74.0, -148.0, 74.0, 148.0, 26.0),
        panel("Écran", -58.0, -116.0, 58.0, 108.0, 6.0),
        thin("Haut-parleur", "M -16,-132 L 16,-132", 5.0),
        Node::path("Bouton", ellipse_path(centered(0.0, 128.0, 9.0, 9.0)), styled(Some(Rgba::WHITE), 5.0)),
    ]);
    p("Ordinateur", "pc ecran moniteur clavier informatique bureau", vec![
        shape("Pied", "M -34,66 L -44,116 L 44,116 L 34,66 Z"),
        block("Socle", -90.0, 114.0, 90.0, 130.0, 8.0),
        block("Moniteur", -190.0, -160.0, 190.0, 80.0, 16.0),
        panel("Écran", -166.0, -136.0, 166.0, 44.0, 4.0),
        dot("Voyant", 0.0, 62.0, 6.0, 6.0),
        shape("Clavier", "M -140,150 L 140,150 L 164,200 L -164,200 Z"),
        thin("Touches", "M -118,166 L 118,166 M -126,182 L -84,182 M -62,182 L 62,182 M 84,182 L 126,182", 5.0),
        oval("Souris", 204.0, 178.0, 16.0, 22.0),
    ]);
    p("Caméra", "tournage film cinema trepied cadreur camera profil", vec![
        shape("Jambe centrale", "M -8,20 L -6,236 L 10,236 L 12,20 Z"),
        shape("Jambe arrière", "M -20,16 L -122,232 L -104,238 L 2,20 Z"),
        shape("Jambe avant", "M 22,16 L 124,232 L 106,238 L 0,20 Z"),
        block("Rotule", -34.0, -6.0, 36.0, 26.0, 8.0),
        ink("Manche", "M -30,14 L -150,62"),
        oval("Bobine arrière", -66.0, -178.0, 54.0, 54.0),
        oval("Bobine avant", 46.0, -178.0, 54.0, 54.0),
        Node::group("Moyeux", vec![dot("Moyeu arrière", -66.0, -178.0, 13.0, 13.0), dot("Moyeu avant", 46.0, -178.0, 13.0, 13.0)]),
        shape("Viseur", "M -116,-104 L -176,-112 L -176,-62 L -116,-70 Z"),
        shape("Pare-soleil", "M 148,-80 L 206,-116 L 206,-14 L 148,-50 Z"),
        block("Objectif", 106.0, -88.0, 152.0, -42.0, 4.0),
        block("Boîtier", -118.0, -128.0, 108.0, -4.0, 14.0),
        panel("Trappe", -86.0, -98.0, 28.0, -34.0, 6.0),
        dot("Voyant", 70.0, -96.0, 9.0, 9.0),
    ]);
    p("Lampe", "lampadaire lumiere eclairage abat-jour", vec![
        shape("Pied", "M -7,-120 L -7,212 L 7,212 L 7,-120 Z"),
        shape("Socle", "M -62,224 C -62,204 62,204 62,224 Z"),
        shape("Abat-jour", "M -54,-230 L 54,-230 L 96,-110 Q 0,-92 -96,-110 Z"),
        ink("Tirette", "M 44,-100 L 44,-50"),
        dot("Bouton", 44.0, -44.0, 8.0, 8.0),
    ]);
    p("Arbre", "foret nature feuillage vegetation exterieur", vec![
        shape("Tronc", "M -34,40 C -26,110 -34,180 -66,236 L 66,236 C 36,180 28,110 34,40 Z"),
        shape("Feuillage", &cloud(0.0, -80.0, 148.0, 138.0, 8)),
        thin("Feuilles", "M -104,-72 Q -96,-112 -56,-112 M 34,-150 Q 74,-150 84,-112 M 20,-10 Q 62,-14 70,-52 M -70,8 Q -62,-22 -28,-22", 6.0),
        thin("Écorce", "M -8,120 C -4,150 -10,176 -16,198 M 14,136 C 12,156 16,176 22,190", 5.0),
    ]);
    p("Maison", "immeuble batiment logement exterieur facade", vec![
        shape("Cheminée", "M 110,-150 L 110,-246 L 166,-246 L 166,-100 Z"),
        block("Façade", -220.0, -50.0, 220.0, 230.0, 0.0),
        shape("Toit", "M 0,-246 L 280,-50 L 262,-30 L -262,-30 L -280,-50 Z"),
        oval("Œil-de-bœuf", 0.0, -116.0, 34.0, 34.0),
        thin("Croisillon", "M -34,-116 L 34,-116 M 0,-150 L 0,-82", 5.0),
        block("Porte", -48.0, 70.0, 48.0, 230.0, 6.0),
        dot("Poignée", 28.0, 156.0, 7.0, 7.0),
        window("Fenêtre gauche", -136.0, 70.0, 42.0, 48.0),
        window("Fenêtre droite", 136.0, 70.0, 42.0, 48.0),
    ]);
    let mut v = vec![block("Façade", -170.0, -290.0, 170.0, 320.0, 0.0), block("Corniche", -190.0, -320.0, 190.0, -284.0, 4.0)];
    for (row, y) in [-212.0, -84.0, 44.0].into_iter().enumerate() {
        for (col, x) in [-104.0, 0.0, 104.0].into_iter().enumerate() {
            v.push(window(&format!("Fenêtre {}.{}", row + 1, col + 1), x, y, 30.0, 44.0));
        }
    }
    v.extend([
        window("Vitrine gauche", -104.0, 206.0, 34.0, 52.0),
        window("Vitrine droite", 104.0, 206.0, 34.0, 52.0),
        ink("Bandeau", "M -170,122 L 170,122"),
        block("Porte", -42.0, 170.0, 42.0, 320.0, 4.0),
        dot("Poignée", 24.0, 250.0, 7.0, 7.0),
    ]);
    p("Immeuble", "maison batiment ville appartement exterieur facade", v);
    p("Bulle de dialogue", "parole phylactere bd replique texte dire parler", vec![
        shape("Bulle", "M -90,96 C -180,84 -230,40 -230,-20 C -230,-92 -130,-138 0,-138 C 130,-138 230,-92 230,-20 C 230,52 130,100 0,100 L -20,99 C -50,126 -90,146 -136,152 C -108,134 -92,116 -90,96 Z"),
        text("Texte", "Texte", 64.0, false, Rgba::INK, 0.0, -19.0),
    ]);
    p("Bulle de pensée", "pensee reflexion reve nuage penser songe idee", vec![
        shape("Nuage", &cloud(0.0, 0.0, 200.0, 96.0, 9)),
        oval("Rond moyen", -150.0, 148.0, 28.0, 21.0),
        oval("Petit rond", -206.0, 190.0, 15.0, 11.0),
    ]);
}

// --- Vue de dessus (plan au sol) ------------------------------------------------------------------

/// Points d'un arc de cercle, de `a0` à `a1` (radians).
fn arc(c: (f64, f64), r: f64, a0: f64, a1: f64, n: usize) -> Vec<(f64, f64)> {
    (0..=n).map(|i| a0 + (a1 - a0) * i as f64 / n as f64).map(|a| (c.0 + r * a.cos(), c.1 + r * a.sin())).collect()
}

fn poly(pts: &[(f64, f64)], close: bool) -> String {
    let mut d: String = pts.iter().enumerate().map(|(i, p)| format!("{} {:.2},{:.2} ", if i == 0 { "M" } else { "L" }, p.0, p.1)).collect();
    if close {
        d.push('Z');
    }
    d
}

/// Champ de la caméra : un secteur clair et ses bords en tirets, vers la droite.
fn cone(name: &str, apex: (f64, f64), half: f64, len: f64, color: Rgba) -> Node {
    let mut pts = vec![apex];
    pts.extend(arc(apex, len, -half, half, 12));
    let mut n = Node::path(name, svg(&poly(&pts, true)), Style { stroke: Some(color), fill: Some(Rgba([color.0[0], color.0[1], color.0[2], 38])), width: 4.0, dash: Some([16.0, 11.0]), ..Style::default() });
    // Ses couleurs ne suivent pas celles du groupe.
    n.roles = Some(Roles::default());
    n
}

fn top_view(out: &mut Vec<Preset>) {
    let cat = CATEGORIES[4];
    let blue = Rgba::rgb(0x25, 0x63, 0xeb);
    let mut p = |name: &str, syn: &str, v: Vec<Node>| add(out, cat, name, &format!("{syn} vue de dessus plan au sol plongee zenithal"), None, Node::group("", v));
    let body = || {
        vec![
            block("Boîtier", -70.0, -34.0, 18.0, 34.0, 8.0),
            shape("Objectif", "M 18,-18 L 52,-26 L 52,26 L 18,18 Z"),
            oval("Bobine", -46.0, -50.0, 20.0, 16.0),
        ]
    };
    for (name, syn, deg) in [
        ("Caméra vue de dessus, grand angle", "camera champ large courte focale", 38.0_f64),
        ("Caméra vue de dessus, focale normale", "camera champ moyen 50 mm", 22.0),
        ("Caméra vue de dessus, téléobjectif", "camera champ serre longue focale", 9.0),
    ] {
        let mut v = vec![cone("Champ", (52.0, 0.0), deg.to_radians(), 420.0, blue)];
        v.extend(body());
        p(name, syn, v);
    }
    p("Personnage vu de dessus", "personne acteur comedien orientation regard epaules", vec![
        oval("Épaules", 0.0, 0.0, 24.0, 50.0),
        oval("Tête", 4.0, 0.0, 21.0, 21.0),
        solid("Nez", "M 24,-7 L 38,0 L 24,7 Z"),
    ]);
    p("Travelling", "rails dolly chariot deplacement camera mouvement", vec![
        thin("Rail", "M -220,-22 L 220,-22 M -220,22 L 220,22", 6.0),
        thin("Traverses", "M -200,-30 L -200,30 M -140,-30 L -140,30 M -80,-30 L -80,30 M -20,-30 L -20,30 M 40,-30 L 40,30 M 100,-30 L 100,30 M 160,-30 L 160,30 M 210,-30 L 210,30", 5.0),
        block("Chariot", -150.0, -44.0, -70.0, 44.0, 8.0),
        Node::path("Sens", svg("M -40,-70 L 130,-70"), Style { head_end: true, ..styled(None, 6.0) }),
    ]);
    p("Mur", "cloison paroi piece", vec![solid("Mur", "M -220,-10 L 220,-10 L 220,10 L -220,10 Z")]);
    p("Angle de murs", "coin cloison paroi piece", vec![solid("Murs", "M -200,-200 L 200,-200 L 200,-180 L -180,-180 L -180,200 L -200,200 Z")]);
    let mut swing = arc((-60.0, 10.0), 120.0, -std::f64::consts::FRAC_PI_2, 0.0, 10);
    swing.insert(0, (-60.0, 10.0));
    p("Porte vue de dessus", "entree ouverture battant passage", vec![
        solid("Mur gauche", "M -200,0 L -60,0 L -60,20 L -200,20 Z"),
        solid("Mur droit", "M 60,0 L 200,0 L 200,20 L 60,20 Z"),
        Node::path("Ouverture", svg(&poly(&swing[1..], false)), Style { dash: Some([10.0, 8.0]), ..styled(None, 3.0) }),
        block("Battant", -66.0, -110.0, -56.0, 10.0, 0.0),
    ]);
    p("Fenêtre vue de dessus", "vitre baie ouverture lumiere", vec![
        solid("Mur gauche", "M -200,-10 L -100,-10 L -100,10 L -200,10 Z"),
        solid("Mur droit", "M 100,-10 L 200,-10 L 200,10 L 100,10 Z"),
        block("Châssis", -100.0, -10.0, 100.0, 10.0, 0.0),
        thin("Vitre", "M -100,0 L 100,0", 3.0),
    ]);
    p("Table vue de dessus", "bureau meuble repas", vec![block("Plateau", -120.0, -70.0, 120.0, 70.0, 10.0)]);
    p("Table ronde vue de dessus", "guéridon meuble repas", vec![oval("Plateau", 0.0, 0.0, 80.0, 80.0)]);
    p("Chaise vue de dessus", "siege assise meuble", vec![block("Assise", -32.0, -32.0, 32.0, 32.0, 8.0), block("Dossier", -40.0, -40.0, -26.0, 40.0, 6.0)]);
    p("Canapé vu de dessus", "sofa divan banquette salon meuble", vec![
        block("Assise", -130.0, -40.0, 130.0, 50.0, 10.0),
        block("Dossier", -150.0, -60.0, 150.0, -34.0, 10.0),
        block("Accoudoir gauche", -150.0, -60.0, -122.0, 50.0, 10.0),
        block("Accoudoir droit", 122.0, -60.0, 150.0, 50.0, 10.0),
        thin("Couture", "M 0,-34 L 0,50", 4.0),
    ]);
    p("Lit vu de dessus", "chambre matelas couchage meuble", vec![
        block("Matelas", -100.0, -140.0, 100.0, 140.0, 10.0),
        block("Oreiller gauche", -86.0, -128.0, -8.0, -86.0, 14.0),
        block("Oreiller droit", 8.0, -128.0, 86.0, -86.0, 14.0),
        thin("Couverture", "M -100,-60 L 100,-60", 5.0),
    ]);
    let warm = Rgba::rgb(0xf0, 0x8c, 0x00);
    p("Projecteur vu de dessus", "lumiere eclairage spot faisceau source", vec![
        cone("Faisceau", (30.0, 0.0), 0.42, 300.0, warm),
        block("Corps", -40.0, -26.0, 30.0, 26.0, 6.0),
        thin("Pied", "M -40,0 L -70,0", 6.0),
    ]);
    p("Lampe vue de dessus", "lumiere eclairage source ampoule", vec![
        oval("Abat-jour", 0.0, 0.0, 44.0, 44.0),
        thin("Rayons", "M 0,-56 L 0,-80 M 0,56 L 0,80 M -56,0 L -80,0 M 56,0 L 80,0 M 40,40 L 56,56 M -40,40 L -56,56 M 40,-40 L 56,-56 M -40,-40 L -56,-56", 5.0),
        dot("Ampoule", 0.0, 0.0, 10.0, 10.0),
    ]);
    let walk = Node::path("Trajet", svg("M -200,40 C -100,-60 60,80 200,-20"), Style { dash: Some([22.0, 14.0]), head_end: true, ..styled(None, 7.0) });
    add(out, cat, "Déplacement de personnage", "trajet marche chemin mouvement acteur fleche vue de dessus plan au sol plongee zenithal", None, walk);
}

/// La caméra vue de dessus, telle que le plan au sol la reconnaît.
pub fn is_camera(name: &str) -> bool {
    name.starts_with("Caméra vue de dessus")
}

/// Contour festonné de `n` bosses autour d'une ellipse.
fn cloud(x: f64, y: f64, rx: f64, ry: f64, n: usize) -> String {
    let at = |i: usize| {
        let a = (i as f64 + 0.25) / n as f64 * std::f64::consts::TAU;
        Point::new(x + rx * a.cos(), y + ry * a.sin())
    };
    let mut d = format!("M {},{}", at(0).x, at(0).y);
    for i in 0..n {
        let (a, b) = (at(i), at(i + 1));
        let r = a.distance(b) * 0.56;
        d += &format!(" A {r},{r} 0 0 1 {},{}", b.x, b.y);
    }
    d + " Z"
}

fn wheel(name: &str, x: f64) -> Node {
    Node::group(name, vec![oval("Pneu", x, 74.0, 62.0, 62.0), oval("Jante", x, 74.0, 34.0, 34.0), dot("Moyeu", x, 74.0, 8.0, 8.0)])
}

fn window(name: &str, x: f64, y: f64, rx: f64, ry: f64) -> Node {
    let cross = format!("M {x},{} L {x},{} M {},{y} L {},{y}", y - ry, y + ry, x - rx, x + rx);
    Node::group(name, vec![block("Cadre", x - rx, y - ry, x + rx, y + ry, 0.0), thin("Croisillon", &cross, 5.0)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn count(c: &str) -> usize {
        library().iter().filter(|p| p.category == c).count()
    }
    fn names(q: &str) -> Vec<&'static str> {
        search(q, None).into_iter().map(|i| library()[i].name.as_str()).collect()
    }

    /// Noms, parties, textes et catégories : tout est traduit.
    #[test]
    fn traduits() {
        for l in Lang::all().filter(|l| *l != Lang::FR) {
            let mut miss: Vec<String> = Vec::new();
            let mut need = |k: &str| {
                if l.find(k).is_none() {
                    miss.push(k.into());
                }
            };
            CATEGORIES.iter().for_each(|c| need(c));
            for p in library() {
                need(&p.name);
                p.nodes[0].walk(&mut |n| {
                    let head = n.name.rsplit_once(' ').filter(|x| x.1.starts_with(|c: char| c.is_ascii_digit())).map_or(n.name.as_str(), |x| x.0);
                    need(head);
                    if let Kind::Text(t) = &n.kind
                        && t.text.chars().count() > 1
                    {
                        need(&t.text);
                    }
                });
            }
            miss.sort();
            miss.dedup();
            assert!(miss.is_empty(), "{} : {}", l.code(), miss.join("\n"));
            let tagged = library().iter().filter(|p| !l.preset_tags(&p.name).is_empty()).count();
            assert_eq!(tagged, library().len(), "{} : mots de recherche", l.code());
            let names: HashSet<&str> = library().iter().map(|p| p.label(l)).collect();
            assert_eq!(names.len(), library().len(), "{} : noms en double", l.code());
        }
        assert_eq!(by_name("Woman sitting, front view").map(|p| p.name.as_str()), Some("Femme assise, de face"));
        assert_eq!(category("arrows"), Some("Flèches"));
        // Un mot d'une autre langue que celle de l'interface trouve quand même.
        assert!(!names("woman running").is_empty());
    }

    #[test]
    fn nombre_par_categorie() {
        assert_eq!(CATEGORIES.map(count), [30, 60, 7, 16, 17]);
        assert!(library().iter().all(|p| CATEGORIES.contains(&p.category)));
    }

    #[test]
    fn noms() {
        let unique: HashSet<_> = library().iter().map(|p| p.name.as_str()).collect();
        assert_eq!(unique.len(), library().len());
        for n in [
            "Femme assise, de face",
            "Homme course, de profil",
            "Femme gros plan, de dos",
            "Flèche droite, rouge",
            "Flèche rotation antihoraire, violet",
            "Cadre de fin, bleu",
            "Repère de tiers",
            "Cadre de début + fin",
            "Bulle de dialogue",
        ] {
            assert!(unique.contains(n), "{n}");
        }
    }

    #[test]
    fn une_racine_centree_et_vectorielle() {
        for p in library() {
            assert_eq!(p.nodes.len(), 1, "{}", p.name);
            let c = p.nodes[0].bounds().unwrap().center();
            assert!(c.x.abs() <= 1.0 && c.y.abs() <= 1.0, "{} : {c:?}", p.name);
            p.nodes[0].walk(&mut |n| {
                assert_eq!(n.id, 0);
                assert!(!n.name.is_empty(), "{}", p.name);
                assert!(!matches!(n.kind, Kind::Image(_)));
            });
        }
    }

    #[test]
    fn mots_cles() {
        for p in library() {
            assert!(p.tags.starts_with(&fold(&p.name)), "{}", p.name);
            assert_eq!(p.tags, fold(&p.tags));
        }
        for (cname, color, _) in ARROW_COLORS {
            let v: Vec<_> = library().iter().filter(|p| p.category == "Flèches" && p.color == Some(color)).collect();
            assert_eq!(v.len(), 10);
            assert!(v.iter().all(|p| words(&p.tags).any(|w| w == cname)));
        }
        assert_eq!(fold("Œil ÉTÉ à Noël"), "oeil ete a noel");
    }

    #[test]
    fn recherche() {
        assert_eq!(names("femme course"), ["Femme course, de face", "Femme course, de profil", "Femme course, de dos"]);
        assert_eq!(search("FLÈCHE bleu", None).len(), 10);
        assert_eq!(search("flèche BLEU", Some("Décor")).len(), 0);
        assert_eq!(search("", Some("Cadres")).len(), 7);
        assert_eq!(names("rotation horaire rouge").len(), 1);
        assert_eq!(names("canape"), ["Canapé", "Canapé vu de dessus"]);
        assert!(names("zzz").is_empty());
    }

    #[test]
    fn cadres_de_fin() {
        let mut ends = 0;
        for p in library() {
            p.nodes[0].walk(&mut |n| {
                if n.end_frame {
                    ends += 1;
                    let b = n.bounds().unwrap();
                    assert!((b.width() / b.height() - 16.0 / 9.0).abs() < 1e-9);
                }
            });
        }
        assert_eq!(ends, 5);
    }
}
