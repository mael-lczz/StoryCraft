//! Rechercher et remplacer dans tous les textes d'un projet.

use crate::model::*;
use crate::node::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    pub text: String,
    /// Respecter la casse.
    pub case: bool,
    /// Mots entiers seulement.
    pub word: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Spot {
    Title,
    Subtitle,
    Credits,
    Sequence(u64),
    Number(u64),
    Duration(u64),
    Field(u64, String),
    /// Lieu de tournage.
    Place(u64),
    Day(u64),
    /// Texte dessiné dans une case.
    Drawn(u64, NodeId),
    /// Texte dessiné dans un gabarit.
    Master(u64, NodeId),
    /// Texte dessiné dans un plan au sol.
    Floor(u64, NodeId),
}

impl Spot {
    pub fn shot(&self) -> Option<u64> {
        match self {
            Spot::Number(s) | Spot::Duration(s) | Spot::Place(s) | Spot::Field(s, _) | Spot::Drawn(s, _) => Some(*s),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub spot: Spot,
    /// Texte entier, et place de l'occurrence en octets.
    pub text: String,
    pub start: usize,
    pub end: usize,
}

/// Occurrences dans un texte, sans chevauchement.
pub fn matches(q: &Query, text: &str) -> Vec<(usize, usize)> {
    let lower = |c: char| c.to_lowercase();
    let want: Vec<char> = if q.case { q.text.chars().collect() } else { q.text.chars().flat_map(lower).collect() };
    if want.is_empty() {
        return Vec::new();
    }
    // Une majuscule peut donner plusieurs minuscules : chaque caractère garde son étendue d'origine.
    let mut hay: Vec<(char, usize, usize)> = Vec::new();
    for (i, c) in text.char_indices() {
        let end = i + c.len_utf8();
        if q.case {
            hay.push((c, i, end));
        } else {
            hay.extend(lower(c).map(|l| (l, i, end)));
        }
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i + want.len() <= hay.len() {
        let hit = hay[i..i + want.len()].iter().zip(&want).all(|(h, w)| h.0 == *w);
        let (start, end) = (hay[i].1, hay[i + want.len() - 1].2);
        let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        let edges = !q.word || !word(text[..start].chars().next_back()) && !word(text[end..].chars().next());
        if hit && edges {
            out.push((start, end));
            i += want.len();
            // Ne pas reprendre au milieu d'un caractère déjà remplacé.
            while i < hay.len() && hay[i].1 < end {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    out
}

fn each(p: &mut Project, f: &mut dyn FnMut(Spot, &mut String)) {
    f(Spot::Title, &mut p.title);
    f(Spot::Subtitle, &mut p.cover.subtitle);
    f(Spot::Credits, &mut p.cover.credits);
    let fields: Vec<String> = p.setup.fields.iter().map(|d| d.id.clone()).collect();
    let mut seen = None;
    for i in 0..p.shots.len() {
        if p.shots[i].seq != seen {
            seen = p.shots[i].seq;
            if let Some(q) = seen.and_then(|id| p.sequences.iter_mut().find(|q| q.id == id)) {
                f(Spot::Sequence(q.id), &mut q.name);
            }
        }
        let s = &mut p.shots[i];
        if let Some(n) = &mut s.num {
            f(Spot::Number(s.id), n);
        }
        f(Spot::Duration(s.id), &mut s.duree);
        f(Spot::Place(s.id), &mut s.place);
        for id in &fields {
            if let Some(v) = s.values.get_mut(id) {
                f(Spot::Field(s.id, id.clone()), v);
            }
        }
        let shot = s.id;
        for n in &mut s.items {
            drawn(n, &|id| Spot::Drawn(shot, id), f);
        }
    }
    for d in &mut p.days {
        f(Spot::Day(d.id), &mut d.name);
    }
    for m in &mut p.masters {
        let master = m.id;
        for n in &mut m.items {
            drawn(n, &|id| Spot::Master(master, id), f);
        }
    }
    for fl in &mut p.floors {
        let floor = fl.id;
        for n in &mut fl.items {
            drawn(n, &|id| Spot::Floor(floor, id), f);
        }
    }
}

/// Textes dessinés, sauf ceux d'objets verrouillés.
fn drawn(n: &mut Node, spot: &dyn Fn(NodeId) -> Spot, f: &mut dyn FnMut(Spot, &mut String)) {
    if n.locked {
        return;
    }
    let id = n.id;
    match &mut n.kind {
        Kind::Text(t) => f(spot(id), &mut t.text),
        Kind::Group { children } => children.iter_mut().for_each(|c| drawn(c, spot, f)),
        _ => {}
    }
}

/// Toutes les occurrences, dans l'ordre du projet.
pub fn find(p: &Project, q: &Query) -> Vec<Hit> {
    let mut out = Vec::new();
    each(&mut p.clone(), &mut |spot, text| {
        out.extend(matches(q, text).into_iter().map(|(start, end)| Hit { spot: spot.clone(), text: text.clone(), start, end }));
    });
    out
}

/// Remplace toutes les occurrences, ou seulement `only` ; renvoie combien.
pub fn replace(p: &mut Project, q: &Query, with: &str, only: Option<&Hit>) -> usize {
    let mut n = 0;
    each(p, &mut |spot, text| {
        if only.is_some_and(|h| h.spot != spot) {
            return;
        }
        let list: Vec<(usize, usize)> = matches(q, text).into_iter().filter(|m| only.is_none_or(|h| (h.start, h.end) == *m)).collect();
        for (a, b) in list.iter().rev() {
            text.replace_range(*a..*b, with);
        }
        n += list.len();
    });
    // Un texte vidé ne laisse ni valeur ni numéro vides.
    for s in &mut p.shots {
        s.values.retain(|_, v| !v.is_empty());
        s.num = s.num.take().filter(|v| !v.trim().is_empty());
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(t: &str) -> Query {
        Query { text: t.into(), ..Default::default() }
    }

    #[test]
    fn occurrences() {
        assert_eq!(matches(&q("été"), "Été, l'ÉTÉ").len(), 2);
        assert_eq!(matches(&Query { case: true, ..q("été") }, "Été, été").len(), 1);
        assert_eq!(matches(&Query { word: true, ..q("mer") }, "mer amer mer, mère").len(), 2);
        assert_eq!(matches(&q("aa"), "aaaaa"), [(0, 2), (2, 4)]);
        assert!(matches(&q(""), "x").is_empty());
        // « İ » donne deux minuscules.
        assert_eq!(matches(&q("i"), "İx"), [(0, 2)]);
    }

    #[test]
    fn remplacer_partout() {
        let mut p = Project::create(Setup::default(), crate::Lang::FR, 2);
        p.title = "Paul".into();
        p.cover.credits = "Avec Paul\net Paul".into();
        p.shots[0].set_value("action", "paul regarde Paul".into());
        p.shots[1].set_value("texte", "Paul".into());
        let ids: Vec<u64> = p.shots.iter().map(|s| s.id).collect();
        p.make_sequence(&ids[..1], "Chez Paul");
        let text = |t: &str| Node::new("T", Kind::Text(TextBody { text: t.into(), size: 10.0, bold: false, align: TextAlign::Left, color: crate::Rgba::INK, m: kurbo::Affine::IDENTITY }));
        let mut items = vec![Node::group("G", vec![text("Paul !")]), text("Paul")];
        items[1].locked = true;
        p.refresh_ids(&mut items);
        p.shots[1].items = items;
        assert_eq!(find(&p, &q("paul")).len(), 8);
        let hits = find(&p, &Query { case: true, ..q("paul") });
        assert_eq!(hits.len(), 1);
        assert_eq!(replace(&mut p, &q("paul"), "Léa", Some(&hits[0])), 1);
        assert_eq!(p.shots[0].value("action"), "Léa regarde Paul");
        assert_eq!(replace(&mut p, &q("Paul"), "Zoé", None), 7);
        assert_eq!((p.title.as_str(), p.sequences[0].name.as_str(), p.cover.credits.as_str()), ("Zoé", "Chez Zoé", "Avec Zoé\net Zoé"));
        assert!(matches!(&p.shots[1].items[0].children()[0].kind, Kind::Text(t) if t.text == "Zoé !"));
        assert!(matches!(&p.shots[1].items[1].kind, Kind::Text(t) if t.text == "Paul"), "objet verrouillé");
        replace(&mut p, &q("Zoé"), "", None);
        assert!(!p.shots[1].values.contains_key("texte"));
    }
}
