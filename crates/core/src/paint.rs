//! Apparence : fond, trait, épaisseur, tirets et pointes d'un objet ou d'un groupe.
//!
//! Dans un groupe (un preset par exemple), chaque couleur a un rôle mémorisé. Sans lui, il faudrait deviner
//! d'après les couleurs du moment, et un fond mis à la couleur du trait ne s'en distinguerait plus jamais.

use crate::color::Rgba;
use crate::node::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tint {
    /// Suit la couleur de trait du groupe.
    Ink,
    /// Suit la couleur de fond du groupe.
    Paper,
}
use Tint::{Ink, Paper};

/// Ce que suivent le fond et le trait d'une forme ; `None` = ni l'un ni l'autre.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Roles {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Tint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<Tint>,
    /// Porte une pointe de flèche, même si elle est désactivée pour l'instant.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub heads: bool,
}

/// Style affiché pour un objet, et réglages qui ont un effet sur lui.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub style: Style,
    pub has_path: bool,
    /// Le réglage des pointes a un effet.
    pub heads: bool,
}

fn leaves<'a>(n: &'a Node, out: &mut Vec<&'a Node>) {
    match &n.kind {
        Kind::Group { children } => children.iter().for_each(|c| leaves(c, out)),
        _ => out.push(n),
    }
}

fn list(n: &Node) -> Vec<&Node> {
    let mut v = Vec::new();
    leaves(n, &mut v);
    v
}

fn style(n: &Node) -> Option<&Style> {
    if let Kind::Path { style, .. } = &n.kind { Some(style) } else { None }
}

fn roles(n: &Node) -> Roles {
    n.roles.unwrap_or_default()
}

/// Donne un rôle à chaque forme du groupe qui n'en a pas encore, d'après ses couleurs actuelles.
pub fn assign_roles(n: &mut Node) {
    if !n.is_group() {
        return;
    }
    let v = list(n);
    if v.iter().all(|n| n.roles.is_some()) {
        return;
    }
    let known = |n: &&&Node| roles(n).stroke == Some(Ink);
    let strokes: Vec<Rgba> = v.iter().filter_map(|n| style(n)?.stroke).collect();
    let main = v.iter().find(known).and_then(|n| style(n)?.stroke).or(strokes.first().copied());
    // Un groupe sans aucun trait (ou sans aucun fond distinct) doit rester réglable.
    let any_stroke = !strokes.is_empty() || v.iter().any(|n| roles(n).stroke.is_some());
    let distinct = |n: &&Node| match n.roles {
        Some(r) => r.fill == Some(Paper),
        None => matches!(&n.kind, Kind::Path { paths, style } if style.fill.map_or(paths.iter().any(|s| s.closed), |c| Some(c) != main)),
    };
    let any_paper = v.iter().any(distinct);
    n.walk_mut(&mut |n| {
        if n.roles.is_some() {
            return;
        }
        n.roles = match &n.kind {
            Kind::Path { paths, style } => Some(Roles {
                fill: match style.fill {
                    Some(c) if Some(c) == main && any_paper => Some(Ink),
                    Some(_) => Some(Paper),
                    None => paths.iter().any(|s| s.closed).then_some(Paper),
                },
                stroke: (style.stroke.is_some() || !any_stroke).then_some(Ink),
                heads: style.head_start || style.head_end,
            }),
            Kind::Text(t) => Some(Roles { fill: strokes.contains(&t.color).then_some(Ink), ..Default::default() }),
            Kind::Image(_) => Some(Roles::default()),
            Kind::Group { .. } => None,
        };
    });
}

/// Épaisseur de référence d'un groupe : celle de son trait le plus épais.
fn reference(n: &Node) -> Option<&Style> {
    let v = list(n);
    let ink: Vec<&Style> = v.iter().filter(|n| roles(n).stroke == Some(Ink)).filter_map(|n| style(n)).collect();
    ink.into_iter().reduce(|a, b| if b.width > a.width { b } else { a })
}

pub fn look(n: &Node) -> Option<Look> {
    match &n.kind {
        Kind::Path { paths, style } => Some(Look { style: style.clone(), has_path: true, heads: paths.iter().any(|s| !s.closed) }),
        Kind::Text(t) => Some(Look { style: Style { stroke: None, fill: Some(t.color), ..Default::default() }, has_path: false, heads: false }),
        Kind::Image(_) => None,
        Kind::Group { .. } => {
            let mut n = n.clone();
            assign_roles(&mut n);
            let v = list(&n);
            if !v.iter().any(|n| style(n).is_some()) {
                return v.iter().find_map(|n| look(n));
            }
            let fill_as = |t| v.iter().find(|n| roles(n).fill == Some(t)).and_then(|n| style(n)).map(|s| s.fill);
            let mut s = reference(&n).cloned().unwrap_or(Style { stroke: fill_as(Ink).flatten(), width: 0.0, ..Default::default() });
            s.fill = fill_as(Paper).or(fill_as(Ink)).flatten();
            let arrow = v.iter().find(|n| roles(n).heads).and_then(|n| style(n));
            (s.head_start, s.head_end) = arrow.map_or((false, false), |a| (a.head_start, a.head_end));
            Some(Look { style: s, has_path: true, heads: arrow.is_some() })
        }
    }
}

fn each_path(n: &mut Node, f: &mut dyn FnMut(&mut Roles, &mut Style)) {
    n.walk_mut(&mut |n| {
        if let Kind::Path { style, .. } = &mut n.kind
            && let Some(r) = &mut n.roles
        {
            f(r, style);
        }
    });
}

pub fn set_fill(n: &mut Node, c: Option<Rgba>) {
    assign_roles(n);
    match &mut n.kind {
        Kind::Path { style, .. } => {
            style.fill = c;
            if let (Some(r), Some(_)) = (&mut n.roles, c) {
                r.fill = Some(Paper);
            }
        }
        Kind::Text(t) => t.color = c.unwrap_or(t.color),
        Kind::Image(_) => {}
        Kind::Group { .. } => {
            let v = list(n);
            if !v.iter().any(|n| style(n).is_some()) {
                // Rien que des textes : leur couleur est leur fond.
                n.walk_mut(&mut |n| {
                    if let Kind::Text(t) = &mut n.kind {
                        t.color = c.unwrap_or(t.color);
                    }
                });
                return;
            }
            let target = if v.iter().any(|n| roles(n).fill == Some(Paper)) { Paper } else { Ink };
            each_path(n, &mut |r, s| {
                if r.fill == Some(target) {
                    s.fill = c;
                }
                // Mèches et reflets : toujours lisibles sur l'encre.
                if r.stroke == Some(Paper) && c.is_some() {
                    s.stroke = c;
                }
            });
        }
    }
}

pub fn set_stroke(n: &mut Node, c: Option<Rgba>) {
    assign_roles(n);
    match &mut n.kind {
        Kind::Path { style, .. } => {
            style.stroke = c;
            if let Some(r) = &mut n.roles
                && c.is_some()
                && r.stroke.is_none()
            {
                r.stroke = Some(Ink);
            }
        }
        Kind::Group { .. } => {
            each_path(n, &mut |r, s| {
                if r.stroke == Some(Ink) {
                    s.stroke = c;
                }
                // Sans trait, les aplats (cheveux, pupilles) restent.
                if r.fill == Some(Ink) && c.is_some() {
                    s.fill = c;
                }
            });
            n.walk_mut(&mut |n| {
                if let (Kind::Text(t), Some(Roles { fill: Some(Ink), .. })) = (&mut n.kind, n.roles) {
                    t.color = c.unwrap_or(t.color);
                }
            });
        }
        _ => {}
    }
}

/// Épaisseur ; dans un groupe, les traits fins restent proportionnellement plus fins.
pub fn set_width(n: &mut Node, w: f64) {
    assign_roles(n);
    let from = reference(n).map_or(0.0, |s| s.width);
    match &mut n.kind {
        Kind::Path { style, .. } => style.width = w,
        Kind::Group { .. } => each_path(n, &mut |r, s| {
            if r.stroke.is_some() {
                s.width = if from > 1e-9 { s.width * w / from } else { w };
            }
        }),
        _ => {}
    }
}

/// Tirets ; dans un groupe, ils sont proportionnels à l'épaisseur de chaque trait.
pub fn set_dash(n: &mut Node, d: Option<[f64; 2]>) {
    assign_roles(n);
    let from = reference(n).map_or(0.0, |s| s.width);
    match &mut n.kind {
        Kind::Path { style, .. } => style.dash = d,
        Kind::Group { .. } => each_path(n, &mut |r, s| {
            if r.stroke.is_some() {
                let k = if from > 1e-9 && s.width > 1e-9 { s.width / from } else { 1.0 };
                s.dash = d.map(|d| [d[0] * k, d[1] * k]);
            }
        }),
        _ => {}
    }
}

/// Pointes ; dans un groupe, seulement sur les flèches (pas sur les bras d'un personnage).
pub fn set_heads(n: &mut Node, start: Option<bool>, end: Option<bool>) {
    assign_roles(n);
    let set = |s: &mut Style| {
        s.head_start = start.unwrap_or(s.head_start);
        s.head_end = end.unwrap_or(s.head_end);
    };
    match &mut n.kind {
        Kind::Path { style, .. } => {
            set(style);
            if let Some(r) = &mut n.roles {
                r.heads |= style.head_start || style.head_end;
            }
        }
        Kind::Group { .. } => each_path(n, &mut |r, s| {
            if r.heads {
                set(s);
            }
        }),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::library;

    const BLUE: Rgba = Rgba::rgb(0x25, 0x63, 0xeb);
    const YELLOW: Rgba = Rgba::rgb(0xfa, 0xcc, 0x15);

    fn preset(name: &str) -> Node {
        library().iter().find(|p| p.name == name).unwrap_or_else(|| panic!("{name}")).nodes[0].clone()
    }
    fn part<'a>(n: &'a Node, name: &str) -> &'a Style {
        list(n).into_iter().find(|n| n.name == name).and_then(style).unwrap_or_else(|| panic!("{name}"))
    }
    fn shown(n: &Node) -> Style {
        look(n).unwrap().style
    }

    /// Tous les presets : ce que montre le panneau est ce qui vient d'être réglé, et tout est réversible.
    #[test]
    fn chaque_preset_suit_le_panneau_et_revient() {
        for p in library() {
            let start = p.nodes[0].clone();
            let s0 = shown(&start);
            let mut n = start.clone();
            for c in [Some(BLUE), None, Some(Rgba::WHITE), Some(Rgba::INK), s0.fill, Some(YELLOW)] {
                set_fill(&mut n, c);
                assert_eq!(shown(&n).fill, c, "fond de {}", p.name);
            }
            for c in [Some(Rgba::WHITE), None, Some(YELLOW), Some(BLUE), s0.stroke] {
                set_stroke(&mut n, c);
                assert_eq!(shown(&n).stroke, c, "trait de {}", p.name);
                assert_eq!(shown(&n).fill, Some(YELLOW), "le trait ne touche pas au fond de {}", p.name);
            }
            set_fill(&mut n, s0.fill);
            for w in [22.0, 0.0, 3.0, s0.width] {
                set_width(&mut n, w.max(0.1));
                assert!((shown(&n).width - w.max(0.1)).abs() < 1e-9, "épaisseur de {}", p.name);
            }
            let same = |a: &Node, b: &Node| {
                list(a).iter().zip(list(b)).all(|(a, b)| match (&a.kind, &b.kind) {
                    (Kind::Path { style: a, .. }, Kind::Path { style: b, .. }) => a.stroke == b.stroke && a.fill == b.fill && (a.width - b.width).abs() < 1e-9,
                    (Kind::Text(a), Kind::Text(b)) => a.color == b.color,
                    _ => false,
                })
            };
            // « Cadre de début + fin » a deux encres : pas d'état unique où revenir.
            if p.name != "Cadre de début + fin" {
                assert!(same(&start, &n), "{} ne revient pas à son état de départ", p.name);
            }
        }
    }

    #[test]
    fn personnage() {
        let mut n = preset("Femme debout, de face");
        assert_eq!((shown(&n).fill, shown(&n).stroke, shown(&n).width), (Some(Rgba::WHITE), Some(Rgba::INK), 9.0));
        set_fill(&mut n, Some(Rgba::INK));
        set_stroke(&mut n, Some(BLUE));
        assert_eq!((part(&n, "Forme").fill, part(&n, "Cheveux").fill), (Some(Rgba::INK), Some(BLUE)));
        set_width(&mut n, 18.0);
        assert_eq!((part(&n, "Forme").width, part(&n, "Plis").width), (18.0, 10.0));
        // Pas de pointes au bout des bras.
        assert!(!look(&n).unwrap().heads);
        set_heads(&mut n, Some(true), Some(true));
        assert!(list(&n).iter().filter_map(|n| style(n)).all(|s| !s.head_start && !s.head_end));
    }

    #[test]
    fn buste_ouvert_et_meches() {
        let mut n = preset("Femme gros plan, de face");
        set_fill(&mut n, Some(YELLOW));
        assert_eq!((part(&n, "Cou et épaules").fill, part(&n, "Visage").fill, part(&n, "Mèches").stroke), (Some(YELLOW), Some(YELLOW), Some(YELLOW)));
        set_stroke(&mut n, Some(BLUE));
        assert_eq!((part(&n, "Cheveux").fill, part(&n, "Mèches").stroke, part(&n, "Iris").stroke), (Some(BLUE), Some(YELLOW), None));
    }

    #[test]
    fn fleches_zoom_et_tirets() {
        let mut n = preset("Flèche zoom avant, rouge");
        assert!(look(&n).unwrap().heads);
        set_heads(&mut n, None, Some(false));
        assert!(!shown(&n).head_end && look(&n).unwrap().heads, "la case reste cochable");
        set_heads(&mut n, None, Some(true));
        assert!(shown(&n).head_end && !part(&n, "Petit cadre").head_end);
        set_dash(&mut n, Some([56.0, 42.0]));
        let d = part(&n, "Petit cadre").dash.unwrap();
        assert_eq!(part(&n, "Flèche haut gauche").dash, Some([56.0, 42.0]));
        assert!((d[0] - 36.0).abs() + (d[1] - 27.0).abs() < 1e-9);
        set_dash(&mut n, None);
        assert_eq!(shown(&n).dash, None);
    }

    /// Projets et presets personnels antérieurs : aucun rôle enregistré.
    #[test]
    fn sans_roles_enregistres() {
        for name in ["Homme assis, de profil", "Voiture", "Homme gros plan, de face"] {
            let mut n = preset(name);
            n.walk_mut(&mut |n| n.roles = None);
            set_fill(&mut n, Some(Rgba::INK));
            set_stroke(&mut n, Some(BLUE));
            assert_eq!((shown(&n).fill, shown(&n).stroke), (Some(Rgba::INK), Some(BLUE)), "{name}");
            set_stroke(&mut n, None);
            set_stroke(&mut n, Some(YELLOW));
            assert_eq!(shown(&n).stroke, Some(YELLOW), "{name}");
        }
    }

    #[test]
    fn groupe_sans_trait_ou_pupilles_seules() {
        let sq = |fill, stroke| Node::path("Carré", rect_path(kurbo::Rect::new(0.0, 0.0, 9.0, 9.0)), Style { fill, stroke, ..Default::default() });
        let mut n = Node::group("G", vec![sq(Some(BLUE), None), sq(Some(YELLOW), None)]);
        set_stroke(&mut n, Some(Rgba::INK));
        assert_eq!(shown(&n).stroke, Some(Rgba::INK));
        let mut n = Node::group("G", vec![sq(Some(BLUE), Some(BLUE))]);
        set_fill(&mut n, Some(YELLOW));
        assert_eq!((shown(&n).fill, shown(&n).stroke), (Some(YELLOW), Some(BLUE)));
        let camera = preset("Caméra");
        let mut n = camera.children().iter().find(|n| n.name == "Moyeux").unwrap().clone();
        set_fill(&mut n, Some(BLUE));
        assert_eq!(shown(&n).fill, Some(BLUE));
    }

    /// Une mèche blonde choisie à la main ne suit plus la couleur de trait.
    #[test]
    fn detail_personnalise() {
        let mut n = preset("Femme debout, de face");
        n.walk_mut(&mut |n| {
            if n.name == "Cheveux" {
                set_fill(n, Some(YELLOW));
            }
        });
        set_stroke(&mut n, Some(BLUE));
        assert_eq!(part(&n, "Cheveux").fill, Some(YELLOW));
    }
}
