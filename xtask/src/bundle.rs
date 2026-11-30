//! Assemblage de `dist/StoryCraft.app`.

use crate::{Result, run_command, workspace_root};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

pub fn run() -> Result {
    if !cfg!(target_os = "macos") {
        return Err("`cargo xtask bundle` ne fonctionne que sur macOS".into());
    }
    let root = workspace_root();
    let metadata = cargo_metadata()?;
    // `cargo metadata` tient compte de CARGO_TARGET_DIR et de .cargo/config.toml.
    let target = metadata["target_directory"]
        .as_str()
        .ok_or("target_directory introuvable")?;
    let version = storycraft_version(&metadata)?;

    run_command(cargo().args([
        "build",
        "--release",
        "-p",
        "storycraft",
        "--target-dir",
        target,
    ]))?;

    let app = root.join("dist/StoryCraft.app");
    if app.exists() {
        fs::remove_dir_all(&app)?;
    }
    let contents = app.join("Contents");
    fs::create_dir_all(contents.join("MacOS"))?;
    fs::create_dir_all(contents.join("Resources"))?;

    let binary = PathBuf::from(target).join("release/storycraft");
    copy(binary, contents.join("MacOS/StoryCraft"))?;
    copy(
        root.join("assets/app-icon/storycraft.icns"),
        contents.join("Resources/StoryCraft.icns"),
    )?;

    let template = fs::read_to_string(root.join("packaging/macos/Info.plist.in"))?;
    fs::write(
        contents.join("Info.plist"),
        template.replace("@VERSION@", version),
    )?;
    fs::write(contents.join("PkgInfo"), "APPL????")?;

    run_command(
        Command::new("codesign")
            .args(["--force", "--deep", "-s", "-"])
            .arg(&app),
    )?;
    println!("StoryCraft {version} : {}", app.display());
    Ok(())
}

fn cargo() -> Command {
    let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    cargo.current_dir(workspace_root());
    cargo
}

fn cargo_metadata() -> Result<Value> {
    let output = cargo()
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn storycraft_version(metadata: &Value) -> Result<&str> {
    metadata["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|package| package["name"] == "storycraft")
        .and_then(|package| package["version"].as_str())
        .ok_or_else(|| "version de storycraft introuvable".into())
}

fn copy(from: PathBuf, to: PathBuf) -> Result {
    fs::copy(&from, &to).map_err(|e| format!("{} : {e}", from.display()))?;
    Ok(())
}
