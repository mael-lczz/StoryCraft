# StoryCraft

**Vector storyboards on A4 pages, offline, no account.**

StoryCraft is a native desktop app written in Rust (egui). It targets macOS first; the code is meant to build on Windows and Linux too. The interface is in English and French, and other languages can be added.

*[Lire en français](README.fr.md)*

Version 0.2.0. Independent project following the conventions of the ArtCraft suite, not affiliated with ArtCraft.

---

## What it does

### Page layout
- A4 page, portrait or landscape, with 1, 2, 4, 6 or 9 frames per page.
- Image ratio: 16:9, 9:16, 4:3, 1:1, 4:5, 2.39:1 or custom.
- Project title and page number on every page. An orange triangle flags text that does not fit.
- Layouts can be saved as templates. The New project window shows templates, a live preview and every option.
- Each project has its own language (pages and fields), separate from the interface language.

### Shots and fields
- Automatic shot number (editable), duration per shot and total duration.
- Sequences: group shots, number them 1A, 1B…, see the duration of each sequence.
- Select several shots (Shift or Cmd click) to move, duplicate or delete them, or change a field in all of them.
- Fields under the image: action, text, voice-over, music, SFX, transition.
- Technical fields: shot size, camera height, movement, focal length, continuity, with suggestions and free input.
- Fields can be shown, hidden, renamed, reordered, added or removed, as free text or as a list.

### Drawing and presets
- Pen, line, rectangle, ellipse, polygon, text, selection and direct selection.
- Snapping to the edges and centers of the frame and of other objects, with guides. Align and distribute objects.
- Image import, with cropping inside the frame.
- 113 presets to drag into frames: characters, arrows, frames and scenery. They stay editable, and any selection can become a preset of your own.

### Files
- `.storycraft` projects, autosave, recovery, recent projects with thumbnails.
- Vector PDF export that matches the preview, all pages or a selection.
- PNG or JPG export of the shots, CSV shot list.

### AI agents
- Built-in MCP server: an AI agent creates, draws and exports a storyboard in the open app, live. See [AI agents (MCP)](#ai-agents-mcp).

## Installing (macOS)

Download `StoryCraft-<version>.zip` from the **[latest release](https://github.com/mael-lczz/StoryCraft/releases/latest)**, open it, and move **StoryCraft** into your **Applications** folder. Requires a Mac with Apple Silicon (M1 or later) and macOS 11 or later.

The app is not notarised by Apple. If macOS blocks it at first launch, allow it in System Settings › Privacy & Security ("Open Anyway").

## Build and run

You need Rust 1.95 or later ([rustup.rs](https://rustup.rs)) and, on macOS, the Xcode tools.

```bash
git clone https://github.com/mael-lczz/StoryCraft.git
cd StoryCraft
cargo run --release
```

To build `dist/StoryCraft.app` with its icon (macOS):

```bash
cargo xtask bundle
```

The app is signed locally (ad hoc). `packaging/macos/release.sh` builds the app and the zip published in the releases, without local folder names in the executable. On Windows and Linux, `cargo build --release` produces the `target/release/storycraft` executable.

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
- **Presets**: bottom right. Drag one into a frame, or double-click to add it to the active shot. "Save as Preset" keeps a selection under "My presets".
- **Tools**: selection V, direct selection A, pen P, line \, rectangle M, ellipse L, polygon O, text T, hand H, zoom Z. Double-click to enter a group, a text or an image crop.
- **Layout**: the "Page" and "Fields" tabs.
- **Sequences**: select shots in the list, then "Shot › New Sequence…". Double-click its name to rename it, drag it to move all its shots.
- **Snapping**: the magnet at the bottom right. Hold Cmd (Ctrl) while dragging to suspend it.
- **Settings**: ⌘, or the gear: languages, defaults, AI agents.
- **Images**: toolbar icon, or drag a file from the Finder onto a frame.

## AI agents (MCP)

StoryCraft contains an MCP server. Claude, Claude Code, Codex, Cursor, VS Code, Windsurf, Gemini CLI or LM Studio can create and draw a storyboard in the open app while you watch. The app opens by itself at the first call.

### Connecting an agent

1. Move StoryCraft to Applications and open it: agents remember where the app is.
2. On first launch, the app detects installed agents. Click "Connect". It stays available in the settings, "AI agents (MCP)" page.
3. Restart the agent and ask, for example, "Make a 6-shot storyboard in StoryCraft".

For any other agent, "Copy configuration" on that page gives the text to paste in its MCP settings:

```json
{
  "mcpServers": {
    "storycraft": {
      "command": "/Applications/StoryCraft.app/Contents/MacOS/StoryCraft",
      "args": ["mcp"]
    }
  }
}
```

### What the agent can do

| Area | Tools |
|---|---|
| Project | `get_project`, `new_project`, `open_project`, `save_project` |
| Export | `export_pdf`, `export_images`, `export_csv` |
| Layout and fields | `list_templates`, `set_layout`, `set_fields` |
| Shots | `get_shot`, `add_shots`, `update_shots`, `move_shot`, `duplicate_shot`, `delete_shots`, `set_sequences` |
| Drawing | `list_presets`, `draw`, `update_items`, `delete_items` |
| Checking | `render` (PNG of a shot or a page), `undo` |

### Safety

- Nothing is written to an agent's settings without your consent (the window or the command below), except to update StoryCraft's own entry if you move the app. The rest of the file is kept.
- Every change made by the agent to the open project can be undone with ⌘Z.
- By default, the tools refuse to replace an existing file or a project with unsaved changes that has never been saved.
- The channel between the agent and the app is local (`127.0.0.1`) and protected by a token. StoryCraft itself sends nothing over the network, but a connected agent reads the open project and may pass it to its AI service.

### Command line

```bash
/Applications/StoryCraft.app/Contents/MacOS/StoryCraft mcp install
```

| Command | Effect |
|---|---|
| `mcp` | Starts the server (this is what agents run) |
| `mcp install` | Connects every detected agent |
| `mcp remove` | Disconnects them |
| `mcp status` | Lists known agents and their status |
| `mcp --headless` | Runs the server without opening the app |

## Where files live

| What | Where |
|---|---|
| `.storycraft` project | zip: `project.json` + `images/` |
| Settings, templates, personal presets, recovery | `~/Library/Application Support/StoryCraft` (macOS), `%APPDATA%\StoryCraft` (Windows), `~/.local/share/StoryCraft` (Linux) |

Autosave writes to the project file four seconds after the last change (it can be turned off in the settings). A project that was never saved is copied to `recuperation` and offered at the next launch.

A project opened in version 0.2 is saved in a new format that version 0.1 cannot read.

## Code

| Folder | Role |
|---|---|
| `crates/core` | Model, layout, presets, PDF, files. One display list drives both the preview (`raster.rs`, tiny-skia) and the PDF (`pdf.rs`, krilla) |
| `crates/mcp` | MCP server, channel to the app, agent setup |
| `crates/ui` | egui interface and end-to-end tests |
| `apps/storycraft` | Launcher |
| `xtask` | Icons and macOS bundle |

## Adding a language

1. Copy `crates/core/locales/en.json` to `<code>.json` and translate the values (the French keys stay the same, as do the words in braces).
2. Add one line to `LANGS` in `crates/core/src/i18n.rs`.

`cargo test --workspace` lists any missing text. Interface, project fields, presets and MCP tools follow.

## Licence

StoryCraft is released under the [PolyForm Noncommercial 1.0.0](LICENSE) licence. You may use, study, change and share it for any **non-commercial** purpose. Commercial use is not allowed without permission.

Fonts, icons and code taken from third-party projects keep their own licences: see [NOTICE.md](NOTICE.md).

© 2026 mael_lczz
