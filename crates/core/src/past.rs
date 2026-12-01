//! Passé d'un projet, gardé dans son fichier : historique de versions et révisions envoyées.
//!
//! Chaque état est un petit projet compressé, recopié tel quel à l'enregistrement. Les images, communes à
//! tous les états, restent dans `Assets` et ne sont écrites qu'une fois.

use crate::assets::Assets;
use crate::model::Project;
use crate::store;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// Écart minimal entre deux versions, à la sauvegarde automatique et à l'enregistrement.
pub const GAP_AUTO: Duration = Duration::from_secs(600);
pub const GAP_SAVE: Duration = Duration::from_secs(60);

pub fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

/// État figé d'un projet.
#[derive(Clone, Debug, PartialEq)]
pub struct Frozen {
    /// En millisecondes depuis 1970.
    pub when: u64,
    pub(crate) data: Arc<Vec<u8>>,
    /// Images qu'il utilise.
    pub(crate) images: Arc<Vec<String>>,
}

impl Frozen {
    pub fn new(p: &Project, when: u64) -> Result<Self, String> {
        Ok(Frozen { when, data: Arc::new(store::encode_bare(p)?), images: Arc::new(p.used_assets()) })
    }
    pub(crate) fn raw(when: u64, data: Vec<u8>, images: Vec<String>) -> Self {
        Frozen { when, data: Arc::new(data), images: Arc::new(images) }
    }
    pub fn project(&self) -> Result<Project, String> {
        store::decode_bare(&self.data)
    }
    /// Le projet et ses images.
    pub fn load(&self, assets: &Assets) -> Result<(Project, Assets), String> {
        Ok((self.project()?, assets.subset(&self.images)))
    }
    pub fn age(&self) -> Duration {
        Duration::from_millis(now().saturating_sub(self.when))
    }
}

/// État envoyé à quelqu'un.
#[derive(Clone, Debug, PartialEq)]
pub struct Revision {
    pub id: u64,
    pub name: String,
    pub note: String,
    pub state: Frozen,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Past {
    /// De la plus récente à la plus ancienne.
    pub versions: Vec<Frozen>,
    /// De la plus ancienne à la plus récente.
    pub revisions: Vec<Revision>,
}

impl Past {
    pub fn is_empty(&self) -> bool {
        self.versions.is_empty() && self.revisions.is_empty()
    }
    /// Images à garder dans le fichier.
    pub fn images(&self) -> impl Iterator<Item = &String> {
        self.versions.iter().chain(self.revisions.iter().map(|r| &r.state)).flat_map(|f| f.images.iter())
    }
    /// Place prise par l'historique, images non comprises.
    pub fn versions_bytes(&self) -> usize {
        self.versions.iter().map(|v| v.data.len()).sum()
    }

    /// Garde une version, si la dernière a plus de `gap` et diffère.
    pub fn keep(&mut self, p: &Project, gap: Duration, max: usize) -> bool {
        if max == 0 || self.versions.first().is_some_and(|v| v.age() < gap) {
            return false;
        }
        let Ok(f) = Frozen::new(p, self.next()) else { return false };
        if self.versions.first().is_some_and(|v| v.data == f.data) {
            return false;
        }
        self.versions.insert(0, f);
        self.prune(max);
        true
    }

    /// Maintenant, ou juste après la dernière version si l'horloge n'a pas avancé.
    fn next(&self) -> u64 {
        self.versions.first().map_or(0, |v| v.when + 1).max(now())
    }

    /// Ajoute des versions venues d'ailleurs, sans doublon.
    pub fn merge(&mut self, list: Vec<Frozen>, max: usize) {
        for f in list {
            if self.versions.iter().all(|v| v.when != f.when) {
                self.versions.push(f);
            }
        }
        self.versions.sort_by_key(|v| std::cmp::Reverse(v.when));
        self.prune(max);
    }

    /// Retire les versions en trop : celles dont les voisines sont les plus proches dans le temps. La plus
    /// ancienne et les plus récentes restent.
    pub fn prune(&mut self, max: usize) {
        let v = &mut self.versions;
        while v.len() > max.max(1) {
            let recent = (max / 2).min(8);
            let i = (recent.max(1)..v.len() - 1).min_by_key(|i| v[i - 1].when.saturating_sub(v[i + 1].when)).unwrap_or(v.len() - 1);
            v.remove(i);
        }
    }

    pub fn revision(&self, id: u64) -> Option<&Revision> {
        self.revisions.iter().find(|r| r.id == id)
    }
    /// Nom proposé pour le prochain envoi : « V3 ».
    pub fn next_name(&self) -> String {
        let n = self.revisions.iter().filter_map(|r| r.name.trim().trim_start_matches(['V', 'v']).parse::<u32>().ok()).max().unwrap_or(self.revisions.len() as u32);
        format!("V{}", n + 1)
    }
    pub fn send(&mut self, p: &Project, name: &str, note: &str) -> Result<u64, String> {
        let id = self.revisions.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        self.revisions.push(Revision { id, name: name.trim().into(), note: note.trim().into(), state: Frozen::new(p, now())? });
        Ok(id)
    }
}

/// Sommaire, dans le fichier du projet.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct Index {
    pub versions: Vec<Entry>,
    pub revisions: Vec<Entry>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct Entry {
    pub file: String,
    pub when: u64,
    pub images: Vec<String>,
    #[serde(skip_serializing_if = "is_zero")]
    pub id: u64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
}

fn is_zero(v: &u64) -> bool {
    *v == 0
}

impl Past {
    /// Sommaire et contenu des entrées, dans le même ordre.
    pub(crate) fn pack(&self) -> (Index, Vec<(String, Arc<Vec<u8>>)>) {
        let mut files = Vec::new();
        let mut entry = |f: &Frozen, file: String| {
            files.push((file.clone(), f.data.clone()));
            Entry { file, when: f.when, images: f.images.to_vec(), ..Default::default() }
        };
        let versions = self.versions.iter().map(|f| entry(f, format!("past/v{}.zip", f.when))).collect();
        let revisions = self.revisions.iter().map(|r| Entry { id: r.id, name: r.name.clone(), note: r.note.clone(), ..entry(&r.state, format!("past/r{}.zip", r.id)) }).collect();
        (Index { versions, revisions }, files)
    }
    pub(crate) fn unpack(index: Index, mut read: impl FnMut(&str) -> Option<Vec<u8>>) -> Past {
        let mut state = |e: &Entry| Some(Frozen::raw(e.when, read(&e.file)?, e.images.clone()));
        let mut out = Past { versions: index.versions.iter().filter_map(&mut state).collect(), revisions: Vec::new() };
        out.versions.sort_by_key(|v| std::cmp::Reverse(v.when));
        out.versions.dedup_by_key(|v| v.when);
        for e in &index.revisions {
            if let Some(state) = state(e)
                && out.revision(e.id).is_none()
            {
                out.revisions.push(Revision { id: e.id, name: e.name.clone(), note: e.note.clone(), state });
            }
        }
        out
    }
}
