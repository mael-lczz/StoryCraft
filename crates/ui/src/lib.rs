//! Interface de StoryCraft (egui), dans les conventions de la suite ArtCraft.

mod actions;
mod agents;
mod app;
mod boards;
mod canvas;
mod chrome;
mod checks;
mod clip;
mod commands;
mod dialogs;
pub(crate) mod docks;
mod export;
mod find;
mod grid;
mod guides;
mod home;
mod icons;
mod keys;
#[cfg(target_os = "macos")]
mod mac;
mod newdoc;
mod panels;
mod persp_ui;
mod presets_ui;
mod revisions;
mod schedule;
mod settings;
mod shots;
mod snap;
mod state;
mod tabs;
mod theme;
mod transfer;
mod updates;
mod versions;
mod widgets;

pub use app::StoryApp;
pub use commands::Cmd;
pub use state::{Tab, Tool};

/// À appeler avant la boucle d'événements (macOS : fichiers ouverts depuis le Finder).
pub fn install_platform() {
    #[cfg(target_os = "macos")]
    mac::install_open_documents();
}

#[cfg(test)]
mod tests;
