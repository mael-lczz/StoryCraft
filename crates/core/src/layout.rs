//! Mise en page : grille de cases et composition d'une case, choisies par recherche exhaustive pour
//! agrandir l'image sans jamais descendre sous un corps lisible.

use crate::fonts::{self, FontId};
use crate::model::*;
use kurbo::Rect;

pub const A4: (f64, f64) = (595.276, 841.89);
pub const MARGIN: f64 = 28.0;
pub const HEADER: f64 = 24.0;
pub const GUTTER: f64 = 14.0;
/// Corps minimal des champs : en dessous, un texte imprimé n'est plus confortable.
pub const MIN_FONT: f64 = 6.5;
/// Corps minimal quand un texte long doit être resserré.
pub const MIN_FIT: f64 = 6.0;
const GAP: f64 = 6.0;
/// Espace entre deux colonnes de champs.
pub const COL_GAP: f64 = 9.0;

/// Dimensions d'une page, en points.
pub fn page_size(f: PageFormat, o: Orientation) -> (f64, f64) {
    let (w, h) = match f {
        PageFormat::A4 => A4,
        PageFormat::A3 => (A4.1, A4.0 * 2.0),
        PageFormat::Letter => (612.0, 792.0),
        PageFormat::Screen => (540.0, 960.0),
    };
    match o {
        Orientation::Portrait => (w, h),
        Orientation::Landscape => (h, w),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// Image, champs techniques à droite, textes dessous.
    Side,
    /// Image, champs techniques puis textes dessous.
    Stack,
    /// Image à gauche, tous les champs à droite.
    Row,
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub page_w: f64,
    pub page_h: f64,
    pub rows: usize,
    pub cols: usize,
    pub cells: Vec<Rect>,
    pub variant: Variant,
    pub font: f64,
    /// Rectangles relatifs au coin haut gauche de la case.
    pub frame: Rect,
    pub tech: Rect,
    pub tech_cols: usize,
    /// Libellés techniques devant la valeur (sinon au-dessus).
    pub tech_inline: bool,
    pub tech_label_w: f64,
    pub below: Rect,
    pub below_cols: usize,
    pub label_w: f64,
    /// Champs visibles qui n'ont pas pu tenir (Textes, Techniques).
    pub dropped: (usize, usize),
}

pub fn line_h(f: f64) -> f64 {
    f * 1.25
}
pub fn label_size(f: f64) -> f64 {
    (f * 0.86).max(MIN_FIT)
}
pub fn row_pad(f: f64) -> f64 {
    f * 0.5
}
pub fn head_h(f: f64) -> f64 {
    f * 2.0
}
/// Hauteur d'un champ technique dont le libellé est au-dessus de la valeur.
pub fn tech_h(f: f64) -> f64 {
    f * 2.85
}
/// Hauteur d'un champ technique dont le libellé est devant la valeur.
pub fn tech_inline_h(f: f64) -> f64 {
    line_h(f) + row_pad(f)
}
/// Largeur d'une colonne parmi `n`.
pub fn col_w(w: f64, n: usize) -> f64 {
    (w - COL_GAP * (n.max(1) - 1) as f64) / n.max(1) as f64
}

fn grids(n: usize) -> Vec<(usize, usize)> {
    (1..=n).filter(|r| n.is_multiple_of(*r)).map(|r| (r, n / r)).collect()
}

/// Ce que la case doit contenir. Les largeurs sont en unités de corps.
struct Need {
    ratio: f64,
    /// Lignes par champ texte.
    lines: Vec<f64>,
    nt: usize,
    below_label: f64,
    tech_label: f64,
    /// Suggestion technique la plus large.
    option: f64,
}

impl Need {
    fn nb(&self) -> usize {
        self.lines.len()
    }
    fn below_rows(&self, cols: usize) -> usize {
        self.nb().div_ceil(cols.max(1))
    }
    /// Hauteur des textes rangés sur `cols` colonnes.
    fn below_h(&self, cols: usize, f: f64) -> f64 {
        let lines: f64 = self.lines.chunks(cols.max(1)).map(|r| r.iter().fold(0.0, |a: f64, b| a.max(*b))).sum();
        lines * line_h(f) + self.below_rows(cols) as f64 * row_pad(f)
    }
    fn below_label_w(&self, cw: f64, f: f64) -> f64 {
        (self.below_label * label_size(f) + f * 0.8).min(cw * 0.4)
    }
    /// Largeurs des libellés (textes, techniques) : égales quand les deux blocs sont l'un sous l'autre.
    fn label_ws(&self, s: &Sol, f: f64) -> (f64, f64) {
        let (b, t) = (self.below_label_w(col_w(s.below.width(), s.below_cols), f), self.tech_label_w(f));
        let same = s.tech_inline && s.variant != Variant::Side && self.nb() > 0;
        if same && (b - t).abs() < f * 2.0 { (b.max(t), b.max(t)) } else { (b, t) }
    }
    fn tech_label_w(&self, f: f64) -> f64 {
        (self.tech_label * label_size(f) + f * 0.8).min(f * 9.0)
    }
    fn below_fits(&self, w: f64, cols: usize, f: f64) -> bool {
        let cw = col_w(w, cols);
        let value = cw - self.below_label_w(cw, f);
        self.nb() == 0 || value >= f * if cols > 1 { 12.0 } else { 10.0 }
    }
    /// Colonnes et hauteur des champs techniques sur une largeur `w`.
    fn tech(&self, w: f64, inline: bool, f: f64) -> Option<(usize, f64)> {
        if self.nt == 0 {
            return Some((1, 0.0));
        }
        let min = if inline { self.tech_label_w(f) + f * 9.0 } else { f * 11.0 };
        let max = (((w + COL_GAP) / (min + COL_GAP)).floor() as usize).min(self.nt);
        if max == 0 {
            return None;
        }
        // Le moins de colonnes possible pour ce nombre de rangées : valeurs plus larges, grille régulière.
        let rows = self.nt.div_ceil(max);
        let h = if inline { tech_inline_h(f) } else { tech_h(f) };
        Some((self.nt.div_ceil(rows), rows as f64 * h))
    }
    /// Place pour écrire, de 0 à 1.
    fn comfort(&self, s: &Sol, f: f64, n: usize) -> f64 {
        let mut k = 1.0;
        if self.nt > 0 {
            let cw = col_w(s.tech.width(), s.tech_cols);
            let value = cw - if s.tech_inline { self.label_ws(s, f).1 } else { 0.0 } - 3.0;
            k *= (value / (self.option * f).max(1.0)).min(1.0).powf(1.5);
        }
        if self.nb() > 0 {
            let cw = col_w(s.below.width(), s.below_cols);
            let value = cw - self.below_label_w(cw, f) - 3.0;
            let rows = self.below_rows(s.below_cols) as f64;
            let lines = ((s.below.height() - rows * row_pad(f)) / line_h(f) + 1e-6).floor() / rows;
            k *= (lines * value / f / 40.0).min(1.0).powf(if n > 6 { 0.8 } else { 1.0 });
        }
        k
    }
}

struct Sol {
    variant: Variant,
    frame: Rect,
    tech: Rect,
    tech_cols: usize,
    tech_inline: bool,
    below: Rect,
    below_cols: usize,
}

/// Compositions possibles d'une case de `w` × `h` au corps `f`.
fn solve(w: f64, h: f64, f: f64, n: &Need) -> Vec<Sol> {
    let mut out = Vec::new();
    let head = head_h(f);
    let bgap = if n.nb() == 0 { 0.0 } else { GAP };
    // L'image ne descend jamais sous le quart de ce que permettrait la case vide.
    let bare = w.min((h - head) * n.ratio);
    let min_iw = bare * 0.25;
    let side_gap = GAP * 1.6;
    for tech_inline in [false, true] {
        if tech_inline && n.nt == 0 {
            continue;
        }
        for below_cols in 1..=n.nb().clamp(1, 3) {
            let below_h = if n.nb() == 0 { 0.0 } else { n.below_h(below_cols, f) };
            let wide = n.below_fits(w, below_cols, f);

            // Pile.
            if let (true, Some((tech_cols, th))) = (wide, n.tech(w, tech_inline, f)) {
                let tgap = if n.nt == 0 { 0.0 } else { GAP };
                let iw = w.min((h - head - tgap - th - bgap - below_h) * n.ratio);
                if iw > 0.0 && iw >= min_iw {
                    let x = (w - iw) / 2.0;
                    let frame = Rect::new(x, head, x + iw, head + iw / n.ratio);
                    let tech = Rect::new(0.0, frame.y1 + tgap, w, frame.y1 + tgap + th);
                    let below = Rect::new(0.0, tech.y1 + bgap, w, h.max(tech.y1 + bgap));
                    out.push(Sol { variant: Variant::Stack, frame, tech, tech_cols, tech_inline, below, below_cols });
                }
            }
            if n.nt + n.nb() == 0 {
                return out;
            }
            for variant in [Variant::Side, Variant::Row] {
                let side = variant == Variant::Side;
                if side && (n.nt == 0 || !wide) || !side && n.nb() == 0 {
                    continue;
                }
                let max_h = h - head - if side { bgap + below_h } else { 0.0 };
                let max_iw = (w * 0.92).min(max_h * n.ratio);
                for step in 0..48 {
                    let iw = max_iw * (1.0 - step as f64 * 0.016);
                    if iw < min_iw || iw <= 0.0 {
                        break;
                    }
                    let ih = iw / n.ratio;
                    let x = iw + side_gap;
                    let rw = w - x;
                    let Some((tech_cols, th)) = n.tech(rw, tech_inline, f) else { continue };
                    let frame = Rect::new(0.0, head, iw, head + ih);
                    if side {
                        let top = ih.max(th);
                        if th <= max_h {
                            let tech = Rect::new(x, head, w, head + top);
                            let below = Rect::new(0.0, head + top + bgap, w, h);
                            out.push(Sol { variant, frame, tech, tech_cols, tech_inline, below, below_cols });
                            break;
                        }
                    } else {
                        let tgap = if n.nt > 0 { GAP } else { 0.0 };
                        if n.below_fits(rw, below_cols, f) && head + th + tgap + below_h <= h {
                            let tech = Rect::new(x, head, w, head + th);
                            let below = Rect::new(x, tech.y1 + tgap, w, h);
                            out.push(Sol { variant, frame, tech, tech_cols, tech_inline, below, below_cols });
                            break;
                        }
                    }
                }
            }
        }
    }
    out
}

/// Lisibilité d'un corps : chute vite sous 8 pt, plafonne vers 10 pt. Une page de `n` grandes cases
/// n'a aucune raison d'employer un petit corps.
fn legibility(f: f64, n: usize) -> f64 {
    let target = match n {
        0..=2 => 9.0,
        3..=4 => 8.0,
        _ => 7.0,
    };
    (1.0 - (-(f - 5.0) / 1.5).exp()).powf(1.5) * (f / target).min(1.0).powi(2)
}

pub fn layout(setup: &Setup) -> Layout {
    let (page_w, page_h) = page_size(setup.page, setup.orientation);
    let n = setup.per_page.max(1) as usize;
    let ratio = setup.ratio.value();
    let fields = |p: Place| setup.fields.iter().filter(|f| f.visible && f.place == p).collect::<Vec<&FieldDef>>();
    let (below, tech) = (fields(Place::Below), fields(Place::Technical));
    let area = Rect::new(MARGIN, MARGIN + HEADER, page_w - MARGIN, page_h - MARGIN);
    let widest = |v: &mut dyn Iterator<Item = &str>, id| v.map(|t| fonts::width(id, 1.0, t)).fold(0.0, f64::max);

    let mut dropped = (0, 0);
    loop {
        let (nb, nt) = (below.len() - dropped.0, tech.len() - dropped.1);
        let lines: Vec<f64> = below[..nb].iter().map(|f| f.lines.max(1) as f64).collect();
        let need = |lines: Vec<f64>| Need {
            ratio,
            lines,
            nt,
            below_label: widest(&mut below[..nb].iter().map(|f| f.label.as_str()), FontId::SemiBold),
            tech_label: widest(&mut tech[..nt].iter().map(|f| f.label.as_str()), FontId::SemiBold),
            option: widest(&mut tech[..nt].iter().flat_map(|f| f.options.iter().map(|o| o.as_str())), FontId::Regular).clamp(6.0, 12.0),
        };
        let mut needs = vec![(need(vec![1.0; nb]), 1.0)];
        if dropped.0 == 0 && lines.iter().any(|l| *l > 1.0) {
            needs.push((need(lines), 1.15));
        }
        let mut best: Option<(f64, Layout)> = None;
        for (rows, cols) in grids(n) {
            let gx = GUTTER.min(area.width() * 0.25 / cols as f64);
            let gy = GUTTER.min(area.height() * 0.25 / rows as f64);
            let w = (area.width() - gx * (cols - 1) as f64) / cols as f64;
            let h = (area.height() - gy * (rows - 1) as f64) / rows as f64;
            // Une seule rangée ou colonne de nombreuses cases ne se justifie que si l'image y gagne nettement.
            let shape = if n >= 4 && (rows == 1 || cols == 1) { 0.9 } else { 1.0 };
            for step in 0..=9 {
                let f = 11.0 - step as f64 * 0.5;
                // L'en-tête « Plan… Durée… » doit tenir ; sans champ, la case est acceptée quoi qu'il arrive.
                if w < f * 16.0 && (nb + nt > 0 || f > MIN_FONT) {
                    continue;
                }
                for (need, bonus) in &needs {
                    for s in solve(w, h, f, need) {
                        let score = s.frame.area().powf(1.2) * legibility(f, n) * need.comfort(&s, f, n) * bonus * shape;
                        if best.as_ref().is_some_and(|b| b.0 >= score) {
                            continue;
                        }
                        let cells = (0..n)
                            .map(|i| {
                                let (r, c) = (i / cols, i % cols);
                                let (x, y) = (area.x0 + c as f64 * (w + gx), area.y0 + r as f64 * (h + gy));
                                Rect::new(x, y, x + w, y + h)
                            })
                            .collect();
                        let (label_w, tech_label_w) = need.label_ws(&s, f);
                        let l = Layout {
                            page_w,
                            page_h,
                            rows,
                            cols,
                            cells,
                            variant: s.variant,
                            font: f,
                            frame: s.frame,
                            tech: s.tech,
                            tech_cols: s.tech_cols,
                            tech_inline: s.tech_inline,
                            tech_label_w,
                            below: s.below,
                            below_cols: s.below_cols,
                            label_w,
                            dropped,
                        };
                        best = Some((score, l));
                    }
                }
            }
        }
        if let Some((_, l)) = best {
            return l;
        }
        // Trop de champs pour la place : on retire le dernier, l'interface le signale.
        if nb > 0 && (nb > nt || nt == 0) {
            dropped.0 += 1;
        } else if nt > 0 {
            dropped.1 += 1;
        } else {
            unreachable!("une case sans champ tient toujours");
        }
    }
}
