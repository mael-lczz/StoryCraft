//! Fichiers : projets `.storycraft`, modèles, presets personnels, réglages, récupération.

use crate::assets::Assets;
use crate::i18n::{self, Lang};
use crate::model::*;
use crate::node::{Kind, Node, Style};
use crate::{tf, tr};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub const EXT: &str = "storycraft";
const MANIFEST: &str = "project.json";
const MAX_JSON: u64 = 256 << 20;
const MAX_ASSET: u64 = 256 << 20;

// --- Projet --------------------------------------------------------------------------------------

/// Conteneur zip : `project.json` et `images/<clé>.(png|jpg)`.
pub fn encode(p: &Project, assets: &Assets) -> Result<Vec<u8>, String> {
    let err = |e: zip::result::ZipError| tf!("Écriture impossible : {e}", e = e);
    let fixed = finite(p);
    let p = fixed.as_ref().unwrap_or(p);
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let deflate = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let store = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    z.start_file(MANIFEST, deflate).map_err(err)?;
    let json = serde_json::to_vec_pretty(p).map_err(|e| e.to_string())?;
    z.write_all(&json).map_err(|e| e.to_string())?;
    for key in p.used_assets() {
        if let Some(a) = assets.get(&key) {
            z.start_file(format!("images/{key}.{}", a.ext()), store).map_err(err)?;
            z.write_all(&a.bytes).map_err(|e| e.to_string())?;
        }
    }
    Ok(z.finish().map_err(err)?.into_inner())
}

/// Le JSON ne sait pas écrire NaN ni l'infini : un objet dégénéré (indessinable) rendrait le fichier
/// illisible. Renvoie une copie sans ces objets, ou `None` si tout va bien.
fn finite(p: &Project) -> Option<Project> {
    fn ok(n: &Node) -> bool {
        n.rot.is_finite()
            && n.opacity.is_finite()
            && match &n.kind {
                Kind::Path { paths, style } => {
                    style.width.is_finite()
                        && style.dash.is_none_or(|d| d.iter().all(|v| v.is_finite()))
                        && paths.iter().flat_map(|s| &s.anchors).all(|a| {
                            a.p.is_finite() && a.hin.is_none_or(|h| h.is_finite()) && a.hout.is_none_or(|h| h.is_finite())
                        })
                }
                Kind::Text(t) => t.size.is_finite() && t.m.is_finite(),
                Kind::Image(i) => i.w.is_finite() && i.h.is_finite() && i.m.is_finite() && i.crop.is_finite(),
                Kind::Group { children } => children.iter().all(ok),
            }
    }
    fn prune(nodes: &mut Vec<Node>) {
        nodes.retain_mut(|n| {
            if let Kind::Group { children } = &mut n.kind {
                prune(children);
                return n.rot.is_finite() && n.opacity.is_finite() && !children.is_empty();
            }
            ok(n)
        });
    }
    let r = p.setup.ratio;
    let bad_ratio = !(r.w.is_finite() && r.h.is_finite());
    if !bad_ratio && p.shots.iter().flat_map(|s| &s.items).all(ok) {
        return None;
    }
    let mut p = p.clone();
    if bad_ratio {
        p.setup.ratio = Ratio::PRESETS[0];
    }
    for s in &mut p.shots {
        prune(&mut s.items);
    }
    Some(p)
}

pub fn decode(data: &[u8]) -> Result<(Project, Assets), String> {
    let bad = tr("Ce fichier n'est pas un projet StoryCraft valide.");
    let mut z = zip::ZipArchive::new(Cursor::new(data)).map_err(|_| bad.to_string())?;
    let mut json = Vec::new();
    z.by_name(MANIFEST).map_err(|_| bad.to_string())?.take(MAX_JSON).read_to_end(&mut json).map_err(|e| e.to_string())?;
    let version = serde_json::from_slice::<serde_json::Value>(&json).map_err(|e| format!("{bad} ({e})"))?["format"].as_u64().unwrap_or(0);
    if version > FORMAT_VERSION as u64 {
        return Err(tr("Ce projet vient d'une version plus récente de StoryCraft.").into());
    }
    let mut p: Project = serde_json::from_slice(&json).map_err(|e| format!("{bad} ({e})"))?;
    sanitize(&mut p);
    let mut assets = Assets::default();
    for i in 0..z.len() {
        let f = z.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().map_err(|e| e.to_string())?.to_string();
        let Some(key) = name.strip_prefix("images/").and_then(|n| n.rsplit_once('.')).map(|(k, _)| k.to_string()) else { continue };
        let mut b = Vec::new();
        f.take(MAX_ASSET).read_to_end(&mut b).map_err(|e| e.to_string())?;
        assets.restore(&key, b)?;
    }
    Ok((p, assets))
}

/// Répare ce qu'un fichier retouché à la main pourrait casser.
fn sanitize(p: &mut Project) {
    if !PER_PAGE.contains(&p.setup.per_page) {
        p.setup.per_page = 2;
    }
    let r = p.setup.ratio;
    if !(r.w > 0.0 && r.h > 0.0 && (r.w / r.h).is_finite()) {
        p.setup.ratio = Ratio::PRESETS[0];
    }
    p.format = FORMAT_VERSION;
    let mut max = p.sequences.iter().map(|s| s.id).max().unwrap_or(0);
    for s in &mut p.shots {
        max = max.max(s.id);
        for n in &mut s.items {
            n.walk_mut(&mut |n| {
                max = max.max(n.id);
                n.opacity = n.opacity.clamp(0.0, 1.0);
            });
        }
    }
    p.next_id = p.next_id.max(max + 1);
    p.fix_sequences();
}

/// Écriture atomique : fichier temporaire voisin puis renommage.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    let err = |e: std::io::Error| tf!("Écriture de « {f} » impossible : {e}", f = path.display(), e = e);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(err)?;
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    // Deux écritures simultanées du même fichier ne partagent pas leur fichier temporaire.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".{name}.{}-{n}.tmp", std::process::id()));
    let res = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res.map_err(err)
}

pub fn save(path: &Path, p: &Project, assets: &Assets) -> Result<(), String> {
    write_atomic(path, &encode(p, assets)?)
}

pub fn load(path: &Path) -> Result<(Project, Assets), String> {
    decode(&std::fs::read(path).map_err(|e| tf!("Lecture de « {f} » impossible : {e}", f = path.display(), e = e))?)
}

// --- Dossier de données --------------------------------------------------------------------------

/// Dossier de données de l'app (`STORYCRAFT_HOME` le remplace, pour les tests).
pub fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("STORYCRAFT_HOME") {
        return d.into();
    }
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("StoryCraft")
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}
fn write_json<T: Serialize>(path: &Path, v: &T) -> Result<(), String> {
    write_atomic(path, &serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
}

/// Repères de composition, dessinés par l'interface seulement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Guides {
    pub thirds: bool,
    pub center: bool,
    /// Zones sûres action et titre.
    pub safe: bool,
    /// Cadre 9:16 et sa zone sûre.
    pub vertical: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub recent: Vec<PathBuf>,
    pub autosave: bool,
    pub scale_strokes: bool,
    pub last_dir: Option<PathBuf>,
    /// La connexion aux agents IA a déjà été proposée.
    pub agents_asked: bool,
    /// Langue de l'interface ; `None` : celle du système.
    pub lang: Option<Lang>,
    /// Langue des nouveaux projets ; `None` : celle de l'interface.
    pub project_lang: Option<Lang>,
    /// Magnétisme.
    pub snap: bool,
    /// Modèle proposé pour un nouveau projet (`Template::id`).
    pub template: String,
    /// Style et corps de texte au lancement.
    pub style: Style,
    pub text_size: f64,
    /// Suggestions des champs d'origine des nouveaux projets, par langue puis par champ.
    pub suggestions: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    pub theme: Theme,
    /// Dossiers proposés ; `None` : le dernier utilisé.
    pub save_dir: Option<PathBuf>,
    pub export_dir: Option<PathBuf>,
    /// Délai de la sauvegarde automatique, en secondes.
    pub autosave_delay: u32,
    /// Copie de récupération des projets jamais enregistrés.
    pub recovery: bool,
    /// Raccourcis modifiés, par commande ; vide : aucun raccourci.
    pub shortcuts: BTreeMap<String, String>,
    pub guides: Guides,
    /// Calque fantôme du plan précédent.
    pub ghost: bool,
    pub ghost_opacity: f64,
    /// Nombre de versions gardées par projet ; 0 : aucune.
    pub versions: usize,
    pub check_updates: bool,
    /// La recherche de mises à jour a déjà été proposée.
    pub updates_asked: bool,
    /// Dernière vérification, en secondes depuis 1970.
    pub last_check: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            recent: Vec::new(),
            autosave: true,
            scale_strokes: true,
            last_dir: None,
            agents_asked: false,
            lang: None,
            project_lang: None,
            snap: true,
            template: String::new(),
            style: Style::default(),
            text_size: 60.0,
            suggestions: BTreeMap::new(),
            theme: Theme::Dark,
            save_dir: None,
            export_dir: None,
            autosave_delay: 4,
            recovery: true,
            shortcuts: BTreeMap::new(),
            guides: Guides::default(),
            ghost: false,
            ghost_opacity: 0.25,
            versions: 40,
            check_updates: false,
            updates_asked: false,
            last_check: 0,
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        read_json(&data_dir().join("settings.json")).unwrap_or_default()
    }
    pub fn save(&self) -> Result<(), String> {
        write_json(&data_dir().join("settings.json"), self)
    }
    /// Langue de l'interface.
    pub fn ui_lang(&self) -> Lang {
        // Les tests imposent la langue par l'environnement.
        let forced = std::env::var("STORYCRAFT_LANG").ok().and_then(|c| Lang::from_code(&c));
        forced.or(self.lang).unwrap_or_else(Lang::system)
    }
    /// Langue des nouveaux projets.
    pub fn new_lang(&self) -> Lang {
        self.project_lang.unwrap_or_else(i18n::ui)
    }
    /// Réglages d'un nouveau projet de langue `lang` : champs traduits, suggestions personnelles.
    pub fn setup(&self, t: &Template, lang: Lang) -> Setup {
        let mut s = t.setup.clone();
        s.translate(t.lang, lang);
        if t.builtin()
            && let Some(mine) = self.suggestions.get(lang.code())
        {
            for f in &mut s.fields {
                if let Some(o) = mine.get(&f.id) {
                    f.options = o.clone();
                    f.kind = if o.is_empty() { FieldKind::Text } else { FieldKind::List };
                }
            }
        }
        s
    }
    pub fn push_recent(&mut self, p: &Path) {
        self.recent.retain(|r| r != p);
        self.recent.insert(0, p.into());
        self.recent.truncate(10);
    }
}

fn file_stem(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == ' ' { c } else { '_' }).collect();
    let s: String = s.trim().chars().take(60).collect::<String>().trim_end().to_string();
    if s.is_empty() { tr("sans-nom").into() } else { s }
}

fn list_json<T: serde::de::DeserializeOwned>(dir: &Path) -> Vec<(PathBuf, T)> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    v.retain(|p| p.extension().is_some_and(|e| e == "json"));
    v.sort();
    v.into_iter().filter_map(|p| Some((p.clone(), read_json(&p)?))).collect()
}

// --- Modèles de mise en page ---------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Template {
    pub name: String,
    pub setup: Setup,
    /// Langue des champs.
    #[serde(default)]
    pub lang: Lang,
    /// Désignation stable, quelle que soit la langue : « 2-16:9-portrait », « user:<nom> ».
    #[serde(skip)]
    pub id: String,
}

impl Template {
    pub fn builtin(&self) -> bool {
        !self.id.starts_with("user:")
    }
    /// Modèle par usage : pub, clip, interview…
    pub fn by_use(&self) -> bool {
        self.id.starts_with("use-")
    }
}

pub fn templates_dir() -> PathBuf {
    data_dir().join("modeles")
}
pub fn templates() -> Vec<(PathBuf, Template)> {
    let mut v: Vec<(PathBuf, Template)> = list_json(&templates_dir());
    for (_, t) in &mut v {
        t.id = format!("user:{}", t.name);
    }
    v
}
pub fn save_template(t: &Template) -> Result<PathBuf, String> {
    let path = templates_dir().join(format!("{}.json", file_stem(&t.name)));
    write_json(&path, t)?;
    Ok(path)
}

/// Modèles fournis, nommés dans la langue `lang` ; leurs champs sont en français, la langue des clés.
pub fn builtin_templates_in(lang: Lang) -> Vec<Template> {
    let d = Setup::default;
    let hide = |mut s: Setup, keep: &[&str]| {
        for f in &mut s.fields {
            f.visible = keep.contains(&f.id.as_str());
        }
        s
    };
    let t = |id: &str, name: &str, setup| Template { name: name.into(), setup, lang: Lang::FR, id: id.into() };
    // Champs d'un modèle par usage : ceux cités, dans cet ordre, puis les autres, masqués.
    let pick = |mut s: Setup, keep: &[&str]| {
        let mut all: Vec<FieldDef> = std::mem::take(&mut s.fields).into_iter().chain(extra_fields().into_iter().filter(|f| keep.contains(&f.id.as_str()))).collect();
        for f in &mut all {
            f.visible = keep.contains(&f.id.as_str());
        }
        all.sort_by_key(|f| keep.iter().position(|k| *k == f.id).unwrap_or(keep.len()));
        Setup { fields: all, ..s }
    };
    // À 6 cases, les champs essentiels seulement : l'image reste grande.
    let six = ["action", "texte", "voix", "sfx", "valeur", "mouvement"];
    let vertical = Ratio::PRESETS[1];
    vec![
        t("2-16:9-portrait", lang.tr("2 cases 16:9, page\u{a0}portrait"), d()),
        t("4-16:9-landscape", lang.tr("4 cases 16:9, page\u{a0}paysage"), Setup { orientation: Orientation::Landscape, per_page: 4, ..d() }),
        t("6-16:9-portrait", lang.tr("6 cases 16:9, page\u{a0}portrait"), hide(Setup { per_page: 6, ..d() }, &six)),
        t("6-16:9-landscape", lang.tr("6 cases 16:9, page\u{a0}paysage"), hide(Setup { orientation: Orientation::Landscape, per_page: 6, ..d() }, &six)),
        t(
            "9-16:9-landscape",
            lang.tr("9 cases 16:9, page\u{a0}paysage"),
            hide(Setup { orientation: Orientation::Landscape, per_page: 9, ..d() }, &["action", "texte", "valeur", "mouvement"]),
        ),
        t("2-9:16-portrait", lang.tr("2 cases 9:16, page\u{a0}portrait"), Setup { ratio: vertical, ..d() }),
        t("4-9:16-portrait", lang.tr("4 cases 9:16, page\u{a0}portrait"), Setup { ratio: vertical, per_page: 4, ..d() }),
        t("6-9:16-portrait", lang.tr("6 cases 9:16, page\u{a0}portrait"), hide(Setup { ratio: vertical, per_page: 6, ..d() }, &six)),
        t(
            "4-2.39:1-landscape",
            lang.tr("4 cases 2.39:1, page\u{a0}paysage"),
            Setup { ratio: Ratio::PRESETS[5], per_page: 4, orientation: Orientation::Landscape, ..d() },
        ),
        t(
            "use-ad",
            lang.tr("Publicité"),
            pick(
                Setup { orientation: Orientation::Landscape, per_page: 4, ..d() },
                &["action", "accroche", "texte", "voix", "musique", "sfx", "valeur", "mouvement", "transition"],
            ),
        ),
        t(
            "use-clip",
            lang.tr("Clip musical"),
            pick(Setup { orientation: Orientation::Landscape, per_page: 9, ..d() }, &["action", "paroles", "valeur", "mouvement", "transition"]),
        ),
        t(
            "use-vertical",
            lang.tr("Vertical réseaux sociaux"),
            pick(Setup { ratio: vertical, orientation: Orientation::Landscape, per_page: 4, ..d() }, &["accroche", "action", "texte", "voix", "appel", "valeur"]),
        ),
        t(
            "use-short",
            lang.tr("Court métrage"),
            pick(
                Setup { ratio: Ratio::PRESETS[5], orientation: Orientation::Landscape, per_page: 4, ..d() },
                &["action", "dialogue", "sfx", "lieu", "valeur", "hauteur", "mouvement", "focale", "raccord", "transition"],
            ),
        ),
        t("use-interview", lang.tr("Interview"), pick(Setup { per_page: 4, ..d() }, &["question", "reponse", "texte", "lieu", "valeur", "hauteur", "focale"])),
    ]
}

pub fn builtin_templates() -> Vec<Template> {
    builtin_templates_in(i18n::ui())
}

// --- Presets personnels --------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserPreset {
    pub name: String,
    pub nodes: Vec<Node>,
    /// Images utilisées, en base64.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub images: BTreeMap<String, String>,
}

impl UserPreset {
    pub fn new(name: String, nodes: Vec<Node>, assets: &Assets) -> Self {
        let mut images = BTreeMap::new();
        for n in &nodes {
            n.walk(&mut |n| {
                if let Kind::Image(i) = &n.kind
                    && let Some(a) = assets.get(&i.asset)
                {
                    images.insert(i.asset.clone(), base64::engine::general_purpose::STANDARD.encode(&a.bytes));
                }
            });
        }
        UserPreset { name, nodes, images }
    }
    pub fn restore_images(&self, assets: &mut Assets) {
        for (k, b) in &self.images {
            if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b) {
                let _ = assets.restore(k, bytes);
            }
        }
    }
}

pub fn presets_dir() -> PathBuf {
    data_dir().join("presets")
}
pub fn user_presets() -> Vec<(PathBuf, UserPreset)> {
    list_json(&presets_dir())
}
pub fn save_user_preset(p: &UserPreset) -> Result<PathBuf, String> {
    let stem = file_stem(&p.name);
    let path = (1..)
        .map(|i| presets_dir().join(if i == 1 { format!("{stem}.json") } else { format!("{stem} {i}.json") }))
        .find(|p| !p.exists())
        .unwrap();
    write_json(&path, p)?;
    Ok(path)
}

// --- Récupération --------------------------------------------------------------------------------

pub fn recovery_dir() -> PathBuf {
    data_dir().join("recuperation")
}

/// Projets non enregistrés laissés par une session précédente, du plus récent au plus ancien.
pub fn recoveries() -> Vec<PathBuf> {
    let mut v: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(recovery_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == EXT))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    v.sort();
    v.into_iter().rev().map(|x| x.1).collect()
}

// --- Historique de versions ----------------------------------------------------------------------

/// Écart minimal entre deux versions, à la sauvegarde automatique et à l'enregistrement.
pub const VERSION_GAP_AUTO: Duration = Duration::from_secs(600);
pub const VERSION_GAP_SAVE: Duration = Duration::from_secs(60);

pub fn versions_dir() -> PathBuf {
    data_dir().join("versions")
}

/// Dossier des versions du projet enregistré dans `path`.
fn version_dir(path: &Path) -> PathBuf {
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    // FNV-1a : le même d'une version de l'app à l'autre.
    let hash = path.to_string_lossy().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    versions_dir().join(format!("{hash:016x}"))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Version {
    pub file: PathBuf,
    pub when: SystemTime,
}

/// Versions du projet enregistré dans `path`, de la plus récente à la plus ancienne.
pub fn versions(path: &Path) -> Vec<Version> {
    let mut v: Vec<Version> = std::fs::read_dir(version_dir(path))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let file = e.path();
            let ms: u64 = file.file_name()?.to_str()?.strip_suffix(&format!(".{EXT}"))?.parse().ok()?;
            Some(Version { file, when: SystemTime::UNIX_EPOCH + Duration::from_millis(ms) })
        })
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.when));
    v
}

/// Garde une version du projet, si la dernière a plus de `gap` et diffère. Les images, communes à toutes les
/// versions, ne sont écrites qu'une fois.
pub fn keep_version(path: &Path, p: &Project, assets: &Assets, gap: Duration, max: usize) -> Result<bool, String> {
    if max == 0 {
        return Ok(false);
    }
    let list = versions(path);
    let now = SystemTime::now();
    if list.first().is_some_and(|v| now.duration_since(v.when).unwrap_or_default() < gap) {
        return Ok(false);
    }
    let data = encode(p, &Assets::default())?;
    if list.first().is_some_and(|v| std::fs::read(&v.file).is_ok_and(|d| d == data)) {
        return Ok(false);
    }
    let dir = version_dir(path);
    for key in p.used_assets() {
        if let Some(a) = assets.get(&key) {
            let f = dir.join("images").join(format!("{key}.{}", a.ext()));
            if !f.exists() {
                write_atomic(&f, &a.bytes)?;
            }
        }
    }
    let mut ms = now.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis();
    while dir.join(format!("{ms}.{EXT}")).exists() {
        ms += 1;
    }
    write_atomic(&dir.join(format!("{ms}.{EXT}")), &data)?;
    prune_versions(path, max);
    Ok(true)
}

/// Retire les versions en trop : celles dont les voisines sont les plus proches dans le temps. La plus
/// ancienne et les plus récentes restent.
fn prune_versions(path: &Path, max: usize) {
    let mut list = versions(path);
    if list.len() <= max {
        return;
    }
    while list.len() > max {
        let recent = (max / 2).min(8);
        let i = (recent.max(1)..list.len() - 1)
            .min_by_key(|i| list[i - 1].when.duration_since(list[i + 1].when).unwrap_or_default())
            .unwrap_or(list.len() - 1);
        let _ = std::fs::remove_file(list.remove(i).file);
    }
    // Images qu'aucune version n'utilise plus.
    let used: std::collections::HashSet<String> = list.iter().filter_map(|v| load(&v.file).ok()).flat_map(|x| x.0.used_assets()).collect();
    for e in std::fs::read_dir(version_dir(path).join("images")).into_iter().flatten().flatten() {
        let f = e.path();
        if f.file_stem().is_none_or(|s| !used.contains(s.to_string_lossy().as_ref())) {
            let _ = std::fs::remove_file(f);
        }
    }
}

pub fn load_version(file: &Path) -> Result<(Project, Assets), String> {
    let (p, mut assets) = load(file)?;
    let dir = file.with_file_name("images");
    for key in p.used_assets() {
        for ext in ["png", "jpg"] {
            if let Ok(b) = std::fs::read(dir.join(format!("{key}.{ext}"))) {
                assets.restore(&key, b)?;
            }
        }
    }
    Ok((p, assets))
}

/// Oublie toutes les versions du projet enregistré dans `path`.
pub fn clear_versions(path: &Path) {
    let _ = std::fs::remove_dir_all(version_dir(path));
}
