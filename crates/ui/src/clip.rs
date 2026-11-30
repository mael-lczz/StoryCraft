//! Presse-papiers du système : textes, images et fichiers venus d'ailleurs.

use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Data {
    #[default]
    Empty,
    Text(String),
    /// Pixels RVBA.
    Image(usize, usize, Vec<u8>),
    Files(Vec<PathBuf>),
}

pub enum Clip {
    System,
    /// Tests : le vrai presse-papiers n'est pas touché.
    Memory(Data),
}

impl Clip {
    pub fn get(&self) -> Data {
        let Clip::Memory(d) = self else { return system().unwrap_or_default() };
        d.clone()
    }

    pub fn set_text(&mut self, t: &str) {
        match self {
            Clip::System => {
                let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(t));
            }
            Clip::Memory(d) => *d = Data::Text(t.into()),
        }
    }
}

/// Fichiers d'abord (le Finder y joint leur nom), puis texte, puis image.
fn system() -> Option<Data> {
    let mut c = arboard::Clipboard::new().ok()?;
    if let Ok(f) = c.get().file_list()
        && !f.is_empty()
    {
        return Some(Data::Files(f));
    }
    if let Ok(t) = c.get_text()
        && !t.trim().is_empty()
    {
        return Some(Data::Text(t));
    }
    let i = c.get_image().ok()?;
    Some(Data::Image(i.width, i.height, i.bytes.into_owned()))
}
