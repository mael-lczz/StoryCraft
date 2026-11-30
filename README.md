# StoryCraft

**Vector storyboards on A4 pages, offline, no account.**

StoryCraft is a native desktop app written in Rust (egui). It targets macOS first; the code is meant to build on Windows and Linux too. The interface is in French.

*[Lire en français](README.fr.md)*

Version 0.1.0. Independent project following the conventions of the ArtCraft suite, not affiliated with ArtCraft.

---

## What it does

### Page layout
- A4 page, portrait or landscape, with 1, 2, 4, 6 or 9 frames per page.
- Image ratio: 16:9, 9:16, 4:3, 1:1, 4:5, 2.39:1 or custom.
- Project title and page number on every page. An orange triangle flags text that does not fit.
- Layouts can be saved as templates.

### Shots and fields
- Automatic shot number (editable), duration per shot and total duration.
- Fields under the image: action, text, voice-over, music, SFX, transition.
- Technical fields: shot size, camera height, movement, focal length, continuity, with suggestions and free input.
- Fields can be shown, hidden, renamed, reordered, added or removed, as free text or as a list.

### Drawing and presets
- Pen, line, rectangle, ellipse, polygon, text, selection and direct selection.
- Image import, with cropping inside the frame.
- 113 presets to drag into frames: characters, arrows, frames and scenery. They stay editable, and any selection can become a preset of your own.

### Files
- `.storycraft` projects, autosave, recovery, recent projects.
- Vector PDF export that matches the preview.

## Build and run

This repository contains source code only. You need Rust 1.95 or later ([rustup.rs](https://rustup.rs)) and, on macOS, the Xcode tools.

```bash
git clone https://github.com/mael-lczz/StoryCraft.git
cd StoryCraft
cargo run --release
```

To build `dist/StoryCraft.app` with its icon (macOS):

```bash
cargo xtask bundle
```

The app is signed locally (ad hoc) and not notarised by Apple. On another Mac, if it is blocked at first launch, allow it in System Settings › Privacy & Security ("Open Anyway"). `packaging/macos/release.sh` builds the app and its DMG, without local folder names in the executable. On Windows and Linux, `cargo build --release` produces the `target/release/storycraft` executable.

## Test

```bash
cargo test --workspace
```

```bash
cargo run --release -p storycraft-core --example export_matrice -- output
```

The second command exports about sixty PDFs (portrait, landscape, every ratio, 1 to 9 frames) with their previews. `packaging/verif/pdfcheck.swift` compares them with the macOS PDF engine.

## Getting started

- **Shots**: list on the left, drag to reorder. Click a field on the page to type, Tab to move to the next one.
- **Presets**: bottom right. Drag one into a frame, or double-click to add it to the active shot. "Enregistrer comme preset" keeps a selection under "Mes presets".
- **Tools**: selection V, direct selection A, pen P, line \, rectangle M, ellipse L, polygon O, text T, hand H, zoom Z. Double-click to enter a group, a text or an image crop.
- **Layout**: the "Page" and "Champs" (fields) tabs.
- **Images**: toolbar icon, or drag a file from the Finder onto a frame.

## Where files live

| What | Where |
|---|---|
| `.storycraft` project | zip: `project.json` + `images/` |
| Settings, templates, personal presets, recovery | `~/Library/Application Support/StoryCraft` (macOS), `%APPDATA%\StoryCraft` (Windows), `~/.local/share/StoryCraft` (Linux) |

Autosave writes to the project file four seconds after the last change (it can be turned off in the "Fichier" menu). A project that was never saved is copied to `recuperation` and offered at the next launch.

## Code

| Folder | Role |
|---|---|
| `crates/core` | Model, layout, presets, PDF, files. One display list drives both the preview (`raster.rs`, tiny-skia) and the PDF (`pdf.rs`, krilla) |
| `crates/ui` | egui interface and end-to-end tests |
| `apps/storycraft` | Launcher |
| `xtask` | Icons and macOS bundle |

## Licence

StoryCraft is released under the [PolyForm Noncommercial 1.0.0](LICENSE) licence. You may use, study, change and share it for any **non-commercial** purpose. Commercial use is not allowed without permission.

Fonts, icons and code taken from third-party projects keep their own licences: see [NOTICE.md](NOTICE.md).

© 2026 mael_lczz
