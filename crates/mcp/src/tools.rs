//! Les outils : définitions et exécution sur un `Host`.

use crate::host::Host;
use kurbo::{Affine, Point, Rect, Vec2};
use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use storycraft_core::scene::Scene;
use storycraft_core::*;
use storycraft_core::export::{self, ImageKind};
use storycraft_core::search::{self, Query};
use storycraft_core::{check, date, i18n, import, list, page, revision, speech, paint, presets, raster, store, tf, timeline, tn};

#[derive(Clone, Debug)]
pub enum Content {
    Json(Value),
    Png(Vec<u8>),
}

pub type Reply = Vec<Content>;
type Res<T> = Result<T, String>;

fn no_project() -> &'static str {
    tr("Aucun projet ouvert : utilise new_project ou open_project.")
}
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
    let shot_id = int(tr("Identifiant du plan (shot_id de get_project)."));
    let board_id = int(tr("Identifiant du plan (shot_id), d'un gabarit (master_id) ou d'un plan au sol (floor_id), tous dans get_project."));
    let shot = json!({
        "number": s(tr("Numéro affiché. Absent ou vide : numérotation automatique.")),
        "duration": s(tr("Durée : « 3 », « 2,5 s », « 1:20 », « 1 min 5 s ».")),
        "sequence": s(tr("Nom de la séquence du plan, créée au besoin. Vide : aucune. Absent : celle du plan précédent pour un nouveau plan, inchangée sinon.")),
        "place": s(tr("Lieu de tournage. Vide : aucun.")),
        "status": {"type": "string", "enum": ["todo", "approved", "done"], "description": tr("Avancement : à faire, validé ou tourné.")},
        "values": {"type": "object", "description": tr("Champs du plan, par identifiant ou libellé (action, texte, voix, musique, sfx, transition, valeur, hauteur, mouvement, focale, raccord, ou ceux de get_project). Une valeur vide efface le champ."), "additionalProperties": {"type": "string"}},
    });
    let setup = json!({
        "title": s(tr("Titre du projet, en tête de chaque page.")),
        "template": s(tr("Nom d'un modèle (voir list_templates) ; les autres réglages s'appliquent par-dessus.")),
        "page_format": {"type": "string", "enum": ["a4", "a3", "letter", "screen"], "description": tr("Format de page ; screen : 16:9, à lire à l'écran.")},
        "orientation": {"type": "string", "enum": ["portrait", "landscape"]},
        "palette": {"type": "array", "items": {"type": "string"}, "description": tr("Couleurs du projet, « #rrggbb » ; remplace la palette.")},
        "subtitle": s(tr("Couverture du PDF de présentation : sous-titre.")),
        "credits": s(tr("Couverture du PDF de présentation : client, équipe, date, une ligne par information.")),
        "ratio": s(tr("Ratio de l'image : « 16:9 », « 9:16 », « 4:3 », « 1:1 », « 4:5 », « 2.39:1 » ou autre « largeur:hauteur ».")),
        "per_page": {"type": "integer", "enum": PER_PAGE, "description": tr("Cases par page.")},
        "target_duration": s(tr("Durée visée du projet : « 30 s », « 1:20 ». Vide : aucune.")),
        "voice_rate": int(tr("Débit de la voix, en mots par minute, de 40 à 600 (150 par défaut).")),
        "language": {"type": "string", "enum": Lang::all().map(Lang::code).collect::<Vec<_>>(), "description": tr("Langue du projet : pages et champs d'origine. Les textes de l'utilisateur ne sont pas traduits.")},
    });
    let style = json!({
        "stroke": s(tr("Couleur du trait, « #rrggbb », « #rrggbbaa » ou « none ».")),
        "fill": s(tr("Couleur de fond (ou du texte), « #rrggbb », « #rrggbbaa » ou « none ».")),
        "width": n(tr("Épaisseur du trait (7 par défaut).")),
        "dash": {"type": "array", "items": {"type": "number"}, "description": tr("[tiret, espace], ou [] pour un trait plein.")},
        "arrow_start": b(tr("Pointe de flèche au début.")),
        "arrow_end": b(tr("Pointe de flèche à la fin.")),
        "opacity": n(tr("Opacité de l'objet, de 0 à 1 ; un groupe s'estompe d'un bloc.")),
    });
    let item = merge(
        json!({
            "type": {"type": "string", "enum": ["preset", "rect", "ellipse", "polygon", "line", "path", "text", "image"]},
            "name": s(tr("Nom du calque.")),
            "x": n(tr("rect, ellipse, polygon, image : bord gauche. preset : centre. line : départ. text : bord gauche, milieu ou bord droit selon align.")),
            "y": n(tr("rect, ellipse, polygon, image, text : bord haut. preset : centre. line : départ.")),
            "w": n(tr("Largeur. preset : largeur maximale.")),
            "h": n(tr("Hauteur. preset : hauteur maximale.")),
            "x2": n(tr("line : arrivée.")),
            "y2": n(tr("line : arrivée.")),
            "sides": int(tr("polygon : nombre de côtés (6 par défaut).")),
            "radius": n(tr("rect : rayon des coins.")),
            "points": {"type": "array", "items": {"type": "array", "items": {"type": "number"}}, "description": tr("path : [[x, y], …], ligne brisée.")},
            "closed": b(tr("path avec points : ferme le tracé.")),
            "d": s(tr("path : données de chemin SVG, dans le repère de la case.")),
            "text": s(tr("text : contenu, plusieurs lignes possibles.")),
            "size": n(tr("text : corps (60 par défaut).")),
            "bold": b(tr("text : gras.")),
            "align": {"type": "string", "enum": ["left", "center", "right"]},
            "preset": s(tr("preset : nom exact donné par list_presets.")),
            "rotate": n(tr("Rotation en degrés, sens horaire, autour du centre.")),
            "flip": {"type": "string", "enum": ["h", "v"], "description": tr("Miroir horizontal ou vertical.")},
            "path": s(tr("image : chemin absolu du fichier (PNG, JPEG, WebP, GIF, BMP, TIFF).")),
            "data": s(tr("image : contenu du fichier en base64, à la place de path.")),
            "fit": {"type": "string", "enum": ["cover", "contain"], "description": tr("image : couvre (défaut) ou tient dans la case, ou dans x, y, w, h s'ils sont donnés.")},
            "behind": b(tr("Place l'objet derrière les autres (par défaut pour une image sans x, y, w, h).")),
        }),
        &style,
    );
    let change = merge(
        json!({
            "id": int(tr("Identifiant de l'objet (get_shot ou draw).")),
            "name": s(tr("Nom du calque.")),
            "dx": n(tr("Déplacement horizontal.")),
            "dy": n(tr("Déplacement vertical.")),
            "center": {"type": "array", "items": {"type": "number"}, "description": tr("[x, y] : nouveau centre.")},
            "scale": n(tr("Facteur d'échelle autour du centre.")),
            "rotate": n(tr("Rotation en degrés, sens horaire, autour du centre.")),
            "flip": {"type": "string", "enum": ["h", "v"]},
            "text": s(tr("Nouveau texte (objet text).")),
            "size": n(tr("Corps (objet text).")),
            "bold": b(tr("Gras (objet text).")),
            "visible": b(tr("Affiché ou masqué.")),
            "locked": b(tr("Verrouillé. Un objet verrouillé ne se modifie qu'avec locked: false.")),
            "order": {"type": "string", "enum": ["front", "back"], "description": tr("Premier plan ou arrière-plan.")},
        }),
        &style,
    );
    let list = |props: Value, required: &[&str], d: &str| json!({"type": "array", "description": d, "items": {"type": "object", "properties": props, "required": required, "additionalProperties": false}});
    let field = json!({
        "id": s(tr("Champ existant à modifier (identifiant ou libellé). Absent : nouveau champ.")),
        "label": s(tr("Libellé affiché.")),
        "visible": b(tr("Affiché sur la page.")),
        "place": {"type": "string", "enum": ["below", "technical"], "description": tr("Sous l'image, ou bloc technique à côté.")},
        "lines": int(tr("Lignes réservées, de 1 à 8.")),
        "spoken": b(tr("Texte lu à voix haute : compte dans le temps de voix (Voix off et Dialogue au départ).")),
        "options": {"type": "array", "items": {"type": "string"}, "description": tr("Suggestions ; [] pour du texte libre.")},
        "position": int(tr("Rang du champ, à partir de 0.")),
        "remove": b(tr("Supprime le champ et ses valeurs dans tous les plans.")),
    });
    let file = |ext: &str| s(&tf!("Chemin absolu (ou ~/…) du fichier .{ext}.", ext = ext));
    let overwrite = b(tr("Remplace un fichier existant. À ne mettre que si l'utilisateur le demande."));
    json!([
        tool("get_project", tr("Lire le projet"), Read, tr("État du projet ouvert : réglages, champs, plans (shot_id, numéro, durée, valeurs), textes qui débordent. À appeler en premier."), json!({}), &[]),
        tool("get_shot", tr("Lire un plan"), Read, tr("Détail d'un plan et de ses objets dessinés (id, type, position, style). Lit aussi un gabarit ou un plan au sol."), json!({"shot_id": board_id}), &["shot_id"]),
        tool("list_templates", tr("Lister les modèles"), Read, tr("Modèles de mise en page disponibles."), json!({}), &[]),
        tool("list_presets", tr("Chercher un preset"), Read, tr("Cherche dans la bibliothèque d'objets prêts à poser (personnages, flèches, cadres, décor, presets de l'utilisateur) et donne leurs noms et tailles."), json!({
            "query": s(tr("Mots cherchés, en français ou en anglais : « femme assise profil », « fleche courbe rouge », « maison ».")),
            "category": {"type": "string", "enum": presets::CATEGORIES.iter().map(|c| tr(c)).chain([user_category()]).collect::<Vec<_>>()},
        }), &[]),
        tool("render", tr("Voir le rendu"), Read, tr("Image PNG d'un plan (shot_id), d'un gabarit, d'un plan au sol ou d'une page (page, à partir de 1)."), json!({"shot_id": board_id, "page": int(tr("Numéro de page, à partir de 1.")), "width": int(tr("Largeur en pixels (1000 par défaut, 2000 au plus)."))}), &[]),
        tool("check_project", tr("Vérifier le projet"), Read, tr("Cases vides, durées manquantes ou illisibles, textes coupés, voix trop longues et durées visées dépassées. Donne aussi le temps de voix estimé de chaque plan."), json!({}), &[]),
        tool("get_changes", tr("Voir les changements"), Read, tr("Révisions envoyées, et plans nouveaux, modifiés, déplacés ou supprimés depuis l'une d'elles (la dernière par défaut)."), json!({"revision": s(tr("Nom de la révision : « V1 »."))}), &[]),
        tool("set_schedule", tr("Régler le plan de tournage"), Edit, tr("Remplace le plan de tournage : des jours et leurs plans, dans l'ordre de tournage. L'ordre de l'histoire ne change pas. Les plans non cités ne sont pas planifiés. Une liste vide retire tous les jours."), json!({
            "days": list(json!({"name": s(tr("Nom du jour ; vide : « Jour 1 », « Jour 2 »…")), "date": s(tr("Date, texte libre.")), "shot_ids": {"type": "array", "items": {"type": "integer"}}}), &["shot_ids"], tr("Jours, dans l'ordre.")),
        }), &["days"]),
        tool("new_project", tr("Nouveau projet"), Edit, tr("Crée un projet dans un nouvel onglet et l'affiche ; les projets déjà ouverts restent dans leurs onglets. Sans fenêtre (--headless), refusé si le projet ouvert a des modifications jamais enregistrées."), merge(setup.clone(), &json!({"shots": list(shot.clone(), &[], tr("Plans du projet, dans l'ordre."))})), &[]),
        tool("open_project", tr("Ouvrir un projet"), Edit, tr("Ouvre un fichier .storycraft dans un nouvel onglet, ou affiche son onglet s'il est déjà ouvert. Sans fenêtre (--headless), refusé si le projet ouvert a des modifications jamais enregistrées."), json!({"path": file("storycraft")}), &["path"]),
        tool("save_project", tr("Enregistrer"), Edit, tr("Enregistre le projet, dans son fichier si path est absent."), json!({"path": file("storycraft"), "overwrite": overwrite}), &[]),
        tool("export_pdf", tr("Exporter en PDF"), Edit, tr("Exporte les pages en PDF vectoriel."), json!({"path": file("pdf"), "pages": s(tr("Pages à exporter : « 1-3, 5 » ; toutes si absent.")), "presentation": b(tr("PDF de présentation : couverture, logo et champs techniques masqués.")), "floor_plans": b(tr("Imprime les plans au sol, chacun avant les plans de sa séquence.")), "overwrite": overwrite}), &["path"]),
        tool("export_shot_list", tr("Exporter la liste imprimable"), Edit, tr("Exporte la liste de plans en PDF : un tableau avec vignettes et cases à cocher."), json!({
            "path": file("pdf"),
            "order": {"type": "string", "enum": ["story", "shooting"], "description": tr("Ordre de l'histoire ou du tournage (par défaut s'il y a un plan de tournage).")},
            "fields": {"type": "array", "items": {"type": "string"}, "description": tr("Champs des colonnes, par identifiant ou libellé ; quelques-uns si absent.")},
            "thumbnails": b(tr("Vignettes (oui par défaut).")),
            "status": b(tr("Colonne de statut (non par défaut).")),
            "overwrite": overwrite,
        }), &["path"]),
        tool("export_timeline", tr("Exporter une timeline"), Edit, tr("Écrit une timeline pour DaVinci Resolve (.fcpxml conseillé, ou .edl) et une image PNG par plan dans un dossier voisin. Les séquences deviennent des marqueurs."), json!({
            "path": s(tr("Chemin absolu (ou ~/…) du fichier .fcpxml ou .edl.")),
            "fps": n(tr("Cadence : 23.976, 24, 25 (par défaut), 29.97, 30, 50, 59.94 ou 60.")),
            "default_duration": n(tr("Durée, en secondes, des plans qui n'en ont pas (3 par défaut).")),
            "width": int(tr("Largeur en pixels (1920 par défaut, 8192 au plus).")),
            "overwrite": overwrite,
        }), &["path"]),
        tool("import_csv", tr("Importer un découpage"), Edit, tr("Ajoute les plans d'un découpage technique CSV : mêmes colonnes que export_csv, en français ou en anglais ; une colonne inconnue devient un champ."), json!({"path": s(tr("Chemin absolu (ou ~/…) du fichier .csv.")), "position": int(tr("Rang du premier plan ajouté, à partir de 0 ; à la fin si absent."))}), &["path"]),
        tool("import_images", tr("Importer des images"), Edit, tr("Ajoute un plan par image, dans l'ordre donné."), json!({"paths": {"type": "array", "items": {"type": "string"}, "description": tr("Chemins absolus (ou ~/…) des images.")}, "position": int(tr("Rang du premier plan ajouté, à partir de 0 ; à la fin si absent."))}), &["paths"]),
        tool("import_shots", tr("Copier des plans d'un autre projet"), Edit, tr("Copie des plans d'un fichier .storycraft, avec dessins, images, champs et séquences."), json!({"path": file("storycraft"), "shot_ids": {"type": "array", "items": {"type": "integer"}, "description": tr("Plans de ce fichier à copier ; tous si absent.")}, "position": int(tr("Rang du premier plan ajouté, à partir de 0 ; à la fin si absent."))}), &["path"]),
        tool("find_replace", tr("Rechercher et remplacer"), Edit, tr("Cherche un texte dans le titre, les séquences, les durées, tous les champs et les textes dessinés ; le remplace si replace est donné."), json!({
            "find": s(tr("Texte cherché.")),
            "replace": s(tr("Texte de remplacement ; absent : recherche seule. Vide : efface.")),
            "case_sensitive": b(tr("Respecte la casse.")),
            "whole_word": b(tr("Mots entiers seulement.")),
        }), &["find"]),
        tool("export_images", tr("Exporter les plans en images"), Edit, tr("Enregistre une image PNG ou JPG par plan, sans la page ni les champs, dans un dossier."), json!({
            "folder": s(tr("Chemin absolu (ou ~/…) du dossier, créé au besoin.")),
            "format": {"type": "string", "enum": ["png", "jpg"], "description": tr("png par défaut.")},
            "width": int(tr("Largeur en pixels (1920 par défaut, 8192 au plus).")),
            "shot_ids": {"type": "array", "items": {"type": "integer"}, "description": tr("Plans à exporter ; tous si absent.")},
            "overwrite": overwrite,
        }), &["folder"]),
        tool("export_csv", tr("Exporter la liste de plans"), Edit, tr("Enregistre la liste de plans (séquences, durées, tous les champs) en CSV pour un tableur."), json!({"path": file("csv"), "separator": {"type": "string", "enum": [",", ";", "\t"], "description": tr("Selon la langue du projet si absent.")}, "overwrite": overwrite}), &["path"]),
        tool("set_sequences", tr("Régler les séquences"), Edit, tr("Remplace le découpage en séquences : chacune réunit des plans qui se suivent. Les plans non cités n'ont pas de séquence. Une liste vide retire toutes les séquences."), json!({
            "sequences": list(json!({"name": s(tr("Nom de la séquence.")), "target_duration": s(tr("Durée visée de la séquence.")), "shot_ids": {"type": "array", "items": {"type": "integer"}}}), &["shot_ids"], tr("Séquences, dans l'ordre.")),
            "numbering": b(tr("Numérote les plans par séquence : 1A, 1B… (oui par défaut).")),
        }), &["sequences"]),
        tool("set_layout", tr("Régler la mise en page"), Edit, tr("Change le titre, la langue, le modèle, l'orientation, le ratio ou le nombre de cases par page. Un modèle remplace aussi la liste des champs."), setup, &[]),
        tool("set_fields", tr("Régler les champs"), Destroy, tr("Affiche, masque, renomme, déplace, ajoute ou supprime des champs."), json!({"fields": list(field, &[], tr("Changements, appliqués dans l'ordre."))}), &["fields"]),
        tool("add_shots", tr("Ajouter des plans"), Edit, tr("Ajoute des plans, en une fois. Les plans vierges d'un projet encore vide sont remplacés."), json!({"shots": list(shot.clone(), &[], tr("Plans, dans l'ordre.")), "position": int(tr("Rang du premier plan ajouté, à partir de 0 ; à la fin si absent."))}), &["shots"]),
        tool("update_shots", tr("Modifier des plans"), Edit, tr("Change le numéro, la durée ou des champs de plans. Ce qui est absent ne change pas."), json!({"shots": list(merge(json!({"shot_id": shot_id}), &shot), &["shot_id"], tr("Plans à modifier."))}), &["shots"]),
        tool("move_shot", tr("Déplacer un plan"), Edit, tr("Déplace un plan dans l'ordre du storyboard."), json!({"shot_id": shot_id, "position": int(tr("Nouveau rang, à partir de 0."))}), &["shot_id", "position"]),
        tool("duplicate_shot", tr("Dupliquer un plan"), Edit, tr("Copie un plan, dessin compris, juste après lui."), json!({"shot_id": shot_id}), &["shot_id"]),
        tool("delete_shots", tr("Supprimer des plans"), Destroy, tr("Supprime des plans et leurs dessins."), json!({"shot_ids": {"type": "array", "items": {"type": "integer"}}}), &["shot_ids"]),
        tool("draw", tr("Dessiner"), Edit, tr("Ajoute des objets dans la case d'un plan, d'un gabarit ou d'un plan au sol, du fond vers l'avant, et donne leurs id. x de 0 à 1600, y de 0 à frame_height (1200 pour un plan au sol). Les couleurs habituelles sont l'encre #161616 et le blanc."), json!({"shot_id": board_id, "items": list(item, &["type"], tr("Objets."))}), &["shot_id", "items"]),
        tool("update_items", tr("Modifier des objets"), Edit, tr("Déplace, transforme ou change le style d'objets dessinés."), json!({"shot_id": board_id, "items": list(change, &["id"], tr("Changements."))}), &["shot_id", "items"]),
        tool("delete_items", tr("Supprimer des objets"), Destroy, tr("Supprime des objets dessinés, ou tous ceux du plan avec all."), json!({"shot_id": board_id, "ids": {"type": "array", "items": {"type": "integer"}}, "all": b(tr("Vide la case (objets verrouillés compris)."))}), &["shot_id"]),
        tool("add_master", tr("Créer un gabarit"), Edit, tr("Crée un gabarit : des objets communs à plusieurs plans (décor, personnage). Le modifier change tous ses plans. Dessine dedans avec draw (shot_id = master_id), puis applique-le avec apply_master."), json!({
            "name": s(tr("Nom du gabarit.")),
            "base_id": int(tr("Gabarit sur lequel il s'appuie (ses objets passent dessous).")),
            "from_shot_id": int(tr("Plan dont des objets deviennent le gabarit ; il le reçoit aussitôt.")),
            "item_ids": {"type": "array", "items": {"type": "integer"}, "description": tr("Objets de from_shot_id à prendre ; tous si absent.")},
        }), &["name"]),
        tool("update_master", tr("Modifier un gabarit"), Destroy, tr("Renomme un gabarit, change sa base ou le supprime."), json!({
            "master_id": int(tr("Identifiant du gabarit.")),
            "name": s(tr("Nouveau nom.")),
            "base_id": int(tr("Nouvelle base ; 0 : aucune. Une boucle est refusée.")),
            "delete": {"type": "string", "enum": ["remove", "detach"], "description": tr("Supprime le gabarit ; remove retire ses objets des plans, detach les y laisse comme objets ordinaires.")},
        }), &["master_id"]),
        tool("apply_master", tr("Appliquer un gabarit"), Edit, tr("Applique un gabarit à des plans (ou le retire), et le place dans chacun : déplacement, taille, miroir."), json!({
            "master_id": int(tr("Identifiant du gabarit.")),
            "shot_ids": {"type": "array", "items": {"type": "integer"}, "description": tr("Plans concernés.")},
            "dx": n(tr("Déplacement horizontal du gabarit dans la case.")),
            "dy": n(tr("Déplacement vertical.")),
            "scale": n(tr("Taille, autour du centre de la case (1 : telle quelle).")),
            "flip": b(tr("Retourné horizontalement.")),
            "remove": b(tr("Retire le gabarit de ces plans.")),
            "detach": b(tr("Ses objets deviennent des objets ordinaires de ces plans.")),
        }), &["master_id", "shot_ids"]),
        tool("floor_plan", tr("Plan au sol"), Edit, tr("Ouvre (ou crée) le plan au sol d'une séquence : la scène vue de dessus, 1600 × 1200. Dessine-le avec draw (shot_id = floor_id) et les presets « vue de dessus » ; lie chaque caméra à son plan, et trace l'axe des 180° entre deux personnages."), json!({
            "sequence": s(tr("Nom de la séquence ; vide ou absent : tout le projet.")),
            "cameras": list(json!({"item_id": int(tr("Objet caméra du plan au sol.")), "shot_id": int(tr("Plan filmé ; 0 : aucun."))}), &["item_id"], tr("Caméras et plans filmés.")),
            "axis": {"type": "array", "items": {"type": "integer"}, "description": tr("Deux objets (personnages) entre lesquels passe l'axe des 180° ; [] le retire.")},
        }), &[]),
        tool("set_perspective", tr("Grille de perspective"), Edit, tr("Règle la grille de perspective de plans : un, deux ou trois points de fuite (même hors de la case). Elle guide le dessin dans l'app et n'est jamais exportée."), json!({
            "shot_ids": {"type": "array", "items": {"type": "integer"}, "description": tr("Plans concernés.")},
            "points": {"type": "array", "items": {"type": "array", "items": {"type": "number"}}, "description": tr("Points de fuite [[x, y], …], de 1 à 3 ; [] retire la grille.")},
            "density": int(tr("Fuyantes par point, de 4 à 96 (24 par défaut).")),
            "opacity": n(tr("Opacité de la grille, de 0.05 à 1.")),
        }), &["shot_ids"]),
        tool("undo", tr("Annuler##défaire"), Edit, tr("Annule la dernière modification faite par ces outils, si l'utilisateur n'a rien changé depuis."), json!({}), &[]),
    ])
}

// --- Arguments -----------------------------------------------------------------------------------

fn parse<T: DeserializeOwned>(v: &Value) -> Res<T> {
    T::deserialize(v).map_err(|e| tf!("Arguments invalides : {e}", e = e))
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
    text_of(&v).map(Some).ok_or_else(|| serde::de::Error::custom(tr("texte attendu")))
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
    sequence: Option<String>,
    place: Option<String>,
    status: Option<Status>,
    values: Map<String, Value>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct SetupArgs {
    title: Option<String>,
    template: Option<String>,
    page_format: Option<PageFormat>,
    palette: Option<Vec<String>>,
    subtitle: Option<String>,
    credits: Option<String>,
    orientation: Option<Orientation>,
    ratio: Option<String>,
    per_page: Option<u8>,
    #[serde(deserialize_with = "loose")]
    target_duration: Option<String>,
    voice_rate: Option<u32>,
    language: Option<String>,
    shots: Vec<ShotArgs>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileArgs {
    path: Option<String>,
    /// export_pdf.
    pages: Option<String>,
    #[serde(default)]
    presentation: bool,
    #[serde(default)]
    floor_plans: bool,
    /// export_csv.
    separator: Option<char>,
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
    spoken: Option<bool>,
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
    opacity: Option<f64>,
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
            return Err(tf!("Arguments invalides : « {k} » inconnu. Possibles : {liste}", k = k, liste = format!("{names:?}")));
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
    Rgba::parse(s).map(Some).ok_or_else(|| tf!("Couleur invalide : « {s} » (attendu : #rrggbb, #rrggbbaa ou none).", s = s))
}

fn expand(path: &str, ext: &str) -> Res<PathBuf> {
    let p = match path.strip_prefix("~/") {
        Some(rest) => dirs::home_dir().ok_or(tr("dossier personnel introuvable"))?.join(rest),
        None => PathBuf::from(path),
    };
    if !p.is_absolute() {
        return Err(tf!("Chemin absolu attendu : « {p} ».", p = path));
    }
    let right = ext.is_empty() || p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext));
    Ok(if right { p } else { PathBuf::from(format!("{}.{ext}", p.display())) })
}

fn ratio(s: &str) -> Res<Ratio> {
    let bad = || tf!("Ratio invalide : « {s} » (attendu : « 16:9 »).", s = s);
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

/// Modèle nommé ainsi, dans n'importe quelle langue.
fn find_template(name: &str) -> Option<store::Template> {
    let mine = templates().into_iter().find(|t| fold(&t.name) == fold(name));
    mine.or_else(|| Lang::all().flat_map(store::builtin_templates_in).find(|t| fold(&t.name) == fold(name)))
}

fn find_lang(code: &str) -> Res<Lang> {
    Lang::from_code(code).ok_or_else(|| tf!("Langue inconnue : « {l} ».", l = code))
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
        tf!("Champ inconnu : « {k} ». Champs du projet : {liste}.", k = key, liste = names.join(", "))
    })
}

fn find_board(p: &Project, id: u64) -> Res<()> {
    p.board(id).map(|_| ()).ok_or_else(|| tf!("Introuvable : {id} n'est ni un plan, ni un gabarit, ni un plan au sol. Les identifiants sont dans get_project.", id = id))
}

fn find_master(p: &Project, id: u64) -> Res<()> {
    p.master(id).map(|_| ()).ok_or_else(|| tf!("Gabarit introuvable : master_id {id}.", id = id))
}

fn masters_json(p: &Project) -> Value {
    p.masters
        .iter()
        .map(|m| json!({"master_id": m.id, "name": m.name, "base_id": m.base, "items": m.items.len(), "shot_ids": p.master_users(m.id)}))
        .collect()
}

fn floor_json(p: &Project, f: &Floor) -> Value {
    let cams: Vec<Value> = f.cameras.iter().map(|(k, v)| json!({"item_id": k, "shot_id": v})).collect();
    json!({"floor_id": f.id, "title": p.floor_title(f, p.lang), "items": f.items.len(), "cameras": cams, "axis": f.axis, "cameras_across_axis": p.wrong_side(f)})
}

fn find_shot(p: &Project, id: u64) -> Res<usize> {
    p.shot_index(id).ok_or_else(|| tf!("Plan introuvable : shot_id {id}. Les identifiants sont dans get_project.", id = id))
}

fn fill_shot(p: &mut Project, i: usize, a: &ShotArgs) -> Res<()> {
    if let Some(n) = &a.number {
        p.shots[i].num = Some(n.trim().to_string()).filter(|n| !n.is_empty());
    }
    if let Some(d) = &a.duration {
        if !d.trim().is_empty() && parse_duration(d).is_none() {
            return Err(tf!("Durée illisible : « {d} ».", d = d));
        }
        p.shots[i].duree = d.trim().into();
    }
    if let Some(s) = a.status {
        p.shots[i].status = s;
    }
    if let Some(l) = &a.place {
        p.shots[i].place = l.trim().into();
    }
    for (k, v) in &a.values {
        let id = find_field(&p.setup, k)?;
        let v = text_of(v).ok_or_else(|| tf!("Texte attendu pour le champ « {k} ».", k = k))?;
        p.shots[i].set_value(&id, v);
    }
    // En dernier : rejoindre une séquence peut déplacer le plan.
    if let Some(name) = &a.sequence {
        let id = p.shots[i].id;
        let k = fold(name);
        if k.is_empty() {
            p.assign_sequence(&[id], None);
        } else if let Some(q) = p.sequences.iter().find(|s| fold(&s.name) == k).map(|s| s.id) {
            p.assign_sequence(&[id], Some(q));
        } else {
            p.make_sequence(&[id], name);
        }
    }
    Ok(())
}

fn apply_setup(p: &mut Project, a: &SetupArgs) -> Res<()> {
    if let Some(l) = &a.language {
        p.set_lang(find_lang(l)?);
    }
    if let Some(name) = &a.template {
        let t = find_template(name).ok_or_else(|| {
            let names: Vec<String> = templates().into_iter().map(|t| t.name).collect();
            tf!("Modèle inconnu : « {nom} ». Modèles : {liste}.", nom = name, liste = names.join(" ; "))
        })?;
        let s = store::Settings::load().setup(&t, p.lang);
        p.apply_setup(s);
    }
    if let Some(r) = &a.ratio {
        p.set_ratio(ratio(r)?);
    }
    if let Some(n) = a.per_page {
        if !PER_PAGE.contains(&n) {
            return Err(tf!("per_page doit valoir {liste}.", liste = format!("{PER_PAGE:?}")));
        }
        p.setup.per_page = n;
    }
    if let Some(f) = a.page_format {
        p.setup.page = f;
    }
    if let Some(o) = a.orientation {
        p.setup.orientation = o;
    }
    if let Some(list) = &a.palette {
        p.palette = list.iter().map(|c| color(c)?.ok_or_else(|| tf!("Couleur invalide : « {s} » (attendu : #rrggbb, #rrggbbaa ou none).", s = c))).collect::<Res<_>>()?;
        let mut seen = Vec::new();
        p.palette.retain(|c| !seen.contains(c) && { seen.push(*c); true });
    }
    if let Some(t) = &a.subtitle {
        p.cover.subtitle = t.trim().into();
    }
    if let Some(t) = &a.credits {
        p.cover.credits = t.trim().into();
    }
    if let Some(t) = &a.title {
        p.title = t.trim().into();
    }
    if let Some(t) = &a.target_duration {
        p.target = target(t)?;
    }
    if let Some(r) = a.voice_rate {
        if !(40..=600).contains(&r) {
            return Err(tr("voice_rate doit être entre 40 et 600.").into());
        }
        p.voice_rate = r;
    }
    Ok(())
}

/// Durée visée, vide ou lisible.
fn target(t: &str) -> Res<String> {
    if !t.trim().is_empty() && parse_duration(t).is_none() {
        return Err(tf!("Durée illisible : « {d} ».", d = t));
    }
    Ok(t.trim().into())
}

// --- Descriptions --------------------------------------------------------------------------------

fn round(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn shot_json(p: &Project, i: usize) -> Value {
    let s = &p.shots[i];
    let mut v = json!({"shot_id": s.id, "number": p.shot_number(i), "position": i, "duration": s.duree, "status": s.status, "values": s.values, "items": s.items.len()});
    if !s.masters.is_empty() {
        v["masters"] = s.masters.iter().map(|u| json!({"master_id": u.master, "dx": round(u.dx), "dy": round(u.dy), "scale": u.scale, "flip": u.flip, "released_items": u.released.values().collect::<Vec<_>>()})).collect();
    }
    if let Some(g) = &s.persp {
        v["perspective"] = json!({"points": g.points.iter().map(|p| [round(p.x), round(p.y)]).collect::<Vec<_>>(), "density": g.density, "opacity": g.opacity});
    }
    if let Some(r) = p.sequence_rank(i) {
        v["sequence"] = p.sequences[r].name.clone().into();
    }
    if !s.place.trim().is_empty() {
        v["place"] = s.place.clone().into();
    }
    v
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
    if n.opacity != 1.0 {
        o.insert("opacity".into(), ((n.opacity * 1000.0).round() / 1000.0).into());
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

fn sequences_json(p: &Project) -> Value {
    let one = |s: &Sequence| {
        let ids: Vec<u64> = p.shots.iter().filter(|x| x.seq == Some(s.id)).map(|x| x.id).collect();
        let mut v = json!({"name": s.name, "duration": format_duration(p.sequence_seconds(s.id), p.lang), "shot_ids": ids});
        if !s.target.is_empty() {
            v["target_duration"] = s.target.clone().into();
        }
        v
    };
    p.sequences.iter().map(one).collect()
}

fn schedule_json(p: &Project) -> Value {
    let one = |k: usize| json!({"name": p.day_title(k, p.lang), "date": p.days[k].date, "duration": format_duration(p.day_seconds(k), p.lang), "shot_ids": p.days[k].shots});
    json!({"days": (0..p.days.len()).map(one).collect::<Vec<_>>(), "unplanned_shot_ids": if p.days.is_empty() { Vec::new() } else { p.unplanned() }})
}

fn project_json(h: &dyn Host) -> Value {
    let Some((p, assets)) = h.doc() else {
        return json!({"open": false, "hint": no_project()});
    };
    let fields: Vec<Value> = p
        .setup
        .fields
        .iter()
        .map(|f| json!({"id": f.id, "label": f.label, "visible": f.visible, "place": f.place, "lines": f.lines, "spoken": f.is_spoken(), "options": f.options}))
        .collect();
    json!({
        "open": true,
        "title": p.title,
        "path": h.path(),
        "unsaved_changes": h.unsaved(),
        "page_format": p.setup.page,
        "palette": p.palette,
        "subtitle": p.cover.subtitle,
        "credits": p.cover.credits,
        "orientation": p.setup.orientation,
        "ratio": p.setup.ratio.label(),
        "per_page": p.setup.per_page,
        "pages": p.page_count(),
        "language": p.lang,
        "total_duration": format_duration(p.total_seconds(), p.lang),
        "target_duration": p.target,
        "voice_rate": p.voice_rate,
        "schedule": schedule_json(p),
        "revisions": assets.1.revisions.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
        "sequences": sequences_json(p),
        "frame_width": FRAME_W,
        "frame_height": round(p.frame_h()),
        "fields": fields,
        "shots": (0..p.shots.len()).map(|i| shot_json(p, i)).collect::<Vec<_>>(),
        "overflowing_texts": overflows(p, assets),
        "masters": masters_json(p),
        "floor_plans": p.floors.iter().map(|f| floor_json(p, f)).collect::<Vec<_>>(),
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
            _ => return Err(tr("flip doit valoir « h » ou « v ».").into()),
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
            _ => return Err(tr("dash attend [tiret, espace] ou [].").into()),
        };
        paint::set_dash(n, d);
    }
    if s.arrow_start.is_some() || s.arrow_end.is_some() {
        paint::set_heads(n, s.arrow_start, s.arrow_end);
    }
    if let Some(o) = s.opacity {
        n.opacity = if o.is_finite() { o.clamp(0.0, 1.0) } else { 1.0 };
    }
    Ok(())
}

fn need(v: Option<f64>, name: &str, kind: &str) -> Res<f64> {
    v.map(num).ok_or_else(|| tf!("« {nom} » manque pour un objet {type}.", nom = name, type = kind))
}

fn boxed(a: &ItemArgs) -> Res<Rect> {
    let (x, y) = (need(a.x, "x", &a.kind)?, need(a.y, "y", &a.kind)?);
    let (w, h) = (need(a.w, "w", &a.kind)?, need(a.h, "h", &a.kind)?);
    if w <= 0.0 || h <= 0.0 {
        return Err(tr("w et h doivent être positifs.").into());
    }
    Ok(Rect::new(x, y, x + w, y + h))
}

fn user_category() -> &'static str {
    tr("Mes presets")
}

fn preset_nodes(name: &str, lang: Lang, assets: &mut Assets) -> Res<Vec<Node>> {
    let k = fold(name);
    if let Some(p) = presets::by_name(name) {
        return Ok(p.nodes_in(i18n::ui(), lang));
    }
    if let Some((_, u)) = store::user_presets().into_iter().find(|u| fold(&u.1.name) == k) {
        u.restore_images(assets);
        return Ok(u.nodes);
    }
    let near: Vec<&str> = presets::search(name, None).into_iter().take(8).map(|i| presets::library()[i].label(i18n::ui())).collect();
    let help = if near.is_empty() { tr("Cherche avec list_presets.").to_string() } else { tf!("Proches : {liste}.", liste = near.join(" ; ")) };
    Err(tf!("Preset inconnu : « {nom} ».", nom = name) + " " + &help)
}

fn make(a: &ItemArgs, frame: Rect, lang: Lang, assets: &mut Assets) -> Res<(Vec<Node>, bool)> {
    let path = |name: &str, paths| Node::path(name, paths, Style::default());
    let mut behind = false;
    let mut nodes = match a.kind.as_str() {
        "rect" => {
            let r = boxed(a)?;
            let rad = a.radius.unwrap_or(0.0).clamp(0.0, r.width().min(r.height()) / 2.0);
            vec![path(tr("Rectangle"), if rad > 0.0 { rounded_rect_path(r, rad) } else { rect_path(r) })]
        }
        "ellipse" => vec![path(tr("Ellipse"), ellipse_path(boxed(a)?))],
        "polygon" => vec![path(tr("Polygone"), polygon_path(boxed(a)?, a.sides.unwrap_or(6).clamp(3, 100)))],
        "line" => {
            let k = &a.kind;
            let (p, q) = (Point::new(need(a.x, "x", k)?, need(a.y, "y", k)?), Point::new(need(a.x2, "x2", k)?, need(a.y2, "y2", k)?));
            vec![path(tr("Ligne"), line_path(p, q))]
        }
        "path" => {
            let paths = match &a.d {
                Some(d) => presets::svg_paths(d)?,
                None => vec![SubPath { anchors: a.points.iter().map(|p| Anchor::corner(num(p[0]), num(p[1]))).collect(), closed: a.closed }],
            };
            let all = || paths.iter().flat_map(|s| &s.anchors).flat_map(|a| [Some(a.p), a.hin, a.hout]).flatten();
            if all().count() < 2 || all().any(|p| !(p.x.abs() <= FAR && p.y.abs() <= FAR)) {
                return Err(tr("Tracé vide ou hors limites : donne « d » ou au moins deux « points ».").into());
            }
            vec![path(tr("Tracé"), paths)]
        }
        "text" => {
            let text = a.text.clone().filter(|t| !t.trim().is_empty()).ok_or(tr("« text » manque."))?;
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
            vec![Node::new(tr("Texte"), Kind::Text(t))]
        }
        "preset" => {
            let mut v = preset_nodes(a.preset.as_deref().ok_or(tr("« preset » manque."))?, lang, assets)?;
            let b = v.iter().filter_map(Node::bounds).reduce(|a, b| a.union(b)).ok_or(tr("preset vide"))?;
            // Comme à la souris : taille d'origine, réduite si elle dépasse de la case.
            let auto = (frame.height() * 0.92 / b.height().max(1.0)).min(frame.width() * 0.96 / b.width().max(1.0)).min(1.0);
            let k = match (a.w, a.h) {
                (None, None) => auto,
                (w, h) => [w.map(|w| w / b.width().max(1.0)), h.map(|h| h / b.height().max(1.0))].into_iter().flatten().fold(f64::MAX, f64::min),
            };
            if !(k > 0.0 && k < 1000.0) {
                return Err(tr("w et h doivent être positifs.").into());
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
                    (std::fs::read(&p).map_err(|e| tf!("Lecture de « {f} » impossible : {e}", f = p.display(), e = e))?, name)
                }
                (None, Some(d)) => {
                    let d = d.rsplit_once("base64,").map_or(d.as_str(), |x| x.1);
                    (base64::Engine::decode(&base64::engine::general_purpose::STANDARD, d.trim()).map_err(|e| tf!("base64 invalide : {e}", e = e))?, tr("Image").into())
                }
                _ => return Err(tr("« path » ou « data » manque.").into()),
            };
            let key = assets.import(&bytes)?;
            let img = assets.get(&key).ok_or(tr("image illisible"))?;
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
                Some(_) => return Err(tr("fit doit valoir « cover » ou « contain ».").into()),
            }
            vec![Node::new(if name.is_empty() { tr("Image").into() } else { name }, Kind::Image(i))]
        }
        k => return Err(tf!("Type inconnu : « {k} » (preset, rect, ellipse, polygon, line, path, text, image).", k = k)),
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
        let Kind::Text(t) = &mut n.kind else { return Err(tf!("L'objet {id} n'est pas un texte.", id = c.id)) };
        if let Some(s) = c.text.as_ref().filter(|s| !s.trim().is_empty()) {
            t.text = s.replace('\r', "");
        }
        t.size = c.size.unwrap_or(t.size).clamp(4.0, 1000.0);
        t.bold = c.bold.unwrap_or(t.bold);
    }
    restyle(n, &c.style)?;
    if let Some(k) = c.scale {
        if !(0.001..=1000.0).contains(&k) {
            return Err(tr("scale doit être entre 0,001 et 1000.").into());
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
        Some(b) if b.x0.abs().max(b.y0.abs()).max(b.x1.abs()).max(b.y1.abs()) > 10.0 * FAR => Err(tr("L'objet sortirait des limites.").into()),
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

fn png(s: &Scene, assets: &Assets, k: f64) -> Res<Vec<u8>> {
    raster::render_page(s, assets, k).ok_or(tr("rendu impossible"))?.encode_png().map_err(|e| e.to_string())
}

// --- Exécution -----------------------------------------------------------------------------------

/// Modifie une copie du projet ; rien n'est appliqué en cas d'erreur.
fn edit(h: &mut dyn Host, label: &str, f: impl FnOnce(&mut Project, &mut Assets) -> Res<Value>) -> Res<Reply> {
    let (mut p, mut a) = h.doc().map(|d| (d.0.clone(), d.1.clone())).ok_or(no_project())?;
    let before = overflows(&p, &a);
    let mut v = f(&mut p, &mut a)?;
    if p.shots.is_empty() {
        p.add_shot(0);
    }
    p.fix_sequences();
    let over: Vec<Value> = overflows(&p, &a).into_iter().filter(|o| !before.contains(o)).collect();
    if !over.is_empty() {
        v["overflowing_texts"] = json!(over);
    }
    h.commit(p, a, label.into());
    Ok(vec![Content::Json(v)])
}

fn may_write(path: &Path, overwrite: bool) -> Res<()> {
    if path.is_dir() {
        return Err(tf!("« {f} » est un dossier.", f = path.display()));
    }
    if path.exists() && !overwrite {
        return Err(tf!("« {f} » existe déjà : choisis un autre nom, ou overwrite si l'utilisateur veut le remplacer.", f = path.display()));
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
            let (p, _) = h.doc().ok_or(no_project())?;
            find_board(p, a.shot_id)?;
            let mut v = match (p.shot_index(a.shot_id), p.master(a.shot_id), p.floor(a.shot_id)) {
                (Some(i), ..) => shot_json(p, i),
                (_, Some(m), _) => json!({"master_id": m.id, "name": m.name, "base_id": m.base, "shot_ids": p.master_users(m.id)}),
                (.., Some(f)) => floor_json(p, f),
                _ => Value::Null,
            };
            v["items"] = p.board(a.shot_id).into_iter().flatten().map(node_json).collect();
            v["frame_height"] = round(p.board_rect(a.shot_id).height()).into();
            one(v)
        }
        "check_project" => {
            parse::<Nothing>(args)?;
            let (p, assets) = h.doc().ok_or(no_project())?;
            let issues: Vec<Value> = check::issues(p, assets, |_| false).into_iter().map(|i| json!({"check": i.check.id(), "shot_id": i.shot, "text": i.text})).collect();
            let round = |v: f64| (v * 10.0).round() / 10.0;
            let voices: Vec<Value> = speech::voices(p)
                .iter()
                .map(|v| json!({"shot_id": p.shots[v.shot].id, "seconds": round(v.seconds), "available": v.room.map(round), "over": v.over().map(round)}))
                .collect();
            one(json!({"issues": issues, "voices": voices, "total_duration": format_duration(p.total_seconds(), p.lang), "target_duration": p.target}))
        }
        "get_changes" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                revision: Option<String>,
            }
            let a: A = parse(args)?;
            let (p, assets) = h.doc().ok_or(no_project())?;
            let all = &assets.1.revisions;
            let names: Vec<Value> = all.iter().map(|r| json!({"name": r.name, "date": date::long(r.state.when, i18n::ui()), "note": r.note})).collect();
            let r = match &a.revision {
                Some(n) => Some(all.iter().rev().find(|r| fold(&r.name) == fold(n)).ok_or_else(|| tf!("Révision inconnue : « {nom} ».", nom = n))?),
                None => all.last(),
            };
            let Some(r) = r else {
                return one(json!({"revisions": names, "hint": tr("Aucune révision : elles se créent dans l'app, à l'export PDF.")}));
            };
            let old = r.state.project()?;
            let d = revision::diff(&old, p);
            let shots: Vec<Value> = d
                .shots
                .iter()
                .map(|c| {
                    let i = p.shot_index(c.shot).unwrap_or_default();
                    let kind = match c.kind {
                        revision::Kind::New => "new",
                        revision::Kind::Changed => "changed",
                        revision::Kind::Moved => "moved",
                    };
                    json!({"shot_id": c.shot, "number": p.shot_number(i), "change": kind, "what": c.parts.iter().map(|x| x.label(p, &old, i18n::ui())).collect::<Vec<_>>()})
                })
                .collect();
            let removed: Vec<Value> = d.removed.iter().filter_map(|id| old.shot_index(*id)).map(|i| json!({"number": old.shot_number(i), "values": old.shots[i].values})).collect();
            one(json!({"revisions": names, "since": r.name, "shots": shots, "removed": removed, "title_changed": d.title, "ratio_changed": d.ratio}))
        }
        "set_schedule" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct DayArgs {
                #[serde(default)]
                name: String,
                #[serde(default)]
                date: String,
                shot_ids: Vec<u64>,
            }
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                days: Vec<DayArgs>,
            }
            let a: A = parse(args)?;
            edit(h, tr("plan de tournage modifié"), |p, _| {
                let mut seen = std::collections::HashSet::new();
                for id in a.days.iter().flat_map(|d| &d.shot_ids) {
                    find_shot(p, *id)?;
                    if !seen.insert(*id) {
                        return Err(tf!("Le plan {id} est prévu deux fois.", id = id));
                    }
                }
                p.days.clear();
                for d in &a.days {
                    let id = p.add_day(&d.name);
                    if let Some(x) = p.day_mut(id) {
                        x.date = d.date.trim().into();
                    }
                    p.schedule(&d.shot_ids, Some(id), None);
                }
                Ok(schedule_json(p))
            })
        }
        "export_shot_list" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                path: String,
                order: Option<String>,
                fields: Option<Vec<String>>,
                thumbnails: Option<bool>,
                status: Option<bool>,
                #[serde(default)]
                overwrite: bool,
            }
            let a: A = parse(args)?;
            let path = expand(&a.path, "pdf")?;
            let (p, assets) = h.doc().ok_or(no_project())?;
            let mut o = list::Options::new(p);
            o.shooting = match a.order.as_deref() {
                None => o.shooting,
                Some("story") => false,
                Some("shooting") => !p.days.is_empty(),
                Some(_) => return Err(tr("order doit valoir « story » ou « shooting ».").into()),
            };
            if let Some(f) = &a.fields {
                o.fields = f.iter().map(|k| find_field(&p.setup, k)).collect::<Res<_>>()?;
            }
            (o.thumbs, o.status) = (a.thumbnails.unwrap_or(true), a.status.unwrap_or(false));
            may_write(&path, a.overwrite)?;
            store::write_atomic(&path, &list::export(p, assets, &o)?)?;
            one(json!({"exported": path, "shots": p.shots.len(), "fields_without_room": list::dropped(p, &o)}))
        }
        "list_templates" => {
            parse::<Nothing>(args)?;
            let list: Vec<Value> = templates()
                .iter()
                .map(|t| json!({"name": fold_spaces(&t.name), "page_format": t.setup.page, "orientation": t.setup.orientation, "ratio": t.setup.ratio.label(), "per_page": t.setup.per_page,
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
            let user = a.category.as_deref().is_some_and(|c| Lang::all().any(|l| l.tr("Mes presets") == c));
            let cat = match a.category.as_deref().filter(|_| !user) {
                Some(c) => Some(presets::category(c).ok_or_else(|| tf!("Catégorie inconnue : « {c} ».", c = c))?),
                None => None,
            };
            let size = |nodes: &[Node]| nodes.iter().filter_map(Node::bounds).reduce(|a, b| a.union(b)).map(|b| (b.width().round(), b.height().round()));
            let row = |name: &str, cat: &str, nodes: &[Node]| {
                let (w, h) = size(nodes).unwrap_or_default();
                json!({"name": name, "category": cat, "w": w, "h": h})
            };
            let mut list = Vec::new();
            if !user {
                list.extend(presets::search(&a.query, cat).into_iter().map(|i| &presets::library()[i]).map(|p| row(p.label(i18n::ui()), tr(p.category), &p.nodes)));
            }
            if user || a.category.is_none() {
                let q = fold(&a.query);
                let hits = store::user_presets().into_iter().filter(|u| q.split(' ').all(|w| fold(&u.1.name).contains(w)));
                let root = store::presets_dir();
                list.extend(hits.map(|u| {
                    let mut v = row(&u.1.name, user_category(), &u.1.nodes);
                    let folder = storycraft_core::library::folder_of(&root, &u.0);
                    if !folder.is_empty() {
                        v["folder"] = folder.into();
                    }
                    v
                }));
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
            let (p, assets) = h.doc().ok_or(no_project())?;
            let w = a.width.unwrap_or(1000.0).clamp(100.0, 2000.0);
            let data = match (a.shot_id, a.page) {
                (Some(id), None) => {
                    find_board(p, id)?;
                    let s = export::board_scene(p, assets, id).ok_or(tr("rendu impossible"))?;
                    png(&s, assets, w.min(2000.0 / (s.h / s.w).max(1.0)) / s.w)?
                }
                (None, page) => {
                    let n = page.unwrap_or(1);
                    if n == 0 || n > p.page_count() {
                        return Err(tf!("Page {n} inexistante : le projet a {total} page(s).", n = n, total = p.page_count()));
                    }
                    let s = page::build(p, &layout(&p.setup), assets, n - 1, None).scene;
                    png(&s, assets, w / s.w)?
                }
                _ => return Err(tr("Donne shot_id ou page, pas les deux.").into()),
            };
            Ok(vec![Content::Png(data)])
        }
        "new_project" => {
            let a: SetupArgs = parse(args)?;
            let settings = store::Settings::load();
            let lang = match &a.language {
                Some(l) => find_lang(l)?,
                None => settings.new_lang(),
            };
            let mut p = Project::create(settings.setup(&store::builtin_templates()[0], lang), lang, 0);
            apply_setup(&mut p, &a)?;
            let blanks = if a.shots.is_empty() { p.setup.per_page.min(2) } else { 0 };
            for _ in 0..blanks {
                p.add_shot(p.shots.len());
            }
            for s in &a.shots {
                let id = p.add_shot(p.shots.len());
                let i = find_shot(&p, id)?;
                fill_shot(&mut p, i, s)?;
            }
            p.fix_sequences();
            h.leave()?;
            h.start(p);
            one(project_json(h))
        }
        "open_project" => {
            let a: FileArgs = parse(args)?;
            let path = expand(&a.path.ok_or(tr("« path » manque."))?, store::EXT)?;
            // Lu d'abord : un fichier illisible ne ferme pas le projet ouvert.
            store::load(&path)?;
            h.leave()?;
            h.open(&path)?;
            one(project_json(h))
        }
        "save_project" => {
            let a: FileArgs = parse(args)?;
            h.doc().ok_or(no_project())?;
            let current = h.path();
            let path = match a.path {
                Some(p) => expand(&p, store::EXT)?,
                None => current.clone().ok_or(tr("Ce projet n'a pas encore de fichier : donne path."))?,
            };
            if current.as_ref() != Some(&path) {
                may_write(&path, a.overwrite)?;
            }
            h.save(&path)?;
            one(json!({"saved": path}))
        }
        "export_pdf" => {
            let a: FileArgs = parse(args)?;
            let path = expand(&a.path.ok_or(tr("« path » manque."))?, "pdf")?;
            let (p, assets) = h.doc().ok_or(no_project())?;
            let pages = export::parse_pages(a.pages.as_deref().unwrap_or_default(), p.page_count())
                .ok_or_else(|| tf!("Pages entre 1 et {n} attendues.", n = p.page_count()))?;
            may_write(&path, a.overwrite)?;
            let x = revision::Extras { floors: a.floor_plans, ..Default::default() };
            let present = a.presentation.then(page::Presentation::default);
            let data = page::export_sent(p, assets, &pages, present.as_ref(), &x, Vec::new())?;
            store::write_atomic(&path, &data)?;
            one(json!({"exported": path, "pages": pages.len(), "overflowing_texts": overflows(p, assets)}))
        }
        "export_csv" => {
            let a: FileArgs = parse(args)?;
            let path = expand(&a.path.ok_or(tr("« path » manque."))?, "csv")?;
            let (p, _) = h.doc().ok_or(no_project())?;
            may_write(&path, a.overwrite)?;
            store::write_atomic(&path, &export::csv(p, a.separator.filter(|c| [',', ';', '\t'].contains(c)).unwrap_or(p.lang.csv())))?;
            one(json!({"exported": path, "shots": p.shots.len()}))
        }
        "export_images" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                folder: String,
                format: Option<String>,
                width: Option<f64>,
                shot_ids: Option<Vec<u64>>,
                #[serde(default)]
                overwrite: bool,
            }
            let a: A = parse(args)?;
            let dir = expand(&a.folder, "")?;
            let kind = match a.format.as_deref() {
                None | Some("png") => ImageKind::Png,
                Some("jpg" | "jpeg") => ImageKind::Jpeg,
                Some(_) => return Err(tr("format doit valoir « png » ou « jpg ».").into()),
            };
            let (p, assets) = h.doc().ok_or(no_project())?;
            let shots: Vec<usize> = match &a.shot_ids {
                Some(ids) => ids.iter().map(|id| find_shot(p, *id)).collect::<Res<_>>()?,
                None => (0..p.shots.len()).collect(),
            };
            let stem = h.path().as_deref().and_then(Path::file_stem).map_or("storyboard".into(), |s| s.to_string_lossy().into_owned());
            let files: Vec<(usize, PathBuf)> = shots.into_iter().map(|i| (i, dir.join(export::shot_file(&stem, p, i, kind)))).collect();
            // Rien n'est écrit si un seul des fichiers existe déjà.
            for (_, f) in &files {
                may_write(f, a.overwrite)?;
            }
            let width = a.width.unwrap_or(1920.0).clamp(64.0, export::MAX_PX);
            for (i, f) in &files {
                store::write_atomic(f, &export::shot_image(p, assets, *i, width, kind)?)?;
            }
            one(json!({"exported": files.iter().map(|f| &f.1).collect::<Vec<_>>()}))
        }
        "export_timeline" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                path: String,
                fps: Option<f64>,
                default_duration: Option<f64>,
                width: Option<u32>,
                #[serde(default)]
                overwrite: bool,
            }
            let a: A = parse(args)?;
            let kind = if a.path.to_lowercase().ends_with(".edl") { timeline::Kind::Edl } else { timeline::Kind::Fcpxml };
            let path = expand(&a.path, kind.ext())?;
            let rate = match a.fps {
                None => timeline::Rate::DEFAULT,
                Some(v) => timeline::Rate::parse(v).ok_or_else(|| tf!("Cadence inconnue : {v}.", v = v))?,
            };
            let fallback = a.default_duration.unwrap_or(3.0);
            if !(fallback > 0.0 && fallback <= 3600.0) {
                return Err(tr("default_duration doit être entre 0 et 3600.").into());
            }
            let o = timeline::Options { kind, rate, fallback, width: a.width.unwrap_or(1920).clamp(64, export::MAX_PX as u32) };
            let (p, assets) = h.doc().ok_or(no_project())?;
            for f in timeline::files(p, &path, &o) {
                may_write(&f, a.overwrite)?;
            }
            let n = timeline::export(p, assets, &path, &o)?;
            one(json!({"exported": path, "images": timeline::image_dir(&path), "shots": n, "shots_without_duration": timeline::missing_durations(p)}))
        }
        "import_csv" | "import_images" | "import_shots" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                path: Option<String>,
                paths: Option<Vec<String>>,
                shot_ids: Option<Vec<u64>>,
                position: Option<usize>,
            }
            let a: A = parse(args)?;
            let at = a.position.unwrap_or(usize::MAX);
            let path = || expand(a.path.as_deref().ok_or(tr("« path » manque."))?, if name == "import_shots" { store::EXT } else { "" });
            let read = |p: &Path| std::fs::read(p).map_err(|e| tf!("Lecture de « {f} » impossible : {e}", f = p.display(), e = e));
            let done = |p: &Project, r: import::Report| {
                let list: Vec<Value> = r.shots.iter().filter_map(|id| p.shot_index(*id)).map(|i| json!({"shot_id": p.shots[i].id, "number": p.shot_number(i)})).collect();
                json!({"shots": list, "new_fields": r.fields})
            };
            match name {
                "import_csv" => {
                    let t = import::parse_csv(&read(&path()?)?)?;
                    edit(h, tr("découpage importé"), |p, _| {
                        let r = import::apply_csv(p, &t, at);
                        Ok(done(p, r))
                    })
                }
                "import_shots" => {
                    let (src, from) = store::load(&path()?)?;
                    let ids = match a.shot_ids {
                        Some(ids) => ids.into_iter().map(|id| find_shot(&src, id).map(|_| id)).collect::<Res<Vec<_>>>()?,
                        None => src.shots.iter().map(|s| s.id).collect(),
                    };
                    edit(h, tr("plans copiés d'un autre projet"), |p, assets| {
                        let r = import::paste(p, assets, &import::extract(&src, &ids), &from, at);
                        Ok(done(p, r))
                    })
                }
                _ => {
                    let files = a.paths.filter(|v| !v.is_empty()).ok_or(tr("« paths » est vide."))?;
                    let data: Vec<(String, Vec<u8>)> = files
                        .iter()
                        .map(|f| {
                            let f = expand(f, "")?;
                            Ok((f.file_stem().unwrap_or_default().to_string_lossy().into_owned(), read(&f)?))
                        })
                        .collect::<Res<_>>()?;
                    edit(h, tr("images importées"), |p, assets| {
                        if p.shots.iter().all(Shot::is_blank) {
                            p.shots.clear();
                            p.sequences.clear();
                        }
                        let at = at.min(p.shots.len());
                        let mut r = import::Report::default();
                        for (k, (stem, bytes)) in data.iter().enumerate() {
                            let key = assets.import(bytes)?;
                            let img = assets.get(&key).ok_or(tr("image illisible"))?;
                            let (w, hh) = (img.w as f64, img.h as f64);
                            let mut i = ImageBody { asset: key, w, h: hh, m: Affine::IDENTITY, crop: Rect::new(0.0, 0.0, w, hh) };
                            cover(&mut i, p.frame_rect());
                            let mut nodes = vec![Node::new(if stem.is_empty() { tr("Image").to_string() } else { stem.clone() }, Kind::Image(i))];
                            adopt(p, &mut nodes);
                            let id = p.add_shot(at + k);
                            p.shots[at + k].items = nodes;
                            r.shots.push(id);
                        }
                        Ok(done(p, r))
                    })
                }
            }
        }
        "find_replace" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                find: String,
                replace: Option<String>,
                #[serde(default)]
                case_sensitive: bool,
                #[serde(default)]
                whole_word: bool,
            }
            let a: A = parse(args)?;
            let q = Query { text: a.find, case: a.case_sensitive, word: a.whole_word };
            if q.text.is_empty() {
                return Err(tr("« find » est vide.").into());
            }
            let (p, _) = h.doc().ok_or(no_project())?;
            let hits = search::find(p, &q);
            let list: Vec<Value> = hits.iter().take(200).map(|x| spot_json(&x.spot, &x.text)).collect();
            match a.replace {
                Some(with) if !hits.is_empty() => {
                    let n = hits.len();
                    edit(h, &tn!(n, "{n} texte remplacé", "{n} textes remplacés"), |p, _| {
                        let n = search::replace(p, &q, &with, None);
                        Ok(json!({"replaced": n, "before": list}))
                    })
                }
                _ => one(json!({"matches": hits.len(), "found": list})),
            }
        }
        "set_sequences" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Seq {
                #[serde(default)]
                name: String,
                target_duration: Option<String>,
                shot_ids: Vec<u64>,
            }
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                sequences: Vec<Seq>,
                numbering: Option<bool>,
            }
            let a: A = parse(args)?;
            edit(h, tr("séquences modifiées"), |p, _| {
                p.shots.iter_mut().for_each(|s| s.seq = None);
                let mut old = std::mem::take(&mut p.sequences);
                for q in &a.sequences {
                    let at: Vec<usize> = q.shot_ids.iter().map(|id| find_shot(p, *id)).collect::<Res<_>>()?;
                    let (Some(lo), Some(hi)) = (at.iter().min(), at.iter().max()) else {
                        return Err(tr("Une séquence contient au moins un plan.").into());
                    };
                    if at.iter().any(|i| p.shots[*i].seq.is_some()) {
                        return Err(tr("Un plan ne peut être que dans une séquence.").into());
                    }
                    if hi - lo + 1 != at.len() {
                        return Err(tr("Les plans d'une séquence doivent se suivre : déplace-les d'abord (move_shot).").into());
                    }
                    let Some(id) = p.make_sequence(&q.shot_ids, &q.name) else { continue };
                    // Une séquence de même nom garde son identité et sa durée visée.
                    let was = old.iter().position(|o| fold(&o.name) == fold(&q.name)).map(|k| old.remove(k));
                    if let Some(s) = p.sequence_mut(id) {
                        if let Some(o) = &was {
                            (s.id, s.target) = (o.id, o.target.clone());
                        }
                        if let Some(t) = &q.target_duration {
                            s.target = target(t)?;
                        }
                    }
                    if let Some(o) = was {
                        p.shots.iter_mut().filter(|s| s.seq == Some(id)).for_each(|s| s.seq = Some(o.id));
                    }
                }
                p.seq_numbers = a.numbering.unwrap_or(true);
                let numbers: Vec<Value> = (0..p.shots.len()).map(|i| json!({"shot_id": p.shots[i].id, "number": p.shot_number(i)})).collect();
                Ok(json!({"sequences": sequences_json(p), "shots": numbers}))
            })
        }
        "set_layout" => {
            let a: SetupArgs = parse(args)?;
            if !a.shots.is_empty() {
                return Err(tr("Utilise add_shots pour ajouter des plans.").into());
            }
            edit(h, tr("mise en page modifiée"), |p, _| {
                apply_setup(p, &a)?;
                Ok(json!({"page_format": p.setup.page, "orientation": p.setup.orientation, "ratio": p.setup.ratio.label(), "per_page": p.setup.per_page, "pages": p.page_count(), "frame_height": round(p.frame_h())}))
            })
        }
        "set_fields" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                fields: Vec<FieldArgs>,
            }
            let a: A = parse(args)?;
            edit(h, tr("champs modifiés"), |p, _| {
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
                return Err(tr("« shots » est vide.").into());
            }
            let n = a.shots.len();
            edit(h, &tn!(n, "{n} plan ajouté", "{n} plans ajoutés"), |p, _| {
                if p.shots.iter().all(Shot::is_blank) {
                    p.shots.clear();
                }
                let at = a.position.unwrap_or(usize::MAX).min(p.shots.len());
                let mut ids = Vec::new();
                for (k, s) in a.shots.iter().enumerate() {
                    if s.shot_id.is_some() {
                        return Err(tr("shot_id n'a pas de sens pour un nouveau plan : utilise update_shots.").into());
                    }
                    let id = p.add_shot(at + k);
                    ids.push(id);
                    fill_shot(p, at + k, s)?;
                }
                p.fix_sequences();
                let out: Vec<Value> = ids.iter().filter_map(|id| p.shot_index(*id)).map(|i| json!({"shot_id": p.shots[i].id, "number": p.shot_number(i)})).collect();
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
            edit(h, &tn!(n, "{n} plan modifié", "{n} plans modifiés"), |p, _| {
                for s in &a.shots {
                    let i = find_shot(p, s.shot_id.ok_or(tr("« shot_id » manque."))?)?;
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
            edit(h, tr("plan déplacé"), |p, _| {
                let i = find_shot(p, a.shot_id)?;
                let to = a.position.min(p.shots.len() - 1);
                p.move_shot(i, if to > i { to + 1 } else { to });
                Ok(json!({"order": p.shots.iter().map(|s| s.id).collect::<Vec<_>>()}))
            })
        }
        "duplicate_shot" => {
            let a: ShotRef = parse(args)?;
            edit(h, tr("plan dupliqué"), |p, _| {
                let i = find_shot(p, a.shot_id)?;
                let id = p.duplicate_shot(i).ok_or(tr("plan introuvable"))?;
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
            edit(h, &tn!(n, "{n} plan supprimé", "{n} plans supprimés"), |p, _| {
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
            edit(h, &tn!(n, "{n} objet dessiné", "{n} objets dessinés"), |p, assets| {
                find_board(p, a.shot_id)?;
                let mut out = Vec::new();
                for (k, it) in items.iter().enumerate() {
                    let (mut nodes, behind) = make(it, p.board_rect(a.shot_id), p.lang, assets).map_err(|e| tf!("Objet {k} : {e}", k = k, e = e))?;
                    adopt(p, &mut nodes);
                    out.extend(nodes.iter().map(|n| json!({"id": n.id, "name": n.name})));
                    // Une caméra vue de dessus posée sur un plan au sol est reconnue comme caméra.
                    let camera = it.preset.as_deref().and_then(presets::by_name).is_some_and(|x| presets::is_camera(&x.name));
                    if camera && let Some(f) = p.floor_mut(a.shot_id) {
                        f.cameras.extend(nodes.iter().map(|n| (n.id, None)));
                    }
                    let s = p.board_mut(a.shot_id).unwrap();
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
            edit(h, &tn!(n, "{n} objet modifié", "{n} objets modifiés"), |p, _| {
                find_board(p, a.shot_id)?;
                let mut out = Vec::new();
                for c in &items {
                    let list = p.board_mut(a.shot_id).unwrap();
                    let node = find_mut(list, c.id).ok_or_else(|| missing(c.id))?;
                    if node.locked && c.locked != Some(false) {
                        return Err(tf!("L'objet {id} est verrouillé par l'utilisateur.", id = c.id));
                    }
                    change(node, c)?;
                    if let Some(o) = &c.order {
                        let (list, at) = parent_list(list, c.id).ok_or_else(|| missing(c.id))?;
                        let node = list.remove(at);
                        match o.as_str() {
                            "front" => list.push(node),
                            "back" => list.insert(0, node),
                            _ => return Err(tr("order doit valoir « front » ou « back ».").into()),
                        }
                    }
                    out.extend(p.board(a.shot_id).and_then(|l| find(l, c.id)).map(node_json));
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
                return Err(tr("Donne ids, ou all.").into());
            }
            edit(h, tr("objets supprimés"), |p, _| {
                find_board(p, a.shot_id)?;
                let list = p.board_mut(a.shot_id).unwrap();
                if a.all {
                    list.clear();
                }
                for id in &a.ids {
                    if find(list, *id).is_some_and(|n| n.locked) {
                        return Err(tf!("L'objet {id} est verrouillé par l'utilisateur.", id = id));
                    }
                    remove(list, *id).ok_or_else(|| missing(*id))?;
                }
                Ok(json!({"remaining": list.len()}))
            })
        }
        "add_master" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                name: String,
                base_id: Option<u64>,
                from_shot_id: Option<u64>,
                item_ids: Option<Vec<u64>>,
            }
            let a: A = parse(args)?;
            edit(h, tr("gabarit créé"), |p, _| {
                let mut taken = Vec::new();
                if let Some(s) = a.from_shot_id {
                    let i = find_shot(p, s)?;
                    let items = &mut p.shots[i].items;
                    let ids: Vec<u64> = a.item_ids.clone().unwrap_or_else(|| items.iter().map(|n| n.id).collect());
                    for id in ids {
                        let at = items.iter().position(|n| n.id == id).ok_or_else(|| missing(id))?;
                        taken.push(items.remove(at));
                    }
                }
                let id = p.add_master(&a.name, taken);
                if let Some(b) = a.base_id {
                    find_master(p, b)?;
                    p.master_mut(id).unwrap().base = Some(b);
                }
                if let Some(s) = a.from_shot_id {
                    p.apply_master(id, &[s]);
                }
                Ok(json!({"master_id": id, "masters": masters_json(p)}))
            })
        }
        "update_master" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                master_id: u64,
                name: Option<String>,
                base_id: Option<u64>,
                delete: Option<String>,
            }
            let a: A = parse(args)?;
            edit(h, tr("gabarit modifié"), |p, _| {
                find_master(p, a.master_id)?;
                if let Some(n) = &a.name {
                    p.master_mut(a.master_id).unwrap().name = n.trim().into();
                }
                match a.base_id {
                    Some(0) => p.master_mut(a.master_id).unwrap().base = None,
                    Some(b) => {
                        find_master(p, b)?;
                        if !p.can_base(a.master_id, b) {
                            return Err(tr("Refusé : ce gabarit s'appuierait sur lui-même (boucle).").into());
                        }
                        p.master_mut(a.master_id).unwrap().base = Some(b);
                    }
                    None => {}
                }
                match a.delete.as_deref() {
                    Some("remove") => p.delete_master(a.master_id, Unlink::Remove),
                    Some("detach") => p.delete_master(a.master_id, Unlink::Detach),
                    Some(_) => return Err(tr("delete doit valoir « remove » ou « detach ».").into()),
                    None => {}
                }
                Ok(json!({"masters": masters_json(p)}))
            })
        }
        "apply_master" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                master_id: u64,
                shot_ids: Vec<u64>,
                dx: Option<f64>,
                dy: Option<f64>,
                scale: Option<f64>,
                flip: Option<bool>,
                #[serde(default)]
                remove: bool,
                #[serde(default)]
                detach: bool,
            }
            let a: A = parse(args)?;
            edit(h, tr("gabarit appliqué"), |p, _| {
                find_master(p, a.master_id)?;
                for s in &a.shot_ids {
                    find_shot(p, *s)?;
                }
                if a.remove || a.detach {
                    for s in &a.shot_ids {
                        if a.detach { p.detach_master(*s, a.master_id) } else { p.unapply_master(*s, a.master_id) }
                    }
                } else {
                    p.apply_master(a.master_id, &a.shot_ids);
                    for s in p.shots.iter_mut().filter(|s| a.shot_ids.contains(&s.id)) {
                        let u = s.masters.iter_mut().find(|u| u.master == a.master_id).unwrap();
                        u.dx = a.dx.map(num).unwrap_or(u.dx).clamp(-FAR, FAR);
                        u.dy = a.dy.map(num).unwrap_or(u.dy).clamp(-FAR, FAR);
                        u.scale = a.scale.map(num).unwrap_or(u.scale).clamp(0.05, 20.0);
                        u.flip = a.flip.unwrap_or(u.flip);
                    }
                }
                Ok(json!({"masters": masters_json(p)}))
            })
        }
        "floor_plan" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Cam {
                item_id: u64,
                shot_id: Option<u64>,
            }
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                sequence: Option<String>,
                #[serde(default)]
                cameras: Vec<Cam>,
                axis: Option<Vec<u64>>,
            }
            let a: A = parse(args)?;
            edit(h, tr("plan au sol"), |p, _| {
                let seq = match a.sequence.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    None => None,
                    Some(name) => Some(
                        p.sequences
                            .iter()
                            .find(|q| fold(&q.name) == fold(name))
                            .map(|q| q.id)
                            .ok_or_else(|| tf!("Séquence inconnue : « {nom} ».", nom = name))?,
                    ),
                };
                let id = p.ensure_floor(seq);
                for c in &a.cameras {
                    if !p.floor(id).unwrap().items.iter().any(|n| n.id == c.item_id) {
                        return Err(missing(c.item_id));
                    }
                    let shot = c.shot_id.filter(|s| *s != 0);
                    if let Some(s) = shot {
                        find_shot(p, s)?;
                    }
                    p.floor_mut(id).unwrap().cameras.insert(c.item_id, shot);
                }
                match a.axis.as_deref() {
                    Some([]) => p.floor_mut(id).unwrap().axis = None,
                    Some([x, y]) => {
                        for k in [x, y] {
                            if !p.floor(id).unwrap().items.iter().any(|n| n.id == *k) {
                                return Err(missing(*k));
                            }
                        }
                        p.floor_mut(id).unwrap().axis = Some([*x, *y]);
                    }
                    Some(_) => return Err(tr("axis : deux objets, ou [] pour retirer l'axe.").into()),
                    None => {}
                }
                Ok(floor_json(p, p.floor(id).unwrap()))
            })
        }
        "set_perspective" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct A {
                shot_ids: Vec<u64>,
                points: Option<Vec<[f64; 2]>>,
                density: Option<u32>,
                opacity: Option<f64>,
            }
            let a: A = parse(args)?;
            edit(h, tr("grille de perspective"), |p, _| {
                let frame = p.frame_rect();
                for s in &a.shot_ids {
                    let i = find_shot(p, *s)?;
                    let g = &mut p.shots[i].persp;
                    match a.points.as_deref() {
                        Some([]) => *g = None,
                        Some(pts) if pts.len() <= Perspective::MAX_POINTS => {
                            let mut x = g.take().unwrap_or_else(|| Perspective::new(pts.len(), frame));
                            x.points = pts.iter().map(|q| Point::new(num(q[0]).clamp(-FAR, FAR), num(q[1]).clamp(-FAR, FAR))).collect();
                            *g = Some(x);
                        }
                        Some(_) => return Err(tr("points : de 1 à 3 points de fuite.").into()),
                        None if g.is_none() => *g = Some(Perspective::new(1, frame)),
                        None => {}
                    }
                    if let Some(x) = g {
                        x.density = a.density.unwrap_or(x.density);
                        x.opacity = a.opacity.unwrap_or(x.opacity);
                        x.sanitize(frame);
                    }
                }
                Ok(json!({"shots": a.shot_ids.iter().filter_map(|s| p.shot_index(*s)).map(|i| shot_json(p, i)).collect::<Vec<_>>()}))
            })
        }
        "undo" => {
            parse::<Nothing>(args)?;
            h.doc().ok_or(no_project())?;
            h.undo()?;
            one(project_json(h))
        }
        _ => Err(tf!("Outil inconnu : {nom}", nom = name)),
    }
}

/// Endroit d'un texte trouvé.
fn spot_json(s: &search::Spot, text: &str) -> Value {
    use search::Spot::*;
    let mut v = match s {
        Title => json!({"field": "title"}),
        Subtitle => json!({"field": "subtitle"}),
        Credits => json!({"field": "credits"}),
        Sequence(_) => json!({"field": "sequence"}),
        Number(id) => json!({"shot_id": id, "field": "number"}),
        Duration(id) => json!({"shot_id": id, "field": "duration"}),
        Field(id, f) => json!({"shot_id": id, "field": f}),
        Place(id) => json!({"shot_id": id, "field": "place"}),
        Day(id) => json!({"day_id": id, "field": "day"}),
        Drawn(id, node) => json!({"shot_id": id, "item": node}),
        Master(id, node) => json!({"master_id": id, "item": node}),
        Floor(id, node) => json!({"floor_id": id, "item": node}),
    };
    v["text"] = text.into();
    v
}

fn missing(id: u64) -> String {
    tf!("Objet introuvable : id {id}. Les identifiants sont dans get_shot.", id = id)
}

fn fold_spaces(s: &str) -> String {
    s.replace('\u{a0}', " ")
}

fn set_field(p: &mut Project, f: &FieldArgs) -> Res<()> {
    let id = match &f.id {
        Some(k) => find_field(&p.setup, k)?,
        None => {
            let label = f.label.clone().filter(|l| !l.trim().is_empty()).ok_or(tr("« label » manque pour un nouveau champ."))?;
            let id = p.setup.new_field_id();
            p.setup.fields.push(FieldDef { id: id.clone(), label, place: Place::Below, kind: FieldKind::Text, options: Vec::new(), visible: true, lines: 1, spoken: None });
            id
        }
    };
    let i = p.setup.fields.iter().position(|d| d.id == id).ok_or(tr("champ introuvable"))?;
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
    d.spoken = f.spoken.or(d.spoken);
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
