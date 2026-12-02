//! Plan au sol : la scène vue de dessus, une par séquence (une pour tout le projet s'il n'y en a
//! pas), dessinée avec les mêmes outils que les cases. Les caméras peuvent être liées à un plan :
//! elles en affichent le numéro. L'axe des 180° signale, à l'écran, les caméras qui le franchissent.

use crate::assets::Assets;
use crate::color::Rgba;
use crate::fonts::{self, FontId};
use crate::model::*;
use crate::node::*;
use crate::scene::{Op, Scene, Stroke};
use kurbo::{Affine, Circle, Point, Rect, Shape};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Taille logique d'un plan au sol (4:3).
pub const FLOOR_W: f64 = 1600.0;
pub const FLOOR_H: f64 = 1200.0;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Floor {
    pub id: u64,
    /// Séquence ; `None` : tout le projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seq: Option<u64>,
    /// Nom de la séquence, gardé si elle disparaît.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default)]
    pub items: Vec<Node>,
    /// Caméras (objets du premier niveau) et plan qu'elles filment.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cameras: BTreeMap<NodeId, Option<u64>>,
    /// Axe des 180° : entre deux objets (les personnages).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<[NodeId; 2]>,
}

pub fn floor_rect() -> Rect {
    Rect::new(0.0, 0.0, FLOOR_W, FLOOR_H)
}

impl Project {
    /// Objets d'une surface de dessin : un plan, un gabarit ou un plan au sol.
    pub fn board(&self, id: u64) -> Option<&Vec<Node>> {
        if let Some(s) = self.shot(id) {
            return Some(&s.items);
        }
        if let Some(m) = self.master(id) {
            return Some(&m.items);
        }
        self.floor(id).map(|f| &f.items)
    }
    pub fn board_mut(&mut self, id: u64) -> Option<&mut Vec<Node>> {
        if let Some(k) = self.shots.iter().position(|s| s.id == id) {
            return Some(&mut self.shots[k].items);
        }
        if let Some(k) = self.masters.iter().position(|m| m.id == id) {
            return Some(&mut self.masters[k].items);
        }
        self.floors.iter_mut().find(|f| f.id == id).map(|f| &mut f.items)
    }
    /// Cadre d'une surface de dessin.
    pub fn board_rect(&self, id: u64) -> Rect {
        if self.floor(id).is_some() { floor_rect() } else { self.frame_rect() }
    }
    pub fn floor(&self, id: u64) -> Option<&Floor> {
        self.floors.iter().find(|f| f.id == id)
    }
    pub fn floor_mut(&mut self, id: u64) -> Option<&mut Floor> {
        self.floors.iter_mut().find(|f| f.id == id)
    }
    /// Plan au sol d'une séquence (ou du projet).
    pub fn floor_of(&self, seq: Option<u64>) -> Option<&Floor> {
        self.floors.iter().find(|f| f.seq == seq)
    }
    /// Plan au sol d'une séquence, créé s'il n'existe pas.
    pub fn ensure_floor(&mut self, seq: Option<u64>) -> u64 {
        if let Some(f) = self.floor_of(seq) {
            return f.id;
        }
        let id = self.id();
        let name = seq.and_then(|q| self.sequences.iter().find(|s| s.id == q)).map(|s| s.name.clone()).unwrap_or_default();
        self.floors.push(Floor { id, seq, name, ..Default::default() });
        id
    }
    /// Sa séquence a disparu : il reste, sans séquence, jusqu'à ce qu'on le rattache ou le supprime.
    pub fn floor_orphan(&self, f: &Floor) -> bool {
        f.seq.is_some_and(|q| self.sequences.iter().all(|s| s.id != q))
    }
    /// « Plan au sol · Séquence 2 : Cuisine ».
    pub fn floor_title(&self, f: &Floor, lang: crate::Lang) -> String {
        let what = match f.seq {
            None => lang.tr("Tout le projet").to_string(),
            Some(q) => match self.sequences.iter().position(|s| s.id == q) {
                Some(r) => self.sequence_title(r, lang),
                None if f.name.trim().is_empty() => lang.tr("Ancienne séquence").into(),
                None => lang.fill("Ancienne séquence « {nom} »", &[("nom", &f.name.trim())]),
            },
        };
        format!("{} · {what}", lang.tr("Plan au sol"))
    }

    /// Rattache un plan au sol à une séquence qui n'en a pas.
    pub fn attach_floor(&mut self, id: u64, seq: Option<u64>) -> bool {
        if self.floor_of(seq).is_some_and(|f| f.id != id) {
            return false;
        }
        let name = seq.and_then(|q| self.sequences.iter().find(|s| s.id == q)).map(|s| s.name.clone()).unwrap_or_default();
        match self.floor_mut(id) {
            Some(f) => {
                (f.seq, f.name) = (seq, name);
                true
            }
            None => false,
        }
    }

    /// Après `fix_sequences` : une séquence dédoublée donne une copie de son plan au sol à sa
    /// seconde partie ; une séquence disparue laisse le sien sans séquence (rien ne se perd) ; les
    /// liens vers des plans ou des objets disparus s'effacent.
    pub(crate) fn fix_floors(&mut self, splits: &[(u64, u64)]) {
        if self.floors.is_empty() {
            return;
        }
        for (from, to) in splits {
            if self.floor_of(Some(*to)).is_some() {
                continue;
            }
            let Some(src) = self.floor_of(Some(*from)).cloned() else { continue };
            let mut copy = src.clone();
            let map = self.refresh_ids_map(&mut copy.items);
            copy.id = self.id();
            copy.seq = Some(*to);
            copy.cameras = src.cameras.iter().filter_map(|(k, v)| Some((*map.get(k)?, *v))).collect();
            copy.axis = src.axis.and_then(|[a, b]| Some([*map.get(&a)?, *map.get(&b)?]));
            self.floors.push(copy);
        }
        let shots: std::collections::HashSet<u64> = self.shots.iter().map(|s| s.id).collect();
        let names: HashMap<u64, String> = self.sequences.iter().map(|s| (s.id, s.name.clone())).collect();
        for f in &mut self.floors {
            if let Some(n) = f.seq.and_then(|q| names.get(&q)) {
                f.name = n.clone();
            }
            let top: Vec<NodeId> = f.items.iter().map(|n| n.id).collect();
            f.cameras.retain(|k, _| top.contains(k));
            for v in f.cameras.values_mut() {
                *v = v.filter(|s| shots.contains(s));
            }
            if f.axis.is_some_and(|a| a.iter().any(|x| !top.contains(x))) {
                f.axis = None;
            }
        }
    }

    /// Centres des deux objets de l'axe des 180°.
    pub fn axis_line(&self, f: &Floor) -> Option<(Point, Point)> {
        let [a, b] = f.axis?;
        let c = |id| f.items.iter().find(|n| n.id == id)?.bounds().map(|r| r.center());
        let (a, b) = (c(a)?, c(b)?);
        ((b - a).hypot() > 1e-6).then_some((a, b))
    }

    /// Caméras placées de l'autre côté de l'axe que la première caméra de l'histoire (celle du plan
    /// le plus tôt, ou à défaut la première posée).
    pub fn wrong_side(&self, f: &Floor) -> Vec<NodeId> {
        let Some((a, b)) = self.axis_line(f) else { return Vec::new() };
        let side = |id: NodeId| {
            let c = f.items.iter().find(|n| n.id == id)?.bounds()?.center();
            let s = (b - a).cross(c - a);
            (s.abs() > 1e-6 * (b - a).hypot()).then_some(s.signum())
        };
        let rank = |id: &NodeId| f.cameras.get(id).copied().flatten().and_then(|s| self.shot_index(s)).unwrap_or(usize::MAX);
        let mut cams: Vec<NodeId> = f.cameras.keys().copied().collect();
        cams.sort_by_key(|id| (rank(id), f.items.iter().position(|n| n.id == *id)));
        let Some(reference) = cams.iter().find_map(|id| side(*id)) else { return Vec::new() };
        cams.into_iter().filter(|id| side(*id).is_some_and(|s| s != reference)).collect()
    }

    /// Plans au sol à imprimer et page (à partir de 0) devant laquelle chacun se place.
    pub fn floor_pages(&self) -> Vec<(u64, usize)> {
        let per = self.setup.per_page.max(1) as usize;
        let mut out = Vec::new();
        if let Some(f) = self.floor_of(None).filter(|f| !f.items.is_empty()) {
            out.push((f.id, 0));
        }
        for q in &self.sequences {
            let Some(f) = self.floor_of(Some(q.id)).filter(|f| !f.items.is_empty()) else { continue };
            if let Some(i) = self.shots.iter().position(|s| s.seq == Some(q.id)) {
                out.push((f.id, i / per));
            }
        }
        out
    }
}

/// Centre de la pastille du numéro d'une caméra : en haut à droite, sans sortir du plan au sol.
pub fn badge_at(n: &Node) -> Option<Point> {
    let b = n.bounds()?;
    let m = 40.0;
    Some(Point::new(b.x1.clamp(m, FLOOR_W - m), b.y0.clamp(m, FLOOR_H - m)))
}

/// Dessine le plan au sol et le numéro des caméras liées. `m` : plan au sol → page.
pub fn draw_floor(p: &Project, f: &Floor, m: Affine, s: &mut Scene, assets: &Assets) {
    for n in &f.items {
        n.draw(m, s, assets);
    }
    let k = m.determinant().abs().sqrt();
    for (id, shot) in &f.cameras {
        let (Some(shot), Some(n)) = (shot, f.items.iter().find(|n| n.id == *id && n.visible)) else { continue };
        let (Some(i), Some(at)) = (p.shot_index(*shot), badge_at(n)) else { continue };
        let num = p.shot_number(i);
        let size = 34.0 * k;
        let tw = fonts::width(FontId::SemiBold, size, &num);
        let r = (tw / 2.0 + size * 0.45).max(size * 0.85);
        let c = m * at;
        s.ops.push(Op::Path {
            path: Circle::new(c, r).to_path(0.1),
            fill: Some(Rgba::WHITE),
            stroke: Some(Stroke { color: Rgba::INK, width: 2.2 * k, dash: None, round: false }),
        });
        s.text(c.x - tw / 2.0, c.y + size * 0.36, size, FontId::SemiBold, Rgba::INK, num);
    }
}

/// Page de plan au sol, au format du projet : titre, puis le plan aussi grand que possible.
pub fn floor_page(p: &Project, f: &Floor, assets: &Assets) -> Scene {
    let (w, h) = crate::layout::page_size(p.setup.page, p.setup.orientation);
    let mut s = Scene { w, h, ops: Vec::new() };
    s.fill(Rect::new(0.0, 0.0, w, h).to_path(0.1), Rgba::WHITE);
    let m0 = crate::layout::MARGIN;
    let title = p.floor_title(f, p.lang);
    let size = 13.0;
    let shown = fonts::ellipsize(FontId::SemiBold, size, &fonts::nfc(&title), w - 2.0 * m0);
    s.text(m0, m0 + 11.0, size, FontId::SemiBold, Rgba::INK, shown);
    if !p.title.trim().is_empty() {
        let t = fonts::ellipsize(FontId::Regular, 8.5, &fonts::nfc(p.title.trim()), w * 0.4);
        let tw = fonts::width(FontId::Regular, 8.5, &t);
        s.text(w - m0 - tw, m0 + 11.0, 8.5, FontId::Regular, Rgba::rgb(0x5c, 0x5c, 0x60), t);
    }
    let area = Rect::new(m0, m0 + 30.0, w - m0, h - m0);
    let k = (area.width() / FLOOR_W).min(area.height() / FLOOR_H);
    let frame = Rect::from_center_size(area.center(), (FLOOR_W * k, FLOOR_H * k));
    let m = Affine::translate(frame.origin().to_vec2()) * Affine::scale(k);
    s.ops.push(Op::PushClip(frame.to_path(0.1)));
    draw_floor(p, f, m, &mut s, assets);
    s.ops.push(Op::PopClip);
    s.ops.push(Op::Path { path: frame.to_path(0.1), fill: None, stroke: Some(Stroke { color: Rgba::INK, width: 0.9, dash: None, round: false }) });
    s
}

/// Pages choisies (`pages`, leurs scènes dans `scenes`) précédées des plans au sol de leurs séquences.
pub fn with_floors(p: &Project, assets: &Assets, pages: &[usize], scenes: Vec<Scene>) -> Vec<Scene> {
    let floors = p.floor_pages();
    let mut out = Vec::new();
    for (i, s) in pages.iter().zip(scenes) {
        for (id, _) in floors.iter().filter(|(_, at)| at == i) {
            if let Some(f) = p.floor(*id) {
                out.push(floor_page(p, f, assets));
            }
        }
        out.push(s);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;

    fn dot(x: f64, y: f64) -> Node {
        Node::path("Rond", ellipse_path(Rect::new(x - 20.0, y - 20.0, x + 20.0, y + 20.0)), Style::default())
    }

    #[test]
    fn axe_des_180() {
        let mut p = Project::create(Setup::default(), Lang::FR, 3);
        let id = p.ensure_floor(None);
        assert_eq!(p.ensure_floor(None), id);
        let mut items = vec![dot(400.0, 600.0), dot(1200.0, 600.0), dot(800.0, 1000.0), dot(600.0, 900.0), dot(900.0, 200.0)];
        p.refresh_ids(&mut items);
        let ids: Vec<NodeId> = items.iter().map(|n| n.id).collect();
        let shots: Vec<u64> = p.shots.iter().map(|s| s.id).collect();
        let f = p.floor_mut(id).unwrap();
        f.items = items;
        f.axis = Some([ids[0], ids[1]]);
        // Le plan 2 est filmé du même côté que le plan 1 ; le plan 3 franchit l'axe.
        f.cameras = [(ids[2], Some(shots[0])), (ids[3], Some(shots[1])), (ids[4], Some(shots[2]))].into();
        let f = p.floor(id).unwrap().clone();
        assert_eq!(p.wrong_side(&f), [ids[4]]);
        // La référence suit l'ordre de l'histoire.
        p.shots.reverse();
        assert_eq!(p.wrong_side(&f), [ids[3], ids[2]]);
        // Un objet supprimé défait l'axe et le lien.
        p.floor_mut(id).unwrap().items.remove(1);
        p.fix_sequences();
        let f = p.floor(id).unwrap();
        assert_eq!((f.axis, f.cameras.len()), (None, 3));
        assert!(p.wrong_side(f).is_empty());
    }

    #[test]
    fn sequences_et_plans_au_sol() {
        let mut p = Project::create(Setup::default(), Lang::FR, 6);
        let ids: Vec<u64> = p.shots.iter().map(|s| s.id).collect();
        let a = p.make_sequence(&ids[0..3], "Cuisine").unwrap();
        let f = p.ensure_floor(Some(a));
        let mut items = vec![dot(100.0, 100.0)];
        p.refresh_ids(&mut items);
        let cam = items[0].id;
        p.floor_mut(f).unwrap().items = items;
        p.floor_mut(f).unwrap().cameras.insert(cam, Some(ids[1]));
        // Une séquence coupée en deux : la seconde partie reçoit une copie.
        p.make_sequence(&[ids[1]], "Rue");
        assert_eq!(p.sequences.len(), 3);
        let second = p.sequences[2].id;
        let copy = p.floor_of(Some(second)).expect("copie").clone();
        assert_ne!(copy.items[0].id, cam);
        assert_eq!(copy.cameras.values().next(), Some(&Some(ids[1])));
        assert_eq!(p.floor_of(Some(a)).unwrap().name, "Cuisine");
        // La séquence disparaît : son plan au sol reste, sans séquence.
        p.dissolve_sequence(a);
        let f = p.floor(f).unwrap();
        assert!(p.floor_orphan(f));
        assert_eq!(p.floor_title(f, Lang::FR), "Plan au sol · Ancienne séquence « Cuisine »");
        // Rattacher à une séquence qui n'en a pas.
        let rue = p.sequences[0].id;
        assert!(p.attach_floor(f.id, Some(rue)));
        assert!(!p.attach_floor(copy.id, Some(rue)), "déjà pris");
    }

    #[test]
    fn pages_de_plan_au_sol() {
        let mut p = Project::create(Setup::default(), Lang::FR, 6);
        let ids: Vec<u64> = p.shots.iter().map(|s| s.id).collect();
        let q = p.make_sequence(&ids[3..5], "B").unwrap();
        let (f, g) = (p.ensure_floor(None), p.ensure_floor(Some(q)));
        assert!(p.floor_pages().is_empty(), "vides : rien à imprimer");
        for id in [f, g] {
            p.floor_mut(id).unwrap().items.push(dot(800.0, 600.0));
        }
        assert_eq!(p.floor_pages(), [(f, 0), (g, 1)]);
        let s = floor_page(&p, p.floor(g).unwrap(), &Assets::default());
        assert!(s.ops.len() > 3);
        let scenes = vec![Scene::default(), Scene::default(), Scene::default()];
        assert_eq!(with_floors(&p, &Assets::default(), &[0, 1, 2], scenes).len(), 5);
        assert_eq!(with_floors(&p, &Assets::default(), &[2], vec![Scene::default()]).len(), 1);
    }
}
