//! Vérification des mises à jour, seul accès réseau de l'app : désactivée par défaut.
//!
//! La requête demande la dernière version publiée sur GitHub et n'envoie rien d'autre.

use crate::{tf, tr};
use serde::Deserialize;

pub const FEED: &str = "https://api.github.com/repos/mael-lczz/StoryCraft/releases/latest";
pub const PAGE: &str = "https://github.com/mael-lczz/StoryCraft/releases/latest";

/// « v0.3.0 » → [0, 3, 0].
pub fn version(s: &str) -> Option<[u32; 3]> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let s = s.split(['-', '+']).next()?;
    let mut it = s.split('.').map(|n| n.parse().ok());
    let v = [it.next()??, it.next().unwrap_or(Some(0))?, it.next().unwrap_or(Some(0))?];
    it.next().is_none().then_some(v)
}

/// Dernière version d'une réponse de GitHub, si elle est plus récente que `current`.
pub fn newer(json: &[u8], current: &str) -> Result<Option<String>, String> {
    #[derive(Deserialize)]
    struct Release {
        tag_name: String,
    }
    let bad = || tr("Réponse inattendue du serveur.").to_string();
    let r: Release = serde_json::from_slice(json).map_err(|_| bad())?;
    let (new, now) = (version(&r.tag_name).ok_or_else(bad)?, version(current).ok_or_else(bad)?);
    Ok((new > now).then(|| new.map(|n| n.to_string()).join(".")))
}

/// Interroge GitHub, avec l'outil `curl` du système.
pub fn fetch() -> Result<Vec<u8>, String> {
    let out = std::process::Command::new("curl")
        .args(["-fsSL", "--max-time", "15", "--proto", "=https", "-A", "StoryCraft", FEED])
        .output()
        .map_err(|e| tf!("curl introuvable : {e}", e = e))?;
    if !out.status.success() {
        return Err(tr("Serveur injoignable.").into());
    }
    Ok(out.stdout)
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
        assert_eq!(newer(br#"{"tag_name": "v0.10.0", "autre": 1}"#, "0.3.0"), Ok(Some("0.10.0".into())));
        assert_eq!(newer(br#"{"tag_name": "v0.3.0"}"#, "0.3.0"), Ok(None));
        assert!(newer(b"<html>", "0.3.0").is_err());
    }
}
