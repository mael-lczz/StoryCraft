//! Mises à jour, seul accès réseau de l'app : recherche désactivée par défaut, installation sur demande.
//!
//! Les requêtes vont aux versions publiées sur GitHub et n'envoient rien d'autre. Elles passent par les outils du
//! système (`curl`, `shasum`, `ditto`, `codesign`). L'app ne se remplace qu'après contrôle du fichier reçu.

use crate::{tf, tr};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const FEED: &str = "https://api.github.com/repos/mael-lczz/StoryCraft/releases/latest";
pub const PAGE: &str = "https://github.com/mael-lczz/StoryCraft/releases/latest";
/// Seule origine acceptée pour l'app à installer.
const FILES: &str = "https://github.com/mael-lczz/StoryCraft/releases/download/";
const BUNDLE_ID: &str = "fr.storycraft.app";
const MAX_SIZE: u64 = 500 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

/// Version publiée.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    /// App à installer ; `None` : à télécharger à la main.
    pub asset: Option<Asset>,
}

/// « v0.3.0 » → [0, 3, 0].
pub fn version(s: &str) -> Option<[u32; 3]> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let s = s.split(['-', '+']).next()?;
    let mut it = s.split('.').map(|n| n.parse().ok());
    let v = [it.next()??, it.next().unwrap_or(Some(0))?, it.next().unwrap_or(Some(0))?];
    it.next().is_none().then_some(v)
}

/// Version d'une réponse de GitHub, si elle est plus récente que `current`.
pub fn newer(json: &[u8], current: &str) -> Result<Option<Release>, String> {
    #[derive(Deserialize)]
    struct File {
        name: String,
        browser_download_url: String,
        size: u64,
        digest: Option<String>,
    }
    #[derive(Deserialize)]
    struct Answer {
        tag_name: String,
        #[serde(default)]
        body: Option<String>,
        #[serde(default)]
        assets: Vec<File>,
    }
    let bad = || tr("Réponse inattendue du serveur.").to_string();
    let r: Answer = serde_json::from_slice(json).map_err(|_| bad())?;
    let (new, now) = (version(&r.tag_name).ok_or_else(bad)?, version(current).ok_or_else(bad)?);
    if new <= now {
        return Ok(None);
    }
    let version = new.map(|n| n.to_string()).join(".");
    let name = format!("StoryCraft-{version}.zip");
    let asset = r.assets.into_iter().find(|a| a.name == name).and_then(|a| {
        let sha256 = a.digest?.strip_prefix("sha256:")?.to_lowercase();
        let ok = a.browser_download_url.starts_with(FILES) && (1..=MAX_SIZE).contains(&a.size) && sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit());
        ok.then_some(Asset { url: a.browser_download_url, size: a.size, sha256 })
    });
    Ok(Some(Release { version, notes: r.body.unwrap_or_default(), asset }))
}

fn curl() -> Command {
    let mut c = Command::new("curl");
    c.args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "-A", "StoryCraft"]);
    c
}

/// Interroge GitHub.
pub fn fetch() -> Result<Vec<u8>, String> {
    let out = curl().args(["--max-time", "15", FEED]).output().map_err(|e| tf!("curl introuvable : {e}", e = e))?;
    if !out.status.success() {
        return Err(tr("Serveur injoignable.").into());
    }
    Ok(out.stdout)
}

// --- Installation (macOS) --------------------------------------------------------------------------

/// L'app `.app` en cours d'exécution, si elle peut se remplacer elle-même.
pub fn installed_app() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let app = exe.ancestors().nth(3)?.to_path_buf();
    let movable = !app.to_string_lossy().contains("/AppTranslocation/");
    (app.extension().is_some_and(|e| e == "app") && movable).then_some(app)
}

/// Dossier de travail, à côté de l'app : le remplacement n'est alors qu'un renommage.
pub fn staging(app: &Path) -> PathBuf {
    app.with_file_name(format!(".storycraft-maj-{}", std::process::id()))
}

/// Fichier en cours de téléchargement, pour suivre l'avancement.
pub fn download_path(app: &Path) -> PathBuf {
    staging(app).join("maj.zip")
}

fn output(program: &str, args: &[&std::ffi::OsStr]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Télécharge une version, la contrôle et remplace `app`. En cas d'échec, `app` reste telle quelle.
pub fn install(app: &Path, version: &str, asset: &Asset) -> Result<(), String> {
    let dir = staging(app);
    let res = (|| {
        std::fs::create_dir_all(&dir).map_err(|e| tf!("Impossible d'écrire à côté de l'app : {e}", e = e))?;
        let zip = download_path(app);
        let max = MAX_SIZE.to_string();
        let ok = curl().args(["--max-time", "900", "--max-filesize", &max, "-o"]).arg(&zip).arg("--").arg(&asset.url).status();
        if !ok.is_ok_and(|s| s.success()) {
            return Err(tr("Téléchargement interrompu.").to_string());
        }
        replace(app, version, asset, &zip)
    })();
    let _ = std::fs::remove_dir_all(&dir);
    res
}

/// Contrôle l'archive reçue, puis met la nouvelle app à la place de l'ancienne.
fn replace(app: &Path, version: &str, asset: &Asset, zip: &Path) -> Result<(), String> {
    let bad = || tr("Le fichier reçu n'est pas celui attendu : rien n'a été changé.").to_string();
    let size = std::fs::metadata(zip).map_err(|e| e.to_string())?.len();
    let sum = output("shasum", &["-a".as_ref(), "256".as_ref(), zip.as_os_str()]).ok_or_else(bad)?;
    if size != asset.size || sum.split_whitespace().next() != Some(asset.sha256.as_str()) {
        return Err(bad());
    }
    let dir = staging(app);
    let out = dir.join("contenu");
    output("ditto", &["-x".as_ref(), "-k".as_ref(), zip.as_os_str(), out.as_os_str()]).ok_or_else(bad)?;
    let new = out.join("StoryCraft.app");
    let plist = new.join("Contents/Info.plist");
    let key = |k: &str| output("plutil", &["-extract".as_ref(), k.as_ref(), "raw".as_ref(), "-o".as_ref(), "-".as_ref(), plist.as_os_str()]);
    let signed = output("codesign", &["--verify".as_ref(), "--deep".as_ref(), "--strict".as_ref(), new.as_os_str()]).is_some();
    if key("CFBundleIdentifier").as_deref() != Some(BUNDLE_ID) || key("CFBundleShortVersionString").as_deref() != Some(version) || !signed {
        return Err(bad());
    }
    let old = dir.join("ancienne.app");
    let err = |e: std::io::Error| tf!("Remplacement de l'app impossible : {e}", e = e);
    std::fs::rename(app, &old).map_err(err)?;
    std::fs::rename(&new, app).map_err(|e| {
        let _ = std::fs::rename(&old, app);
        err(e)
    })
}

/// Rouvre l'app une fois celle-ci quittée.
pub fn relaunch(app: &Path) {
    const WAIT: &str = r#"while kill -0 "$1" 2>/dev/null; do sleep 0.2; done; open "$2""#;
    let _ = Command::new("/bin/sh").args(["-c", WAIT, "sh", &std::process::id().to_string()]).arg(app).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(version("v0.3.0"), Some([0, 3, 0]));
        assert_eq!(version("1.2"), Some([1, 2, 0]));
        assert_eq!(version("0.4.1-beta"), Some([0, 4, 1]));
        for bad in ["", "v", "1.x", "1.2.3.4"] {
            assert_eq!(version(bad), None, "{bad}");
        }
        assert_eq!(newer(br#"{"tag_name": "v0.3.0"}"#, "0.3.0"), Ok(None));
        assert!(newer(b"<html>", "0.3.0").is_err());
        let r = newer(br#"{"tag_name": "v0.10.0", "autre": 1, "body": null}"#, "0.3.0").unwrap().unwrap();
        assert_eq!((r.version.as_str(), r.asset), ("0.10.0", None));
    }

    #[test]
    fn fichier_a_installer() {
        let sha = "a".repeat(64);
        let answer = |name: &str, url: &str, digest: &str| {
            let j = format!(r#"{{"tag_name": "v0.4.0", "body": "Notes", "assets": [{{"name": "{name}", "browser_download_url": "{url}", "size": 10, "digest": "{digest}"}}]}}"#);
            newer(j.as_bytes(), "0.3.0").unwrap().unwrap().asset
        };
        let (name, url, digest) = ("StoryCraft-0.4.0.zip", format!("{FILES}v0.4.0/StoryCraft-0.4.0.zip"), format!("sha256:{sha}"));
        assert_eq!(answer(name, &url, &digest), Some(Asset { url: url.clone(), size: 10, sha256: sha }));
        // Autre nom, autre origine, empreinte absente ou abîmée : rien à installer.
        assert!(answer("StoryCraft-0.3.0.zip", &url, &digest).is_none());
        assert!(answer(name, "https://github.com/autre/StoryCraft/releases/download/x.zip", &digest).is_none());
        assert!(answer(name, &url.replace("https", "http"), &digest).is_none());
        for d in ["", "md5:00", "sha256:zz", "sha256:00"] {
            assert!(answer(name, &url, d).is_none(), "{d}");
        }
    }

    #[cfg(target_os = "macos")]
    fn fake_app(app: &Path, id: &str, version: &str) {
        let c = app.join("Contents");
        std::fs::create_dir_all(c.join("MacOS")).unwrap();
        std::fs::copy("/bin/echo", c.join("MacOS/StoryCraft")).unwrap();
        let plist = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>{id}</string><key>CFBundleExecutable</key><string>StoryCraft</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>"
        );
        std::fs::write(c.join("Info.plist"), plist).unwrap();
        assert!(Command::new("codesign").args(["--force", "-s", "-"]).arg(app).output().unwrap().status.success());
    }

    /// Une bonne archive remplace l'app ; toute autre la laisse intacte.
    #[cfg(target_os = "macos")]
    #[test]
    fn remplacement() {
        let root = std::env::temp_dir().join(format!("storycraft-maj-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // Un nom à espaces et accents, comme peut l'avoir un dossier.
        let app = root.join("Mes apps é").join("StoryCraft.app");
        fake_app(&app, BUNDLE_ID, "0.3.0");
        let now = || std::fs::read_to_string(app.join("Contents/Info.plist")).unwrap();
        let pack = |name: &str, id: &str, version: &str| {
            let new = root.join(name).join("StoryCraft.app");
            fake_app(&new, id, version);
            let zip = root.join(format!("{name}.zip"));
            assert!(Command::new("ditto").args(["-c", "-k", "--keepParent"]).arg(&new).arg(&zip).status().unwrap().success());
            let sum = output("shasum", &["-a".as_ref(), "256".as_ref(), zip.as_os_str()]).unwrap();
            let asset = Asset { url: String::new(), size: std::fs::metadata(&zip).unwrap().len(), sha256: sum.split_whitespace().next().unwrap().into() };
            (zip, asset)
        };
        let run = |zip: &Path, a: &Asset| {
            std::fs::create_dir_all(staging(&app)).unwrap();
            let r = replace(&app, "0.4.0", a, zip);
            let _ = std::fs::remove_dir_all(staging(&app));
            r
        };
        let (zip, good) = pack("bon", BUNDLE_ID, "0.4.0");
        for bad in [Asset { sha256: "0".repeat(64), ..good.clone() }, Asset { size: good.size + 1, ..good.clone() }] {
            assert!(run(&zip, &bad).is_err());
        }
        for (name, id, v) in [("autre-app", "fr.autre.app", "0.4.0"), ("autre-version", BUNDLE_ID, "0.3.9")] {
            let (zip, a) = pack(name, id, v);
            assert!(run(&zip, &a).is_err(), "{name}");
        }
        // Modifiée après signature.
        let altered = root.join("altere").join("StoryCraft.app");
        fake_app(&altered, BUNDLE_ID, "0.4.0");
        std::fs::write(altered.join("Contents/MacOS/StoryCraft"), b"autre chose").unwrap();
        let zip2 = root.join("altere.zip");
        Command::new("ditto").args(["-c", "-k", "--keepParent"]).arg(&altered).arg(&zip2).status().unwrap();
        let sum = output("shasum", &["-a".as_ref(), "256".as_ref(), zip2.as_os_str()]).unwrap();
        let a = Asset { url: String::new(), size: std::fs::metadata(&zip2).unwrap().len(), sha256: sum.split_whitespace().next().unwrap().into() };
        assert!(run(&zip2, &a).is_err());
        assert!(now().contains("0.3.0"), "l'app n'a pas bougé");
        run(&zip, &good).unwrap();
        assert!(now().contains("0.4.0"));
        assert_eq!(std::fs::read_dir(app.parent().unwrap()).unwrap().count(), 1, "rien ne traîne à côté");
        // Téléchargement impossible : message, rien de changé.
        assert!(install(&app, "0.5.0", &Asset { url: "file:///etc/hosts".into(), ..good }).is_err());
        assert!(now().contains("0.4.0"));
        let _ = std::fs::remove_dir_all(root);
    }
}
