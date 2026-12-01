//! Bibliothèque de presets personnels : un dossier de l'ordinateur, ses sous-dossiers, et des fichiers de
//! plusieurs sortes. Les fichiers viennent parfois d'inconnus : tailles bornées, jamais hors du dossier.

use crate::assets::Assets;
use crate::node::{ImageBody, Kind, Node};
use crate::store::{self, UserPreset};
use crate::{tf, tr, vector};
use kurbo::{Affine, Rect};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::SystemTime;

/// Extension d'un paquet de presets à partager.
pub const PACK: &str = "storypresets";
pub const IMAGES: [&str; 8] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"];
const MARK: &str = "storypresets.json";
const MAX_FILE: u64 = 64 << 20;
const MAX_TOTAL: u64 = 512 << 20;
const MAX_FILES: usize = 4000;
const MAX_DEPTH: usize = 8;

fn ext(p: &Path) -> String {
    p.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// Fichier qui peut devenir un preset.
pub fn readable(p: &Path) -> bool {
    let e = ext(p);
    matches!(e.as_str(), "json" | "svg" | "ai" | "pdf") || IMAGES.contains(&e.as_str())
}

/// Extensions proposées à l'import.
pub fn import_exts() -> Vec<&'static str> {
    let mut v = vec![PACK, "json", "svg", "ai", "pdf"];
    v.extend(IMAGES);
    v
}

#[derive(Clone, Default)]
pub struct Library {
    /// Triés par dossier puis par nom.
    pub presets: Vec<(PathBuf, UserPreset)>,
    /// Dossiers, en chemin relatif (« Décors/Cuisine »), triés.
    pub folders: Vec<String>,
    /// Fichiers illisibles, et pourquoi.
    pub errors: Vec<(PathBuf, String)>,
    /// Presets dont une partie est devenue une image.
    pub flattened: Vec<PathBuf>,
}

/// Dossier d'un preset, relatif à `root` ; vide : la racine.
pub fn folder_of(root: &Path, file: &Path) -> String {
    let dir = file.parent().and_then(|d| d.strip_prefix(root).ok()).unwrap_or(Path::new(""));
    dir.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

/// « Décors/Cuisine » dans `root` ; `None` si ce chemin en sort.
pub fn folder_path(root: &Path, folder: &str) -> Option<PathBuf> {
    let mut out = root.to_path_buf();
    let mut depth = 0;
    for part in folder.split('/').filter(|p| !p.is_empty()) {
        let ok = matches!(Path::new(part).components().collect::<Vec<_>>()[..], [Component::Normal(_)]) && !part.starts_with('.') && !part.contains(['\\', ':']);
        depth += 1;
        if !ok || depth > MAX_DEPTH {
            return None;
        }
        out.push(part);
    }
    Some(out)
}

type Loaded = Result<(UserPreset, bool), String>;
/// Date, taille, langue des messages, contenu.
type Cached = (Option<SystemTime>, u64, crate::Lang, Loaded);

/// Lit un fichier de preset, de n'importe quelle sorte ; `true` : une partie est devenue une image.
pub fn load(path: &Path) -> Loaded {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Cached>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let (time, len) = (meta.modified().ok(), meta.len());
    if let Some(c) = cache.lock().unwrap_or_else(PoisonError::into_inner).get(path)
        && c.0 == time
        && c.1 == len
        // Une erreur se dit dans la langue du moment.
        && (c.3.is_ok() || c.2 == crate::i18n::ui())
    {
        return c.3.clone();
    }
    let out = if len > MAX_FILE { Err(tr("Fichier trop gros.").into()) } else { read(path) };
    cache.lock().unwrap_or_else(PoisonError::into_inner).insert(path.into(), (time, len, crate::i18n::ui(), out.clone()));
    out
}

fn read(path: &Path) -> Loaded {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let name = crate::fonts::nfc(&path.file_stem().unwrap_or_default().to_string_lossy());
    let mut assets = Assets::default();
    match ext(path).as_str() {
        "json" => {
            let mut p: UserPreset = serde_json::from_slice(&data).map_err(|_| tr("Ce fichier n'est pas un preset StoryCraft.").to_string())?;
            p.nodes.retain(|n| n.bounds().is_some_and(|b| b.is_finite()));
            if p.nodes.is_empty() {
                return Err(tr("Ce dessin est vide.").into());
            }
            if p.name.trim().is_empty() {
                p.name = name;
            }
            Ok((p, false))
        }
        "svg" => drawn(name, vector::svg(&data, &mut assets)?, &assets),
        "ai" | "pdf" => drawn(name, vector::pdf(&data, &mut assets)?, &assets),
        _ => {
            let key = assets.import(&data)?;
            let a = assets.get(&key).ok_or(tr("image illisible"))?;
            let (w, h) = (a.w as f64, a.h as f64);
            let k = vector::SIZE / w.max(h);
            let m = Affine::scale(k) * Affine::translate((-w / 2.0, -h / 2.0));
            let n = Node::new(name.clone(), Kind::Image(ImageBody { asset: key, w, h, m, crop: Rect::new(0.0, 0.0, w, h) }));
            Ok((UserPreset::new(name, vec![n], &assets), false))
        }
    }
}

fn drawn(name: String, d: vector::Drawing, assets: &Assets) -> Loaded {
    // Un dessin de plusieurs objets se pose d'un bloc.
    let nodes = if d.nodes.len() > 1 { vec![Node::group(name.clone(), d.nodes)] } else { d.nodes };
    Ok((UserPreset::new(name, nodes, assets), d.flattened))
}

/// Fichiers du dossier : (fichiers, dossiers), sans suivre les liens.
fn walk(root: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut files, mut dirs) = (Vec::new(), Vec::new());
    let mut todo = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = todo.pop() {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let p = e.path();
            if e.file_name().to_string_lossy().starts_with('.') || files.len() >= MAX_FILES || dirs.len() >= MAX_FILES {
                continue;
            }
            match e.file_type() {
                Ok(t) if t.is_dir() && depth < MAX_DEPTH => {
                    dirs.push(p.clone());
                    todo.push((p, depth + 1));
                }
                Ok(t) if t.is_file() => files.push(p),
                _ => {}
            }
        }
    }
    files.sort_by_key(|p| (folder_of(root, p), p.file_name().map(|n| n.to_string_lossy().to_lowercase())));
    dirs.sort();
    (files, dirs)
}

pub fn scan(root: &Path) -> Library {
    let (files, dirs) = walk(root);
    let mut lib = Library { folders: dirs.iter().map(|d| folder_of(root, &d.join("x"))).collect(), ..Default::default() };
    for f in files.into_iter().filter(|f| readable(f)) {
        match load(&f) {
            Ok((p, flat)) => {
                if flat {
                    lib.flattened.push(f.clone());
                }
                lib.presets.push((f, p));
            }
            Err(e) => lib.errors.push((f, e)),
        }
    }
    lib
}

/// Ce qui change quand le dossier change : noms, tailles et dates.
pub fn signature(root: &Path) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let (files, dirs) = walk(root);
    let mut h = DefaultHasher::new();
    dirs.hash(&mut h);
    for f in files.into_iter().filter(|f| readable(f)) {
        let m = std::fs::metadata(&f).ok();
        (f, m.as_ref().map(|m| m.len()), m.and_then(|m| m.modified().ok())).hash(&mut h);
    }
    h.finish()
}

/// Chemin libre : « nom.ext », « nom 2.ext »…
fn free(dir: &Path, name: &str, ext: &str) -> PathBuf {
    (1..).map(|i| dir.join(if i == 1 { format!("{name}.{ext}") } else { format!("{name} {i}.{ext}") })).find(|p| !p.exists()).unwrap()
}

fn free_dir(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    (2..).map(|i| path.with_file_name(format!("{name} {i}"))).find(|p| !p.exists()).unwrap()
}

/// Enregistre un preset dans un dossier.
pub fn save(root: &Path, folder: &str, p: &UserPreset) -> Result<PathBuf, String> {
    let dir = folder_path(root, folder).ok_or(tr("Nom de dossier impossible."))?;
    let path = free(&dir, &store::file_stem(&p.name), "json");
    store::write_json(&path, p)?;
    Ok(path)
}

pub fn create_folder(root: &Path, folder: &str) -> Result<(), String> {
    let dir = folder_path(root, folder).filter(|d| d != root).ok_or(tr("Nom de dossier impossible."))?;
    if dir.exists() {
        return Err(tr("Un dossier porte déjà ce nom.").into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())
}

/// Renomme un dossier sur place ; renvoie son nouveau chemin relatif.
pub fn rename_folder(root: &Path, folder: &str, name: &str) -> Result<String, String> {
    let from = folder_path(root, folder).filter(|d| d != root && d.is_dir()).ok_or(tr("Nom de dossier impossible."))?;
    let parent = folder.rsplit_once('/').map_or("", |x| x.0);
    let new = if parent.is_empty() { name.trim().to_string() } else { format!("{parent}/{}", name.trim()) };
    if name.contains('/') || name.trim().is_empty() {
        return Err(tr("Nom de dossier impossible.").into());
    }
    let to = folder_path(root, &new).ok_or(tr("Nom de dossier impossible."))?;
    // Sur macOS, changer la casse d'un nom désigne le même dossier.
    if to.exists() && std::fs::canonicalize(&to).ok() != std::fs::canonicalize(&from).ok() {
        return Err(tr("Un dossier porte déjà ce nom.").into());
    }
    std::fs::rename(from, to).map_err(|e| e.to_string())?;
    Ok(new)
}

/// Supprime les presets d'un dossier, puis les dossiers devenus vides. Les autres fichiers restent :
/// renvoie combien.
pub fn delete_folder(root: &Path, folder: &str) -> Result<usize, String> {
    let dir = folder_path(root, folder).filter(|d| d != root && d.is_dir()).ok_or(tr("Nom de dossier impossible."))?;
    let (files, mut dirs) = walk(&dir);
    let mut left = 0;
    for f in files {
        if readable(&f) {
            std::fs::remove_file(&f).map_err(|e| e.to_string())?;
        } else {
            left += 1;
        }
    }
    dirs.push(dir);
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for d in dirs {
        let _ = std::fs::remove_file(d.join(".DS_Store"));
        let _ = std::fs::remove_dir(d);
    }
    Ok(left)
}

/// Range un preset dans un autre dossier.
pub fn move_to(root: &Path, file: &Path, folder: &str) -> Result<PathBuf, String> {
    let dir = folder_path(root, folder).ok_or(tr("Nom de dossier impossible."))?;
    if !file.starts_with(root) || file.parent() == Some(&dir) {
        return Ok(file.into());
    }
    let stem = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let to = free(&dir, &stem, &file.extension().unwrap_or_default().to_string_lossy());
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::rename(file, &to).map_err(|e| e.to_string())?;
    Ok(to)
}

pub fn rename(file: &Path, name: &str) -> Result<PathBuf, String> {
    let e = file.extension().unwrap_or_default().to_string_lossy().into_owned();
    let dir = file.parent().unwrap_or(Path::new("."));
    let stem = store::file_stem(name);
    let same = file.file_stem().is_some_and(|s| s.to_string_lossy() == stem);
    let to = if same { file.to_path_buf() } else { free(dir, &stem, &e) };
    if ext(file) == "json" {
        let (mut p, _) = load(file)?;
        p.name = name.trim().into();
        store::write_json(&to, &p)?;
        if !same {
            std::fs::remove_file(file).map_err(|e| e.to_string())?;
        }
    } else if !same {
        std::fs::rename(file, &to).map_err(|e| e.to_string())?;
    }
    Ok(to)
}

// --- Import et partage ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub added: Vec<PathBuf>,
    /// Ajoutés, mais en partie devenus des images.
    pub flattened: usize,
    /// « nom : raison ».
    pub errors: Vec<String>,
}

/// Copie des fichiers, dossiers et paquets dans la bibliothèque. Rien n'est jamais remplacé.
pub fn import(root: &Path, folder: &str, files: &[PathBuf]) -> Report {
    let mut r = Report::default();
    let Some(dir) = folder_path(root, folder) else {
        r.errors.push(tr("Nom de dossier impossible.").into());
        return r;
    };
    for f in files {
        let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if f.is_dir() {
            let base = free_dir(dir.join(store::file_stem(&name)));
            let (list, _) = walk(f);
            for x in list.iter().filter(|x| readable(x)) {
                let sub = folder_of(f, x).split('/').filter(|p| !p.is_empty()).map(store::file_stem).collect::<Vec<_>>().join("/");
                match folder_path(&base, &sub) {
                    Some(d) => add(&mut r, x, &d),
                    None => r.errors.push(x.display().to_string()),
                }
            }
        } else if ext(f) == PACK {
            match std::fs::metadata(f).map_err(|e| e.to_string()).and_then(|m| if m.len() > MAX_TOTAL { Err(tr("Fichier trop gros.").into()) } else { std::fs::read(f).map_err(|e| e.to_string()) }) {
                Ok(data) => unpack(&mut r, &data, &dir, &name),
                Err(e) => r.errors.push(format!("{name} : {e}")),
            }
        } else if readable(f) {
            add(&mut r, f, &dir);
        } else {
            r.errors.push(tf!("{nom} : type de fichier non pris en charge.", nom = name));
        }
    }
    r
}

fn add(r: &mut Report, f: &Path, dir: &Path) {
    let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
    // Illisible : rien n'est copié.
    match load(f) {
        Err(e) => r.errors.push(format!("{name} : {e}")),
        Ok((_, flat)) => {
            let to = free(dir, &store::file_stem(&f.file_stem().unwrap_or_default().to_string_lossy()), &ext(f));
            match std::fs::create_dir_all(dir).and_then(|_| std::fs::copy(f, &to)) {
                Ok(_) => {
                    r.added.push(to);
                    r.flattened += flat as usize;
                }
                Err(e) => r.errors.push(format!("{name} : {e}")),
            }
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Mark {
    format: u32,
}

/// Un seul fichier à envoyer : les presets choisis et leurs dossiers, relatifs à `base`.
pub fn pack(base: &Path, files: &[PathBuf]) -> Result<Vec<u8>, String> {
    let err = |e: zip::result::ZipError| tf!("Écriture impossible : {e}", e = e);
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    z.start_file(MARK, opt).map_err(err)?;
    z.write_all(&serde_json::to_vec(&Mark { format: 1 }).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    for f in files {
        let folder = folder_of(base, f);
        let name = crate::fonts::nfc(&f.file_name().unwrap_or_default().to_string_lossy());
        let inner = if folder.is_empty() { name } else { format!("{}/{name}", crate::fonts::nfc(&folder)) };
        z.start_file(format!("presets/{inner}"), opt).map_err(err)?;
        z.write_all(&std::fs::read(f).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    }
    Ok(z.finish().map_err(err)?.into_inner())
}

fn unpack(r: &mut Report, data: &[u8], dir: &Path, name: &str) {
    let bad = || format!("{name} : {}", tr("ce n'est pas un paquet de presets."));
    let Ok(mut z) = zip::ZipArchive::new(Cursor::new(data)) else { return r.errors.push(bad()) };
    let mark = z.by_name(MARK).ok().and_then(|f| serde_json::from_reader::<_, Mark>(f.take(1 << 16)).ok());
    match mark {
        None => return r.errors.push(bad()),
        Some(m) if m.format > 1 => return r.errors.push(format!("{name} : {}", tr("ce paquet vient d'une version plus récente de StoryCraft."))),
        _ => {}
    }
    let tmp = std::env::temp_dir().join(format!("storycraft-presets-{}-{}", std::process::id(), crate::past::now()));
    let mut total = 0;
    for i in 0..z.len().min(MAX_FILES) {
        let Ok(f) = z.by_index(i) else { continue };
        let Ok(inner) = f.name().map(|n| n.to_string()) else { continue };
        let Some(inner) = inner.strip_prefix("presets/").filter(|n| !n.is_empty() && !n.ends_with('/')) else { continue };
        let (folder, file) = inner.rsplit_once('/').unwrap_or(("", inner));
        // Chaque nom est refait : rien ne peut sortir du dossier.
        let stem = Path::new(file).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let e = ext(Path::new(file));
        let to = folder_path(dir, folder);
        let (Some(to), true) = (to, readable(Path::new(file)) && !file.starts_with('.')) else {
            r.errors.push(tf!("{nom} : type de fichier non pris en charge.", nom = file));
            continue;
        };
        let mut b = Vec::new();
        if f.take(MAX_FILE + 1).read_to_end(&mut b).is_err() || b.len() as u64 > MAX_FILE {
            r.errors.push(format!("{file} : {}", tr("Fichier trop gros.")));
            continue;
        }
        total += b.len() as u64;
        if total > MAX_TOTAL {
            r.errors.push(bad());
            break;
        }
        let part = tmp.join(i.to_string()).join(format!("{}.{e}", store::file_stem(&stem)));
        if store::write_atomic(&part, &b).is_ok() {
            add(r, &part, &to);
        }
    }
    let _ = std::fs::remove_dir_all(tmp);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Style, rect_path};

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("storycraft-lib-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn preset(name: &str) -> UserPreset {
        UserPreset::new(name.into(), vec![Node::path("R", rect_path(Rect::new(-50.0, -50.0, 50.0, 50.0)), Style::default())], &Assets::default())
    }
    fn png() -> Vec<u8> {
        let mut out = Vec::new();
        image::RgbaImage::from_pixel(20, 10, image::Rgba([200, 30, 30, 255])).write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
        out
    }
    const SVG: &str = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10'><rect width='10' height='5' fill='#f00'/><circle cx='5' cy='8' r='2'/></svg>";

    #[test]
    fn dossiers_et_sortes_de_fichiers() {
        let root = dir("sortes");
        save(&root, "", &preset("Coureuse ★")).unwrap();
        save(&root, "Décors/Cuisine", &preset("Table")).unwrap();
        save(&root, "Décors/Cuisine", &preset("Table")).unwrap();
        std::fs::write(root.join("Décors/chaise.SVG"), SVG).unwrap();
        std::fs::write(root.join("photo.png"), png()).unwrap();
        std::fs::write(root.join("abime.svg"), "<svg").unwrap();
        std::fs::write(root.join("autre.json"), "{}").unwrap();
        std::fs::write(root.join("lisez-moi.txt"), "x").unwrap();
        std::fs::write(root.join(".cache.svg"), SVG).unwrap();
        let sig = signature(&root);
        let l = scan(&root);
        let names: Vec<(String, &str)> = l.presets.iter().map(|(f, p)| (folder_of(&root, f), p.name.as_str())).collect();
        assert_eq!(names.len(), 5, "{names:?}");
        assert!(names.contains(&("Décors".into(), "chaise")) && names.contains(&("".into(), "photo")));
        assert_eq!(l.folders, ["Décors", "Décors/Cuisine"]);
        assert_eq!(l.errors.len(), 2, "{:?}", l.errors);
        let svg = &l.presets.iter().find(|p| p.1.name == "chaise").unwrap().1;
        assert_eq!((svg.nodes.len(), svg.nodes[0].children().len()), (1, 2), "posé d'un bloc, en tracés");
        let photo = &l.presets.iter().find(|p| p.1.name == "photo").unwrap().1;
        assert_eq!(photo.images.len(), 1);
        assert_eq!(signature(&root), sig);
        // Ranger, renommer, supprimer.
        let t = l.presets.iter().find(|p| p.1.name == "Table").unwrap().0.clone();
        let to = move_to(&root, &t, "").unwrap();
        assert_eq!(folder_of(&root, &to), "");
        assert_ne!(signature(&root), sig);
        assert_eq!(move_to(&root, &to, "").unwrap(), to);
        let r = rename(&to, "Grande table").unwrap();
        assert_eq!((load(&r).unwrap().0.name.as_str(), to.exists()), ("Grande table", false));
        assert_eq!(rename_folder(&root, "Décors/Cuisine", "Salon").unwrap(), "Décors/Salon");
        assert!(rename_folder(&root, "Décors", "../x").is_err() && rename_folder(&root, "", "x").is_err());
        assert!(create_folder(&root, "Décors").is_err() && create_folder(&root, "..").is_err() && create_folder(&root, "").is_err());
        create_folder(&root, "Vide").unwrap();
        assert!(scan(&root).folders.contains(&"Vide".into()));
        std::fs::write(root.join("Décors/notes.txt"), "à garder").unwrap();
        assert_eq!(delete_folder(&root, "Décors").unwrap(), 1);
        assert!(root.join("Décors/notes.txt").exists() && !root.join("Décors/Salon").exists());
        assert_eq!(delete_folder(&root, "Vide").unwrap(), 0);
        assert!(!root.join("Vide").exists());
        assert!(delete_folder(&root, "").is_err() && delete_folder(&root, "../..").is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn partage() {
        let (a, b) = (dir("partage-a"), dir("partage-b"));
        save(&a, "", &preset("Seul")).unwrap();
        save(&a, "Décors/Cuisine", &preset("Table")).unwrap();
        std::fs::write(a.join("Décors/photo.png"), png()).unwrap();
        let files: Vec<PathBuf> = scan(&a).presets.into_iter().map(|p| p.0).collect();
        let pack_file = a.join(format!("tout.{PACK}"));
        std::fs::write(&pack_file, pack(&a, &files).unwrap()).unwrap();
        for k in 1..=2 {
            let r = import(&b, "Reçus", std::slice::from_ref(&pack_file));
            assert_eq!((r.added.len(), r.errors.len()), (3, 0), "{:?}", r.errors);
            assert_eq!(scan(&b).presets.len(), 3 * k, "jamais remplacés");
        }
        assert!(scan(&b).folders.contains(&"Reçus/Décors/Cuisine".into()));
        // Un dossier entier, et des fichiers refusés.
        std::fs::write(a.join("x.txt"), "x").unwrap();
        std::fs::write(a.join("faux.svg"), "pas un svg").unwrap();
        let r = import(&b, "", &[a.join("Décors"), a.join("x.txt"), a.join("faux.svg"), a.join("absent.png")]);
        assert_eq!((r.added.len(), r.errors.len()), (2, 3), "{:?}", r.errors);
        assert!(b.join("Décors/Cuisine").is_dir());
        for d in [a, b] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn paquets_malveillants() {
        let root = dir("malveillant");
        let inside = root.join("presets");
        std::fs::create_dir_all(&inside).unwrap();
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opt = zip::write::SimpleFileOptions::default();
        z.start_file(MARK, opt).unwrap();
        z.write_all(b"{\"format\":1}").unwrap();
        for n in ["presets/../../evade.svg", "presets/a/../../../evade.svg", "presets//abs.svg", "presets/.cache.svg", "presets/x.sh", "presets/C:\\evade.svg", "presets/bon.svg", "evade.svg"] {
            z.start_file(n, opt).unwrap();
            z.write_all(SVG.as_bytes()).unwrap();
        }
        let f = root.join(format!("p.{PACK}"));
        std::fs::write(&f, z.finish().unwrap().into_inner()).unwrap();
        let r = import(&inside, "", &[f]);
        assert!(r.added.iter().all(|p| p.starts_with(&inside) && !p.components().any(|c| c == Component::ParentDir)), "{:?}", r.added);
        assert!(r.added.iter().any(|p| p.ends_with("bon.svg")));
        let out: Vec<PathBuf> = std::fs::read_dir(&root).unwrap().flatten().map(|e| e.path()).collect();
        assert_eq!(out.len(), 2, "{out:?}");
        for bad in [&b"rien"[..], b"PK\x05\x06"] {
            let f = root.join(format!("mauvais.{PACK}"));
            std::fs::write(&f, bad).unwrap();
            assert_eq!(import(&inside, "", &[f]).errors.len(), 1);
        }
        #[cfg(unix)]
        {
            // Un lien ne fait pas sortir du dossier.
            std::fs::write(root.join("dehors.svg"), SVG).unwrap();
            std::os::unix::fs::symlink(&root, inside.join("lien")).unwrap();
            std::os::unix::fs::symlink(root.join("dehors.svg"), inside.join("lien.svg")).unwrap();
            assert!(scan(&inside).presets.iter().all(|p| p.1.name != "dehors" && p.1.name != "lien"));
        }
        let _ = std::fs::remove_dir_all(root);
    }
}
