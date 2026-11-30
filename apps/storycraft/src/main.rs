//! Lanceur de StoryCraft.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::ExitCode;

#[cfg(target_os = "macos")]
const ICON: &[u8] = include_bytes!("../../../assets/app-icon/storycraft-macos-512.png");
#[cfg(not(target_os = "macos"))]
const ICON: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/256x256/apps/storycraft.png");

fn icon() -> egui::IconData {
    let img = image::load_from_memory(ICON).expect("icône").to_rgba8();
    egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    // Lancé par un agent IA : serveur MCP, sans fenêtre.
    if args.first().is_some_and(|a| a == "mcp") {
        return storycraft_mcp::cli(&args[1..]);
    }
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("StoryCraft : {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> eframe::Result {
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
    eframe::run_native("StoryCraft", options, Box::new(|cc| {
        let mut app = storycraft_ui::StoryApp::new(&cc.egui_ctx, args, true);
        app.start_agents(&cc.egui_ctx);
        Ok(Box::new(app))
    }))
}
