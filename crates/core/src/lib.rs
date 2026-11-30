//! StoryCraft : modèle de document, mise en page, rendu, presets et fichiers (sans interface).

pub mod assets;
pub mod color;
pub mod export;
pub mod fonts;
pub mod i18n;
pub mod import;
pub mod layout;
pub mod model;
pub mod node;
pub mod page;
pub mod paint;
pub mod pdf;
pub mod presets;
pub mod raster;
pub mod scene;
pub mod search;
pub mod store;
pub mod timeline;
pub mod update;

pub use assets::{Asset, Assets};
pub use color::Rgba;
pub use i18n::{Lang, tr};
pub use layout::{Layout, layout};
pub use model::*;
pub use node::*;

/// Largeur logique d'une case. La hauteur dépend du ratio (`FRAME_W / ratio`).
pub const FRAME_W: f64 = 1600.0;
