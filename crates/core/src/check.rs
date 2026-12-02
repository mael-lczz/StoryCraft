//! Contrôle d'un projet avant de l'exporter.

use crate::assets::Assets;
use crate::i18n;
use crate::model::*;
use crate::page::{self, Slot};
use crate::{speech, tf, tr};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Check {
    EmptyFrame,
    NoDuration,
    BadDuration,
    Overflow,
    Voice,
    Target,
}

impl Check {
    pub const ALL: [Check; 6] = [Check::EmptyFrame, Check::NoDuration, Check::BadDuration, Check::Overflow, Check::Voice, Check::Target];
    /// Nom stable, dans les réglages.
    pub fn id(self) -> &'static str {
        match self {
            Check::EmptyFrame => "empty_frame",
            Check::NoDuration => "no_duration",
            Check::BadDuration => "bad_duration",
            Check::Overflow => "overflow",
            Check::Voice => "voice",
            Check::Target => "target",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Check::EmptyFrame => tr("Cases vides"),
            Check::NoDuration => tr("Durées manquantes"),
            Check::BadDuration => tr("Durées illisibles"),
            Check::Overflow => tr("Textes coupés"),
            Check::Voice => tr("Voix trop longues"),
            Check::Target => tr("Durée visée dépassée"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub check: Check,
    pub shot: Option<u64>,
    /// Champ de la page en cause.
    pub slot: Option<Slot>,
    pub text: String,
}

/// Dépassement d'une durée visée, en secondes.
pub fn over(total: f64, target: Option<f64>) -> Option<f64> {
    target.map(|t| total - t).filter(|d| *d > 0.05)
}

/// Problèmes relevés, dans l'ordre des contrôles puis du projet. `off` : contrôles désactivés.
pub fn issues(p: &Project, assets: &Assets, off: impl Fn(Check) -> bool) -> Vec<Issue> {
    let l = i18n::ui();
    let secs = |t| format_duration(t, l);
    let mut out = Vec::new();
    let name = |i: usize| tf!("Plan {n}", n = p.shot_number(i));
    for c in Check::ALL.into_iter().filter(|c| !off(*c)) {
        let shot = |i: usize, slot: Option<Slot>, text: String| Issue { check: c, shot: Some(p.shots[i].id), slot, text };
        match c {
            Check::EmptyFrame => {
                let seen = |s: &Shot| p.drawn(s).iter().any(|n| n.visible && n.opacity > 0.0);
                out.extend((0..p.shots.len()).filter(|i| !seen(&p.shots[*i])).map(|i| shot(i, None, name(i))));
            }
            Check::NoDuration | Check::BadDuration => {
                for (i, s) in p.shots.iter().enumerate() {
                    let empty = s.duree.trim().is_empty();
                    let bad = !empty && parse_duration(&s.duree).is_none_or(|d| d <= 0.0);
                    if if c == Check::NoDuration { empty } else { bad } {
                        let text = if empty { name(i) } else { format!("{} : « {} »", name(i), s.duree.trim()) };
                        out.push(shot(i, Some(Slot::Duration(s.id)), text));
                    }
                }
            }
            Check::Overflow => {
                let lay = crate::layout(&p.setup);
                for k in 0..p.page_count() {
                    for z in page::build(p, &lay, assets, k, None).zones.into_iter().filter(|z| z.overflow) {
                        let (id, what) = match &z.slot {
                            Slot::Title => (None, tr("Titre du projet").to_string()),
                            Slot::Num(id) => (Some(*id), tr("Numéro").into()),
                            Slot::Duration(id) => (Some(*id), tr("Durée").into()),
                            Slot::Field(id, f) => (Some(*id), p.setup.fields.iter().find(|d| d.id == *f).map(|d| d.label.clone()).unwrap_or_default()),
                        };
                        let text = match id.and_then(|id| p.shot_index(id)) {
                            Some(i) => format!("{} : {what}", name(i)),
                            None => what,
                        };
                        out.push(Issue { check: c, shot: id, slot: Some(z.slot), text });
                    }
                }
            }
            Check::Voice => {
                for v in speech::voices(p) {
                    if let Some(d) = v.over() {
                        out.push(shot(v.shot, None, format!("{} : {}", name(v.shot), tf!("voix d'environ {d}, {trop} de trop", d = secs(v.seconds), trop = secs(d)))));
                    }
                }
            }
            Check::Target => {
                if let Some(d) = over(p.total_seconds(), p.target_seconds()) {
                    out.push(Issue { check: c, shot: None, slot: None, text: tf!("Projet : {d} de trop", d = secs(d)) });
                }
                for (k, s) in p.sequences.iter().enumerate() {
                    if let Some(d) = over(p.sequence_seconds(s.id), p.sequence_target(s.id)) {
                        let first = p.shots.iter().find(|x| x.seq == Some(s.id)).map(|x| x.id);
                        out.push(Issue { check: c, shot: first, slot: None, text: tf!("{sequence} : {d} de trop", sequence = p.sequence_title(k, l), d = secs(d)) });
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Lang, Node, Style, rect_path};

    #[test]
    fn controles() {
        let mut p = Project::create(Setup::default(), Lang::FR, 3);
        let count = |p: &Project, c: Check| issues(p, &Assets::default(), |x| x != c).len();
        assert_eq!((count(&p, Check::EmptyFrame), count(&p, Check::NoDuration), count(&p, Check::BadDuration)), (3, 3, 0));
        p.shots[0].items = vec![Node::path("R", rect_path(kurbo::Rect::new(0.0, 0.0, 10.0, 10.0)), Style::default())];
        p.shots[1].items = p.shots[0].items.clone();
        p.shots[1].items[0].visible = false;
        p.shots[0].duree = "3 s".into();
        p.shots[1].duree = "longtemps".into();
        p.shots[2].duree = "0".into();
        assert_eq!((count(&p, Check::EmptyFrame), count(&p, Check::NoDuration), count(&p, Check::BadDuration)), (2, 0, 2));
        p.shots[2].set_value("action", "très long ".repeat(200));
        let cut = issues(&p, &Assets::default(), |x| x != Check::Overflow);
        assert_eq!((cut.len(), cut[0].shot), (1, Some(p.shots[2].id)));
        p.shots[0].set_value("voix", "mot ".repeat(20));
        assert_eq!(count(&p, Check::Voice), 0, "le plan suivant n'a pas de durée lisible");
        p.shots[1].duree = "1".into();
        p.shots[2].duree = "1".into();
        assert_eq!(count(&p, Check::Voice), 1);
        p.target = "4 s".into();
        assert_eq!(count(&p, Check::Target), 1);
        let id = p.shots[0].id;
        p.make_sequence(&[id], "A");
        p.sequences[0].target = "2".into();
        assert_eq!(count(&p, Check::Target), 2);
        p.target = "5 s".into();
        assert_eq!(count(&p, Check::Target), 1, "une durée égale ne dépasse pas");
        assert!(issues(&p, &Assets::default(), |_| true).is_empty());
    }
}
