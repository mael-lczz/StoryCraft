//! Liste de plans imprimable : un tableau avec vignettes et cases à cocher.

use crate::assets::Assets;
use crate::color::Rgba;
use crate::fonts::{self, FontId};
use crate::layout::{MARGIN, page_size};
use crate::model::*;
use crate::page::frame_affine;
use crate::scene::{Op, Scene, Stroke};
use kurbo::{Affine, Rect, Shape};

const GREY: Rgba = Rgba::rgb(0x5c, 0x5c, 0x60);
const RULE: Rgba = Rgba::rgb(0xc9, 0xc9, 0xcc);
const BAND: Rgba = Rgba::rgb(0xee, 0xef, 0xf2);
/// Largeur en dessous de laquelle une colonne de texte ne se lit plus.
const MIN_COL: f64 = 50.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// Ordre du tournage ; sinon, de l'histoire.
    pub shooting: bool,
    /// Une page par jour de tournage.
    pub day_pages: bool,
    pub checkbox: bool,
    pub thumbs: bool,
    pub place: bool,
    pub status: bool,
    /// Champs, dans l'ordre des colonnes.
    pub fields: Vec<String>,
}

impl Options {
    /// Quelques champs parlants, dans l'ordre du projet.
    pub fn new(p: &Project) -> Self {
        let wanted = ["action", "dialogue", "voix", "valeur", "mouvement", "focale"];
        let shown: Vec<String> = p.setup.fields.iter().filter(|f| f.visible).map(|f| f.id.clone()).collect();
        let mut fields: Vec<String> = shown.iter().filter(|f| wanted.contains(&f.as_str())).take(5).cloned().collect();
        if fields.is_empty() {
            fields = shown.into_iter().take(4).collect();
        }
        let places = p.shots.iter().any(|s| !s.place.trim().is_empty());
        Options { shooting: !p.days.is_empty(), day_pages: true, checkbox: true, thumbs: true, place: places, status: false, fields }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Cell<'a> {
    Box,
    Thumb,
    Number,
    Duration,
    Place,
    Status,
    Field(&'a FieldDef),
}

struct Table<'a> {
    cols: Vec<(Cell<'a>, f64, f64)>,
    font: f64,
    w: f64,
    h: f64,
    thumb: (f64, f64),
}

/// Colonnes et largeurs ; second résultat : champs qui n'ont pas de place.
fn table<'a>(p: &'a Project, o: &Options) -> (Table<'a>, usize) {
    let (w, h) = page_size(p.setup.page, p.setup.orientation);
    let k = (w / 595.276).clamp(1.0, 1.6).sqrt();
    let font = 7.6 * k;
    let inner = w - 2.0 * MARGIN;
    let ratio = p.setup.ratio.value();
    let tw = (92.0 * k).min(62.0 * k * ratio);
    let thumb = (tw, tw / ratio);
    let mut fixed: Vec<(Cell, f64)> = Vec::new();
    if o.checkbox {
        fixed.push((Cell::Box, 20.0 * k));
    }
    if o.thumbs {
        fixed.push((Cell::Thumb, thumb.0 + 8.0));
    }
    fixed.push((Cell::Number, 36.0 * k));
    fixed.push((Cell::Duration, 40.0 * k));
    let mut tail: Vec<(Cell, f64)> = Vec::new();
    // Dans l'ordre du tournage, les plans sont déjà rangés par lieu.
    if o.place && !o.shooting {
        tail.push((Cell::Place, 74.0 * k));
    }
    if o.status {
        tail.push((Cell::Status, 46.0 * k));
    }
    let used: f64 = fixed.iter().chain(&tail).map(|c| c.1).sum();
    let mut fields: Vec<(Cell, f64)> =
        o.fields.iter().filter_map(|id| p.setup.fields.iter().find(|f| f.id == *id)).map(|f| (Cell::Field(f), if f.place == Place::Below { 1.6 } else { 1.0 })).collect();
    let room = (inner - used).max(0.0);
    let wanted = fields.len();
    while !fields.is_empty() && fields.iter().any(|f| room * f.1 / fields.iter().map(|f| f.1).sum::<f64>() < MIN_COL * k) {
        fields.pop();
    }
    let dropped = wanted - fields.len();
    let sum: f64 = fields.iter().map(|f| f.1).sum();
    let mut cols = Vec::new();
    let mut x = MARGIN;
    for (c, cw) in fixed.into_iter().chain(fields.into_iter().map(|(c, f)| (c, room * f / sum))).chain(tail) {
        cols.push((c, x, cw));
        x += cw;
    }
    (Table { cols, font, w, h, thumb }, dropped)
}

/// Champs choisis qui n'ont pas de place.
pub fn dropped(p: &Project, o: &Options) -> usize {
    table(p, o).1
}

/// Groupe de lignes : titre, sous-titre, plans.
struct Group {
    title: String,
    info: String,
    page_break: bool,
    /// (lieu, plans)
    parts: Vec<(Option<String>, Vec<u64>)>,
}

fn groups(p: &Project, o: &Options) -> Vec<Group> {
    let l = p.lang;
    let info = |ids: &[u64]| {
        let n = ids.len();
        let t: f64 = ids.iter().filter_map(|id| p.shot(*id)).map(|s| s.seconds()).sum();
        let shots = l.fill(if l.one(n) { "{n} plan" } else { "{n} plans" }, &[("n", &n)]);
        if t > 0.0 { format!("{shots}   ·   {}", format_duration(t, l)) } else { shots }
    };
    if o.shooting {
        let mut days: Vec<(String, Vec<u64>)> = (0..p.days.len())
            .map(|k| {
                let date = p.days[k].date.trim();
                let title = p.day_title(k, l);
                (if date.is_empty() { title } else { format!("{title}   ·   {date}") }, p.days[k].shots.clone())
            })
            .filter(|d| !d.1.is_empty())
            .collect();
        let rest = p.unplanned();
        if !rest.is_empty() {
            days.push((l.tr("Non planifiés").into(), rest));
        }
        return days
            .into_iter()
            .map(|(title, ids)| {
                let parts = p.by_place(&ids);
                let single = parts.len() == 1 && parts[0].0.is_empty();
                let parts = parts.into_iter().map(|(place, ids)| ((!single).then(|| if place.is_empty() { l.tr("Sans lieu").to_string() } else { place }), ids)).collect();
                Group { title, info: info(&ids), page_break: o.day_pages, parts }
            })
            .collect();
    }
    let mut out: Vec<Group> = Vec::new();
    let mut seen = None;
    for (i, s) in p.shots.iter().enumerate() {
        if i == 0 || s.seq != seen {
            seen = s.seq;
            let title = match p.sequence_rank(i) {
                Some(k) => p.sequence_title(k, l),
                None if p.sequences.is_empty() => String::new(),
                None => l.tr("Hors séquence").into(),
            };
            out.push(Group { title, info: String::new(), page_break: false, parts: vec![(None, Vec::new())] });
        }
        out.last_mut().unwrap().parts[0].1.push(s.id);
    }
    for g in &mut out {
        g.info = info(&g.parts[0].1);
    }
    out
}

fn new_page(p: &Project, t: &Table, pages: &mut Vec<Scene>) -> f64 {
    let l = p.lang;
    let mut s = Scene { w: t.w, h: t.h, ops: Vec::new() };
    s.fill(Rect::new(0.0, 0.0, t.w, t.h).to_path(0.1), Rgba::WHITE);
    let base = MARGIN + 11.0;
    let title = if p.title.trim().is_empty() { "Storyboard".to_string() } else { fonts::nfc(p.title.trim()).replace(char::is_control, " ") };
    s.text(MARGIN, base, 14.0, FontId::SemiBold, Rgba::INK, fonts::ellipsize(FontId::SemiBold, 14.0, &title, t.w * 0.6));
    let right = l.tr("Liste de plans");
    s.text(t.w - MARGIN - fonts::width(FontId::Regular, 8.5, right), base, 8.5, FontId::Regular, GREY, right);
    // En-têtes de colonnes.
    let y = base + 20.0;
    let f = t.font * 0.92;
    for (c, x, cw) in &t.cols {
        let label = match c {
            Cell::Box | Cell::Thumb => "",
            Cell::Number => l.tr("Plan"),
            Cell::Duration => l.tr("Durée"),
            Cell::Place => l.tr("Lieu de tournage"),
            Cell::Status => l.tr("Statut"),
            Cell::Field(d) => &d.label,
        };
        let label = fonts::ellipsize(FontId::SemiBold, f, &fonts::nfc(label), cw - 5.0);
        s.text(*x, y, f, FontId::SemiBold, GREY, label);
    }
    s.line(MARGIN, y + 4.5, t.w - MARGIN, y + 4.5, 1.0, Rgba::INK);
    pages.push(s);
    y + 5.0
}

/// Les pages de la liste.
pub fn scenes(p: &Project, assets: &Assets, o: &Options) -> Vec<Scene> {
    let l = p.lang;
    let (t, _) = table(p, o);
    let lh = t.font * 1.28;
    let bottom = t.h - MARGIN - 6.0;
    let mut pages: Vec<Scene> = Vec::new();
    let mut y = new_page(p, &t, &mut pages);
    let top = y;
    let thumb_h = if o.thumbs { t.thumb.1 + 8.0 } else { 0.0 };
    let min_row = thumb_h.max(lh * 1.6 + 6.0);
    let max_row = ((bottom - top) * 0.45).max(min_row);
    for (k, g) in groups(p, o).iter().enumerate() {
        if g.page_break && k > 0 {
            y = new_page(p, &t, &mut pages);
        }
        let head = t.font * 2.3;
        if !g.title.is_empty() {
            // Un titre ne reste pas seul au bas d'une page.
            if y + head + min_row > bottom {
                y = new_page(p, &t, &mut pages);
            }
            let s = pages.last_mut().unwrap();
            let f = t.font * 1.12;
            s.fill(Rect::new(MARGIN, y + 2.0, t.w - MARGIN, y + head).to_path(0.1), BAND);
            let iw = fonts::width(FontId::Regular, t.font, &g.info);
            s.text(MARGIN + 5.0, y + head * 0.66, f, FontId::SemiBold, Rgba::INK, fonts::ellipsize(FontId::SemiBold, f, &fonts::nfc(&g.title), t.w - 2.0 * MARGIN - iw - 24.0));
            s.text(t.w - MARGIN - iw - 5.0, y + head * 0.66, t.font, FontId::Regular, GREY, g.info.clone());
            y += head;
        }
        for (place, ids) in &g.parts {
            if let Some(place) = place {
                if y + lh * 1.7 + min_row > bottom {
                    y = new_page(p, &t, &mut pages);
                }
                let s = pages.last_mut().unwrap();
                s.text(MARGIN + 5.0, y + lh * 1.2, t.font, FontId::SemiBold, GREY, fonts::ellipsize(FontId::SemiBold, t.font, &fonts::nfc(place), t.w - 2.0 * MARGIN - 10.0));
                y += lh * 1.6;
                s.line(MARGIN, y, t.w - MARGIN, y, 0.4, RULE);
            }
            for id in ids {
                let Some(i) = p.shot_index(*id) else { continue };
                let shot = &p.shots[i];
                let texts: Vec<Vec<String>> = t
                    .cols
                    .iter()
                    .map(|(c, _, cw)| {
                        let v = match c {
                            Cell::Box | Cell::Thumb => return Vec::new(),
                            Cell::Number => p.shot_number(i),
                            Cell::Duration => display_duration(&shot.duree),
                            Cell::Place => shot.place.clone(),
                            Cell::Status => shot.status.label(l).into(),
                            Cell::Field(d) => shot.value(&d.id).to_string(),
                        };
                        let font = if *c == Cell::Number { FontId::SemiBold } else { FontId::Regular };
                        if v.trim().is_empty() { Vec::new() } else { fonts::wrap(font, t.font, &fonts::nfc(v.trim()), cw - 6.0) }
                    })
                    .collect();
                let tall = texts.iter().map(Vec::len).max().unwrap_or(0) as f64 * lh + 8.0;
                let row = tall.clamp(min_row, max_row);
                if y + row > bottom {
                    y = new_page(p, &t, &mut pages);
                }
                let s = pages.last_mut().unwrap();
                let rows = ((row - 8.0) / lh + 1e-6).floor().max(1.0) as usize;
                for ((c, x, cw), lines) in t.cols.iter().zip(&texts) {
                    match c {
                        Cell::Box => {
                            let side = t.font * 1.35;
                            let r = Rect::new(*x + 1.0, y + 4.5, x + 1.0 + side, y + 4.5 + side);
                            s.ops.push(Op::Path { path: r.to_path(0.1), fill: None, stroke: Some(Stroke { color: Rgba::INK, width: 0.8, dash: None, round: false }) });
                            if shot.status == Status::Done {
                                s.line(r.x0 + side * 0.2, r.y0 + side * 0.52, r.x0 + side * 0.43, r.y1 - side * 0.22, 1.2, Rgba::INK);
                                s.line(r.x0 + side * 0.43, r.y1 - side * 0.22, r.x1 - side * 0.16, r.y0 + side * 0.22, 1.2, Rgba::INK);
                            }
                        }
                        Cell::Thumb => {
                            let r = Rect::new(*x, y + 4.0, x + t.thumb.0, y + 4.0 + t.thumb.1);
                            s.ops.push(Op::PushClip(r.to_path(0.1)));
                            let m: Affine = frame_affine(r);
                            for n in p.drawn(shot).iter() {
                                n.draw(m, s, assets);
                            }
                            s.ops.push(Op::PopClip);
                            s.ops.push(Op::Path { path: r.to_path(0.1), fill: None, stroke: Some(Stroke { color: Rgba::INK, width: 0.6, dash: None, round: false }) });
                        }
                        _ => {
                            let font = if *c == Cell::Number { FontId::SemiBold } else { FontId::Regular };
                            for (k, text) in lines.iter().take(rows).enumerate() {
                                let cut = k + 1 == rows && lines.len() > rows;
                                let text = if cut { fonts::ellipsize(font, t.font, &format!("{text} …"), cw - 6.0) } else { text.clone() };
                                s.text(*x, y + 4.0 + t.font * 0.98 + k as f64 * lh, t.font, font, Rgba::INK, text);
                            }
                        }
                    }
                }
                y += row;
                s.line(MARGIN, y, t.w - MARGIN, y, 0.4, RULE);
            }
        }
        y += 4.0;
    }
    let n = pages.len();
    for (i, s) in pages.iter_mut().enumerate() {
        let pag = l.fill("Page {n} / {total}", &[("n", &(i + 1)), ("total", &n)]);
        s.text(t.w - MARGIN - fonts::width(FontId::Regular, 8.0, &pag), t.h - 14.0, 8.0, FontId::Regular, GREY, pag);
    }
    pages
}

pub fn export(p: &Project, assets: &Assets, o: &Options) -> Result<Vec<u8>, String> {
    let title = if p.title.trim().is_empty() { "Storyboard" } else { p.title.trim() };
    crate::pdf::write(title, p.lang, &scenes(p, assets, o), assets)
}
