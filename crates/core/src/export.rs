//! Exports autres que le PDF : images des plans, liste de plans en CSV, choix de pages.

use crate::assets::Assets;
use crate::color::Rgba;
use crate::model::*;
use crate::raster;
use crate::scene::{Op, Scene};
use crate::tr;
use kurbo::{Affine, Shape};
use std::collections::HashSet;

/// Plus grande image produite, en pixels de côté.
pub const MAX_PX: f64 = 8192.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageKind {
    Png,
    Jpeg,
}

impl ImageKind {
    pub fn ext(self) -> &'static str {
        match self {
            ImageKind::Png => "png",
            ImageKind::Jpeg => "jpg",
        }
    }
}

/// Le dessin d'un plan, sans le cadre de la page.
pub fn shot_scene(p: &Project, assets: &Assets, i: usize) -> Scene {
    let f = p.frame_rect();
    let mut s = Scene { w: f.width(), h: f.height(), ops: Vec::new() };
    s.fill(f.to_path(0.1), Rgba::WHITE);
    s.ops.push(Op::PushClip(f.to_path(0.1)));
    for n in p.drawn(&p.shots[i]).iter() {
        n.draw(Affine::IDENTITY, &mut s, assets);
    }
    s.ops.push(Op::PopClip);
    s
}

/// Le dessin d'un plan, d'un gabarit (bases comprises) ou d'un plan au sol.
pub fn board_scene(p: &Project, assets: &Assets, id: u64) -> Option<Scene> {
    if let Some(i) = p.shot_index(id) {
        return Some(shot_scene(p, assets, i));
    }
    let f = p.board_rect(id);
    let mut s = Scene { w: f.width(), h: f.height(), ops: Vec::new() };
    s.fill(f.to_path(0.1), Rgba::WHITE);
    s.ops.push(Op::PushClip(f.to_path(0.1)));
    if p.master(id).is_some() {
        for n in p.master_nodes(id) {
            n.draw(Affine::IDENTITY, &mut s, assets);
        }
    } else {
        crate::floor::draw_floor(p, p.floor(id)?, Affine::IDENTITY, &mut s, assets);
    }
    s.ops.push(Op::PopClip);
    Some(s)
}

/// Couleur du dessin en un point de la case.
pub fn color_at(p: &Project, assets: &Assets, i: usize, at: kurbo::Point) -> Option<Rgba> {
    board_color_at(p, assets, p.shots.get(i)?.id, at)
}

/// Couleur du dessin en un point d'un plan, d'un gabarit ou d'un plan au sol.
pub fn board_color_at(p: &Project, assets: &Assets, id: u64, at: kurbo::Point) -> Option<Rgba> {
    let mut pix = tiny_skia::Pixmap::new(1, 1)?;
    raster::render(&board_scene(p, assets, id)?, assets, Affine::translate((0.5 - at.x, 0.5 - at.y)), &mut pix);
    let c = pix.pixels()[0].demultiply();
    Some(Rgba::rgb(c.red(), c.green(), c.blue()))
}

/// Image d'un plan de `width` pixels de large, ramenée à `MAX_PX` au plus.
pub fn shot_image(p: &Project, assets: &Assets, i: usize, width: f64, kind: ImageKind) -> Result<Vec<u8>, String> {
    let s = shot_scene(p, assets, i);
    let k = (width / s.w).min(MAX_PX / s.w).min(MAX_PX / s.h);
    let pix = raster::render_page(&s, assets, k).ok_or_else(|| tr("Rendu impossible.").to_string())?;
    match kind {
        ImageKind::Png => pix.encode_png().map_err(|e| e.to_string()),
        ImageKind::Jpeg => {
            // Fond blanc opaque : la couleur prémultipliée est la couleur.
            let rgb: Vec<u8> = pix.pixels().iter().flat_map(|c| [c.red(), c.green(), c.blue()]).collect();
            let mut out = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92)
                .encode(&rgb, pix.width(), pix.height(), image::ExtendedColorType::Rgb8)
                .map_err(|e| e.to_string())?;
            Ok(out)
        }
    }
}

/// Nom de fichier : le rang garde l'ordre, le numéro affiché le rend lisible.
pub fn shot_file(stem: &str, p: &Project, i: usize, kind: ImageKind) -> String {
    let num: String = p.shot_number(i).chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).take(40).collect();
    let digits = p.shots.len().to_string().len().max(2);
    format!("{stem}-{:0digits$}-{num}.{}", i + 1, kind.ext())
}

/// Pages choisies, à partir de 0 : « 1-3, 5 ». Vide : toutes.
pub fn parse_pages(text: &str, count: usize) -> Option<Vec<usize>> {
    let t = text.trim();
    if t.is_empty() {
        return Some((0..count).collect());
    }
    let (mut out, mut seen) = (Vec::new(), HashSet::new());
    for part in t.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()) {
        let (a, b) = match part.split_once(['-', '–']) {
            Some((a, b)) => {
                let a = if a.trim().is_empty() { 1 } else { a.trim().parse().ok()? };
                let b = if b.trim().is_empty() { count } else { b.trim().parse().ok()? };
                (a, b)
            }
            None => {
                let n: usize = part.parse().ok()?;
                (n, n)
            }
        };
        if a == 0 || b > count || a > b {
            return None;
        }
        out.extend((a - 1..b).filter(|i| seen.insert(*i)));
    }
    (!out.is_empty()).then_some(out)
}

/// Liste de plans : une ligne par plan, tous les champs du projet, en UTF-8 (avec BOM, pour Excel).
pub fn csv(p: &Project, sep: char) -> Vec<u8> {
    let l = p.lang;
    let cell = |s: &str| if s.contains([sep, '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
    let mut head: Vec<String> = [l.tr("Séquence"), l.tr("Nom de la séquence"), l.tr("Plan"), l.tr("Durée"), l.tr("Secondes")].map(String::from).to_vec();
    head.extend(p.setup.fields.iter().map(|f| f.label.clone()));
    head.push(l.tr("Statut").into());
    let (places, days) = (p.shots.iter().any(|s| !s.place.trim().is_empty()), !p.days.is_empty());
    if places {
        head.push(l.tr("Lieu de tournage").into());
    }
    if days {
        head.push(l.tr("Jour de tournage").into());
    }
    let mut out = String::from("\u{feff}");
    let mut row = |cells: Vec<String>| {
        let line: Vec<String> = cells.iter().map(|c| cell(c)).collect();
        out.push_str(&line.join(&sep.to_string()));
        out.push_str("\r\n");
    };
    row(head);
    for (i, s) in p.shots.iter().enumerate() {
        let rank = p.sequence_rank(i);
        let secs = parse_duration(&s.duree).map_or(String::new(), |v| trim_number(v, 3, l));
        let mut v = vec![
            rank.map_or(String::new(), |r| (r + 1).to_string()),
            rank.map_or(String::new(), |r| p.sequences[r].name.clone()),
            p.shot_number(i),
            display_duration(&s.duree),
            secs,
        ];
        v.extend(p.setup.fields.iter().map(|f| s.value(&f.id).to_string()));
        v.push(s.status.label(l).into());
        if places {
            v.push(s.place.clone());
        }
        if days {
            v.push(p.day_of(s.id).map_or(String::new(), |k| p.day_title(k, l)));
        }
        row(v);
    }
    out.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choix_des_pages() {
        assert_eq!(parse_pages("", 3), Some(vec![0, 1, 2]));
        assert_eq!(parse_pages("1-2, 5; 2", 5), Some(vec![0, 1, 4]));
        assert_eq!(parse_pages("3-", 4), Some(vec![2, 3]));
        assert_eq!(parse_pages("-2", 4), Some(vec![0, 1]));
        for bad in ["0", "6", "3-2", "a", ",", "1-9"] {
            assert_eq!(parse_pages(bad, 5), None, "{bad}");
        }
    }

    #[test]
    fn tableau_csv() {
        let mut p = Project::default();
        p.shots[0].duree = "2,5".into();
        p.shots[0].set_value("action", "Elle dit « oui » ; \"puis\"\nsort".into());
        let t = String::from_utf8(csv(&p, ';')).unwrap();
        let t = t.strip_prefix('\u{feff}').unwrap();
        assert!(t.starts_with("Séquence;Nom de la séquence;Plan;Durée;Secondes;Action;Texte;"), "{t}");
        assert!(t.contains("\r\n;;1;2,5 s;2,5;\"Elle dit « oui » ; \"\"puis\"\"\nsort\";"), "{t}");
        p.set_lang(crate::Lang::EN);
        let t = String::from_utf8(csv(&p, ',')).unwrap();
        assert!(t.contains("Sequence,Sequence name,Shot,Duration,Seconds,Action,"), "{t}");
        assert!(t.contains(",2.5,"), "{t}");
    }

    #[test]
    fn images_des_plans() {
        let p = Project::default();
        for (k, sig) in [(ImageKind::Png, &b"\x89PNG"[..]), (ImageKind::Jpeg, &b"\xff\xd8\xff"[..])] {
            let b = shot_image(&p, &Assets::default(), 0, 320.0, k).unwrap();
            assert!(b.starts_with(sig));
            let i = image::load_from_memory(&b).unwrap().to_rgb8();
            assert_eq!((i.width(), i.height()), (320, 180));
            assert_eq!(i.get_pixel(5, 5).0, [255, 255, 255]);
        }
        assert_eq!(shot_file("Film", &p, 0, ImageKind::Png), "Film-01-1.png");
    }
}
