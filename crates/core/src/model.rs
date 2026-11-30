//! Projet, plans, champs et modèles de mise en page.

use crate::FRAME_W;
use crate::node::*;
use kurbo::{Rect, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FORMAT_VERSION: u32 = 1;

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
        let n = |v: f64| format!("{v:.2}").trim_end_matches('0').trim_end_matches('.').replace('.', ",");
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
}

/// Tout ce qu'un modèle de mise en page enregistre.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setup {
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
    }
}

impl Default for Setup {
    fn default() -> Self {
        use Place::*;
        Setup {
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

impl Setup {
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
        self.num.is_none() && self.duree.is_empty() && self.values.is_empty() && self.items.is_empty()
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
}

impl Default for Project {
    fn default() -> Self {
        Project::new(Setup::default())
    }
}

impl Project {
    pub fn new(setup: Setup) -> Self {
        let mut p = Project { format: FORMAT_VERSION, title: String::new(), setup, shots: Vec::new(), next_id: 1 };
        for _ in 0..p.setup.per_page.min(2) {
            p.add_shot(p.shots.len());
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
        self.shots.insert(at.min(self.shots.len()), Shot { id, ..Default::default() });
        id
    }
    pub fn duplicate_shot(&mut self, i: usize) -> Option<u64> {
        let mut s = self.shots.get(i)?.clone();
        s.id = self.id();
        s.num = None;
        self.refresh_ids(&mut s.items);
        let id = s.id;
        self.shots.insert(i + 1, s);
        Some(id)
    }
    /// Déplace un plan devant la position `to` (comptée avant le déplacement).
    pub fn move_shot(&mut self, from: usize, to: usize) {
        if from >= self.shots.len() {
            return;
        }
        let s = self.shots.remove(from);
        let to = if to > from { to - 1 } else { to };
        self.shots.insert(to.min(self.shots.len()), s);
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
        match &self.shots[i].num {
            Some(n) => n.clone(),
            None => (i + 1).to_string(),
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
        for n in self.shots.iter_mut().flat_map(|s| &mut s.items) {
            n.translate(d);
            n.walk_mut(&mut |n| fix_end_frame(n, v, new));
        }
    }

    pub fn apply_setup(&mut self, s: Setup) {
        self.set_ratio(s.ratio);
        self.setup = s;
    }

    /// Clés des images utilisées.
    pub fn used_assets(&self) -> Vec<String> {
        let mut v = Vec::new();
        for n in self.shots.iter().flat_map(|s| &s.items) {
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
            "h" => 3600.0,
            "ms" => 0.001,
            "min" | "mn" | "m" | "'" => 60.0,
            "" if last == 3600.0 => 60.0,
            "" | "s" | "sec" | "secs" | "seconde" | "secondes" | "\"" | "''" => 1.0,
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

pub fn format_duration(t: f64) -> String {
    let t = (t * 10.0).round() / 10.0;
    let num = |v: f64| format!("{v:.1}").trim_end_matches('0').trim_end_matches('.').replace('.', ",");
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
