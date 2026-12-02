//! Imports : découpage technique en CSV, et plans d'un autre projet.

use crate::assets::Assets;
use crate::i18n::Lang;
use crate::model::*;
use crate::{presets, tr};
use std::collections::HashMap;

// --- CSV -----------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Column {
    SeqNumber,
    SeqName,
    Number,
    Duration,
    Seconds,
    Status,
    Place,
    Day,
    /// Champ du projet, ou à créer, reconnu par son libellé.
    Field(String),
    Skip,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Row {
    seq: Option<(String, String)>,
    number: String,
    duration: String,
    seconds: String,
    status: Status,
    place: String,
    day: String,
    /// (libellé, texte)
    values: Vec<(String, String)>,
}

/// Découpage lu dans un fichier CSV.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    rows: Vec<Row>,
    /// Libellés des colonnes de champs.
    pub fields: Vec<String>,
}

impl Table {
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// Plans ajoutés.
    pub shots: Vec<u64>,
    /// Champs créés.
    pub fields: Vec<String>,
}

/// UTF-8 ou UTF-16 (avec BOM), sinon Windows-1252, comme l'écrit Excel.
fn text(data: &[u8]) -> String {
    let wide = |le: bool| {
        let units: Vec<u16> = data[2..].as_chunks::<2>().0.iter().map(|c| if le { u16::from_le_bytes(*c) } else { u16::from_be_bytes(*c) }).collect();
        String::from_utf16_lossy(&units)
    };
    match data {
        [0xff, 0xfe, ..] => wide(true),
        [0xfe, 0xff, ..] => wide(false),
        _ => {
            let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
            match std::str::from_utf8(data) {
                Ok(s) => s.to_string(),
                Err(_) => data.iter().map(|b| cp1252(*b)).collect(),
            }
        }
    }
}

fn cp1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™',
        'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    if (0x80..0xa0).contains(&b) { HIGH[b as usize - 0x80] } else { b as char }
}

/// Le séparateur le plus fréquent de la première ligne, hors guillemets.
fn separator(t: &str) -> char {
    let mut quoted = false;
    let mut n = HashMap::new();
    for c in t.chars() {
        match c {
            '"' => quoted = !quoted,
            '\n' | '\r' if !quoted => break,
            ',' | ';' | '\t' if !quoted => *n.entry(c).or_insert(0) += 1,
            _ => {}
        }
    }
    [';', ',', '\t'].into_iter().max_by_key(|c| (n.get(c).copied().unwrap_or(0), *c == ';')).unwrap_or(';')
}

fn cells(t: &str, sep: char) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut cell) = (Vec::new(), Vec::new(), String::new());
    let mut quoted = false;
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                cell.push('"');
                it.next();
            }
            '"' if quoted => quoted = false,
            '"' if cell.trim().is_empty() => {
                cell.clear();
                quoted = true;
            }
            c if quoted => {
                if c != '\r' {
                    cell.push(c);
                }
            }
            c if c == sep => row.push(std::mem::take(&mut cell)),
            '\n' | '\r' => {
                if c == '\r' && it.peek() == Some(&'\n') {
                    it.next();
                }
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows.retain(|r| r.iter().any(|c| !c.trim().is_empty()));
    rows
}

/// Minuscules sans accents ni ponctuation.
fn fold(s: &str) -> String {
    let t: String = presets::fold(s).chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Colonne désignée par un en-tête, dans n'importe quelle langue.
fn known(head: &str) -> Option<Column> {
    let h = fold(head);
    let is = |key: &str, more: &[&str]| Lang::all().any(|l| fold(l.tr(key)) == h) || more.contains(&h.as_str());
    let list = [
        (is("Nom de la séquence", &["scene name", "nom de la scene", "nom sequence"]), Column::SeqName),
        (is("Séquence", &["seq", "scene", "scenes"]), Column::SeqNumber),
        (is("Plan", &["plan n", "n plan", "n de plan", "numero", "numero de plan", "shot number", "shot no", "shot n", "n", "no"]), Column::Number),
        (is("Durée", &["length", "time", "temps"]), Column::Duration),
        (is("Secondes", &["sec", "secs", "s"]), Column::Seconds),
        (is("Statut", &["etat", "state"]), Column::Status),
        (is("Lieu de tournage", &["lieux de tournage", "shooting location"]), Column::Place),
        (is("Jour de tournage", &["jours de tournage", "shooting day"]), Column::Day),
    ];
    list.into_iter().find(|x| x.0).map(|x| x.1)
}

fn status(s: &str) -> Option<Status> {
    let h = fold(s);
    if ["shot", "done", "fait", "ok"].contains(&h.as_str()) {
        return Some(Status::Done);
    }
    Status::ALL.into_iter().find(|v| Lang::all().any(|l| fold(v.label(l)) == h))
}

/// Colonnes d'un en-tête. Dans un export, les champs sont entre les colonnes fixes et le statut : un champ
/// nommé comme une colonne se reconnaît à sa place.
fn columns(head: &[String]) -> Vec<Column> {
    let mut out: Vec<Column> = Vec::new();
    for (i, h) in head.iter().enumerate() {
        let h = h.trim();
        let later = |c: &Column| head[i + 1..].iter().any(|x| known(x).as_ref() == Some(c));
        out.push(match known(h) {
            _ if h.is_empty() => Column::Skip,
            Some(c @ (Column::Status | Column::Place | Column::Day)) if later(&c) => Column::Field(h.into()),
            Some(c) if !out.contains(&c) => c,
            _ => Column::Field(h.into()),
        });
    }
    out
}

/// Lit un découpage : séparateur et encodage détectés, en-têtes en français ou en anglais.
pub fn parse_csv(data: &[u8]) -> Result<Table, String> {
    let t = text(data);
    let mut lines = cells(&t, separator(&t)).into_iter();
    let head = lines.next().ok_or_else(|| tr("Ce fichier est vide.").to_string())?;
    let cols = columns(&head);
    if head.len() < 2 && !cols.iter().any(|c| !matches!(c, Column::Field(_) | Column::Skip)) {
        return Err(tr("Aucune colonne reconnue : la première ligne doit donner les titres des colonnes.").into());
    }
    let mut table = Table::default();
    for c in &cols {
        if let Column::Field(l) = c
            && !table.fields.contains(l)
        {
            table.fields.push(l.clone());
        }
    }
    for line in lines {
        let mut r = Row::default();
        let (mut number, mut name) = (String::new(), String::new());
        for (c, v) in cols.iter().zip(line) {
            let v = v.trim().to_string();
            match c {
                Column::SeqNumber => number = v,
                Column::SeqName => name = v,
                Column::Number => r.number = v,
                Column::Duration => r.duration = v,
                Column::Seconds => r.seconds = v,
                Column::Status => r.status = status(&v).unwrap_or_default(),
                Column::Place => r.place = v,
                Column::Day => r.day = v,
                Column::Field(l) if !v.is_empty() => r.values.push((l.clone(), v)),
                _ => {}
            }
        }
        if !number.is_empty() || !name.is_empty() {
            r.seq = Some((number, name));
        }
        table.rows.push(r);
    }
    if table.rows.is_empty() {
        return Err(tr("Aucun plan dans ce fichier.").into());
    }
    Ok(table)
}

/// Champ du projet portant ce libellé, dans n'importe quelle langue.
fn field_id(setup: &Setup, label: &str) -> Option<String> {
    let h = fold(label);
    let exact = setup.fields.iter().find(|f| fold(&f.label) == h || f.id == label);
    exact.map(|f| f.id.clone()).or_else(|| {
        let base = Setup::default().fields.into_iter().chain(extra_fields());
        let id = base.into_iter().find(|f| Lang::all().any(|l| fold(l.tr(&f.label)) == h))?.id;
        setup.fields.iter().any(|f| f.id == id).then_some(id)
    })
}

/// Crée un champ, le plus proche possible d'un champ d'origine.
fn add_field(p: &mut Project, label: &str) -> String {
    let h = fold(label);
    let base = Setup::default().fields.into_iter().chain(extra_fields());
    let mut f = base
        .into_iter()
        .find(|f| Lang::all().any(|l| fold(l.tr(&f.label)) == h) && p.setup.fields.iter().all(|x| x.id != f.id))
        .unwrap_or_else(|| FieldDef { id: p.setup.new_field_id(), label: label.into(), place: Place::Below, kind: FieldKind::Text, options: Vec::new(), visible: true, lines: 1, spoken: None });
    f.label = label.into();
    let id = f.id.clone();
    p.setup.fields.push(f);
    id
}

/// Ajoute les plans du tableau à la position `at`. Les plans vierges d'un projet encore vide sont remplacés.
pub fn apply_csv(p: &mut Project, t: &Table, at: usize) -> Report {
    let mut report = Report::default();
    let mut src = Project { shots: Vec::new(), sequences: Vec::new(), ..p.clone() };
    let mut ids: HashMap<String, String> = HashMap::new();
    for l in &t.fields {
        // Une colonne vide partout n'ajoute pas de champ.
        let used = t.rows.iter().any(|r| r.values.iter().any(|v| v.0 == *l));
        let id = match field_id(&src.setup, l).filter(|id| !ids.values().any(|x| x == id)) {
            Some(id) => id,
            None if used => {
                report.fields.push(l.clone());
                add_field(&mut src, l)
            }
            None => continue,
        };
        ids.insert(l.clone(), id);
    }
    let mut run: Option<(&(String, String), u64)> = None;
    for r in &t.rows {
        let id = src.id();
        let mut s = Shot { id, status: r.status, place: r.place.clone(), ..Default::default() };
        s.duree = if r.duration.is_empty() || parse_duration(&r.duration).is_none() && parse_duration(&r.seconds).is_some() {
            r.seconds.clone()
        } else {
            r.duration.clone()
        };
        for (l, v) in &r.values {
            if let Some(f) = ids.get(l) {
                s.set_value(f, v.clone());
            }
        }
        s.num = Some(r.number.clone()).filter(|n| !n.is_empty());
        match &r.seq {
            None => run = None,
            Some(q) => {
                if run.is_none_or(|x| x.0 != q) {
                    let seq = src.id();
                    src.sequences.push(Sequence { id: seq, target: String::new(), name: if q.1.is_empty() && q.0.parse::<u32>().is_err() { q.0.clone() } else { q.1.clone() } });
                    run = Some((q, seq));
                }
                s.seq = run.map(|x| x.1);
            }
        }
        src.shots.push(s);
    }
    p.setup = src.setup.clone();
    p.next_id = src.next_id;
    let at = if p.shots.iter().all(Shot::is_blank) {
        p.shots.clear();
        p.sequences.clear();
        0
    } else {
        at
    };
    report.shots = insert(p, src, at);
    for (id, r) in report.shots.iter().zip(&t.rows).filter(|x| !x.1.day.is_empty()) {
        let known = (0..p.days.len()).find(|k| fold(&p.day_title(*k, p.lang)) == fold(&r.day)).map(|k| p.days[k].id);
        let day = known.unwrap_or_else(|| p.add_day(&r.day));
        p.schedule(&[*id], Some(day), None);
    }
    // Un numéro égal à la numérotation automatique le redevient.
    for id in &report.shots {
        let Some(i) = p.shot_index(*id) else { continue };
        if p.shots[i].num.as_ref().is_some_and(|n| *n == p.auto_number(i)) {
            p.shots[i].num = None;
        }
    }
    report
}

/// Insère les plans et séquences de `src` (aux identifiants libres dans `p`) à la position `at`.
fn insert(p: &mut Project, src: Project, at: usize) -> Vec<u64> {
    let at = at.min(p.shots.len());
    let all: Vec<u64> = src.shots.iter().map(|s| s.id).collect();
    let mut groups: Vec<(Vec<u64>, String)> = Vec::new();
    let mut last = None;
    for s in src.shots {
        match s.seq.and_then(|id| src.sequences.iter().find(|q| q.id == id)) {
            Some(q) if last == Some(q.id) => groups.last_mut().unwrap().0.push(s.id),
            Some(q) => groups.push((vec![s.id], q.name.clone())),
            None => {}
        }
        last = s.seq;
        p.shots.push(Shot { seq: None, ..s });
    }
    for (ids, name) in &groups {
        p.make_sequence(ids, name);
    }
    p.move_shots(&all, at, None);
    p.fix_sequences();
    all
}

// --- Plans d'un autre projet -----------------------------------------------------------------------

/// Projet réduit à quelques plans, prêt à être copié ailleurs.
pub fn extract(p: &Project, ids: &[u64]) -> Project {
    let mut out = p.clone();
    out.shots.retain(|s| ids.contains(&s.id));
    out.cover = Cover::default();
    out.days.clear();
    out.floors.clear();
    out.target.clear();
    out.fix_sequences();
    out.keep_used_masters();
    out
}

/// Gabarits de `src` repris dans `p` : un gabarit semblable déjà présent sert de nouveau, sans doublon.
/// Renvoie les correspondances des gabarits et de leurs objets.
fn paste_masters(p: &mut Project, src: &Project) -> (HashMap<u64, u64>, HashMap<u64, u64>) {
    let (mut masters, mut nodes) = (HashMap::new(), HashMap::new());
    let mut left: Vec<&crate::Master> = src.masters.iter().collect();
    // Les bases d'abord, pour comparer chaque gabarit à base égale.
    while !left.is_empty() {
        let k = left.iter().position(|m| m.base.is_none_or(|b| masters.contains_key(&b) || src.master(b).is_none())).unwrap_or(0);
        let m = left.remove(k);
        let base = m.base.and_then(|b| masters.get(&b).copied());
        let same = p.masters.iter().find(|x| x.name == m.name && x.base == base && crate::master::same_nodes(&x.items, &m.items));
        match same {
            Some(x) => {
                crate::master::pair_ids(&m.items, &x.items, &mut nodes);
                masters.insert(m.id, x.id);
            }
            None => {
                let mut items = m.items.clone();
                nodes.extend(p.refresh_ids_map(&mut items));
                let id = p.id();
                p.masters.push(crate::Master { id, name: m.name.clone(), items, base });
                masters.insert(m.id, id);
            }
        }
    }
    (masters, nodes)
}

/// Copie les plans de `src` dans `p`, à la position `at`, avec leurs images.
pub fn paste(p: &mut Project, assets: &mut Assets, src: &Project, from: &Assets, at: usize) -> Report {
    let mut src = src.clone();
    let mut report = Report::default();
    src.cover = Cover::default();
    src.set_lang(p.lang);
    src.set_ratio(p.setup.ratio);
    for k in src.used_assets() {
        if let Some(a) = from.get(&k) {
            assets.0.entry(k).or_insert_with(|| a.clone());
        }
    }
    // Les champs d'origine se retrouvent par identifiant, les autres par libellé.
    let base: Vec<String> = Setup::default().fields.into_iter().chain(extra_fields()).map(|f| f.id).collect();
    let mut ids: HashMap<String, String> = HashMap::new();
    for f in &src.setup.fields {
        let same = p.setup.fields.iter().find(|d| d.id == f.id && (base.contains(&f.id) || fold(&d.label) == fold(&f.label)));
        let same = same.or_else(|| p.setup.fields.iter().find(|d| fold(&d.label) == fold(&f.label))).map(|d| d.id.clone());
        let used = src.shots.iter().any(|s| !s.value(&f.id).trim().is_empty());
        let id = match same {
            Some(id) => id,
            None if used => {
                let mut d = f.clone();
                if p.setup.fields.iter().any(|x| x.id == d.id) {
                    d.id = p.setup.new_field_id();
                }
                report.fields.push(d.label.clone());
                p.setup.fields.push(d.clone());
                d.id
            }
            None => continue,
        };
        ids.insert(f.id.clone(), id);
    }
    let (masters, master_nodes) = paste_masters(p, &src);
    let mut seqs = HashMap::new();
    for q in &mut src.sequences {
        let id = p.id();
        seqs.insert(q.id, id);
        q.id = id;
    }
    for s in &mut src.shots {
        s.id = p.id();
        s.num = None;
        s.seq = s.seq.and_then(|q| seqs.get(&q).copied());
        s.values = std::mem::take(&mut s.values).into_iter().filter_map(|(k, v)| Some((ids.get(&k)?.clone(), v))).collect();
        let map = p.refresh_ids_map(&mut s.items);
        for u in &mut s.masters {
            u.master = masters.get(&u.master).copied().unwrap_or(0);
            u.released = u.released.iter().filter_map(|(k, v)| Some((*master_nodes.get(k)?, *map.get(v)?))).collect();
        }
        s.masters.retain(|u| u.master != 0);
    }
    let at = if p.shots.iter().all(Shot::is_blank) {
        p.shots.clear();
        p.sequences.clear();
        0
    } else {
        at
    };
    report.shots = insert(p, src, at);
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export;

    fn sample(lang: Lang) -> Project {
        let mut p = Project::create(Setup::default(), Lang::FR, 4);
        p.shots[0].duree = "2,5".into();
        p.shots[0].set_value("action", "Elle dit « oui » ; \"puis\"\nsort, vite".into());
        p.shots[0].set_value("valeur", "Gros plan".into());
        p.shots[1].status = Status::Done;
        p.shots[2].num = Some("12bis".into());
        p.shots[2].status = Status::Approved;
        p.shots[3].duree = "1 min 5 s".into();
        let ids: Vec<u64> = p.shots.iter().map(|s| s.id).collect();
        p.make_sequence(&ids[0..2], "Cuisine");
        p.set_lang(lang);
        p
    }

    /// Ce qu'un CSV transporte d'un projet.
    fn essence(p: &Project) -> Vec<(String, f64, Status, Option<String>, Vec<(String, String)>)> {
        (0..p.shots.len())
            .map(|i| {
                let s = &p.shots[i];
                let values = s.values.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                (p.shot_number(i), s.seconds(), s.status, p.sequence_rank(i).map(|r| p.sequences[r].name.clone()), values)
            })
            .collect()
    }

    #[test]
    fn aller_et_retour() {
        for lang in [Lang::FR, Lang::EN] {
            for sep in [',', ';', '\t'] {
                let p = sample(lang);
                let t = parse_csv(&export::csv(&p, sep)).unwrap();
                let mut q = Project::create(Setup::new(lang), lang, 2);
                let r = apply_csv(&mut q, &t, 0);
                assert_eq!((r.shots.len(), r.fields.len()), (4, 0));
                assert_eq!(essence(&q), essence(&p), "{} {sep:?}", lang.code());
                assert!(q.shots[0].num.is_none());
                // Lieux et jours de tournage aussi.
                let mut p = p;
                let ids: Vec<u64> = p.shots.iter().map(|s| s.id).collect();
                p.shots[1].place = "Studio".into();
                let (a, b) = (p.add_day(""), p.add_day("Extérieurs"));
                p.schedule(&ids[..1], Some(a), None);
                p.schedule(&ids[2..], Some(b), None);
                let mut q = Project::create(Setup::new(lang), lang, 2);
                let r = apply_csv(&mut q, &parse_csv(&export::csv(&p, sep)).unwrap(), 0);
                assert_eq!((r.fields.len(), q.shots[1].place.as_str()), (0, "Studio"));
                assert_eq!(q.shots.iter().map(|s| q.day_of(s.id).map(|k| q.day_title(k, lang))).collect::<Vec<_>>(), p.shots.iter().map(|s| p.day_of(s.id).map(|k| p.day_title(k, lang))).collect::<Vec<_>>());
                assert_eq!(essence(&q), essence(&p));
            }
        }
        // Un CSV anglais dans un projet français : les champs d'origine se retrouvent.
        let t = parse_csv(&export::csv(&sample(Lang::EN), ',')).unwrap();
        let mut q = Project::create(Setup::default(), Lang::FR, 1);
        assert!(apply_csv(&mut q, &t, 0).fields.is_empty());
        assert_eq!(q.shots[1].status, Status::Done);
    }

    #[test]
    fn fichiers_varies() {
        // Windows-1252, sans BOM, colonnes inconnues et vides.
        let t = parse_csv(b"N\xb0;Dur\xe9e;Description;Lieu;;Vide\r\n1;3 s;Elle entre;Caf\xe9;x;\r\n;;;;;\r\n7;;;\x80;;").unwrap();
        assert_eq!((t.len(), t.fields.join(",")), (2, "Description,Lieu,Vide".into()));
        let mut p = Project::default();
        p.shots[0].duree = "9".into();
        let r = apply_csv(&mut p, &t, 1);
        assert_eq!(r.fields, ["Description", "Lieu"]);
        assert_eq!(p.shots.len(), 4);
        assert_eq!((p.shot_number(1), p.shot_number(2)), ("1".into(), "7".into()));
        assert_eq!((p.shots[1].value("lieu"), p.shots[2].value("lieu")), ("Café", "€"));
        // UTF-16 d'Excel.
        let wide: Vec<u8> = [0xff, 0xfe].into_iter().chain("Plan\tAction\nA\tMidi à la mer".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        let mut q = Project::default();
        apply_csv(&mut q, &parse_csv(&wide).unwrap(), 0);
        assert_eq!((q.shots.len(), q.shots[0].num.as_deref(), q.shots[0].value("action")), (1, Some("A"), "Midi à la mer"));
        for bad in [&b""[..], b"\xef\xbb\xbf", b"Plan;Action", b"bonjour\nx"] {
            assert!(parse_csv(bad).is_err(), "{bad:?}");
        }
        // Un champ nommé comme une colonne.
        let mut p = Project::create(Setup::default(), Lang::FR, 1);
        p.setup.fields.push(FieldDef { id: "champ1".into(), label: "Statut".into(), place: Place::Below, kind: FieldKind::Text, options: vec![], visible: true, lines: 1, spoken: None });
        p.shots[0].set_value("champ1", "Validé".into());
        p.shots[0].status = Status::Done;
        let mut q = Project { shots: vec![], ..p.clone() };
        apply_csv(&mut q, &parse_csv(&export::csv(&p, ';')).unwrap(), 0);
        assert_eq!((q.shots[0].value("champ1"), q.shots[0].status), ("Validé", Status::Done));
    }

    #[test]
    fn plans_d_un_autre_projet() {
        let mut a = sample(Lang::FR);
        a.setup.fields.push(FieldDef { id: "champ1".into(), label: "Lumière".into(), place: Place::Below, kind: FieldKind::Text, options: vec![], visible: true, lines: 1, spoken: None });
        a.shots[1].set_value("champ1", "Contre-jour".into());
        let mut img = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(8, 8, image::Rgb([1, 2, 3])).write_to(&mut img, image::ImageFormat::Png).unwrap();
        let mut from = Assets::default();
        let key = from.import(&img.into_inner()).unwrap();
        let body = crate::ImageBody { asset: key.clone(), w: 8.0, h: 8.0, m: kurbo::Affine::IDENTITY, crop: kurbo::Rect::new(0.0, 0.0, 8.0, 8.0) };
        let mut items = vec![crate::Node::new("I", crate::Kind::Image(body))];
        a.refresh_ids(&mut items);
        a.shots[1].items = items;
        let ids: Vec<u64> = a.shots.iter().map(|s| s.id).collect();

        let mut b = Project::create(Setup { ratio: Ratio::PRESETS[1], ..Setup::new(Lang::EN) }, Lang::EN, 2);
        b.setup.fields.push(FieldDef { id: "champ1".into(), label: "Props".into(), place: Place::Below, kind: FieldKind::Text, options: vec![], visible: true, lines: 1, spoken: None });
        b.shots[0].duree = "4".into();
        let mut assets = Assets::default();
        let clip = extract(&a, &ids[0..3]);
        let r = paste(&mut b, &mut assets, &clip, &from, 1);
        assert_eq!((r.shots.len(), r.fields.as_slice()), (3, &["Lumière".to_string()][..]));
        assert_eq!(b.shots.len(), 5);
        assert_eq!(b.shots[1].value("valeur"), "Close-up");
        assert_eq!((b.shots[2].value("champ1"), b.shots[2].value("champ2")), ("", "Contre-jour"));
        assert!(assets.get(&key).is_some());
        assert_eq!((b.sequences.len(), b.sequences[0].name.as_str()), (1, "Cuisine"));
        // Identifiants uniques.
        let mut all: Vec<u64> = b.shots.iter().map(|s| s.id).chain(b.sequences.iter().map(|s| s.id)).collect();
        for n in b.shots.iter().flat_map(|s| &s.items) {
            n.walk(&mut |n| all.push(n.id));
        }
        let n = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), n);
        // Collés au milieu d'une séquence, les plans la rejoignent.
        let mut c = sample(Lang::FR);
        paste(&mut c, &mut Assets::default(), &extract(&a, &ids[3..]), &from, 1);
        assert_eq!((c.sequences.len(), c.shots[1].seq), (1, c.shots[0].seq));
    }
}
