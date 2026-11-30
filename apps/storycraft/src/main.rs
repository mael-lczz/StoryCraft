//! Lanceur de StoryCraft.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::PathBuf;

#[cfg(target_os = "macos")]
const ICON: &[u8] = include_bytes!("../../../assets/app-icon/storycraft-macos-512.png");
#[cfg(not(target_os = "macos"))]
const ICON: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/256x256/apps/storycraft.png");

fn icon() -> egui::IconData {
    let img = image::load_from_memory(ICON).expect("icône").to_rgba8();
    egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() }
}

fn main() -> eframe::Result {
    storycraft_ui::install_platform();
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).filter(|p| p.exists()).collect();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("StoryCraft")
            .with_app_id("fr.storycraft.app")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 600.0])
            .with_icon(icon())
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native("StoryCraft", options, Box::new(|cc| Ok(Box::new(storycraft_ui::StoryApp::new(&cc.egui_ctx, args, true)))))
}
