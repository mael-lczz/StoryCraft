//! Ce qui a changé depuis une révision, et sa présentation sur les pages.

use crate::color::Rgba;
use crate::date;
use crate::fonts::{self, FontId};
use crate::i18n::Lang;
use crate::layout::{MARGIN, page_size};
use crate::model::*;
use crate::page::Page;
use crate::past::Revision;
use crate::scene::Scene;
use kurbo::{Rect, Shape};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    New,
    Changed,
    Moved,
}

impl Kind {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Kind::New => l.tr("Nouveau##plan"),
            Kind::Changed => l.tr("Modifié##plan"),
            Kind::Moved => l.tr("Déplacé##plan"),
        }
    }
    pub fn color(self) -> Rgba {
        match self {
            Kind::New => Rgba::rgb(0x16, 0x95, 0x5a),
            Kind::Changed => Rgba::rgb(0x25, 0x63, 0xeb),
            Kind::Moved => Rgba::rgb(0x71, 0x46, 0xdc),
        }
    }
}

/// Ce qui diffère dans un plan.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Drawing,
    Number,
    Duration,
    Field(String),
}

impl Part {
    pub fn label(&self, p: &Project, old: &Project, l: Lang) -> String {
        match self {
            Part::Drawing => l.tr("dessin").into(),
            Part::Number => l.tr("numéro").into(),
            Part::Duration => l.tr("durée").into(),
            Part::Field(id) => p.setup.fields.iter().chain(&old.setup.fields).find(|f| f.id == *id).map_or(String::new(), |f| f.label.clone()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub shot: u64,
    pub kind: Kind,
    pub parts: Vec<Part>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diff {
    /// Dans l'ordre du projet.
    pub shots: Vec<Change>,
    /// Plans supprimés, dans l'ancien ordre.
    pub removed: Vec<u64>,
    pub title: bool,
    pub ratio: bool,
}

impl Diff {
    pub fn is_empty(&self) -> bool {
        self.shots.is_empty() && self.removed.is_empty() && !self.title && !self.ratio
    }
    pub fn marks(&self) -> HashMap<u64, Kind> {
        self.shots.iter().map(|c| (c.shot, c.kind)).collect()
    }
    pub fn count(&self, k: Kind) -> usize {
        self.shots.iter().filter(|c| c.kind == k).count()
    }
}

/// Ce qui diffère entre deux états d'un plan (`a` dans le projet `pa`, `b` dans `pb`). Le statut et le
/// planning ne comptent pas ; un gabarit modifié change le dessin de ses plans.
pub fn parts(pa: &Project, old: &Shot, pb: &Project, new: &Shot) -> Vec<Part> {
    let mut out = Vec::new();
    if pa.drawn(old) != pb.drawn(new) {
        out.push(Part::Drawing);
    }
    if old.num != new.num {
        out.push(Part::Number);
    }
    if old.duree.trim() != new.duree.trim() {
        out.push(Part::Duration);
    }
    let mut keys: Vec<&String> = old.values.keys().chain(new.values.keys()).collect();
    keys.sort();
    keys.dedup();
    out.extend(keys.into_iter().filter(|k| old.value(k).trim() != new.value(k).trim()).map(|k| Part::Field(k.clone())));
    out
}

/// Plans qui n'ont pas bougé les uns par rapport aux autres : la plus longue suite restée dans l'ordre.
fn steady(old: &[u64], new: &[u64]) -> HashSet<u64> {
    let rank: HashMap<u64, usize> = old.iter().enumerate().map(|(i, id)| (*id, i)).collect();
    let seq: Vec<(u64, usize)> = new.iter().filter_map(|id| Some((*id, *rank.get(id)?))).collect();
    let mut best = vec![1usize; seq.len()];
    let mut from = vec![usize::MAX; seq.len()];
    for i in 0..seq.len() {
        for k in 0..i {
            if seq[k].1 < seq[i].1 && best[k] + 1 > best[i] {
                best[i] = best[k] + 1;
                from[i] = k;
            }
        }
    }
    let mut out = HashSet::new();
    // Au premier maximum : le résultat ne dépend que de l'ordre.
    let mut at = (0..seq.len()).rev().max_by_key(|i| best[*i]).unwrap_or(usize::MAX);
    while let Some((id, _)) = seq.get(at) {
        out.insert(*id);
        at = from[at];
    }
    out
}

pub fn diff(old: &Project, new: &Project) -> Diff {
    let before: HashMap<u64, &Shot> = old.shots.iter().map(|s| (s.id, s)).collect();
    let here: HashSet<u64> = new.shots.iter().map(|s| s.id).collect();
    let order = |p: &Project| p.shots.iter().map(|s| s.id).collect::<Vec<_>>();
    let still = steady(&order(old), &order(new));
    // Les séquences gardent leur identifiant : en changer, c'est être déplacé.
    let kept: HashSet<u64> = new.sequences.iter().map(|s| s.id).collect();
    let known: HashSet<u64> = old.sequences.iter().map(|s| s.id).filter(|id| kept.contains(id)).collect();
    let seq = |s: &Shot| s.seq.filter(|q| known.contains(q));
    let mut out = Diff { title: old.title.trim() != new.title.trim(), ratio: old.setup.ratio != new.setup.ratio, ..Default::default() };
    for s in &new.shots {
        let Some(o) = before.get(&s.id) else {
            out.shots.push(Change { shot: s.id, kind: Kind::New, parts: Vec::new() });
            continue;
        };
        let parts = parts(old, o, new, s);
        let moved = !still.contains(&s.id) || (seq(s) != seq(o) && s.seq.is_none_or(|q| known.contains(&q)));
        if !parts.is_empty() || moved {
            out.shots.push(Change { shot: s.id, kind: if parts.is_empty() { Kind::Moved } else { Kind::Changed }, parts });
        }
    }
    out.removed = old.shots.iter().map(|s| s.id).filter(|id| !here.contains(id)).collect();
    out
}

/// Ce qu'un envoi ajoute aux pages.
#[derive(Clone, Debug, Default)]
pub struct Extras {
    /// « V2 · 1er décembre 2026 », au bas des pages.
    pub label: Option<String>,
    pub marks: HashMap<u64, Kind>,
    /// Plans au sol imprimés avant les plans de leur séquence.
    pub floors: bool,
}

/// « V2 · 1er décembre 2026 ».
pub fn stamp(name: &str, when: u64, l: Lang) -> String {
    format!("{}   ·   {}", name.trim(), date::long(when, l))
}

pub fn decorate(page: &mut Page, l: Lang, x: &Extras) {
    let s = &mut page.scene;
    if let Some(t) = &x.label {
        let t = fonts::ellipsize(FontId::Regular, 8.0, &fonts::nfc(t), s.w * 0.6);
        s.text(MARGIN, s.h - 11.0, 8.0, FontId::Regular, Rgba::rgb(0x5c, 0x5c, 0x60), t);
    }
    for c in &page.cells {
        let Some(k) = x.marks.get(&c.shot) else { continue };
        let r = c.rect;
        s.fill(Rect::new(r.x0 - 6.4, r.y0 - 0.6, r.x0 - 4.0, r.y1).to_path(0.1), k.color());
        s.text(r.x0, r.y0 - 2.2, 6.2, FontId::SemiBold, k.color(), k.label(l));
    }
}

/// Pages « Changements depuis V1 ».
pub fn summary(old: &Revision, before: &Project, p: &Project, d: &Diff, name: &str, note: &str, when: u64) -> Vec<Scene> {
    const GREY: Rgba = Rgba::rgb(0x5c, 0x5c, 0x60);
    let l = p.lang;
    let (w, h) = page_size(p.setup.page, p.setup.orientation);
    let unit = (w.min(h) / 595.276).clamp(0.9, 1.5);
    let (f, lh) = (9.5 * unit, 9.5 * 1.45 * unit);
    let inner = w - 2.0 * MARGIN;
    let mut pages: Vec<Scene> = Vec::new();
    let mut y = f64::MAX;
    let mut line = |pages: &mut Vec<Scene>, x: f64, size: f64, font, color, text: &str, gap: f64| {
        for (i, t) in fonts::wrap(font, size, &fonts::nfc(text), inner - x).into_iter().enumerate() {
            y += if i == 0 { gap } else { 0.0 };
            if y + size * 1.45 > h - MARGIN - 8.0 {
                let mut s = Scene { w, h, ops: Vec::new() };
                s.fill(Rect::new(0.0, 0.0, w, h).to_path(0.1), Rgba::WHITE);
                s.text(MARGIN, h - 11.0, 8.0, FontId::Regular, GREY, stamp(name, when, l));
                pages.push(s);
                y = MARGIN + 4.0;
            }
            y += size * 1.45;
            pages.last_mut().unwrap().text(MARGIN + x, y, size, font, color, t);
        }
    };
    let title = l.fill("Changements depuis {version}", &[("version", &old.name)]);
    line(&mut pages, 0.0, 16.0 * unit, FontId::SemiBold, Rgba::INK, &title, 0.0);
    let dates = format!("{}   →   {}", stamp(&old.name, old.state.when, l), stamp(name, when, l));
    line(&mut pages, 0.0, f, FontId::Regular, GREY, &dates, 0.0);
    if !note.trim().is_empty() {
        for t in note.trim().lines() {
            line(&mut pages, 0.0, f, FontId::Regular, Rgba::INK, t, 2.0);
        }
    }
    if d.title {
        line(&mut pages, 0.0, f, FontId::Regular, Rgba::INK, &l.fill("Titre du projet : {titre}", &[("titre", &p.title.trim())]), lh * 0.6);
    }
    if d.ratio {
        line(&mut pages, 0.0, f, FontId::Regular, Rgba::INK, &l.fill("Ratio de l'image : {ratio}", &[("ratio", &p.setup.ratio.label())]), lh * 0.6);
    }
    for k in [Kind::New, Kind::Changed, Kind::Moved] {
        let list: Vec<&Change> = d.shots.iter().filter(|c| c.kind == k).collect();
        if list.is_empty() {
            continue;
        }
        line(&mut pages, 0.0, 11.0 * unit, FontId::SemiBold, k.color(), &format!("{} ({})", plural(k, l), list.len()), lh * 0.8);
        for c in list {
            let Some(i) = p.shot_index(c.shot) else { continue };
            let mut t = l.fill("Plan {n}", &[("n", &p.shot_number(i))]);
            if !c.parts.is_empty() {
                let what: Vec<String> = c.parts.iter().map(|x| x.label(p, before, l)).collect();
                t = format!("{t}   {}", what.join(", "));
            } else if let Some(v) = p.setup.fields.iter().map(|f| p.shots[i].value(&f.id).trim()).find(|v| !v.is_empty()) {
                t = format!("{t}   {}", fonts::ellipsize(FontId::Regular, f, &v.replace('\n', " "), inner * 0.8));
            }
            line(&mut pages, 10.0, f, FontId::Regular, Rgba::INK, &t, 0.0);
        }
    }
    if !d.removed.is_empty() {
        line(&mut pages, 0.0, 11.0 * unit, FontId::SemiBold, Rgba::rgb(0xc6, 0x2f, 0x39), &format!("{} ({})", l.tr("Plans supprimés"), d.removed.len()), lh * 0.8);
        for id in &d.removed {
            if let Some(i) = before.shot_index(*id) {
                line(&mut pages, 10.0, f, FontId::Regular, Rgba::INK, &l.fill("Plan {n} de {version}", &[("n", &before.shot_number(i)), ("version", &old.name)]), 0.0);
            }
        }
    }
    if d.is_empty() {
        line(&mut pages, 0.0, f, FontId::Regular, Rgba::INK, l.tr("Aucun changement."), lh);
    }
    pages
}

fn plural(k: Kind, l: Lang) -> &'static str {
    match k {
        Kind::New => l.tr("Nouveaux plans"),
        Kind::Changed => l.tr("Plans modifiés"),
        Kind::Moved => l.tr("Plans déplacés"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::past::Past;

    fn project(n: usize) -> Project {
        Project::create(Setup::default(), Lang::FR, n)
    }

    #[test]
    fn ce_qui_change() {
        let old = project(5);
        let id: Vec<u64> = old.shots.iter().map(|s| s.id).collect();
        let mut p = old.clone();
        assert!(diff(&old, &p).is_empty());
        // Statut, planning et numéros automatiques ne comptent pas.
        p.shots[0].status = Status::Done;
        p.shots[0].place = "Studio".into();
        let d = p.add_day("");
        p.schedule(&id, Some(d), None);
        p.setup.per_page = 6;
        assert!(diff(&old, &p).is_empty());
        p.shots[1].set_value("action", "Elle entre".into());
        p.shots[1].duree = "3".into();
        p.move_shot(4, 0);
        p.shots.remove(3);
        let new = p.add_shot(2);
        let x = diff(&old, &p);
        let kinds: Vec<(u64, Kind)> = x.shots.iter().map(|c| (c.shot, c.kind)).collect();
        assert_eq!(kinds, [(id[4], Kind::Moved), (new, Kind::New), (id[1], Kind::Changed)]);
        assert_eq!(x.shots[2].parts, [Part::Duration, Part::Field("action".into())]);
        assert_eq!(x.removed, [id[2]]);
        // Insérer un plan devant ne déplace pas les autres.
        let mut p = old.clone();
        p.add_shot(0);
        assert_eq!((diff(&old, &p).count(Kind::New), diff(&old, &p).shots.len()), (1, 1));
        // Grouper des plans dans une nouvelle séquence ne les déplace pas ; en changer, si.
        let mut a = old.clone();
        a.make_sequence(&id[..2], "A");
        assert!(diff(&old, &a).is_empty());
        let mut b = a.clone();
        b.assign_sequence(&id[1..2], None);
        assert_eq!(diff(&a, &b).count(Kind::Moved), 1);
    }

    #[test]
    fn envois() {
        let mut p = project(3);
        let mut past = Past::default();
        assert_eq!(past.next_name(), "V1");
        past.send(&p, "V1", "").unwrap();
        assert_eq!(past.next_name(), "V2");
        past.send(&p, "Montage client", "").unwrap();
        assert_eq!(past.next_name(), "V2");
        past.send(&p, "v7", "").unwrap();
        assert_eq!(past.next_name(), "V8");
        let first = past.revisions[0].clone();
        let before = first.state.project().unwrap();
        assert_eq!(before, p);
        for i in 0..300 {
            let id = p.add_shot(0);
            p.shot_mut(id).unwrap().set_value("action", format!("Action {i}"));
        }
        p.shots.remove(302);
        let d = diff(&before, &p);
        let pages = summary(&first, &before, &p, &d, "V2", "Retours du client\nFin refaite", 0);
        assert!(pages.len() > 2, "{}", pages.len());
        assert_eq!(summary(&first, &before, &before, &Diff::default(), "V2", "", 0).len(), 1);
    }
}
