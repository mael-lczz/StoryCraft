//! Les outils : définitions et exécution sur un `Host`.

use crate::host::Host;
use kurbo::{Affine, Point, Rect, Vec2};
use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use storycraft_core::scene::{Op, Scene};
use storycraft_core::*;
use storycraft_core::{page, paint, presets, raster, store};

#[derive(Clone, Debug)]
pub enum Content {
    Json(Value),
    Png(Vec<u8>),
}

pub type Reply = Vec<Content>;
type Res<T> = Result<T, String>;

const NO_PROJECT: &str = "Aucun projet ouvert : utilise new_project ou open_project.";
/// Bornes des coordonnées et des tailles reçues.
const FAR: f64 = 20_000.0;

// --- Définitions ---------------------------------------------------------------------------------

/// Effet de l'outil, annoncé à l'agent.
#[derive(Clone, Copy, PartialEq)]
enum Effect {
    Read,
    Edit,
    Destroy,
}

fn tool(name: &str, title: &str, effect: Effect, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "title": title,
        "description": description,
        "inputSchema": {"type": "object", "properties": properties, "required": required, "additionalProperties": false},
        "annotations": {
            "title": title,
            "readOnlyHint": effect == Effect::Read,
            "destructiveHint": effect == Effect::Destroy,
            "openWorldHint": false,
        },
    })
}

fn merge(mut a: Value, b: &Value) -> Value {
    if let (Some(a), Some(b)) = (a.as_object_mut(), b.as_object()) {
        a.extend(b.clone());
    }
    a
}

pub fn definitions() -> Value {
    use Effect::*;
    let s = |d: &str| json!({"type": "string", "description": d});
    let n = |d: &str| json!({"type": "number", "description": d});
    let int = |d: &str| json!({"type": "integer", "description": d});
    let b = |d: &str| json!({"type": "boolean", "description": d});
    let shot_id = int("Identifiant du plan (shot_id de get_project).");
    let shot = json!({
        "number": s("Numéro affiché. Absent ou vide : numérotation automatique."),
        "duration": s("Durée : « 3 », « 2,5 s », « 1:20 », « 1 min 5 s »."),
        "values": {"type": "object", "description": "Champs du plan, par identifiant ou libellé (action, texte, voix, musique, sfx, transition, valeur, hauteur, mouvement, focale, raccord, ou ceux de get_project). Une valeur vide efface le champ.", "additionalProperties": {"type": "string"}},
    });
    let setup = json!({
        "title": s("Titre du projet, en tête de chaque page."),
        "template": s("Nom d'un modèle (voir list_templates) ; les autres réglages s'appliquent par-dessus."),
        "orientation": {"type": "string", "enum": ["portrait", "landscape"]},
        "ratio": s("Ratio de l'image : « 16:9 », « 9:16 », « 4:3 », « 1:1 », « 4:5 », « 2.39:1 » ou autre « largeur:hauteur »."),
        "per_page": {"type": "integer", "enum": PER_PAGE, "description": "Cases par page."},
    });
    let style = json!({
        "stroke": s("Couleur du trait, « #rrggbb », « #rrggbbaa » ou « none »."),
        "fill": s("Couleur de fond (ou du texte), « #rrggbb », « #rrggbbaa » ou « none »."),
        "width": n("Épaisseur du trait (7 par défaut)."),
        "dash": {"type": "array", "items": {"type": "number"}, "description": "[tiret, espace], ou [] pour un trait plein."},
        "arrow_start": b("Pointe de flèche au début."),
        "arrow_end": b("Pointe de flèche à la fin."),
    });
    let item = merge(
        json!({
            "type": {"type": "string", "enum": ["preset", "rect", "ellipse", "polygon", "line", "path", "text", "image"]},
            "name": s("Nom du calque."),
            "x": n("rect, ellipse, polygon, image : bord gauche. preset : centre. line : départ. text : bord gauche, milieu ou bord droit selon align."),
            "y": n("rect, ellipse, polygon, image, text : bord haut. preset : centre. line : départ."),
            "w": n("Largeur. preset : largeur maximale."),
            "h": n("Hauteur. preset : hauteur maximale."),
            "x2": n("line : arrivée."),
            "y2": n("line : arrivée."),
            "sides": int("polygon : nombre de côtés (6 par défaut)."),
            "radius": n("rect : rayon des coins."),
            "points": {"type": "array", "items": {"type": "array", "items": {"type": "number"}}, "description": "path : [[x, y], …], ligne brisée."},
            "closed": b("path avec points : ferme le tracé."),
            "d": s("path : données de chemin SVG, dans le repère de la case."),
            "text": s("text : contenu, plusieurs lignes possibles."),
            "size": n("text : corps (60 par défaut)."),
            "bold": b("text : gras."),
            "align": {"type": "string", "enum": ["left", "center", "right"]},
            "preset": s("preset : nom exact donné par list_presets."),
            "rotate": n("Rotation en degrés, sens horaire, autour du centre."),
            "flip": {"type": "string", "enum": ["h", "v"], "description": "Miroir horizontal ou vertical."},
            "path": s("image : chemin absolu du fichier (PNG, JPEG, WebP, GIF, BMP, TIFF)."),
            "data": s("image : contenu du fichier en base64, à la place de path."),
            "fit": {"type": "string", "enum": ["cover", "contain"], "description": "image : couvre (défaut) ou tient dans la case, ou dans x, y, w, h s'ils sont donnés."},
            "behind": b("Place l'objet derrière les autres (par défaut pour une image sans x, y, w, h)."),
        }),
        &style,
    );
    let change = merge(
        json!({
            "id": int("Identifiant de l'objet (get_shot ou draw)."),
            "name": s("Nom du calque."),
            "dx": n("Déplacement horizontal."),
            "dy": n("Déplacement vertical."),
            "center": {"type": "array", "items": {"type": "number"}, "description": "[x, y] : nouveau centre."},
            "scale": n("Facteur d'échelle autour du centre."),
            "rotate": n("Rotation en degrés, sens horaire, autour du centre."),
            "flip": {"type": "string", "enum": ["h", "v"]},
            "text": s("Nouveau texte (objet text)."),
            "size": n("Corps (objet text)."),
            "bold": b("Gras (objet text)."),
            "visible": b("Affiché ou masqué."),
            "locked": b("Verrouillé. Un objet verrouillé ne se modifie qu'avec locked: false."),
            "order": {"type": "string", "enum": ["front", "back"], "description": "Premier plan ou arrière-plan."},
        }),
        &style,
    );
    let list = |props: Value, required: &[&str], d: &str| json!({"type": "array", "description": d, "items": {"type": "object", "properties": props, "required": required, "additionalProperties": false}});
    let field = json!({
        "id": s("Champ existant à modifier (identifiant ou libellé). Absent : nouveau champ."),
        "label": s("Libellé affiché."),
        "visible": b("Affiché sur la page."),
        "place": {"type": "string", "enum": ["below", "technical"], "description": "Sous l'image, ou bloc technique à côté."},
        "lines": int("Lignes réservées, de 1 à 8."),
        "options": {"type": "array", "items": {"type": "string"}, "description": "Suggestions ; [] pour du texte libre."},
        "position": int("Rang du champ, à partir de 0."),
        "remove": b("Supprime le champ et ses valeurs dans tous les plans."),
    });
    let file = |ext: &str| s(&format!("Chemin absolu (ou ~/…) du fichier .{ext}."));
    let overwrite = b("Remplace un fichier existant. À ne mettre que si l'utilisateur le demande.");
    json!([
        tool("get_project", "Lire le projet", Read, "État du projet ouvert : réglages, champs, plans (shot_id, numéro, durée, valeurs), textes qui débordent. À appeler en premier.", json!({}), &[]),
        tool("get_shot", "Lire un plan", Read, "Détail d'un plan et de ses objets dessinés (id, type, position, style).", json!({"shot_id": shot_id}), &["shot_id"]),
        tool("list_templates", "Lister les modèles", Read, "Modèles de mise en page disponibles.", json!({}), &[]),
        tool("list_presets", "Chercher un preset", Read, "Cherche dans la bibliothèque d'objets prêts à poser (personnages, flèches, cadres, décor, presets de l'utilisateur) et donne leurs noms et tailles.", json!({
            "query": s("Mots cherchés, en français : « femme assise profil », « fleche courbe rouge », « maison »."),
            "category": {"type": "string", "enum": [presets::CATEGORIES[0], presets::CATEGORIES[1], presets::CATEGORIES[2], presets::CATEGORIES[3], USER_CATEGORY]},
        }), &[]),
        tool("render", "Voir le rendu", Read, "Image PNG d'un plan (shot_id) ou d'une page (page, à partir de 1).", json!({"shot_id": shot_id, "page": int("Numéro de page, à partir de 1."), "width": int("Largeur en pixels (1000 par défaut, 2000 au plus).")}), &[]),
        tool("new_project", "Nouveau projet", Edit, "Crée un projet et l'affiche. Refusé si le projet ouvert a des modifications jamais enregistrées.", merge(setup.clone(), &json!({"shots": list(shot.clone(), &[], "Plans du projet, dans l'ordre.")})), &[]),
        tool("open_project", "Ouvrir un projet", Edit, "Ouvre un fichier .storycraft. Refusé si le projet ouvert a des modifications jamais enregistrées.", json!({"path": file("storycraft")}), &["path"]),
        tool("save_project", "Enregistrer", Edit, "Enregistre le projet, dans son fichier si path est absent.", json!({"path": file("storycraft"), "overwrite": overwrite}), &[]),
        tool("export_pdf", "Exporter en PDF", Edit, "Exporte toutes les pages en PDF vectoriel.", json!({"path": file("pdf"), "overwrite": overwrite}), &["path"]),
        tool("set_layout", "Régler la mise en page", Edit, "Change le titre, le modèle, l'orientation, le ratio ou le nombre de cases par page. Un modèle remplace aussi la liste des champs.", setup, &[]),
        tool("set_fields", "Régler les champs", Destroy, "Affiche, masque, renomme, déplace, ajoute ou supprime des champs.", json!({"fields": list(field, &[], "Changements, appliqués dans l'ordre.")}), &["fields"]),
        tool("add_shots", "Ajouter des plans", Edit, "Ajoute des plans, en une fois. Les plans vierges d'un projet encore vide sont remplacés.", json!({"shots": list(shot.clone(), &[], "Plans, dans l'ordre."), "position": int("Rang du premier plan ajouté, à partir de 0 ; à la fin si absent.")}), &["shots"]),
        tool("update_shots", "Modifier des plans", Edit, "Change le numéro, la durée ou des champs de plans. Ce qui est absent ne change pas.", json!({"shots": list(merge(json!({"shot_id": shot_id}), &shot), &["shot_id"], "Plans à modifier.")}), &["shots"]),
        tool("move_shot", "Déplacer un plan", Edit, "Déplace un plan dans l'ordre du storyboard.", json!({"shot_id": shot_id, "position": int("Nouveau rang, à partir de 0.")}), &["shot_id", "position"]),
        tool("duplicate_shot", "Dupliquer un plan", Edit, "Copie un plan, dessin compris, juste après lui.", json!({"shot_id": shot_id}), &["shot_id"]),
        tool("delete_shots", "Supprimer des plans", Destroy, "Supprime des plans et leurs dessins.", json!({"shot_ids": {"type": "array", "items": {"type": "integer"}}}), &["shot_ids"]),
        tool("draw", "Dessiner", Edit, "Ajoute des objets dans la case d'un plan, du fond vers l'avant, et donne leurs id. x de 0 à 1600, y de 0 à frame_height. Les couleurs habituelles sont l'encre #161616 et le blanc.", json!({"shot_id": shot_id, "items": list(item, &["type"], "Objets.")}), &["shot_id", "items"]),
        tool("update_items", "Modifier des objets", Edit, "Déplace, transforme ou change le style d'objets dessinés.", json!({"shot_id": shot_id, "items": list(change, &["id"], "Changements.")}), &["shot_id", "items"]),
        tool("delete_items", "Supprimer des objets", Destroy, "Supprime des objets dessinés, ou tous ceux du plan avec all.", json!({"shot_id": shot_id, "ids": {"type": "array", "items": {"type": "integer"}}, "all": b("Vide la case (objets verrouillés compris).")}), &["shot_id"]),
        tool("undo", "Annuler", Edit, "Annule la dernière modification faite par ces outils, si l'utilisateur n'a rien changé depuis.", json!({}), &[]),
    ])
}

// --- Arguments -----------------------------------------------------------------------------------

fn parse<T: DeserializeOwned>(v: &Value) -> Res<T> {
    T::deserialize(v).map_err(|e| format!("Arguments invalides : {e}"))
}

/// Texte, ou nombre écrit sans guillemets.
fn text_of(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Null => Some(String::new()),
        _ => None,
    }
}

fn loose<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    let v = Value::deserialize(d)?;
    text_of(&v).map(Some).ok_or_else(|| serde::de::Error::custom("texte attendu"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShotRef {
    shot_id: u64,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct ShotArgs {
    shot_id: Option<u64>,
    #[serde(deserialize_with = "loose")]
    number: Option<String>,
    #[serde(deserialize_with = "loose")]
    duration: Option<String>,
    values: Map<String, Value>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct SetupArgs {
    title: Option<String>,
    template: Option<String>,
    orientation: Option<Orientation>,
    ratio: Option<String>,
    per_page: Option<u8>,
    shots: Vec<ShotArgs>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileArgs {
    path: Option<String>,
    #[serde(default)]
    overwrite: bool,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct FieldArgs {
    id: Option<String>,
    label: Option<String>,
    visible: Option<bool>,
    place: Option<Place>,
    lines: Option<u8>,
    options: Option<Vec<String>>,
    position: Option<usize>,
    remove: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct StyleArgs {
    stroke: Option<String>,
    fill: Option<String>,
    width: Option<f64>,
    dash: Option<Vec<f64>>,
    arrow_start: Option<bool>,
    arrow_end: Option<bool>,
}

// `flatten` interdit `deny_unknown_fields` : `known` vérifie les noms.
#[derive(Default, Deserialize)]
#[serde(default)]
struct ItemArgs {
    #[serde(rename = "type")]
    kind: String,
    name: Option<String>,
    x: Option<f64>,
    y: Option<f64>,
    w: Option<f64>,
    h: Option<f64>,
    x2: Option<f64>,
    y2: Option<f64>,
    sides: Option<usize>,
    radius: Option<f64>,
    points: Vec<[f64; 2]>,
    closed: bool,
    d: Option<String>,
    #[serde(deserialize_with = "loose")]
    text: Option<String>,
    size: Option<f64>,
    bold: bool,
    align: TextAlign,
    preset: Option<String>,
    rotate: Option<f64>,
    flip: Option<String>,
    path: Option<String>,
    data: Option<String>,
    fit: Option<String>,
    behind: Option<bool>,
    #[serde(flatten)]
    style: StyleArgs,
}

#[derive(Deserialize)]
struct ChangeArgs {
    id: u64,
    name: Option<String>,
    dx: Option<f64>,
    dy: Option<f64>,
    center: Option<[f64; 2]>,
    scale: Option<f64>,
    rotate: Option<f64>,
    flip: Option<String>,
    #[serde(default, deserialize_with = "loose")]
    text: Option<String>,
    size: Option<f64>,
    bold: Option<bool>,
    visible: Option<bool>,
    locked: Option<bool>,
    order: Option<String>,
    #[serde(flatten)]
    style: StyleArgs,
}

/// Refuse les noms absents du schéma de l'outil : une faute de frappe ne passe pas inaperçue.
fn known(tool: &str, items: &[Value]) -> Res<()> {
    let defs = definitions();
    let props = defs.as_array().and_then(|d| d.iter().find(|t| t["name"] == tool)).map(|t| t["inputSchema"]["properties"]["items"]["items"]["properties"].clone());
    let props = props.unwrap_or_default();
    for k in items.iter().filter_map(Value::as_object).flat_map(Map::keys) {
        if props.get(k).is_none() {
            let names: Vec<&String> = props.as_object().map(|o| o.keys().collect()).unwrap_or_default();
            return Err(format!("Arguments invalides : « {k} » inconnu. Possibles : {names:?}"));
        }
    }
    Ok(())
}

fn num(v: f64) -> f64 {
    v.clamp(-FAR, FAR)
}

fn color(s: &str) -> Res<Option<Rgba>> {
    if s == "none" {
        return Ok(None);
    }
    Rgba::parse(s).map(Some).ok_or_else(|| format!("Couleur invalide : « {s} » (attendu : #rrggbb, #rrggbbaa ou none)."))
}

fn expand(path: &str, ext: &str) -> Res<PathBuf> {
    let p = match path.strip_prefix("~/") {
        Some(rest) => dirs::home_dir().ok_or("dossier personnel introuvable")?.join(rest),
        None => PathBuf::from(path),
    };
    if !p.is_absolute() {
        return Err(format!("Chemin absolu attendu : « {path} »."));
    }
    let right = ext.is_empty() || p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext));
    Ok(if right { p } else { PathBuf::from(format!("{}.{ext}", p.display())) })
}

fn ratio(s: &str) -> Res<Ratio> {
    let bad = || format!("Ratio invalide : « {s} » (attendu : « 16:9 »).");
    let (w, h) = s.split_once([':', '/']).ok_or_else(bad)?;
    let n = |t: &str| t.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0);
    let r = Ratio { w: n(w).ok_or_else(bad)?, h: n(h).ok_or_else(bad)? };
    if (0.1..=10.0).contains(&(r.w / r.h)) { Ok(r) } else { Err(bad()) }
}

fn templates() -> Vec<store::Template> {
    let mut v = store::builtin_templates();
    v.extend(store::templates().into_iter().map(|t| t.1));
    v
}

/// Minuscules sans accents, espaces ordinaires.
fn fold(s: &str) -> String {
    presets::fold(s).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn find_field(setup: &Setup, key: &str) -> Res<String> {
    let k = fold(key);
    let by = |f: &&FieldDef| f.id == key || fold(&f.label) == k;
    setup.fields.iter().find(by).map(|f| f.id.clone()).ok_or_else(|| {
        let names: Vec<String> = setup.fields.iter().map(|f| format!("{} ({})", f.id, f.label)).collect();
        format!("Champ inconnu : « {key} ». Champs du projet : {}.", names.join(", "))
    })
}

fn find_shot(p: &Project, id: u64) -> Res<usize> {
    p.shot_index(id).ok_or_else(|| format!("Plan introuvable : shot_id {id}. Les identifiants sont dans get_project."))
}

fn fill_shot(p: &mut Project, i: usize, a: &ShotArgs) -> Res<()> {
    if let Some(n) = &a.number {
        p.shots[i].num = Some(n.trim().to_string()).filter(|n| !n.is_empty());
    }
    if let Some(d) = &a.duration {
        if !d.trim().is_empty() && parse_duration(d).is_none() {
            return Err(format!("Durée illisible : « {d} »."));
        }
        p.shots[i].duree = d.trim().into();
    }
    for (k, v) in &a.values {
        let id = find_field(&p.setup, k)?;
        let v = text_of(v).ok_or_else(|| format!("Texte attendu pour le champ « {k} »."))?;
        p.shots[i].set_value(&id, v);
    }
    Ok(())
}

fn apply_setup(p: &mut Project, a: &SetupArgs) -> Res<()> {
    if let Some(name) = &a.template {
        let list = templates();
        let t = list.iter().find(|t| fold(&t.name) == fold(name)).ok_or_else(|| {
            let names: Vec<&str> = list.iter().map(|t| t.name.as_str()).collect();
            format!("Modèle inconnu : « {name} ». Modèles : {}.", names.join(" ; "))
        })?;
        p.apply_setup(t.setup.clone());
    }
    if let Some(r) = &a.ratio {
        p.set_ratio(ratio(r)?);
    }
    if let Some(n) = a.per_page {
        if !PER_PAGE.contains(&n) {
            return Err(format!("per_page doit valoir {PER_PAGE:?}."));
        }
        p.setup.per_page = n;
    }
    if let Some(o) = a.orientation {
        p.setup.orientation = o;
    }
    if let Some(t) = &a.title {
        p.title = t.trim().into();
    }
    Ok(())
}

// --- Descriptions --------------------------------------------------------------------------------

fn round(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn shot_json(p: &Project, i: usize) -> Value {
    let s = &p.shots[i];
    json!({"shot_id": s.id, "number": p.shot_number(i), "position": i, "duration": s.duree, "values": s.values, "items": s.items.len()})
}

fn node_json(n: &Node) -> Value {
    let mut o = Map::new();
    o.insert("id".into(), n.id.into());
    o.insert("name".into(), n.name.clone().into());
    let kind = match &n.kind {
        Kind::Path { style, .. } => {
            let hex = |c: Option<Rgba>| c.map_or("none".to_string(), Rgba::hex);
            o.insert("stroke".into(), hex(style.stroke).into());
            o.insert("fill".into(), hex(style.fill).into());
            o.insert("width".into(), round(style.width).into());
            "path"
        }
        Kind::Text(t) => {
            o.insert("text".into(), t.text.clone().into());
            o.insert("size".into(), round(t.size).into());
            o.insert("fill".into(), t.color.hex().into());
            "text"
        }
        Kind::Image(_) => "image",
        Kind::Group { children } => {
            o.insert("children".into(), children.len().into());
            "group"
        }
    };
    o.insert("type".into(), kind.into());
    if let Some(b) = n.bounds() {
        o.insert("x".into(), round(b.x0).into());
        o.insert("y".into(), round(b.y0).into());
        o.insert("w".into(), round(b.width()).into());
        o.insert("h".into(), round(b.height()).into());
    }
    if n.rot != 0.0 {
        o.insert("rotate".into(), round(n.rot.to_degrees()).into());
    }
    if !n.visible {
        o.insert("visible".into(), false.into());
    }
    if n.locked {
        o.insert("locked".into(), true.into());
    }
    Value::Object(o)
}

/// Textes qui ne tiennent pas sur la page (triangle orange dans l'app).
fn overflows(p: &Project, assets: &Assets) -> Vec<Value> {
    let l = layout(&p.setup);
    let mut v = Vec::new();
    for i in 0..p.page_count() {
        for z in page::build(p, &l, assets, i, None).zones.into_iter().filter(|z| z.overflow) {
            v.push(match z.slot {
                page::Slot::Title => json!({"field": "title"}),
                page::Slot::Num(s) => json!({"shot_id": s, "field": "number"}),
                page::Slot::Duration(s) => json!({"shot_id": s, "field": "duration"}),
                page::Slot::Field(s, f) => json!({"shot_id": s, "field": f}),
            });
        }
    }
    v
}

fn project_json(h: &dyn Host) -> Value {
    let Some((p, assets)) = h.doc() else {
        return json!({"open": false, "hint": NO_PROJECT});
    };
    let fields: Vec<Value> = p
        .setup
        .fields
        .iter()
        .map(|f| json!({"id": f.id, "label": f.label, "visible": f.visible, "place": f.place, "lines": f.lines, "options": f.options}))
        .collect();
    json!({
        "open": true,
        "title": p.title,
        "path": h.path(),
        "unsaved_changes": h.unsaved(),
        "orientation": p.setup.orientation,
        "ratio": p.setup.ratio.label(),
        "per_page": p.setup.per_page,
        "pages": p.page_count(),
        "total_duration": format_duration(p.total_seconds()),
        "frame_width": FRAME_W,
        "frame_height": round(p.frame_h()),
        "fields": fields,
        "shots": (0..p.shots.len()).map(|i| shot_json(p, i)).collect::<Vec<_>>(),
        "overflowing_texts": overflows(p, assets),
    })
}

// --- Dessin --------------------------------------------------------------------------------------

fn centered_at(c: Point, a: Affine) -> Affine {
    Affine::translate(c.to_vec2()) * a * Affine::translate(-c.to_vec2())
}

fn turn(n: &mut Node, degrees: Option<f64>, flip: Option<&str>) -> Res<()> {
    if let Some(f) = flip {
        let a = match f {
            "h" => Affine::scale_non_uniform(-1.0, 1.0),
            "v" => Affine::scale_non_uniform(1.0, -1.0),
            _ => return Err("flip doit valoir « h » ou « v ».".into()),
        };
        if let Some(b) = n.bounds() {
            n.transform(centered_at(b.center(), a), RotChange::Flip, false);
        }
    }
    if let Some(d) = degrees.filter(|d| *d != 0.0) {
        let r = (d % 360.0).to_radians();
        if let Some(b) = n.bounds() {
            n.transform(centered_at(b.center(), Affine::rotate(r)), RotChange::Add(r), false);
        }
    }
    Ok(())
}

fn restyle(n: &mut Node, s: &StyleArgs) -> Res<()> {
    if let Some(c) = &s.fill {
        paint::set_fill(n, color(c)?);
    }
    if let Some(c) = &s.stroke {
        paint::set_stroke(n, color(c)?);
    }
    if let Some(w) = s.width {
        paint::set_width(n, w.clamp(0.0, 1000.0));
    }
    if let Some(d) = &s.dash {
        let d = match d[..] {
            [] => None,
            [a, b] if a > 0.0 && b >= 0.0 => Some([a.min(FAR), b.min(FAR)]),
            _ => return Err("dash attend [tiret, espace] ou [].".into()),
        };
        paint::set_dash(n, d);
    }
    if s.arrow_start.is_some() || s.arrow_end.is_some() {
        paint::set_heads(n, s.arrow_start, s.arrow_end);
    }
    Ok(())
}

fn need(v: Option<f64>, name: &str, kind: &str) -> Res<f64> {
    v.map(num).ok_or_else(|| format!("« {name} » manque pour un objet {kind}."))
}

fn boxed(a: &ItemArgs) -> Res<Rect> {
    let (x, y) = (need(a.x, "x", &a.kind)?, need(a.y, "y", &a.kind)?);
    let (w, h) = (need(a.w, "w", &a.kind)?, need(a.h, "h", &a.kind)?);
    if w <= 0.0 || h <= 0.0 {
        return Err("w et h doivent être positifs.".into());
    }
    Ok(Rect::new(x, y, x + w, y + h))
}

const USER_CATEGORY: &str = "Mes presets";

fn preset_nodes(name: &str, assets: &mut Assets) -> Res<Vec<Node>> {
    let k = fold(name);
    if let Some(p) = presets::library().iter().find(|p| fold(&p.name) == k) {
        return Ok(p.nodes.clone());
    }
    if let Some((_, u)) = store::user_presets().into_iter().find(|u| fold(&u.1.name) == k) {
        u.restore_images(assets);
        return Ok(u.nodes);
    }
    let near: Vec<&str> = presets::search(name, None).into_iter().take(8).map(|i| presets::library()[i].name.as_str()).collect();
    Err(format!("Preset inconnu : « {name} ». {}", if near.is_empty() { "Cherche avec list_presets.".into() } else { format!("Proches : {}.", near.join(" ; ")) }))
}

fn make(a: &ItemArgs, frame: Rect, assets: &mut Assets) -> Res<(Vec<Node>, bool)> {
    let path = |name: &str, paths| Node::path(name, paths, Style::default());
    let mut behind = false;
    let mut nodes = match a.kind.as_str() {
        "rect" => {
            let r = boxed(a)?;
            let rad = a.radius.unwrap_or(0.0).clamp(0.0, r.width().min(r.height()) / 2.0);
            vec![path("Rectangle", if rad > 0.0 { rounded_rect_path(r, rad) } else { rect_path(r) })]
        }
        "ellipse" => vec![path("Ellipse", ellipse_path(boxed(a)?))],
        "polygon" => vec![path("Polygone", polygon_path(boxed(a)?, a.sides.unwrap_or(6).clamp(3, 100)))],
        "line" => {
            let k = &a.kind;
            let (p, q) = (Point::new(need(a.x, "x", k)?, need(a.y, "y", k)?), Point::new(need(a.x2, "x2", k)?, need(a.y2, "y2", k)?));
            vec![path("Ligne", line_path(p, q))]
        }
        "path" => {
            let paths = match &a.d {
                Some(d) => presets::svg_paths(d)?,
                None => vec![SubPath { anchors: a.points.iter().map(|p| Anchor::corner(num(p[0]), num(p[1]))).collect(), closed: a.closed }],
            };
            let all = || paths.iter().flat_map(|s| &s.anchors).flat_map(|a| [Some(a.p), a.hin, a.hout]).flatten();
            if all().count() < 2 || all().any(|p| !(p.x.abs() <= FAR && p.y.abs() <= FAR)) {
                return Err("Tracé vide ou hors limites : donne « d » ou au moins deux « points ».".into());
            }
            vec![path("Tracé", paths)]
        }
        "text" => {
            let text = a.text.clone().filter(|t| !t.trim().is_empty()).ok_or("« text » manque.")?;
            let mut t = TextBody {
                text: text.replace('\r', ""),
                size: a.size.unwrap_or(60.0).clamp(4.0, 1000.0),
                bold: a.bold,
                align: a.align,
                color: Rgba::INK,
                m: Affine::IDENTITY,
            };
            let (w, _) = t.local_size();
            let dx = match a.align {
                TextAlign::Left => 0.0,
                TextAlign::Center => w / 2.0,
                TextAlign::Right => w,
            };
            t.m = Affine::translate((need(a.x, "x", &a.kind)? - dx, need(a.y, "y", &a.kind)?));
            vec![Node::new("Texte", Kind::Text(t))]
        }
        "preset" => {
            let mut v = preset_nodes(a.preset.as_deref().ok_or("« preset » manque.")?, assets)?;
            let b = v.iter().filter_map(Node::bounds).reduce(|a, b| a.union(b)).ok_or("preset vide")?;
            // Comme à la souris : taille d'origine, réduite si elle dépasse de la case.
            let auto = (frame.height() * 0.92 / b.height().max(1.0)).min(frame.width() * 0.96 / b.width().max(1.0)).min(1.0);
            let k = match (a.w, a.h) {
                (None, None) => auto,
                (w, h) => [w.map(|w| w / b.width().max(1.0)), h.map(|h| h / b.height().max(1.0))].into_iter().flatten().fold(f64::MAX, f64::min),
            };
            if !(k > 0.0 && k < 1000.0) {
                return Err("w et h doivent être positifs.".into());
            }
            let c = Vec2::new(a.x.map_or(frame.center().x, num), a.y.map_or(frame.center().y, num));
            for n in &mut v {
                n.transform(Affine::translate(c) * Affine::scale(k) * Affine::translate(-b.center().to_vec2()), RotChange::Keep, true);
            }
            v
        }
        "image" => {
            let (bytes, name) = match (&a.path, &a.data) {
                (Some(p), _) => {
                    let p = expand(p, "")?;
                    let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                    (std::fs::read(&p).map_err(|e| format!("Lecture de « {} » impossible : {e}", p.display()))?, name)
                }
                (None, Some(d)) => {
                    let d = d.rsplit_once("base64,").map_or(d.as_str(), |x| x.1);
                    (base64::Engine::decode(&base64::engine::general_purpose::STANDARD, d.trim()).map_err(|e| format!("base64 invalide : {e}"))?, "Image".into())
                }
                _ => return Err("« path » ou « data » manque.".into()),
            };
            let key = assets.import(&bytes)?;
            let img = assets.get(&key).ok_or("image illisible")?;
            let (w, h) = (img.w as f64, img.h as f64);
            let mut i = ImageBody { asset: key, w, h, m: Affine::IDENTITY, crop: Rect::new(0.0, 0.0, w, h) };
            let placed = [a.x, a.y, a.w, a.h].iter().any(Option::is_some);
            let r = if placed { boxed(a)? } else { frame };
            behind = !placed;
            match a.fit.as_deref() {
                None | Some("cover") => cover(&mut i, r),
                Some("contain") => {
                    let k = (r.width() / w).min(r.height() / h);
                    i.m = Affine::translate(r.center().to_vec2() - Vec2::new(w, h) * (k / 2.0)) * Affine::scale(k);
                }
                Some(_) => return Err("fit doit valoir « cover » ou « contain ».".into()),
            }
            vec![Node::new(if name.is_empty() { "Image".into() } else { name }, Kind::Image(i))]
        }
        k => return Err(format!("Type inconnu : « {k} » (preset, rect, ellipse, polygon, line, path, text, image).")),
    };
    for n in &mut nodes {
        if let Some(name) = a.name.as_ref().filter(|n| !n.trim().is_empty()) {
            n.name = name.trim().into();
        }
        restyle(n, &a.style)?;
        turn(n, a.rotate, a.flip.as_deref())?;
    }
    Ok((nodes, a.behind.unwrap_or(behind)))
}

fn change(n: &mut Node, c: &ChangeArgs) -> Res<()> {
    if let Some(l) = c.locked {
        n.locked = l;
    }
    if let Some(v) = c.visible {
        n.visible = v;
    }
    if let Some(name) = c.name.as_ref().filter(|n| !n.trim().is_empty()) {
        n.name = name.trim().into();
    }
    if c.text.is_some() || c.size.is_some() || c.bold.is_some() {
        let Kind::Text(t) = &mut n.kind else { return Err(format!("L'objet {} n'est pas un texte.", c.id)) };
        if let Some(s) = c.text.as_ref().filter(|s| !s.trim().is_empty()) {
            t.text = s.replace('\r', "");
        }
        t.size = c.size.unwrap_or(t.size).clamp(4.0, 1000.0);
        t.bold = c.bold.unwrap_or(t.bold);
    }
    restyle(n, &c.style)?;
    if let Some(k) = c.scale {
        if !(0.001..=1000.0).contains(&k) {
            return Err("scale doit être entre 0,001 et 1000.".into());
        }
        if let Some(b) = n.bounds() {
            n.transform(centered_at(b.center(), Affine::scale(k)), RotChange::Keep, true);
        }
    }
    turn(n, c.rotate, c.flip.as_deref())?;
    let mut d = Vec2::new(num(c.dx.unwrap_or(0.0)), num(c.dy.unwrap_or(0.0)));
    if let (Some([x, y]), Some(b)) = (c.center, n.bounds()) {
        d += Point::new(num(x), num(y)) - b.center();
    }
    n.translate(d);
    match n.bounds() {
        Some(b) if b.x0.abs().max(b.y0.abs()).max(b.x1.abs()).max(b.y1.abs()) > 10.0 * FAR => Err("L'objet sortirait des limites.".into()),
        _ => Ok(()),
    }
}

/// Donne des identifiants aux objets et remet les cadres de fin au ratio du projet.
fn adopt(p: &mut Project, nodes: &mut [Node]) {
    p.refresh_ids(nodes);
    let (v, h) = (p.setup.ratio.value(), p.frame_h());
    for n in nodes {
        n.walk_mut(&mut |n| fix_end_frame(n, v, h));
    }
}

fn render_shot(p: &Project, assets: &Assets, i: usize, width: f64) -> Res<Vec<u8>> {
    use kurbo::Shape;
    let f = p.frame_rect();
    let k = width / f.width();
    let mut s = Scene { w: f.width(), h: f.height(), ops: Vec::new() };
    s.fill(f.to_path(0.1), Rgba::WHITE);
    s.ops.push(Op::PushClip(f.to_path(0.1)));
    for n in &p.shots[i].items {
        n.draw(Affine::IDENTITY, &mut s, assets);
    }
    s.ops.push(Op::PopClip);
    png(&s, assets, k)
}

fn png(s: &Scene, assets: &Assets, k: f64) -> Res<Vec<u8>> {
    raster::render_page(s, assets, k).ok_or("rendu impossible")?.encode_png().map_err(|e| e.to_string())
}

// --- Exécution -----------------------------------------------------------------------------------

/// Modifie une copie du projet ; rien n'est appliqué en cas d'erreur.
fn edit(h: &mut dyn Host, label: &str, f: impl FnOnce(&mut Project, &mut Assets) -> Res<Value>) -> Res<Reply> {
    let (mut p, mut a) = h.doc().map(|d| (d.0.clone(), d.1.clone())).ok_or(NO_PROJECT)?;
    let before = overflows(&p, &a);
    let mut v = f(&mut p, &mut a)?;
    if p.shots.is_empty() {
        p.add_shot(0);
    }
    let over: Vec<Value> = overflows(&p, &a).into_iter().filter(|o| !before.contains(o)).collect();
    if !over.is_empty() {
        v["overflowing_texts"] = json!(over);
    }
    h.commit(p, a, label.into());
    Ok(vec![Content::Json(v)])
}

fn may_write(path: &Path, overwrite: bool) -> Res<()> {
    if path.is_dir() {
        return Err(format!("« {} » est un dossier.", path.display()));
    }
    if path.exists() && !overwrite {
        return Err(format!("« {} » existe déjà : choisis un autre nom, ou overwrite si l'utilisateur veut le remplacer.", path.display()));
    }
    Ok(())
}

pub fn call(h: &mut dyn Host, name: &str, args: &Value) -> Res<Reply> {
    let one = |v: Value| Ok(vec![Content::Json(v)]);
    match name {
        "get_project" => {
            parse::<Nothing>(args)?;
            one(project_json(h))
        }
        "get_shot" => {
            let a: ShotRef = parse(args)?;
            let (p, _) = h.doc().ok_or(NO_PROJECT)?;
            let i = find_shot(p, a.shot_id)?;
            let mut v = shot_json(p, i);
            v["items"] = p.shots[i].items.iter().map(node_json).collect();
            v["frame_height"] = round(p.frame_h()).into();
            one(v)
        }
        "list_templates" => {
            parse::<Nothing>(args)?;
            let list: Vec<Value> = templates()
                .iter()
                .map(|t| json!({"name": fold_spaces(&t.name), "orientation": t.setup.orientation, "ratio": t.setup.ratio.label(), "per_page": t.setup.per_page,
                    "fields": t.setup.fields.iter().filter(|f| f.visible).map(|f| &f.id).collect::<Vec<_>>()}))
                .collect();
            one(json!({"templates": list}))
        }
        "list_presets" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                #[serde(default)]
                query: String,
                category: Option<String>,
            }
            let a: A = parse(args)?;
            let user = a.category.as_deref() == Some(USER_CATEGORY);
            let size = |nodes: &[Node]| nodes.iter().filter_map(Node::bounds).reduce(|a, b| a.union(b)).map(|b| (b.width().round(), b.height().round()));
            let row = |name: &str, cat: &str, nodes: &[Node]| {
                let (w, h) = size(nodes).unwrap_or_default();
                json!({"name": name, "category": cat, "w": w, "h": h})
            };
            let mut list = Vec::new();
            if !user {
                list.extend(presets::search(&a.query, a.category.as_deref()).into_iter().map(|i| &presets::library()[i]).map(|p| row(&p.name, p.category, &p.nodes)));
            }
            if user || a.category.is_none() {
                let q = fold(&a.query);
                let hits = store::user_presets().into_iter().filter(|u| q.split(' ').all(|w| fold(&u.1.name).contains(w)));
                list.extend(hits.map(|u| row(&u.1.name, USER_CATEGORY, &u.1.nodes)));
            }
            one(json!({"presets": list}))
        }
        "render" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                shot_id: Option<u64>,
                page: Option<usize>,
                width: Option<f64>,
            }
            let a: A = parse(args)?;
            let (p, assets) = h.doc().ok_or(NO_PROJECT)?;
            let w = a.width.unwrap_or(1000.0).clamp(100.0, 2000.0);
            let data = match (a.shot_id, a.page) {
                (Some(id), None) => render_shot(p, assets, find_shot(p, id)?, w.min(2000.0 / (p.frame_h() / FRAME_W).max(1.0)))?,
                (None, page) => {
                    let n = page.unwrap_or(1);
                    if n == 0 || n > p.page_count() {
                        return Err(format!("Page {n} inexistante : le projet a {} page(s).", p.page_count()));
                    }
                    let s = page::build(p, &layout(&p.setup), assets, n - 1, None).scene;
                    png(&s, assets, w / s.w)?
                }
                _ => return Err("Donne shot_id ou page, pas les deux.".into()),
            };
            Ok(vec![Content::Png(data)])
        }
        "new_project" => {
            let a: SetupArgs = parse(args)?;
            let mut p = Project::new(Setup::default());
            apply_setup(&mut p, &a)?;
            p.shots.clear();
            let blanks = if a.shots.is_empty() { p.setup.per_page.min(2) } else { 0 };
            for _ in 0..blanks {
                p.add_shot(p.shots.len());
            }
            for s in &a.shots {
                p.add_shot(p.shots.len());
                let i = p.shots.len() - 1;
                fill_shot(&mut p, i, s)?;
            }
            h.leave()?;
            h.start(p);
            one(project_json(h))
        }
        "open_project" => {
            let a: FileArgs = parse(args)?;
            let path = expand(&a.path.ok_or("« path » manque.")?, store::EXT)?;
            // Lu d'abord : un fichier illisible ne ferme pas le projet ouvert.
            store::load(&path)?;
            h.leave()?;
            h.open(&path)?;
            one(project_json(h))
        }
        "save_project" => {
            let a: FileArgs = parse(args)?;
            h.doc().ok_or(NO_PROJECT)?;
            let current = h.path();
            let path = match a.path {
                Some(p) => expand(&p, store::EXT)?,
                None => current.clone().ok_or("Ce projet n'a pas encore de fichier : donne path.")?,
            };
            if current.as_ref() != Some(&path) {
                may_write(&path, a.overwrite)?;
            }
            h.save(&path)?;
            one(json!({"saved": path}))
        }
        "export_pdf" => {
            let a: FileArgs = parse(args)?;
            let path = expand(&a.path.ok_or("« path » manque.")?, "pdf")?;
            let (p, assets) = h.doc().ok_or(NO_PROJECT)?;
            may_write(&path, a.overwrite)?;
            store::write_atomic(&path, &page::export_pdf(p, assets)?)?;
            one(json!({"exported": path, "pages": p.page_count(), "overflowing_texts": overflows(p, assets)}))
        }
        "set_layout" => {
            let a: SetupArgs = parse(args)?;
            if !a.shots.is_empty() {
                return Err("Utilise add_shots pour ajouter des plans.".into());
            }
            edit(h, "mise en page modifiée", |p, _| {
                apply_setup(p, &a)?;
                Ok(json!({"orientation": p.setup.orientation, "ratio": p.setup.ratio.label(), "per_page": p.setup.per_page, "pages": p.page_count(), "frame_height": round(p.frame_h())}))
            })
        }
        "set_fields" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                fields: Vec<FieldArgs>,
            }
            let a: A = parse(args)?;
            edit(h, "champs modifiés", |p, _| {
                for f in &a.fields {
                    set_field(p, f)?;
                }
                Ok(json!({"fields": p.setup.fields.iter().map(|f| json!({"id": f.id, "label": f.label, "visible": f.visible})).collect::<Vec<_>>()}))
            })
        }
        "add_shots" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                shots: Vec<ShotArgs>,
                position: Option<usize>,
            }
            let a: A = parse(args)?;
            if a.shots.is_empty() {
                return Err("« shots » est vide.".into());
            }
            let n = a.shots.len();
            edit(h, &format!("{n} plan{} ajouté{}", plural(n), plural(n)), |p, _| {
                if p.shots.iter().all(Shot::is_blank) {
                    p.shots.clear();
                }
                let at = a.position.unwrap_or(usize::MAX).min(p.shots.len());
                let mut out = Vec::new();
                for (k, s) in a.shots.iter().enumerate() {
                    if s.shot_id.is_some() {
                        return Err("shot_id n'a pas de sens pour un nouveau plan : utilise update_shots.".into());
                    }
                    p.add_shot(at + k);
                    fill_shot(p, at + k, s)?;
                }
                for i in at..at + n {
                    out.push(json!({"shot_id": p.shots[i].id, "number": p.shot_number(i)}));
                }
                Ok(json!({"shots": out, "frame_height": round(p.frame_h())}))
            })
        }
        "update_shots" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                shots: Vec<ShotArgs>,
            }
            let a: A = parse(args)?;
            let n = a.shots.len();
            edit(h, &format!("{n} plan{} modifié{}", plural(n), plural(n)), |p, _| {
                for s in &a.shots {
                    let i = find_shot(p, s.shot_id.ok_or("« shot_id » manque.")?)?;
                    fill_shot(p, i, s)?;
                }
                Ok(json!({"updated": n}))
            })
        }
        "move_shot" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                shot_id: u64,
                position: usize,
            }
            let a: A = parse(args)?;
            edit(h, "plan déplacé", |p, _| {
                let i = find_shot(p, a.shot_id)?;
                let to = a.position.min(p.shots.len() - 1);
                p.move_shot(i, if to > i { to + 1 } else { to });
                Ok(json!({"order": p.shots.iter().map(|s| s.id).collect::<Vec<_>>()}))
            })
        }
        "duplicate_shot" => {
            let a: ShotRef = parse(args)?;
            edit(h, "plan dupliqué", |p, _| {
                let i = find_shot(p, a.shot_id)?;
                let id = p.duplicate_shot(i).ok_or("plan introuvable")?;
                Ok(json!({"shot_id": id, "number": p.shot_number(i + 1)}))
            })
        }
        "delete_shots" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                shot_ids: Vec<u64>,
            }
            let a: A = parse(args)?;
            let n = a.shot_ids.len();
            edit(h, &format!("{n} plan{} supprimé{}", plural(n), plural(n)), |p, _| {
                for id in &a.shot_ids {
                    let i = find_shot(p, *id)?;
                    p.shots.remove(i);
                }
                Ok(json!({"deleted": n, "remaining": p.shots.len()}))
            })
        }
        "draw" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                shot_id: u64,
                items: Vec<Value>,
            }
            let a: A = parse(args)?;
            known(name, &a.items)?;
            let items: Vec<ItemArgs> = a.items.iter().map(parse).collect::<Res<_>>()?;
            let n = items.len();
            edit(h, &format!("{n} objet{} dessiné{}", plural(n), plural(n)), |p, assets| {
                let i = find_shot(p, a.shot_id)?;
                let mut out = Vec::new();
                for (k, it) in items.iter().enumerate() {
                    let (mut nodes, behind) = make(it, p.frame_rect(), assets).map_err(|e| format!("Objet {k} : {e}"))?;
                    adopt(p, &mut nodes);
                    out.extend(nodes.iter().map(|n| json!({"id": n.id, "name": n.name})));
                    let s = &mut p.shots[i].items;
                    let at = if behind { 0 } else { s.len() };
                    s.splice(at..at, nodes);
                }
                Ok(json!({"items": out}))
            })
        }
        "update_items" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                shot_id: u64,
                items: Vec<Value>,
            }
            let a: A = parse(args)?;
            known(name, &a.items)?;
            let items: Vec<ChangeArgs> = a.items.iter().map(parse).collect::<Res<_>>()?;
            let n = items.len();
            edit(h, &format!("{n} objet{} modifié{}", plural(n), plural(n)), |p, _| {
                let i = find_shot(p, a.shot_id)?;
                let mut out = Vec::new();
                for c in &items {
                    let list = &mut p.shots[i].items;
                    let node = find_mut(list, c.id).ok_or_else(|| missing(c.id))?;
                    if node.locked && c.locked != Some(false) {
                        return Err(format!("L'objet {} est verrouillé par l'utilisateur.", c.id));
                    }
                    change(node, c)?;
                    if let Some(o) = &c.order {
                        let (list, at) = parent_list(list, c.id).ok_or_else(|| missing(c.id))?;
                        let node = list.remove(at);
                        match o.as_str() {
                            "front" => list.push(node),
                            "back" => list.insert(0, node),
                            _ => return Err("order doit valoir « front » ou « back ».".into()),
                        }
                    }
                    out.extend(find(&p.shots[i].items, c.id).map(node_json));
                }
                Ok(json!({"items": out}))
            })
        }
        "delete_items" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                shot_id: u64,
                #[serde(default)]
                ids: Vec<u64>,
                #[serde(default)]
                all: bool,
            }
            let a: A = parse(args)?;
            if a.all == !a.ids.is_empty() {
                return Err("Donne ids, ou all.".into());
            }
            edit(h, "objets supprimés", |p, _| {
                let i = find_shot(p, a.shot_id)?;
                let list = &mut p.shots[i].items;
                if a.all {
                    list.clear();
                }
                for id in &a.ids {
                    if find(list, *id).is_some_and(|n| n.locked) {
                        return Err(format!("L'objet {id} est verrouillé par l'utilisateur."));
                    }
                    remove(list, *id).ok_or_else(|| missing(*id))?;
                }
                Ok(json!({"remaining": list.len()}))
            })
        }
        "undo" => {
            parse::<Nothing>(args)?;
            h.doc().ok_or(NO_PROJECT)?;
            h.undo()?;
            one(project_json(h))
        }
        _ => Err(format!("Outil inconnu : {name}")),
    }
}

fn missing(id: u64) -> String {
    format!("Objet introuvable : id {id}. Les identifiants sont dans get_shot.")
}

fn plural(n: usize) -> &'static str {
    if n > 1 { "s" } else { "" }
}

fn fold_spaces(s: &str) -> String {
    s.replace('\u{a0}', " ")
}

fn set_field(p: &mut Project, f: &FieldArgs) -> Res<()> {
    let id = match &f.id {
        Some(k) => find_field(&p.setup, k)?,
        None => {
            let label = f.label.clone().filter(|l| !l.trim().is_empty()).ok_or("« label » manque pour un nouveau champ.")?;
            let id = p.setup.new_field_id();
            p.setup.fields.push(FieldDef { id: id.clone(), label, place: Place::Below, kind: FieldKind::Text, options: Vec::new(), visible: true, lines: 1 });
            id
        }
    };
    let i = p.setup.fields.iter().position(|d| d.id == id).ok_or("champ introuvable")?;
    if f.remove {
        p.setup.fields.remove(i);
        for s in &mut p.shots {
            s.values.remove(&id);
        }
        return Ok(());
    }
    let d = &mut p.setup.fields[i];
    if let Some(l) = f.label.as_ref().filter(|l| !l.trim().is_empty()) {
        d.label = l.trim().into();
    }
    d.visible = f.visible.unwrap_or(d.visible);
    d.place = f.place.unwrap_or(d.place);
    d.lines = f.lines.unwrap_or(d.lines).clamp(1, 8);
    if let Some(o) = &f.options {
        d.kind = if o.is_empty() { FieldKind::Text } else { FieldKind::List };
        d.options = o.clone();
    }
    if let Some(at) = f.position {
        let d = p.setup.fields.remove(i);
        p.setup.fields.insert(at.min(p.setup.fields.len()), d);
    }
    Ok(())
}
