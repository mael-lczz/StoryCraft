//! Projet, plans, champs et modèles de mise en page.

use crate::FRAME_W;
use crate::color::Rgba;
use crate::i18n::{self, Lang};
use crate::node::*;
use crate::{Floor, Master, MasterUse, Perspective};
use kurbo::{Rect, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 1 : V0.1. 2 : langue du projet et séquences. 3 : format de page, statuts, palette, opacité, couverture.
/// 4 : durées visées, voix, planning, et dans le fichier l'historique et les révisions.
/// 5 : gabarits, plans au sol et grilles de perspective.
pub const FORMAT_VERSION: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ratio {
    pub w: f64,
    pub h: f64,
}

impl Ratio {
    pub const PRESETS: [Ratio; 6] = [
        Ratio { w: 16.0, h: 9.0 },
        Ratio { w: 9.0, h: 16.0 },
        Ratio { w: 4.0, h: 3.0 },
        Ratio { w: 1.0, h: 1.0 },
        Ratio { w: 4.0, h: 5.0 },
        Ratio { w: 2.39, h: 1.0 },
    ];
    pub fn value(self) -> f64 {
        let v = self.w / self.h;
        if v.is_finite() && v > 0.0 { v.clamp(0.1, 10.0) } else { 16.0 / 9.0 }
    }
    pub fn label(self) -> String {
        let n = |v| trim_number(v, 2, i18n::ui());
        format!("{}:{}", n(self.w), n(self.h))
    }
    pub fn is_preset(self) -> bool {
        Self::PRESETS.contains(&self)
    }
    pub fn frame_h(self) -> f64 {
        FRAME_W / self.value()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    Portrait,
    Landscape,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageFormat {
    #[default]
    A4,
    A3,
    Letter,
    /// 16:9, à lire à l'écran.
    Screen,
}

impl PageFormat {
    pub const ALL: [PageFormat; 4] = [PageFormat::A4, PageFormat::A3, PageFormat::Letter, PageFormat::Screen];
    pub fn label(self) -> &'static str {
        match self {
            PageFormat::A4 => "A4",
            PageFormat::A3 => "A3",
            PageFormat::Letter => "US Letter",
            PageFormat::Screen => i18n::tr("Écran 16:9"),
        }
    }
}

/// Avancement d'un plan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Todo,
    Approved,
    Done,
}

impl Status {
    pub const ALL: [Status; 3] = [Status::Todo, Status::Approved, Status::Done];
    pub fn label(self, lang: Lang) -> &'static str {
        // Les clés sont statiques : sans traduction, la clé elle-même s'affiche.
        match self {
            Status::Todo => lang.tr("À faire"),
            Status::Approved => lang.tr("Validé"),
            Status::Done => lang.tr("Tourné"),
        }
    }
    pub fn color(self) -> Rgba {
        match self {
            Status::Todo => Rgba::rgb(0x8a, 0x93, 0xa3),
            Status::Approved => Rgba::rgb(0x2f, 0x80, 0xed),
            Status::Done => Rgba::rgb(0x1f, 0xa8, 0x5b),
        }
    }
    fn is_todo(&self) -> bool {
        *self == Status::Todo
    }
}

/// Couverture du PDF de présentation.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cover {
    pub subtitle: String,
    /// Client, équipe, date… une ligne par information.
    pub credits: String,
    /// Image du logo (clé d'`Assets`).
    pub logo: Option<String>,
}

impl Cover {
    fn is_default(&self) -> bool {
        *self == Cover::default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// Sous l'image.
    Below,
    /// Champ technique, à côté de l'image quand la place le permet.
    Technical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    Text,
    List,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldDef {
    pub id: String,
    pub label: String,
    pub place: Place,
    pub kind: FieldKind,
    #[serde(default)]
    pub options: Vec<String>,
    pub visible: bool,
    /// Lignes réservées dans la page.
    pub lines: u8,
    /// Texte lu à voix haute ; `None` : selon le champ d'origine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spoken: Option<bool>,
}

impl FieldDef {
    pub fn is_spoken(&self) -> bool {
        self.spoken.unwrap_or(matches!(self.id.as_str(), "voix" | "dialogue"))
    }
}

/// Tout ce qu'un modèle de mise en page enregistre.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setup {
    #[serde(default)]
    pub page: PageFormat,
    pub orientation: Orientation,
    pub ratio: Ratio,
    pub per_page: u8,
    pub fields: Vec<FieldDef>,
}

pub const PER_PAGE: [u8; 5] = [1, 2, 4, 6, 9];

fn field(id: &str, label: &str, place: Place, lines: u8, options: &[&str]) -> FieldDef {
    FieldDef {
        id: id.into(),
        label: label.into(),
        place,
        kind: if options.is_empty() { FieldKind::Text } else { FieldKind::List },
        options: options.iter().map(|s| s.to_string()).collect(),
        visible: true,
        lines,
        spoken: None,
    }
}

impl Default for Setup {
    fn default() -> Self {
        use Place::*;
        Setup {
            page: PageFormat::A4,
            orientation: Orientation::Portrait,
            ratio: Ratio::PRESETS[0],
            per_page: 2,
            fields: vec![
                field("action", "Action", Below, 2, &[]),
                field("texte", "Texte", Below, 1, &[]),
                field("voix", "Voix off", Below, 1, &[]),
                field("musique", "Musique", Below, 1, &[]),
                field("sfx", "SFX", Below, 1, &[]),
                field("transition", "Transition", Below, 1, &["Cut", "Fondu enchaîné", "Fondu au noir", "Volet", "Match cut", "J-cut", "L-cut"]),
                field(
                    "valeur",
                    "Valeur",
                    Technical,
                    1,
                    &[
                        "Très gros plan", "Gros plan", "Plan rapproché poitrine", "Plan rapproché taille", "Plan américain", "Plan moyen",
                        "Plan d'ensemble", "Plan général", "Insert",
                    ],
                ),
                field("hauteur", "Hauteur", Technical, 1, &["Hauteur des yeux", "Plongée", "Contre-plongée", "Zénithal", "Ras du sol", "Débullé"]),
                field(
                    "mouvement",
                    "Mouvement",
                    Technical,
                    1,
                    &[
                        "Fixe", "Panoramique G→D", "Panoramique D→G", "Tilt up", "Tilt down", "Travelling avant", "Travelling arrière",
                        "Travelling latéral", "Zoom avant", "Zoom arrière", "Caméra épaule",
                    ],
                ),
                field("focale", "Focale", Technical, 1, &["16 mm", "24 mm", "35 mm", "50 mm", "85 mm", "135 mm"]),
                field("raccord", "Raccord", Technical, 1, &["Regard", "Mouvement", "Axe", "Geste", "Son", "Objet"]),
            ],
        }
    }
}

/// Champs propres aux modèles par usage (clés françaises).
pub fn extra_fields() -> Vec<FieldDef> {
    use Place::*;
    vec![
        field("accroche", "Accroche", Below, 1, &[]),
        field("appel", "Appel à l'action", Below, 1, &[]),
        field("dialogue", "Dialogue", Below, 2, &[]),
        field("paroles", "Paroles", Below, 1, &[]),
        field("question", "Question", Below, 2, &[]),
        field("reponse", "Réponse", Below, 2, &[]),
        field("lieu", "Lieu", Technical, 1, &["Intérieur jour", "Intérieur nuit", "Extérieur jour", "Extérieur nuit", "Studio"]),
    ]
}

/// Les champs d'origine (clés françaises).
fn builtin_fields() -> &'static [FieldDef] {
    static F: std::sync::OnceLock<Vec<FieldDef>> = std::sync::OnceLock::new();
    F.get_or_init(|| Setup::default().fields.into_iter().chain(extra_fields()).collect())
}

impl Setup {
    /// Réglages d'origine, champs dans la langue `lang`.
    pub fn new(lang: Lang) -> Self {
        let mut s = Setup::default();
        s.translate(Lang::FR, lang);
        s
    }

    /// Traduit les libellés et suggestions d'origine ; ce que l'utilisateur a écrit ne change pas.
    pub fn translate(&mut self, from: Lang, to: Lang) {
        for d in &mut self.fields {
            let Some(base) = builtin_fields().iter().find(|b| b.id == d.id) else { continue };
            if d.label == from.tr(&base.label) {
                d.label = to.tr(&base.label).into();
            }
            for o in &mut d.options {
                if let Some(k) = base.options.iter().find(|k| from.tr(k) == *o) {
                    *o = to.tr(k).into();
                }
            }
        }
    }

    /// Nouvel identifiant de champ, unique.
    pub fn new_field_id(&self) -> String {
        (1..).map(|i| format!("champ{i}")).find(|id| self.fields.iter().all(|f| &f.id != id)).unwrap()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    pub id: u64,
    /// Numéro saisi ; `None` = numérotation automatique.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub num: Option<String>,
    #[serde(default)]
    pub duree: String,
    #[serde(default)]
    pub values: BTreeMap<String, String>,
    #[serde(default)]
    pub items: Vec<Node>,
    /// Séquence du plan. Les plans d'une séquence se suivent toujours (`fix_sequences`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seq: Option<u64>,
    #[serde(default, skip_serializing_if = "Status::is_todo")]
    pub status: Status,
    /// Lieu de tournage.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub place: String,
    /// Gabarits appliqués, du dessous vers le dessus.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub masters: Vec<MasterUse>,
    /// Grille de perspective, à l'écran seulement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persp: Option<Perspective>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sequence {
    pub id: u64,
    #[serde(default)]
    pub name: String,
    /// Durée visée, telle que saisie ; vide : aucune.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub target: String,
}

/// Jour de tournage et ses plans, dans l'ordre prévu.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Day {
    pub id: u64,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    #[serde(default)]
    pub shots: Vec<u64>,
}

/// Débit de voix d'origine, en mots par minute.
pub const VOICE_RATE: u32 = 150;

fn voice_rate() -> u32 {
    VOICE_RATE
}
fn is_voice_rate(v: &u32) -> bool {
    *v == VOICE_RATE
}

impl Shot {
    pub fn value(&self, field: &str) -> &str {
        self.values.get(field).map_or("", |s| s.as_str())
    }
    pub fn set_value(&mut self, field: &str, v: String) {
        if v.is_empty() {
            self.values.remove(field);
        } else {
            self.values.insert(field.into(), v);
        }
    }
    pub fn is_blank(&self) -> bool {
        self.num.is_none() && self.duree.is_empty() && self.values.is_empty() && self.items.is_empty() && self.masters.is_empty()
    }
    pub fn seconds(&self) -> f64 {
        parse_duration(&self.duree).unwrap_or(0.0)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub format: u32,
    pub title: String,
    pub setup: Setup,
    pub shots: Vec<Shot>,
    pub next_id: u64,
    /// Langue du contenu : pages, champs et durées.
    #[serde(default)]
    pub lang: Lang,
    /// Dans l'ordre des plans.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sequences: Vec<Sequence>,
    /// Numérote par séquence : 1A, 1B, 2A…
    #[serde(default = "yes")]
    pub seq_numbers: bool,
    /// Couleurs du projet, proposées à côté des couleurs de base.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub palette: Vec<Rgba>,
    #[serde(default, skip_serializing_if = "Cover::is_default")]
    pub cover: Cover,
    /// Durée visée, telle que saisie ; vide : aucune.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub target: String,
    /// Débit de la voix, en mots par minute.
    #[serde(default = "voice_rate", skip_serializing_if = "is_voice_rate")]
    pub voice_rate: u32,
    /// Plan de tournage.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub days: Vec<Day>,
    /// Gabarits du projet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub masters: Vec<Master>,
    /// Plans au sol.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub floors: Vec<Floor>,
}

fn yes() -> bool {
    true
}

impl Default for Project {
    fn default() -> Self {
        Project::new(Setup::default())
    }
}

impl Project {
    pub fn new(setup: Setup) -> Self {
        let n = setup.per_page.min(2) as usize;
        Self::create(setup, Lang::FR, n)
    }
    /// Projet de `shots` plans vides ; `lang` est la langue des champs de `setup`.
    pub fn create(setup: Setup, lang: Lang, shots: usize) -> Self {
        let mut p = Project {
            format: FORMAT_VERSION,
            title: String::new(),
            setup,
            shots: Vec::new(),
            next_id: 1,
            lang,
            sequences: Vec::new(),
            seq_numbers: true,
            palette: Vec::new(),
            cover: Cover::default(),
            target: String::new(),
            voice_rate: VOICE_RATE,
            days: Vec::new(),
            masters: Vec::new(),
            floors: Vec::new(),
        };
        for i in 0..shots {
            p.add_shot(i);
        }
        p
    }
    pub fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id - 1
    }
    pub fn frame_h(&self) -> f64 {
        self.setup.ratio.frame_h()
    }
    pub fn frame_rect(&self) -> Rect {
        Rect::new(0.0, 0.0, FRAME_W, self.frame_h())
    }
    pub fn add_shot(&mut self, at: usize) -> u64 {
        let id = self.id();
        let at = at.min(self.shots.len());
        // Un plan ajouté rejoint la séquence de celui qui le précède.
        let seq = self.shots.get(at.saturating_sub(1)).and_then(|s| s.seq);
        self.shots.insert(at, Shot { id, seq, ..Default::default() });
        id
    }
    pub fn duplicate_shot(&mut self, i: usize) -> Option<u64> {
        let mut s = self.shots.get(i)?.clone();
        s.id = self.id();
        (s.num, s.status) = (None, Status::Todo);
        let map = self.refresh_ids_map(&mut s.items);
        for u in &mut s.masters {
            u.released = u.released.iter().filter_map(|(k, v)| Some((*k, *map.get(v)?))).collect();
        }
        let id = s.id;
        self.shots.insert(i + 1, s);
        Some(id)
    }
    /// Déplace un plan devant la position `to` (comptée avant le déplacement).
    pub fn move_shot(&mut self, from: usize, to: usize) {
        if let Some(id) = self.shots.get(from).map(|s| s.id) {
            self.move_shots(&[id], to, None);
        }
    }
    /// Déplace des plans, dans leur ordre, devant la position `to` (comptée avant le déplacement).
    /// `hint` : séquence visée, quand la destination est la limite de deux séquences.
    pub fn move_shots(&mut self, ids: &[u64], to: usize, hint: Option<Option<u64>>) {
        let at = self.shots.iter().take(to).filter(|s| !ids.contains(&s.id)).count();
        let (mut block, mut rest): (Vec<Shot>, Vec<Shot>) = std::mem::take(&mut self.shots).into_iter().partition(|s| ids.contains(&s.id));
        let prev = at.checked_sub(1).and_then(|i| rest.get(i)).map(|s| s.seq);
        let next = rest.get(at).map(|s| s.seq);
        // Au milieu d'une séquence, on la rejoint forcément.
        let inside = prev == next && prev.flatten().is_some();
        let hint = hint.filter(|h| Some(*h) == prev || Some(*h) == next);
        let around = [prev, next];
        for s in &mut block {
            let whole = s.seq.is_some() && !rest.iter().any(|r| r.seq == s.seq);
            let keep = !inside && (whole || hint.is_none() && (s.seq.is_none() || around.contains(&Some(s.seq))));
            if !keep {
                s.seq = hint.or(prev).or(next).flatten();
            }
        }
        rest.splice(at..at, block);
        self.shots = rest;
    }

    // --- Séquences -------------------------------------------------------------------------------

    /// Remet d'accord plans et séquences : ordre des plans, séquences vides retirées, séquence coupée
    /// en deux par une autre dédoublée.
    pub fn fix_sequences(&mut self) {
        self.fix_days();
        if self.sequences.is_empty() && self.shots.iter().all(|s| s.seq.is_none()) {
            self.fix_floors(&[]);
            return;
        }
        // Séquences dédoublées : (d'origine, nouvelle).
        let mut splits = Vec::new();
        let mut old = std::mem::take(&mut self.sequences);
        let mut out: Vec<Sequence> = Vec::new();
        // Séquence d'origine du plan précédent, et celle qui la remplace.
        let mut run: Option<(u64, u64)> = None;
        for i in 0..self.shots.len() {
            let Some(s) = self.shots[i].seq else {
                run = None;
                continue;
            };
            if run.is_none_or(|r| r.0 != s) {
                let seq = if let Some(k) = old.iter().position(|q| q.id == s) {
                    Some(old.remove(k))
                } else {
                    let copy = out.iter().find(|q| q.id == s).map(|q| q.name.clone()).map(|name| Sequence { id: self.id(), name, target: String::new() });
                    splits.extend(copy.as_ref().map(|c| (s, c.id)));
                    copy
                };
                run = seq.map(|q| {
                    let id = q.id;
                    out.push(q);
                    (s, id)
                });
            }
            self.shots[i].seq = run.map(|r| r.1);
        }
        self.sequences = out;
        self.fix_floors(&splits);
    }
    /// Réunit des plans en une nouvelle séquence, à la place du premier.
    pub fn make_sequence(&mut self, ids: &[u64], name: &str) -> Option<u64> {
        let first = self.shots.iter().position(|s| ids.contains(&s.id))?;
        self.move_shots(ids, first, None);
        let id = self.id();
        self.sequences.push(Sequence { id, name: name.trim().into(), target: String::new() });
        for s in self.shots.iter_mut().filter(|s| ids.contains(&s.id)) {
            s.seq = Some(id);
        }
        self.fix_sequences();
        Some(id)
    }
    /// Place des plans dans une séquence, à sa suite, ou hors de toute séquence.
    pub fn assign_sequence(&mut self, ids: &[u64], seq: Option<u64>) {
        match seq {
            Some(q) => {
                let Some(last) = self.shots.iter().rposition(|s| s.seq == Some(q)) else { return };
                let ids: Vec<u64> = self.shots.iter().filter(|s| ids.contains(&s.id) && s.seq != Some(q)).map(|s| s.id).collect();
                // Un plan qui touche déjà la séquence ne bouge pas.
                let first = self.shots.iter().position(|s| s.seq == Some(q)).unwrap_or(0);
                let just_before = first >= ids.len() && self.shots[first - ids.len()..first].iter().all(|s| ids.contains(&s.id));
                if !just_before {
                    self.move_shots(&ids, last + 1, None);
                }
                self.shots.iter_mut().filter(|s| ids.contains(&s.id)).for_each(|s| s.seq = Some(q));
            }
            None => {
                for id in ids {
                    let Some(q) = self.shot(*id).and_then(|s| s.seq) else { continue };
                    let (Some(i), Some(first), Some(last)) =
                        (self.shot_index(*id), self.shots.iter().position(|s| s.seq == Some(q)), self.shots.iter().rposition(|s| s.seq == Some(q)))
                    else {
                        continue;
                    };
                    if i != first {
                        self.move_shots(&[*id], last + 1, None);
                    }
                    if let Some(s) = self.shot_mut(*id) {
                        s.seq = None;
                    }
                }
            }
        }
        self.fix_sequences();
    }
    /// Retire une séquence ; ses plans restent.
    pub fn dissolve_sequence(&mut self, id: u64) {
        self.shots.iter_mut().filter(|s| s.seq == Some(id)).for_each(|s| s.seq = None);
        self.fix_sequences();
    }
    pub fn sequence_mut(&mut self, id: u64) -> Option<&mut Sequence> {
        self.sequences.iter_mut().find(|s| s.id == id)
    }
    /// Rang (à partir de 0) de la séquence du plan `i`.
    pub fn sequence_rank(&self, i: usize) -> Option<usize> {
        let id = self.shots[i].seq?;
        self.sequences.iter().position(|s| s.id == id)
    }
    /// Le plan `i` ouvre-t-il une séquence ?
    pub fn opens_sequence(&self, i: usize) -> bool {
        self.shots[i].seq.is_some() && (i == 0 || self.shots[i - 1].seq != self.shots[i].seq)
    }
    pub fn sequence_seconds(&self, id: u64) -> f64 {
        self.shots.iter().filter(|s| s.seq == Some(id)).map(|s| s.seconds()).sum()
    }
    pub fn target_seconds(&self) -> Option<f64> {
        parse_duration(&self.target).filter(|d| *d > 0.0)
    }
    pub fn sequence_target(&self, id: u64) -> Option<f64> {
        self.sequences.iter().find(|s| s.id == id).and_then(|s| parse_duration(&s.target)).filter(|d| *d > 0.0)
    }
    /// « Séquence 1 : Cuisine ».
    pub fn sequence_title(&self, rank: usize, lang: Lang) -> String {
        let n = rank + 1;
        match self.sequences[rank].name.trim() {
            "" => lang.fill("Séquence {n}", &[("n", &n)]),
            name => lang.fill("Séquence {n} : {nom}", &[("n", &n), ("nom", &name)]),
        }
    }

    // --- Plan de tournage ------------------------------------------------------------------------

    /// Un plan n'est prévu qu'une fois, et les plans supprimés quittent le planning.
    fn fix_days(&mut self) {
        let mut left: std::collections::HashSet<u64> = if self.days.is_empty() { return } else { self.shots.iter().map(|s| s.id).collect() };
        for d in &mut self.days {
            d.shots.retain(|id| left.remove(id));
        }
    }
    pub fn add_day(&mut self, name: &str) -> u64 {
        let id = self.id();
        self.days.push(Day { id, name: name.trim().into(), ..Default::default() });
        id
    }
    pub fn day(&self, id: u64) -> Option<&Day> {
        self.days.iter().find(|d| d.id == id)
    }
    pub fn day_mut(&mut self, id: u64) -> Option<&mut Day> {
        self.days.iter_mut().find(|d| d.id == id)
    }
    pub fn day_of(&self, shot: u64) -> Option<usize> {
        self.days.iter().position(|d| d.shots.contains(&shot))
    }
    /// « Jour 2 », ou son nom.
    pub fn day_title(&self, k: usize, lang: Lang) -> String {
        match self.days[k].name.trim() {
            "" => lang.fill("Jour {n}", &[("n", &(k + 1))]),
            n => n.into(),
        }
    }
    pub fn day_seconds(&self, k: usize) -> f64 {
        self.days[k].shots.iter().filter_map(|id| self.shot(*id)).map(|s| s.seconds()).sum()
    }
    /// Plans prévus aucun jour, dans l'ordre de l'histoire.
    pub fn unplanned(&self) -> Vec<u64> {
        let on: std::collections::HashSet<u64> = self.days.iter().flat_map(|d| d.shots.iter().copied()).collect();
        self.shots.iter().map(|s| s.id).filter(|id| !on.contains(id)).collect()
    }
    /// Place des plans dans un jour, devant `before` (à la fin sinon), ou hors planning.
    pub fn schedule(&mut self, ids: &[u64], day: Option<u64>, before: Option<u64>) {
        let mut before = before;
        // Le repère qui bouge lui-même laisse sa place au plan suivant.
        if let Some(d) = day.and_then(|d| self.day(d)) {
            while let Some(b) = before.filter(|b| ids.contains(b)) {
                before = d.shots.iter().position(|s| *s == b).and_then(|i| d.shots.get(i + 1)).copied();
            }
        }
        let ids: Vec<u64> = ids.iter().copied().filter(|id| self.shot(*id).is_some()).collect();
        for d in &mut self.days {
            d.shots.retain(|s| !ids.contains(s));
        }
        if let Some(d) = day.and_then(|d| self.day_mut(d)) {
            let at = before.and_then(|b| d.shots.iter().position(|s| *s == b)).unwrap_or(d.shots.len());
            d.shots.splice(at..at, ids);
        }
        self.fix_days();
    }
    /// Plans regroupés par lieu de tournage, dans l'ordre d'apparition des lieux.
    pub fn by_place(&self, ids: &[u64]) -> Vec<(String, Vec<u64>)> {
        let mut out: Vec<(String, Vec<u64>)> = Vec::new();
        for id in ids {
            let Some(s) = self.shot(*id) else { continue };
            let place = s.place.trim();
            match out.iter_mut().find(|g| g.0 == place) {
                Some(g) => g.1.push(*id),
                None => out.push((place.into(), vec![*id])),
            }
        }
        out
    }
    /// Lieux déjà saisis, triés.
    pub fn places(&self) -> Vec<String> {
        let mut v: Vec<String> = self.shots.iter().map(|s| s.place.trim().to_string()).filter(|p| !p.is_empty()).collect();
        v.sort_by_key(|p| p.to_lowercase());
        v.dedup();
        v
    }

    // --- Langue ----------------------------------------------------------------------------------

    /// Change la langue du contenu : champs, suggestions et valeurs choisies parmi elles.
    pub fn set_lang(&mut self, to: Lang) {
        let from = std::mem::replace(&mut self.lang, to);
        if from == to {
            return;
        }
        self.setup.translate(from, to);
        for base in builtin_fields() {
            for s in &mut self.shots {
                if let Some(v) = s.values.get_mut(&base.id)
                    && let Some(k) = base.options.iter().find(|k| from.tr(k) == *v)
                {
                    *v = to.tr(k).into();
                }
            }
        }
    }

    pub fn shot_index(&self, id: u64) -> Option<usize> {
        self.shots.iter().position(|s| s.id == id)
    }
    pub fn shot(&self, id: u64) -> Option<&Shot> {
        self.shots.iter().find(|s| s.id == id)
    }
    pub fn shot_mut(&mut self, id: u64) -> Option<&mut Shot> {
        self.shots.iter_mut().find(|s| s.id == id)
    }
    pub fn refresh_ids(&mut self, nodes: &mut [Node]) {
        for n in nodes {
            n.walk_mut(&mut |n| n.id = self.id());
        }
    }
    pub fn shot_number(&self, i: usize) -> String {
        self.shots[i].num.clone().unwrap_or_else(|| self.auto_number(i))
    }
    /// Numéro automatique : le rang, ou « 2C » pour le troisième plan de la deuxième séquence.
    pub fn auto_number(&self, i: usize) -> String {
        if !self.seq_numbers || self.sequences.is_empty() {
            return (i + 1).to_string();
        }
        let seq = self.shots[i].seq;
        let k = self.shots[..i].iter().filter(|s| s.seq == seq).count();
        match self.sequence_rank(i) {
            Some(r) => format!("{}{}", r + 1, letters(k)),
            None => (k + 1).to_string(),
        }
    }
    pub fn total_seconds(&self) -> f64 {
        self.shots.iter().map(|s| s.seconds()).sum()
    }
    pub fn page_count(&self) -> usize {
        self.shots.len().div_ceil(self.setup.per_page.max(1) as usize).max(1)
    }

    /// Change le ratio : le contenu reste centré, les cadres de fin reprennent le ratio.
    pub fn set_ratio(&mut self, ratio: Ratio) {
        let old = self.frame_h();
        self.setup.ratio = ratio;
        let new = self.frame_h();
        let d = Vec2::new(0.0, (new - old) / 2.0);
        let v = ratio.value();
        let masters = self.masters.iter_mut().flat_map(|m| &mut m.items);
        for n in self.shots.iter_mut().flat_map(|s| &mut s.items).chain(masters) {
            n.translate(d);
            n.walk_mut(&mut |n| fix_end_frame(n, v, new));
        }
        for g in self.shots.iter_mut().filter_map(|s| s.persp.as_mut()) {
            g.points.iter_mut().for_each(|p| *p += d);
        }
    }

    pub fn apply_setup(&mut self, s: Setup) {
        self.set_ratio(s.ratio);
        self.setup = s;
    }

    /// Clés des images utilisées.
    pub fn used_assets(&self) -> Vec<String> {
        let mut v: Vec<String> = self.cover.logo.iter().cloned().collect();
        let others = self.masters.iter().flat_map(|m| &m.items).chain(self.floors.iter().flat_map(|f| &f.items));
        for n in self.shots.iter().flat_map(|s| &s.items).chain(others) {
            n.walk(&mut |n| {
                if let Kind::Image(i) = &n.kind {
                    v.push(i.asset.clone());
                }
            });
        }
        v.sort();
        v.dedup();
        v
    }
}

/// Remet un cadre de fin au ratio `v`, même centre, même largeur si elle tient dans la case.
pub fn fix_end_frame(n: &mut Node, v: f64, frame_h: f64) {
    if !n.end_frame {
        return;
    }
    let Some(o) = n.obb() else { return };
    let (w, h) = (o.rect.width(), o.rect.height());
    if w <= 0.0 || h <= 0.0 || (w / h / v - 1.0).abs() < 1e-9 {
        return;
    }
    let nw = w.min(FRAME_W).min(frame_h * v);
    let a = o.scale_about(0.5, 0.5, nw / w, nw / v / h);
    n.transform(a, RotChange::Keep, false);
}

/// Durée en secondes : « 3 », « 2,5 s », « 1:20 », « 1 min 5 s », « 500 ms ».
pub fn parse_duration(s: &str) -> Option<f64> {
    let s = s.trim().to_lowercase().replace(',', ".").replace(['’', '′'], "'").replace(['”', '″'], "\"");
    if s.is_empty() {
        return None;
    }
    if s.contains(':') {
        let mut t = 0.0;
        for p in s.split(':') {
            t = t * 60.0 + p.trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0)?;
        }
        return Some(t);
    }
    let (mut total, mut num, mut unit, mut any) = (0.0, String::new(), String::new(), false);
    // Unité du nombre précédent : « 1h30 » vaut 1 h 30 min.
    let mut last = 0.0;
    let mut flush = |num: &mut String, unit: &mut String| -> Option<()> {
        if num.is_empty() {
            return if unit.trim().is_empty() { Some(()) } else { None };
        }
        let v: f64 = num.parse().ok()?;
        let k = match unit.trim() {
            "h" | "hr" | "hrs" | "heure" | "heures" | "hour" | "hours" => 3600.0,
            "ms" => 0.001,
            "min" | "mins" | "mn" | "m" | "minute" | "minutes" | "'" => 60.0,
            "" if last == 3600.0 => 60.0,
            "" | "s" | "sec" | "secs" | "seconde" | "secondes" | "second" | "seconds" | "\"" | "''" => 1.0,
            _ => return None,
        };
        total += v * k;
        last = k;
        any = true;
        num.clear();
        unit.clear();
        Some(())
    };
    for c in s.chars() {
        if c.is_ascii_digit() || c == '.' {
            if !unit.trim().is_empty() {
                flush(&mut num, &mut unit)?;
            }
            num.push(c);
        } else {
            unit.push(c);
        }
    }
    flush(&mut num, &mut unit)?;
    any.then_some(total)
}

/// A, B… Z, AA, AB…
fn letters(mut k: usize) -> String {
    let mut out = String::new();
    loop {
        out.insert(0, (b'A' + (k % 26) as u8) as char);
        match (k / 26).checked_sub(1) {
            Some(n) => k = n,
            None => return out,
        }
    }
}

/// Nombre sans zéros inutiles, avec le séparateur décimal de la langue.
pub fn trim_number(v: f64, decimals: usize, lang: Lang) -> String {
    let s = format!("{v:.decimals$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s };
    s.replace('.', &lang.decimal().to_string())
}

pub fn format_duration(t: f64, lang: Lang) -> String {
    let t = (t * 10.0).round() / 10.0;
    let num = |v| trim_number(v, 1, lang);
    if t < 60.0 {
        return format!("{} s", num(t));
    }
    let m = (t / 60.0).floor();
    let s = t - m * 60.0;
    if m < 60.0 { format!("{m:.0} min {} s", num(s)) } else { format!("{:.0} h {:.0} min {} s", (m / 60.0).floor(), m % 60.0, num(s)) }
}

/// Durée telle qu'affichée sur la page : un nombre seul reçoit l'unité « s ».
pub fn display_duration(s: &str) -> String {
    let t = s.trim();
    if t.is_empty() {
        return String::new();
    }
    if t.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.') { format!("{t} s") } else { t.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(n: usize) -> Project {
        Project::create(Setup::default(), Lang::FR, n)
    }
    fn numbers(p: &Project) -> String {
        (0..p.shots.len()).map(|i| p.shot_number(i)).collect::<Vec<_>>().join(" ")
    }
    fn ids(p: &Project) -> Vec<u64> {
        p.shots.iter().map(|s| s.id).collect()
    }
    /// Chaque séquence est d'un seul tenant, dans l'ordre, et non vide.
    fn check(p: &Project) {
        let mut seen: Vec<u64> = p.shots.iter().filter_map(|s| s.seq).collect();
        seen.dedup();
        assert_eq!(seen, p.sequences.iter().map(|s| s.id).collect::<Vec<_>>());
    }

    #[test]
    fn champs_traduits() {
        for l in Lang::all().filter(|l| *l != Lang::FR) {
            for f in builtin_fields() {
                for k in std::iter::once(&f.label).chain(&f.options).filter(|k| !k.ends_with(" mm")) {
                    assert!(l.find(k).is_some(), "{} : {k}", l.code());
                }
                // Deux suggestions confondues ne se retrouveraient plus en changeant de langue.
                let mut names: Vec<&str> = f.options.iter().map(|o| l.tr(o)).collect();
                names.sort();
                names.dedup();
                assert_eq!(names.len(), f.options.len(), "{} : {}", l.code(), f.label);
            }
        }
    }

    #[test]
    fn changer_de_langue() {
        let mut p = project(2);
        p.shots[0].set_value("valeur", "Gros plan".into());
        p.shots[0].set_value("action", "Gros plan".into());
        p.shots[1].set_value("valeur", "Plan ceinture".into());
        p.setup.fields[0].label = "Description".into();
        p.setup.fields[6].options.push("Plan ceinture".into());
        let before = p.clone();
        p.set_lang(Lang::EN);
        assert_eq!((p.setup.fields[0].label.as_str(), p.setup.fields[1].label.as_str()), ("Description", "Text"));
        assert_eq!((p.shots[0].value("valeur"), p.shots[0].value("action")), ("Close-up", "Gros plan"));
        assert_eq!(p.shots[1].value("valeur"), "Plan ceinture");
        assert_eq!(p.setup.fields[6].options.last().unwrap(), "Plan ceinture");
        p.set_lang(Lang::FR);
        assert_eq!(p, before, "aller et retour");
    }

    #[test]
    fn sequences() {
        let mut p = project(6);
        let id = ids(&p);
        assert_eq!(numbers(&p), "1 2 3 4 5 6");
        let a = p.make_sequence(&id[0..2], "Cuisine").unwrap();
        let b = p.make_sequence(&id[2..5], "").unwrap();
        check(&p);
        assert_eq!(numbers(&p), "1A 1B 2A 2B 2C 1");
        assert_eq!((p.sequence_title(0, Lang::FR), p.sequence_title(1, Lang::EN)), ("Séquence 1 : Cuisine".into(), "Sequence 2".into()));
        p.shots[0].duree = "2".into();
        p.shots[1].duree = "3,5".into();
        assert_eq!(p.sequence_seconds(a), 5.5);
        p.seq_numbers = false;
        assert_eq!(numbers(&p), "1 2 3 4 5 6");
        p.seq_numbers = true;
        // Un plan ajouté ou dupliqué reste dans la séquence.
        let n = p.add_shot(2);
        assert_eq!(p.shot(n).unwrap().seq, Some(a));
        p.shots.remove(2);
        // Au milieu d'une autre séquence, un plan la rejoint.
        p.move_shots(&[id[0]], 4, None);
        p.fix_sequences();
        check(&p);
        assert_eq!(p.shot(id[0]).unwrap().seq, Some(b));
        assert_eq!(numbers(&p), "1A 2A 2B 2C 2D 1");
        // À la limite, la destination tranche.
        p.move_shots(&[id[0]], 1, Some(Some(a)));
        p.fix_sequences();
        assert_eq!(ids(&p), id[1..2].iter().chain(&id[0..1]).chain(&id[2..]).copied().collect::<Vec<_>>());
        assert_eq!(numbers(&p), "1A 1B 2A 2B 2C 1");
        // Une séquence entière se déplace sans se dissoudre.
        p.move_shots(&[id[1], id[0]], 5, Some(None));
        p.fix_sequences();
        check(&p);
        assert_eq!(p.sequences.iter().map(|s| s.id).collect::<Vec<_>>(), [b, a]);
        assert_eq!(numbers(&p), "1A 1B 1C 2A 2B 1");
        // Découper le milieu d'une séquence : la suite garde son nom.
        p.sequence_mut(b).unwrap().name = "Rue".into();
        p.make_sequence(&[id[3]], "Voiture");
        check(&p);
        assert_eq!(p.sequences.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Rue", "Voiture", "Rue", "Cuisine"]);
        // Sortir un plan du milieu ne coupe pas la séquence.
        let mut q = project(4);
        let k = ids(&q);
        let s = q.make_sequence(&k[0..3], "S").unwrap();
        q.assign_sequence(&[k[1]], None);
        check(&q);
        assert_eq!((q.sequences.len(), q.shot(k[1]).unwrap().seq), (1, None));
        assert_eq!(ids(&q), [k[0], k[2], k[1], k[3]]);
        // Rejoindre par le début ne déplace pas le plan qui touche la séquence.
        q.assign_sequence(&[k[3]], Some(s));
        check(&q);
        assert_eq!(ids(&q), [k[0], k[2], k[3], k[1]]);
        q.dissolve_sequence(s);
        assert!(q.sequences.is_empty() && q.shots.iter().all(|s| s.seq.is_none()));
        assert_eq!(numbers(&q), "1 2 3 4");
        // Lettres au-delà de Z.
        assert_eq!([0, 25, 26, 51, 52, 702].map(letters), ["A", "Z", "AA", "AZ", "BA", "AAA"]);
    }

    /// Des déplacements au hasard gardent tous les plans et des séquences d'un seul tenant.
    #[test]
    fn sequences_au_hasard() {
        let mut seed = 7u64;
        let mut rnd = move |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        let mut p = project(12);
        for _ in 0..3000 {
            let n = p.shots.len();
            let some: Vec<u64> = (0..1 + rnd(4)).map(|_| p.shots[rnd(n)].id).collect();
            let hint = [None, Some(p.shots[rnd(n)].seq)][rnd(2)];
            match rnd(6) {
                0..3 => p.move_shots(&some, rnd(n + 1), hint),
                3 => drop(p.make_sequence(&some, "x")),
                4 => p.assign_sequence(&some, p.shots[rnd(n)].seq),
                _ => p.shots[rnd(n)].seq = Some(rnd(40) as u64),
            }
            p.fix_sequences();
            check(&p);
            let mut all = ids(&p);
            all.sort();
            all.dedup();
            assert_eq!(all.len(), 12);
        }
    }

    #[test]
    fn planning() {
        let mut p = project(5);
        let id = ids(&p);
        let (a, b) = (p.add_day(""), p.add_day("Extérieurs"));
        p.schedule(&id[..3], Some(a), None);
        assert_eq!((p.day_title(0, Lang::FR), p.day_title(1, Lang::FR)), ("Jour 1".into(), "Extérieurs".into()));
        assert_eq!(p.unplanned(), &id[3..]);
        p.schedule(&[id[4]], Some(a), Some(id[1]));
        assert_eq!(p.days[0].shots, [id[0], id[4], id[1], id[2]]);
        // Devant un plan qui bouge lui-même.
        p.schedule(&[id[4], id[1]], Some(a), Some(id[4]));
        assert_eq!(p.days[0].shots, [id[0], id[4], id[1], id[2]]);
        p.schedule(&[id[0]], Some(b), None);
        assert_eq!((p.days[0].shots.len(), p.days[1].shots.clone(), p.day_of(id[0])), (3, vec![id[0]], Some(1)));
        p.schedule(&[id[0]], None, None);
        assert_eq!(p.unplanned(), [id[0], id[3]]);
        // L'ordre de l'histoire et les numéros ne changent pas ; un plan supprimé quitte le planning.
        assert_eq!((ids(&p), numbers(&p)), (id.clone(), "1 2 3 4 5".into()));
        p.shots.retain(|s| s.id != id[1]);
        p.fix_sequences();
        assert_eq!(p.days[0].shots, [id[4], id[2]]);
        // Les copies ne sont pas prévues, mais gardent leur lieu.
        p.shots[1].place = "Studio".into();
        p.duplicate_shot(1);
        assert_eq!((p.shots[2].place.as_str(), p.day_of(p.shots[2].id)), ("Studio", None));
        p.shot_mut(id[4]).unwrap().place = "Parc".into();
        p.shots[0].place = "Parc".into();
        let groups = p.by_place(&[id[4], id[2], id[0]]);
        assert_eq!(groups, [("Parc".to_string(), vec![id[4], id[0]]), ("Studio".to_string(), vec![id[2]])]);
        assert_eq!(p.places(), ["Parc", "Studio"]);
    }
}
