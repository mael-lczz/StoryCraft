//! Gabarits : des objets dessinés une fois et partagés par plusieurs plans, comme les gabarits
//! d'InDesign. Modifier le gabarit change tous les plans qui l'utilisent. Un plan peut en recevoir
//! plusieurs, chacun placé, agrandi et retourné à sa façon, et libérer un objet pour le modifier
//! chez lui seulement.

use crate::model::*;
use crate::node::*;
use kurbo::{Affine, Point};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};

fn one() -> f64 {
    1.0
}
fn is_one(v: &f64) -> bool {
    *v == 1.0
}
fn is_zero(v: &f64) -> bool {
    *v == 0.0
}
fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Master {
    pub id: u64,
    #[serde(default)]
    pub name: String,
    /// Dans le repère d'une case, du dessous vers le dessus.
    #[serde(default)]
    pub items: Vec<Node>,
    /// Gabarit sur lequel celui-ci s'appuie : ses objets sont dessinés dessous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<u64>,
}

/// Gabarit appliqué à un plan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MasterUse {
    pub master: u64,
    /// Déplacement, en unités de case.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub dx: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub dy: f64,
    /// Agrandissement autour du centre de la case.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub scale: f64,
    /// Retourné horizontalement.
    #[serde(default, skip_serializing_if = "is_false")]
    pub flip: bool,
    /// Objets libérés : objet du gabarit → sa copie modifiable dans le plan.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub released: BTreeMap<NodeId, NodeId>,
}

impl MasterUse {
    pub fn new(master: u64) -> Self {
        MasterUse { master, dx: 0.0, dy: 0.0, scale: 1.0, flip: false, released: BTreeMap::new() }
    }
    pub fn is_placed(&self) -> bool {
        self.dx != 0.0 || self.dy != 0.0 || self.scale != 1.0 || self.flip
    }
}

/// Que faire des plans qui utilisent un gabarit supprimé.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlink {
    /// Ses objets quittent les plans.
    Remove,
    /// Ses objets restent, comme objets ordinaires.
    Detach,
}

impl Project {
    pub fn master(&self, id: u64) -> Option<&Master> {
        self.masters.iter().find(|m| m.id == id)
    }
    pub fn master_mut(&mut self, id: u64) -> Option<&mut Master> {
        self.masters.iter_mut().find(|m| m.id == id)
    }

    /// Le gabarit et ceux sur lesquels il s'appuie, du dessous vers le dessus. Une boucle s'arrête.
    pub fn master_chain(&self, id: u64) -> Vec<&Master> {
        let mut out: Vec<&Master> = Vec::new();
        let mut at = Some(id);
        while let Some(m) = at.and_then(|i| self.master(i)) {
            if out.iter().any(|x| x.id == m.id) {
                break;
            }
            out.push(m);
            at = m.base;
        }
        out.reverse();
        out
    }

    /// `master` peut-il s'appuyer sur `base` ? Refusé s'il en résulte une boucle.
    pub fn can_base(&self, master: u64, base: u64) -> bool {
        master != base && self.master(base).is_some() && !self.master_chain(base).iter().any(|m| m.id == master)
    }

    /// Objets du gabarit, bases comprises, dans le repère de la case.
    pub fn master_nodes(&self, id: u64) -> Vec<Node> {
        self.master_chain(id).into_iter().flat_map(|m| m.items.iter().cloned()).collect()
    }

    /// Ce que le gabarit montre sous ses propres objets quand on le dessine : ses bases.
    pub fn master_under(&self, id: u64) -> Vec<Node> {
        let chain = self.master_chain(id);
        chain.iter().take(chain.len().saturating_sub(1)).flat_map(|m| m.items.iter().cloned()).collect()
    }

    /// Repère du gabarit → case du plan.
    pub fn use_affine(&self, u: &MasterUse) -> Affine {
        let c = self.frame_rect().center().to_vec2();
        let k = if u.scale.is_finite() && u.scale > 0.0 { u.scale } else { 1.0 };
        Affine::translate(c + kurbo::Vec2::new(u.dx, u.dy)) * Affine::scale_non_uniform(if u.flip { -k } else { k }, k) * Affine::translate(-c)
    }

    /// Objets des gabarits d'un plan, placés, sans ceux qu'il a libérés.
    pub fn under(&self, s: &Shot) -> Vec<Node> {
        let mut out = Vec::new();
        for u in &s.masters {
            let a = self.use_affine(u);
            for mut n in self.master_nodes(u.master).into_iter().filter(|n| !u.released.contains_key(&n.id)) {
                place(&mut n, a, u.flip);
                out.push(n);
            }
        }
        out
    }

    /// Tout ce qui se dessine dans la case d'un plan : ses gabarits, puis ses propres objets.
    pub fn drawn<'a>(&self, s: &'a Shot) -> Cow<'a, [Node]> {
        if s.masters.is_empty() {
            return Cow::Borrowed(&s.items);
        }
        let mut v = self.under(s);
        v.extend(s.items.iter().cloned());
        Cow::Owned(v)
    }

    /// Plans qui utilisent ce gabarit, directement ou par un gabarit qui s'appuie dessus.
    pub fn master_users(&self, id: u64) -> Vec<u64> {
        let uses = |s: &Shot| s.masters.iter().any(|u| self.master_chain(u.master).iter().any(|m| m.id == id));
        self.shots.iter().filter(|s| uses(s)).map(|s| s.id).collect()
    }

    /// Nouveau gabarit, vide ou avec ces objets (identifiants renouvelés).
    pub fn add_master(&mut self, name: &str, mut items: Vec<Node>) -> u64 {
        self.refresh_ids(&mut items);
        let id = self.id();
        self.masters.push(Master { id, name: name.trim().into(), items, base: None });
        id
    }

    pub fn duplicate_master(&mut self, id: u64, name: &str) -> Option<u64> {
        let m = self.master(id)?.clone();
        let new = self.add_master(name, m.items);
        self.master_mut(new)?.base = m.base;
        Some(new)
    }

    /// Applique un gabarit aux plans ; ceux qui l'ont déjà le gardent tel quel.
    pub fn apply_master(&mut self, master: u64, shots: &[u64]) -> usize {
        if self.master(master).is_none() {
            return 0;
        }
        let mut n = 0;
        for s in self.shots.iter_mut().filter(|s| shots.contains(&s.id)) {
            if s.masters.iter().all(|u| u.master != master) {
                s.masters.push(MasterUse::new(master));
                n += 1;
            }
        }
        n
    }

    /// Retire un gabarit d'un plan. Les objets libérés restent, comme objets ordinaires.
    pub fn unapply_master(&mut self, shot: u64, master: u64) {
        if let Some(s) = self.shot_mut(shot) {
            s.masters.retain(|u| u.master != master);
        }
    }

    /// Libère l'objet `node` (au premier niveau du gabarit) dans le plan : une copie placée, modifiable
    /// ici seulement, prend sa place. Renvoie l'identifiant de la copie.
    pub fn release(&mut self, shot: u64, master: u64, node: NodeId) -> Option<NodeId> {
        let s = self.shot(shot)?;
        let k = s.masters.iter().position(|u| u.master == master)?;
        if s.masters[k].released.contains_key(&node) {
            return None;
        }
        let mut n = self.master_nodes(master).into_iter().find(|n| n.id == node)?;
        let u = s.masters[k].clone();
        place(&mut n, self.use_affine(&u), u.flip);
        self.refresh_ids(std::slice::from_mut(&mut n));
        let id = n.id;
        // La copie se range sous les objets du plan, à la hauteur du gabarit.
        let at = self.shot(shot)?.items.iter().take_while(|x| released_in(self.shot(shot).unwrap(), x.id)).count();
        let s = self.shot_mut(shot)?;
        s.items.insert(at, n);
        s.masters[k].released.insert(node, id);
        Some(id)
    }

    /// Relie de nouveau un objet libéré : sa copie disparaît. `local` est la copie dans le plan.
    pub fn restore(&mut self, shot: u64, local: NodeId) -> bool {
        let Some(s) = self.shot_mut(shot) else { return false };
        let mut found = false;
        for u in &mut s.masters {
            let before = u.released.len();
            u.released.retain(|_, l| *l != local);
            found |= u.released.len() != before;
        }
        if found {
            remove(&mut s.items, local);
        }
        found
    }

    /// Relie de nouveau tous les objets libérés d'un gabarit dans un plan.
    pub fn restore_all(&mut self, shot: u64, master: u64) {
        let Some(s) = self.shot_mut(shot) else { return };
        let Some(u) = s.masters.iter_mut().find(|u| u.master == master) else { return };
        let gone: Vec<NodeId> = std::mem::take(&mut u.released).into_values().collect();
        for id in gone {
            remove(&mut s.items, id);
        }
    }

    /// Le gabarit devient des objets ordinaires du plan, sous ses propres objets.
    pub fn detach_master(&mut self, shot: u64, master: u64) {
        let Some(s) = self.shot(shot) else { return };
        let Some(u) = s.masters.iter().find(|u| u.master == master).cloned() else { return };
        let mut nodes: Vec<Node> = self.master_nodes(master).into_iter().filter(|n| !u.released.contains_key(&n.id)).collect();
        let a = self.use_affine(&u);
        for n in &mut nodes {
            place(n, a, u.flip);
        }
        self.refresh_ids(&mut nodes);
        let s = self.shot_mut(shot).unwrap();
        s.masters.retain(|x| x.master != master);
        s.items.splice(0..0, nodes);
    }

    /// Supprime un gabarit. Les gabarits qui s'appuient dessus gardent son apparence (`Detach`) ou
    /// passent à sa propre base (`Remove`).
    pub fn delete_master(&mut self, id: u64, how: Unlink) {
        let Some(m) = self.master(id).cloned() else { return };
        if how == Unlink::Detach {
            let users: Vec<(u64, Vec<u64>)> = self
                .shots
                .iter()
                .map(|s| (s.id, s.masters.iter().filter(|u| self.master_chain(u.master).iter().any(|x| x.id == id)).map(|u| u.master).collect()))
                .collect();
            for (shot, list) in users {
                for master in list {
                    self.detach_master(shot, master);
                }
            }
            // Les gabarits dérivés reprennent ses objets (et ceux de ses bases) à leur compte.
            let inherited = self.master_nodes(id);
            let kids: Vec<u64> = self.masters.iter().filter(|x| x.base == Some(id)).map(|x| x.id).collect();
            for k in kids {
                let mut nodes = inherited.clone();
                self.refresh_ids(&mut nodes);
                if let Some(x) = self.master_mut(k) {
                    x.items.splice(0..0, nodes);
                    x.base = None;
                }
            }
        } else {
            for x in self.masters.iter_mut().filter(|x| x.base == Some(id)) {
                x.base = m.base;
            }
            for s in &mut self.shots {
                s.masters.retain(|u| u.master != id);
            }
        }
        self.masters.retain(|x| x.id != id);
    }

    /// Objet du gabarit (au premier niveau) dessiné en `p` dans la case du plan : (gabarit, objet).
    pub fn master_hit(&self, shot: &Shot, p: Point, tol: f64) -> Option<(u64, NodeId)> {
        for u in shot.masters.iter().rev() {
            let a = self.use_affine(u);
            let local = a.inverse() * p;
            let k = a.determinant().abs().sqrt().max(1e-9);
            let nodes = self.master_nodes(u.master);
            if let Some(n) = nodes.iter().rev().filter(|n| !u.released.contains_key(&n.id) && n.visible).find(|n| n.hit(local, tol / k).is_some()) {
                return Some((u.master, n.id));
            }
        }
        None
    }

    /// Copie libérée → (gabarit, objet d'origine).
    pub fn released_from(&self, shot: u64, local: NodeId) -> Option<(u64, NodeId)> {
        let s = self.shot(shot)?;
        s.masters.iter().find_map(|u| u.released.iter().find(|(_, l)| **l == local).map(|(m, _)| (u.master, *m)))
    }

    /// Gabarits en usage, sans les autres, et en gardant les bases.
    pub fn keep_used_masters(&mut self) {
        let mut keep: HashSet<u64> = HashSet::new();
        for u in self.shots.iter().flat_map(|s| &s.masters) {
            keep.extend(self.master_chain(u.master).iter().map(|m| m.id));
        }
        self.masters.retain(|m| keep.contains(&m.id));
    }

    /// Renouvelle les identifiants et renvoie la correspondance ancien → nouveau.
    pub fn refresh_ids_map(&mut self, nodes: &mut [Node]) -> HashMap<NodeId, NodeId> {
        let mut map = HashMap::new();
        for n in nodes {
            n.walk_mut(&mut |n| {
                let new = self.id();
                map.insert(n.id, new);
                n.id = new;
            });
        }
        map
    }
}

/// La copie est-elle déjà une copie libérée de ce plan ?
fn released_in(s: &Shot, id: NodeId) -> bool {
    s.masters.iter().any(|u| u.released.values().any(|l| *l == id))
}

/// Place un objet du gabarit dans la case.
pub fn place(n: &mut Node, a: Affine, flip: bool) {
    n.transform(a, if flip { RotChange::Flip } else { RotChange::Keep }, true);
}

/// Deux listes d'objets semblables, aux identifiants près.
pub fn same_nodes(a: &[Node], b: &[Node]) -> bool {
    let strip = |v: &[Node]| {
        let mut v = v.to_vec();
        for n in &mut v {
            n.walk_mut(&mut |n| n.id = 0);
        }
        v
    };
    a.len() == b.len() && strip(a) == strip(b)
}

/// Correspondance des identifiants de deux arbres de même forme.
pub fn pair_ids(a: &[Node], b: &[Node], out: &mut HashMap<NodeId, NodeId>) {
    for (x, y) in a.iter().zip(b) {
        out.insert(x.id, y.id);
        pair_ids(x.children(), y.children(), out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;
    use kurbo::Rect;

    fn square(x: f64) -> Node {
        Node::path("Carré", rect_path(Rect::new(x, 100.0, x + 100.0, 200.0)), Style::default())
    }

    fn project() -> Project {
        Project::create(Setup::default(), Lang::FR, 3)
    }

    #[test]
    fn gabarit_partage() {
        let mut p = project();
        let m = p.add_master("Décor", vec![square(100.0)]);
        let ids: Vec<u64> = p.shots.iter().map(|s| s.id).collect();
        assert_eq!(p.apply_master(m, &ids[..2]), 2);
        assert_eq!(p.apply_master(m, &ids[..2]), 0, "pas deux fois");
        p.shots[0].items.push(square(800.0));
        let d = p.drawn(&p.shots[0]).to_vec();
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].bounds(), Some(Rect::new(100.0, 100.0, 200.0, 200.0)), "le gabarit dessous");
        assert!(p.drawn(&p.shots[2]).is_empty());
        // Modifier le gabarit change tous ses plans.
        p.master_mut(m).unwrap().items[0].translate(kurbo::Vec2::new(10.0, 0.0));
        assert_eq!(p.under(&p.shots[1])[0].bounds().unwrap().x0, 110.0);
        assert_eq!(p.master_users(m), ids[..2]);
    }

    #[test]
    fn placer_agrandir_retourner() {
        let mut p = project();
        let m = p.add_master("Perso", vec![square(0.0)]);
        let id = p.shots[0].id;
        p.apply_master(m, &[id]);
        let c = p.frame_rect().center();
        let u = &mut p.shots[0].masters[0];
        (u.scale, u.flip, u.dx) = (2.0, true, 50.0);
        let b = p.under(&p.shots[0])[0].bounds().unwrap();
        // x de 0 à 100 → autour du centre, doublé et retourné, puis décalé.
        assert!((b.x1 - (c.x + 50.0 + (c.x - 0.0) * 2.0)).abs() < 1e-6, "{b:?}");
        assert!((b.width() - 200.0).abs() < 1e-6);
        let Kind::Path { style, .. } = &p.under(&p.shots[0])[0].kind else { panic!() };
        assert_eq!(style.width, Style::default().width * 2.0, "les traits suivent");
    }

    #[test]
    fn liberer_retablir_detacher() {
        let mut p = project();
        let m = p.add_master("Décor", vec![square(100.0), square(400.0)]);
        let id = p.shots[0].id;
        p.apply_master(m, &[id]);
        let node = p.master(m).unwrap().items[1].id;
        let hit = p.master_hit(&p.shots[0], Point::new(401.0, 150.0), 2.0);
        assert_eq!(hit, Some((m, node)));
        let local = p.release(id, m, node).unwrap();
        assert_eq!(p.release(id, m, node), None, "déjà libéré");
        assert_eq!(p.under(&p.shots[0]).len(), 1);
        assert_eq!(p.shots[0].items.len(), 1);
        assert_eq!(p.released_from(id, local), Some((m, node)));
        // La copie se modifie seule ; le gabarit ne la touche plus.
        find_mut(&mut p.shots[0].items, local).unwrap().translate(kurbo::Vec2::new(0.0, 300.0));
        p.master_mut(m).unwrap().items[1].translate(kurbo::Vec2::new(5.0, 0.0));
        assert_eq!(p.shots[0].items[0].bounds().unwrap().y0, 400.0);
        assert!(p.restore(id, local));
        assert!(p.shots[0].items.is_empty() && p.under(&p.shots[0]).len() == 2);
        p.release(id, m, node);
        p.detach_master(id, m);
        assert!(p.shots[0].masters.is_empty());
        assert_eq!(p.shots[0].items.len(), 2, "objets ordinaires, la copie libérée comprise");
    }

    #[test]
    fn base_et_boucles() {
        let mut p = project();
        let a = p.add_master("A", vec![square(0.0)]);
        let b = p.add_master("B", vec![square(300.0)]);
        let c = p.add_master("C", vec![square(600.0)]);
        assert!(p.can_base(b, a));
        p.master_mut(b).unwrap().base = Some(a);
        p.master_mut(c).unwrap().base = Some(b);
        assert!(!p.can_base(a, c), "boucle refusée");
        assert!(!p.can_base(a, a));
        assert_eq!(p.master_nodes(c).len(), 3);
        assert_eq!(p.master_under(c).len(), 2);
        // Une boucle écrite à la main ne fait pas tourner en rond.
        p.master_mut(a).unwrap().base = Some(c);
        assert_eq!(p.master_chain(c).len(), 3);
        p.master_mut(a).unwrap().base = None;
        let id = p.shots[0].id;
        p.apply_master(c, &[id]);
        assert_eq!(p.master_users(a), [id]);
        // Supprimer A en gardant son apparence.
        let mut q = p.clone();
        q.delete_master(a, Unlink::Detach);
        assert_eq!(q.master_nodes(c).len(), 3);
        assert_eq!(q.master(b).unwrap().base, None);
        // Supprimer B en retirant ses objets : C s'appuie sur A.
        p.delete_master(b, Unlink::Remove);
        assert_eq!(p.master(c).unwrap().base, Some(a));
        assert_eq!(p.master_nodes(c).len(), 2);
        p.delete_master(c, Unlink::Detach);
        assert!(p.shots[0].masters.is_empty());
        assert_eq!(p.shots[0].items.len(), 2, "le plan garde ce qu'il montrait");
    }

    /// Modifier un gabarit change le dessin de ses plans : ils apparaissent comme modifiés.
    #[test]
    fn revisions_et_gabarit() {
        let mut p = project();
        let m = p.add_master("Décor", vec![square(100.0)]);
        let ids: Vec<u64> = p.shots.iter().map(|s| s.id).collect();
        p.apply_master(m, &ids[..2]);
        let old = p.clone();
        p.master_mut(m).unwrap().items[0].translate(kurbo::Vec2::new(30.0, 0.0));
        let d = crate::revision::diff(&old, &p);
        assert_eq!(d.shots.iter().map(|c| c.shot).collect::<Vec<_>>(), ids[..2]);
        assert!(d.shots.iter().all(|c| c.kind == crate::revision::Kind::Changed && c.parts == [crate::revision::Part::Drawing]));
        // Le contrôle avant export voit le gabarit : la case n'est pas vide.
        let empty = crate::check::issues(&p, &crate::Assets::default(), |c| c != crate::check::Check::EmptyFrame);
        assert_eq!(empty.iter().filter_map(|i| i.shot).collect::<Vec<_>>(), [ids[2]]);
        // Changer de ratio garde le gabarit centré dans la case.
        let before = p.under(&p.shots[0])[0].bounds().unwrap().center().y - p.frame_rect().center().y;
        p.set_ratio(crate::Ratio { w: 4.0, h: 3.0 });
        let after = p.under(&p.shots[0])[0].bounds().unwrap().center().y - p.frame_rect().center().y;
        assert!((before - after).abs() < 1e-6);
    }

    #[test]
    fn semblables() {
        let mut p = project();
        let mut a = vec![square(0.0)];
        let mut b = a.clone();
        p.refresh_ids(&mut a);
        p.refresh_ids(&mut b);
        assert!(same_nodes(&a, &b));
        b[0].translate(kurbo::Vec2::new(1.0, 0.0));
        assert!(!same_nodes(&a, &b));
    }
}
