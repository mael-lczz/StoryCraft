//! Construction d'une page : la scène à dessiner et la carte des zones cliquables.

use crate::assets::Assets;
use crate::color::Rgba;
use crate::fonts::{self, FontId};
use crate::layout::*;
use crate::model::*;
use crate::revision::{self, Extras};
use crate::scene::{Op, Scene, Stroke};
use crate::{FRAME_W, Layout};
use kurbo::{Affine, Rect, Shape};

const GREY: Rgba = Rgba::rgb(0x5c, 0x5c, 0x60);
const RULE: Rgba = Rgba::rgb(0xc9, 0xc9, 0xcc);

#[derive(Clone, Debug, PartialEq)]
pub enum Slot {
    Title,
    Num(u64),
    Duration(u64),
    Field(u64, String),
}

#[derive(Clone, Debug)]
pub struct Zone {
    pub slot: Slot,
    /// Zone de saisie, en points.
    pub rect: Rect,
    pub font: f64,
    pub bold: bool,
    /// Le texte n'a pas tenu en entier.
    pub overflow: bool,
    pub multiline: bool,
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub shot: u64,
    pub rect: Rect,
    pub frame: Rect,
}

#[derive(Clone, Debug, Default)]
pub struct Page {
    pub scene: Scene,
    pub zones: Vec<Zone>,
    pub cells: Vec<Cell>,
}

/// Case (repère dessin) → page.
pub fn frame_affine(frame: Rect) -> Affine {
    Affine::translate(frame.origin().to_vec2()) * Affine::scale(frame.width() / FRAME_W)
}

/// Texte d'un champ réparti en lignes.
struct Fitted {
    font: f64,
    /// Espace sous le texte, trait compris.
    pad: f64,
    lines: Vec<String>,
    /// Lignes attribuées (au moins `lines.len()`).
    rows: usize,
    overflow: bool,
}

/// Répartit la hauteur entre les champs, rangés par rangées de `cols`.
fn fit_rows(texts: &[(String, u8)], cols: usize, w: f64, h: f64, font: f64) -> Vec<Fitted> {
    let cols = cols.max(1);
    let n = texts.len().div_ceil(cols);
    if n == 0 {
        return Vec::new();
    }
    let reserved: Vec<usize> = texts.chunks(cols).map(|r| r.iter().map(|t| t.1.max(1) as usize).max().unwrap_or(1)).collect();
    let mut f = font;
    loop {
        let wrapped: Vec<Vec<String>> = texts.iter().map(|(t, _)| fonts::wrap(FontId::Regular, f, t, w)).collect();
        let wanted: Vec<usize> = wrapped.chunks(cols).map(|r| r.iter().map(Vec::len).max().unwrap_or(1)).collect();
        let cap = |pad: f64| (((h - n as f64 * pad) / line_h(f) + 1e-6).floor() as usize).max(n);
        // Texte trop long : rangées plus serrées d'abord, corps plus petit ensuite.
        let total: usize = wanted.iter().sum();
        let pad = if total > cap(row_pad(font)) { row_pad(font) * 0.55 } else { row_pad(font) };
        if total > cap(pad) && f - 0.25 >= MIN_FIT {
            f -= 0.25;
            continue;
        }
        let mut rows = vec![1usize; n];
        let mut left = cap(pad) - n;
        let mut grow = |want: &dyn Fn(usize) -> usize, rows: &mut Vec<usize>| {
            loop {
                let mut any = false;
                for i in 0..n {
                    if left > 0 && rows[i] < want(i) {
                        rows[i] += 1;
                        left -= 1;
                        any = true;
                    }
                }
                if !any {
                    break;
                }
            }
        };
        grow(&|i| wanted[i], &mut rows);
        grow(&|i| reserved[i], &mut rows);
        grow(&|i| reserved[i] * 3, &mut rows);
        return wrapped.into_iter().enumerate().map(|(i, lines)| truncate(&texts[i].0, lines, rows[i / cols], f, pad, w)).collect();
    }
}

fn truncate(text: &str, mut lines: Vec<String>, rows: usize, font: f64, pad: f64, w: f64) -> Fitted {
    let overflow = lines.len() > rows && !text.is_empty();
    if overflow {
        let rest = lines[rows - 1..].join(" ");
        lines.truncate(rows - 1);
        let mut last = fonts::ellipsize(FontId::Regular, font, &rest, w);
        if !last.ends_with('…') {
            last = fonts::ellipsize(FontId::Regular, font, &format!("{rest} …"), w);
        }
        lines.push(last);
    }
    Fitted { font, pad, lines, rows, overflow }
}

/// Construit la page `index`. `hide` : zone en cours d'édition, dont le texte n'est pas dessiné.
pub fn build(p: &Project, l: &Layout, assets: &Assets, index: usize, hide: Option<&Slot>) -> Page {
    let mut page = Page { scene: Scene { w: l.page_w, h: l.page_h, ops: Vec::new() }, ..Default::default() };
    page.scene.fill(Rect::new(0.0, 0.0, l.page_w, l.page_h).to_path(0.1), Rgba::WHITE);
    header(&mut page, p, l, index, hide);
    let per = p.setup.per_page.max(1) as usize;
    for (i, shot) in p.shots.iter().enumerate().skip(index * per).take(per) {
        cell(&mut page, p, l, assets, i, shot, l.cells[i - index * per], hide);
    }
    page
}

/// « Séquence 1 : Cuisine · 12 s », pour le plan qui doit l'afficher.
pub fn sequence_head(p: &Project, i: usize) -> Option<String> {
    let rank = p.sequence_rank(i)?;
    let per = p.setup.per_page.max(1) as usize;
    if !p.opens_sequence(i) && !i.is_multiple_of(per) {
        return None;
    }
    let title = p.sequence_title(rank, p.lang);
    let t = p.sequence_seconds(p.sequences[rank].id);
    Some(if t > 0.0 { format!("{title} · {}", format_duration(t, p.lang)) } else { title })
}

/// Texte d'un champ d'une seule ligne.
fn one_line(s: &str) -> String {
    fonts::nfc(s.trim()).replace(char::is_control, " ")
}

fn header(page: &mut Page, p: &Project, l: &Layout, index: usize, hide: Option<&Slot>) {
    let base = MARGIN + 11.0;
    let pag = p.lang.fill("Page {n} / {total}", &[("n", &(index + 1)), ("total", &p.page_count())]);
    let total = p.total_seconds();
    let info = if total > 0.0 { format!("{}   ·   {pag}", p.lang.fill("Durée totale : {d}", &[("d", &format_duration(total, p.lang))])) } else { pag };
    let iw = fonts::width(FontId::Regular, 8.5, &info);
    page.scene.text(l.page_w - MARGIN - iw, base, 8.5, FontId::Regular, GREY, info);
    let max = l.page_w - 2.0 * MARGIN - iw - 16.0;
    let title = one_line(&p.title);
    let mut size = 14.0;
    while size > 9.0 && fonts::width(FontId::SemiBold, size, &title) > max {
        size -= 0.5;
    }
    let shown = fonts::ellipsize(FontId::SemiBold, size, &title, max);
    let overflow = shown != title;
    if hide != Some(&Slot::Title) {
        page.scene.text(MARGIN, base, size, FontId::SemiBold, Rgba::INK, shown);
    }
    let rect = Rect::new(MARGIN, MARGIN - 4.0, MARGIN + max, MARGIN + 17.0);
    page.zones.push(Zone { slot: Slot::Title, rect, font: size, bold: true, overflow, multiline: false });
}

#[allow(clippy::too_many_arguments)]
fn cell(page: &mut Page, p: &Project, l: &Layout, assets: &Assets, i: usize, shot: &Shot, rect: Rect, hide: Option<&Slot>) {
    let o = rect.origin().to_vec2();
    let f = l.font;
    let s = &mut page.scene;
    let frame = l.frame + o;

    // En-tête : numéro et durée.
    s.line(rect.x0, rect.y0, rect.x1, rect.y0, 1.2, Rgba::INK);
    let base = rect.y0 + f * 1.35;
    let hf = f + 0.5;
    let lab = format!("{} ", p.lang.tr("Plan"));
    let lw = fonts::width(FontId::SemiBold, hf, &lab);
    s.text(rect.x0, base, hf, FontId::SemiBold, Rgba::INK, lab);
    let half = rect.x0 + rect.width() * 0.5;
    let num_rect = Rect::new(rect.x0 + lw, rect.y0 + 1.0, half - 4.0, rect.y0 + head_h(f) - 1.0);
    let num = one_line(&p.shot_number(i));
    let shown = fonts::ellipsize(FontId::SemiBold, hf, &num, num_rect.width());
    let num_over = shown != num;
    let num_slot = Slot::Num(shot.id);
    let num_end = num_rect.x0 + fonts::width(FontId::SemiBold, hf, &shown);
    if hide != Some(&num_slot) {
        s.text(num_rect.x0, base, hf, FontId::SemiBold, Rgba::INK, shown);
    }
    let dl = p.lang.tr("Durée");
    let df = label_size(f);
    let dlw = fonts::width(FontId::SemiBold, df, dl) + f * 0.5;
    let dw = (f * 6.5).min(rect.width() * 0.5 - dlw);
    let dur_rect = Rect::new(rect.x1 - dw, rect.y0 + 1.0, rect.x1, rect.y0 + head_h(f) - 1.0);
    s.text(dur_rect.x0 - dlw, base, df, FontId::SemiBold, GREY, dl);
    // Séquence, sur son premier plan et en tête de page.
    if let Some(t) = sequence_head(p, i) {
        let x = num_end + f * 1.2;
        let room = dur_rect.x0 - dlw - f - x;
        if room > f * 5.0 {
            s.text(x, base, df, FontId::Regular, GREY, fonts::ellipsize(FontId::Regular, df, &one_line(&t), room));
        }
    }
    s.line(dur_rect.x0, base + f * 0.3, dur_rect.x1, base + f * 0.3, 0.4, RULE);
    let dur = one_line(&display_duration(&shot.duree));
    let shown = fonts::ellipsize(FontId::Regular, f, &dur, dw - 2.0);
    let dur_over = shown != dur;
    let dur_slot = Slot::Duration(shot.id);
    if hide != Some(&dur_slot) {
        s.text(dur_rect.x0 + 1.5, base, f, FontId::Regular, Rgba::INK, shown);
    }
    page.zones.push(Zone { slot: num_slot, rect: num_rect, font: hf, bold: true, overflow: num_over, multiline: false });
    page.zones.push(Zone { slot: dur_slot, rect: dur_rect, font: f, bold: false, overflow: dur_over, multiline: false });

    // Dessin, limité à la case.
    let border = frame.to_path(0.1);
    s.ops.push(Op::PushClip(border.clone()));
    let m = frame_affine(frame);
    for n in p.drawn(shot).iter() {
        n.draw(m, s, assets);
    }
    s.ops.push(Op::PopClip);
    s.ops.push(Op::Path { path: border, fill: None, stroke: Some(Stroke { color: Rgba::INK, width: 0.9, dash: None, round: false }) });
    page.cells.push(Cell { shot: shot.id, rect, frame });

    // Champs techniques.
    let take = |place: Place, drop: usize| {
        let v: Vec<&FieldDef> = p.setup.fields.iter().filter(|d| d.visible && d.place == place).collect();
        let n = v.len() - drop.min(v.len());
        v.into_iter().take(n).collect::<Vec<_>>()
    };
    let tech = take(Place::Technical, l.dropped.1);
    if !tech.is_empty() {
        let area = l.tech + o;
        let cols = l.tech_cols.max(1);
        let rows = tech.len().div_ceil(cols);
        let cw = col_w(area.width(), cols);
        let lf = label_size(f);
        let lw = if l.tech_inline { l.tech_label_w } else { 0.0 };
        let ch = (area.height() / rows as f64).min(if l.tech_inline { tech_inline_h(f) * 1.7 } else { tech_h(f) * 1.7 });
        for (k, d) in tech.iter().enumerate() {
            let (r, c) = (k / cols, k % cols);
            let x = area.x0 + c as f64 * (cw + COL_GAP);
            let y = area.y0 + r as f64 * ch;
            let label = fonts::ellipsize(FontId::SemiBold, lf, &fonts::nfc(&d.label), if l.tech_inline { lw - 2.0 } else { cw });
            let top = if l.tech_inline { y } else { y + lf * 1.3 };
            let bottom = y + ch - if l.tech_inline { row_pad(f) * 0.4 } else { f * 0.45 };
            let text = fonts::nfc(shot.value(&d.id));
            let fit = fit_rows(&[(text, 1)], 1, cw - lw - 3.0, bottom - top + row_pad(f), f).remove(0);
            let base = if l.tech_inline { fit.font * 0.98 } else { lf };
            page.scene.text(x, y + base, lf, FontId::SemiBold, GREY, label);
            draw_value(page, Slot::Field(shot.id, d.id.clone()), &fit, Rect::new(x + lw, top, x + cw, bottom), hide, true);
        }
    }

    // Textes sous l'image (ou à droite).
    let below = take(Place::Below, l.dropped.0);
    let area = l.below + o;
    let cols = l.below_cols.max(1);
    let cw = col_w(area.width(), cols);
    let lf = label_size(f);
    let texts: Vec<(String, u8)> = below.iter().map(|d| (fonts::nfc(shot.value(&d.id)), d.lines)).collect();
    let fits = fit_rows(&texts, cols, cw - l.label_w - 3.0, area.height(), f);
    let mut y = area.y0;
    for (row, fits) in below.chunks(cols).zip(fits.chunks(cols)) {
        let h = fits[0].rows as f64 * line_h(fits[0].font) + fits[0].pad;
        for (c, (d, fit)) in row.iter().zip(fits).enumerate() {
            let x = area.x0 + c as f64 * (cw + COL_GAP);
            let label = fonts::ellipsize(FontId::SemiBold, lf, &fonts::nfc(&d.label), l.label_w - 2.0);
            page.scene.text(x, y + fit.font * 0.98, lf, FontId::SemiBold, GREY, label);
            let rect = Rect::new(x + l.label_w, y, x + cw, y + h - fit.pad * 0.4);
            draw_value(page, Slot::Field(shot.id, d.id.clone()), fit, rect, hide, true);
        }
        y += h;
    }
}

fn draw_value(page: &mut Page, slot: Slot, fit: &Fitted, rect: Rect, hide: Option<&Slot>, multiline: bool) {
    let s = &mut page.scene;
    s.line(rect.x0, rect.y1, rect.x1, rect.y1, 0.4, RULE);
    if hide != Some(&slot) {
        for (i, line) in fit.lines.iter().enumerate() {
            s.text(rect.x0 + 1.5, rect.y0 + fit.font * 0.98 + i as f64 * line_h(fit.font), fit.font, FontId::Regular, Rgba::INK, line.clone());
        }
    }
    page.zones.push(Zone { slot, rect, font: fit.font, bold: false, overflow: fit.overflow, multiline });
}

/// Réglages du PDF de présentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Presentation {
    pub cover: bool,
    /// Logo au bas de chaque page.
    pub logo: bool,
    pub hide_technical: bool,
}

impl Default for Presentation {
    fn default() -> Self {
        Presentation { cover: true, logo: true, hide_technical: true }
    }
}

/// Image ramenée dans `r`, sans déformation.
fn logo(s: &mut Scene, assets: &Assets, key: &str, r: Rect, anchor: f64) {
    let Some(a) = assets.get(key) else { return };
    let (w, h) = (a.w as f64, a.h as f64);
    let k = (r.width() / w).min(r.height() / h);
    let at = (r.x0 + (r.width() - w * k) * anchor, r.y0 + (r.height() - h * k) / 2.0);
    s.ops.push(Op::Image { asset: key.into(), m: Affine::translate(at) * Affine::scale(k) });
}

/// Couverture : logo, titre, sous-titre, chiffres du projet et crédits.
pub fn cover(p: &Project, assets: &Assets) -> Scene {
    let (w, h) = page_size(p.setup.page, p.setup.orientation);
    let mut s = Scene { w, h, ops: Vec::new() };
    s.fill(Rect::new(0.0, 0.0, w, h).to_path(0.1), Rgba::WHITE);
    let unit = w.min(h) / 595.276;
    let inner = w * 0.76;
    let x0 = (w - inner) / 2.0;
    let center = |s: &mut Scene, y: f64, size: f64, font, color, t: &str| {
        let tw = fonts::width(font, size, t);
        s.text((w - tw) / 2.0, y, size, font, color, t);
    };
    let logo_h = if let Some(k) = p.cover.logo.as_ref().filter(|k| assets.get(k).is_some()) {
        logo(&mut s, assets, k, Rect::new(x0 + inner * 0.15, h * 0.12, x0 + inner * 0.85, h * 0.36), 0.5);
        h * 0.36
    } else {
        h * 0.24
    };
    // Titre : jusqu'à trois lignes.
    let text = if p.title.trim().is_empty() { "Storyboard".to_string() } else { one_line(&p.title) };
    let mut size = 40.0 * unit;
    let mut lines = fonts::wrap(FontId::SemiBold, size, &text, inner);
    while lines.len() > 3 && size > 14.0 * unit {
        size -= unit;
        lines = fonts::wrap(FontId::SemiBold, size, &text, inner);
    }
    lines.truncate(3);
    let mut y = logo_h + h * 0.07 + size;
    for l in &lines {
        center(&mut s, y, size, FontId::SemiBold, Rgba::INK, &fonts::ellipsize(FontId::SemiBold, size, l, inner));
        y += size * 1.2;
    }
    let sub = 17.0 * unit;
    if !p.cover.subtitle.trim().is_empty() {
        y += sub * 0.2;
        for l in fonts::wrap(FontId::Regular, sub, &one_line(&p.cover.subtitle), inner).iter().take(2) {
            center(&mut s, y, sub, FontId::Regular, GREY, l);
            y += sub * 1.3;
        }
    }
    let rule = y + 2.0 * unit;
    s.line(w / 2.0 - 30.0 * unit, rule, w / 2.0 + 30.0 * unit, rule, 1.6 * unit, Rgba::INK);
    let n = p.shots.len();
    let mut info = p.lang.fill(if p.lang.one(n) { "{n} plan" } else { "{n} plans" }, &[("n", &n)]);
    if p.total_seconds() > 0.0 {
        info = format!("{info}   ·   {}", format_duration(p.total_seconds(), p.lang));
    }
    center(&mut s, rule + 26.0 * unit, 11.0 * unit, FontId::Regular, GREY, &info);
    // Crédits, au bas de la page.
    let size = 10.5 * unit;
    let room = ((h - MARGIN - rule - 60.0 * unit) / (size * 1.45)).floor().max(0.0) as usize;
    let credits = fonts::nfc(p.cover.credits.trim());
    let lines: Vec<String> = credits.lines().flat_map(|l| fonts::wrap(FontId::Regular, size, l, inner)).take(room).collect();
    let mut y = h - MARGIN * 1.4 - lines.len().saturating_sub(1) as f64 * size * 1.45;
    for l in &lines {
        center(&mut s, y, size, FontId::Regular, GREY, l);
        y += size * 1.45;
    }
    s
}

/// Pages de présentation (à partir de 0), précédées de la couverture.
pub fn presentation(p: &Project, assets: &Assets, pages: &[usize], o: &Presentation, x: &Extras) -> Vec<Scene> {
    let mut shown = p.clone();
    if o.hide_technical {
        shown.setup.fields.iter_mut().filter(|f| f.place == Place::Technical).for_each(|f| f.visible = false);
    }
    let l = crate::layout(&shown.setup);
    let mut out: Vec<Scene> = if o.cover { vec![cover(p, assets)] } else { Vec::new() };
    for i in pages.iter().filter(|i| **i < p.page_count()) {
        let mut page = build(&shown, &l, assets, *i, None);
        revision::decorate(&mut page, p.lang, x);
        let mut s = page.scene;
        if let Some(k) = p.cover.logo.as_ref().filter(|_| o.logo) {
            logo(&mut s, assets, k, Rect::new(l.page_w - MARGIN - 110.0, l.page_h - 22.0, l.page_w - MARGIN, l.page_h - 6.0), 1.0);
        }
        out.push(s);
    }
    out
}

pub fn export_presentation(p: &Project, assets: &Assets, pages: &[usize], o: &Presentation) -> Result<Vec<u8>, String> {
    export_sent(p, assets, pages, Some(o), &Extras::default(), Vec::new())
}

/// Toutes les pages.
pub fn scenes(p: &Project, assets: &Assets) -> Vec<Scene> {
    let l = crate::layout(&p.setup);
    (0..p.page_count()).map(|i| build(p, &l, assets, i, None).scene).collect()
}

pub fn export_pdf(p: &Project, assets: &Assets) -> Result<Vec<u8>, String> {
    let all: Vec<usize> = (0..p.page_count()).collect();
    export_pdf_pages(p, assets, &all)
}

/// PDF des pages choisies (à partir de 0).
pub fn export_pdf_pages(p: &Project, assets: &Assets, pages: &[usize]) -> Result<Vec<u8>, String> {
    let title = if p.title.trim().is_empty() { "Storyboard" } else { p.title.trim() };
    let l = crate::layout(&p.setup);
    let scenes: Vec<Scene> = pages.iter().filter(|i| **i < p.page_count()).map(|i| build(p, &l, assets, *i, None).scene).collect();
    crate::pdf::write(title, p.lang, &scenes, assets)
}

/// Pages choisies (à partir de 0), avec ce qu'un envoi y ajoute, suivies de `tail`.
pub fn export_sent(p: &Project, assets: &Assets, pages: &[usize], present: Option<&Presentation>, x: &Extras, tail: Vec<Scene>) -> Result<Vec<u8>, String> {
    let title = if p.title.trim().is_empty() { "Storyboard" } else { p.title.trim() };
    let pages: Vec<usize> = pages.iter().copied().filter(|i| *i < p.page_count()).collect();
    let pages = &pages[..];
    let mut scenes = match present {
        Some(o) => {
            let mut v = presentation(p, assets, pages, o, x);
            if x.floors {
                let cover = if o.cover { Some(v.remove(0)) } else { None };
                v = crate::floor::with_floors(p, assets, pages, v);
                v.splice(0..0, cover);
            }
            v
        }
        None => {
            let l = crate::layout(&p.setup);
            let one = |i: &usize| {
                let mut page = build(p, &l, assets, *i, None);
                revision::decorate(&mut page, p.lang, x);
                page.scene
            };
            let v = pages.iter().map(one).collect();
            if x.floors { crate::floor::with_floors(p, assets, pages, v) } else { v }
        }
    };
    scenes.extend(tail);
    crate::pdf::write(title, p.lang, &scenes, assets)
}
