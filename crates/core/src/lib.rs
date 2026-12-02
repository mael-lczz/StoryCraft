//! StoryCraft : modèle de document, mise en page, rendu, presets et fichiers (sans interface).

pub mod assets;
pub mod check;
pub mod color;
pub mod date;
pub mod export;
pub mod floor;
pub mod fonts;
pub mod i18n;
pub mod import;
pub mod layout;
pub mod library;
pub mod list;
pub mod master;
pub mod model;
pub mod node;
pub mod page;
pub mod past;
pub mod paint;
pub mod pdf;
pub mod persp;
pub mod presets;
pub mod raster;
pub mod revision;
pub mod scene;
pub mod search;
pub mod speech;
pub mod store;
pub mod timeline;
pub mod update;
pub mod vector;

pub use assets::{Asset, Assets};
pub use color::Rgba;
pub use i18n::{Lang, tr};
pub use layout::{Layout, layout};
pub use floor::{FLOOR_H, FLOOR_W, Floor, floor_rect};
pub use master::{Master, MasterUse, Unlink};
pub use model::*;
pub use node::*;
pub use persp::Perspective;

/// Largeur logique d'une case. La hauteur dépend du ratio (`FRAME_W / ratio`).
pub const FRAME_W: f64 = 1600.0;
