//! Fichiers : projets `.storycraft`, modèles, presets personnels, réglages, récupération.

use crate::assets::Assets;
use crate::model::*;
use crate::node::{Kind, Node};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const EXT: &str = "storycraft";
const MANIFEST: &str = "project.json";
const MAX_JSON: u64 = 256 << 20;
const MAX_ASSET: u64 = 256 << 20;

// --- Projet --------------------------------------------------------------------------------------

/// Conteneur zip : `project.json` et `images/<clé>.(png|jpg)`.
pub fn encode(p: &Project, assets: &Assets) -> Result<Vec<u8>, String> {
    let err = |e: zip::result::ZipError| format!("Écriture impossible : {e}");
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
                return n.rot.is_finite() && !children.is_empty();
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
    let bad = "Ce fichier n'est pas un projet StoryCraft valide.";
    let mut z = zip::ZipArchive::new(Cursor::new(data)).map_err(|_| bad.to_string())?;
    let mut json = Vec::new();
    z.by_name(MANIFEST).map_err(|_| bad.to_string())?.take(MAX_JSON).read_to_end(&mut json).map_err(|e| e.to_string())?;
    let version = serde_json::from_slice::<serde_json::Value>(&json).map_err(|e| format!("{bad} ({e})"))?["format"].as_u64().unwrap_or(0);
    if version > FORMAT_VERSION as u64 {
        return Err("Ce projet vient d'une version plus récente de StoryCraft.".into());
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
    let mut max = 0;
    for s in &p.shots {
        max = max.max(s.id);
        for n in &s.items {
            n.walk(&mut |n| max = max.max(n.id));
        }
    }
    p.next_id = p.next_id.max(max + 1);
}

/// Écriture atomique : fichier temporaire voisin puis renommage.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    let err = |e: std::io::Error| format!("Écriture de « {} » impossible : {e}", path.display());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(err)?;
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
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
    decode(&std::fs::read(path).map_err(|e| format!("Lecture de « {} » impossible : {e}", path.display()))?)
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub recent: Vec<PathBuf>,
    pub autosave: bool,
    pub scale_strokes: bool,
    pub last_dir: Option<PathBuf>,
    /// La connexion aux agents IA a déjà été proposée.
    pub agents_asked: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { recent: Vec::new(), autosave: true, scale_strokes: true, last_dir: None, agents_asked: false }
    }
}

impl Settings {
    pub fn load() -> Self {
        read_json(&data_dir().join("settings.json")).unwrap_or_default()
    }
    pub fn save(&self) -> Result<(), String> {
        write_json(&data_dir().join("settings.json"), self)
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
    if s.is_empty() { "sans-nom".into() } else { s }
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
}

pub fn templates_dir() -> PathBuf {
    data_dir().join("modeles")
}
pub fn templates() -> Vec<(PathBuf, Template)> {
    list_json(&templates_dir())
}
pub fn save_template(t: &Template) -> Result<PathBuf, String> {
    let path = templates_dir().join(format!("{}.json", file_stem(&t.name)));
    write_json(&path, t)?;
    Ok(path)
}

pub fn builtin_templates() -> Vec<Template> {
    let d = Setup::default;
    let hide = |mut s: Setup, keep: &[&str]| {
        for f in &mut s.fields {
            f.visible = keep.contains(&f.id.as_str());
        }
        s
    };
    let t = |name: &str, setup| Template { name: name.into(), setup };
    // À 6 cases, les champs essentiels seulement : l'image reste grande.
    let six = ["action", "texte", "voix", "sfx", "valeur", "mouvement"];
    let vertical = Ratio::PRESETS[1];
    vec![
        t("2 cases 16:9, page\u{a0}portrait", d()),
        t("4 cases 16:9, page\u{a0}paysage", Setup { orientation: Orientation::Landscape, per_page: 4, ..d() }),
        t("6 cases 16:9, page\u{a0}portrait", hide(Setup { per_page: 6, ..d() }, &six)),
        t("6 cases 16:9, page\u{a0}paysage", hide(Setup { orientation: Orientation::Landscape, per_page: 6, ..d() }, &six)),
        t(
            "9 cases 16:9, page\u{a0}paysage",
            hide(Setup { orientation: Orientation::Landscape, per_page: 9, ..d() }, &["action", "texte", "valeur", "mouvement"]),
        ),
        t("2 cases 9:16, page\u{a0}portrait", Setup { ratio: vertical, ..d() }),
        t("4 cases 9:16, page\u{a0}portrait", Setup { ratio: vertical, per_page: 4, ..d() }),
        t("6 cases 9:16, page\u{a0}portrait", hide(Setup { ratio: vertical, per_page: 6, ..d() }, &six)),
        t("4 cases 2.39:1, page\u{a0}paysage", Setup { ratio: Ratio::PRESETS[5], per_page: 4, orientation: Orientation::Landscape, ..d() }),
    ]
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
