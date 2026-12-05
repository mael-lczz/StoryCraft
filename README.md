# StoryCraft

**Vector storyboards, ready to print or present, offline, no account.**

StoryCraft is a native desktop app written in Rust (egui). It targets macOS first; the code is meant to build on Windows and Linux too. The interface is in English and French, and other languages can be added.

*[Lire en français](README.fr.md)*

Version 0.6.0. Independent project following the conventions of the ArtCraft suite, not affiliated with ArtCraft.

---

## What it does

### Page layout
- A4, A3, US Letter or 16:9 screen page, portrait or landscape, with 1, 2, 4, 6 or 9 frames per page.
- Image ratio: 16:9, 9:16, 4:3, 1:1, 4:5, 2.39:1 or custom.
- Project title and page number on every page. An orange triangle flags text that does not fit.
- Templates by use (commercial, music video, vertical social media, short film, interview), and layouts can be saved as templates. The New project window shows templates, a live preview and every option.
- Each project has its own language (pages and fields), separate from the interface language.

### Shots and fields
- Automatic shot number (editable), duration per shot and total duration.
- Sequences: group shots, number them 1A, 1B…, see the duration of each sequence.
- Status per shot (to do, approved, filmed), with a color.
- Target duration per project and per sequence, with the overrun. Estimated voice time per shot, by simple counting, with an alert when the voice runs too long.
- Shooting schedule: shots by day and by location, without changing the story order. Printable shot list with thumbnails and checkboxes.
- Revisions: send a "V1", track what changes next, compare shot by shot, restore a shot, print the changes.
- Project check before exporting: empty frames, missing durations, cut-off texts, voices too long.
- Grid view of every shot, to reorder them visually.
- Find and replace in every field, sequences and drawn texts included.
- Copy shots from one project to another, with their drawings, images, fields and sequences.
- Select several shots (Shift or Cmd click) to move, duplicate or delete them, or change a field in all of them.
- Fields under the image: action, text, voice-over, music, SFX, transition.
- Technical fields: shot size, camera height, movement, focal length, continuity, with suggestions and free input.
- Fields can be shown, hidden, renamed, reordered, added or removed, as free text or as a list.

### Drawing and presets
- Pen, line, rectangle, ellipse, polygon, text, selection and direct selection.
- Snapping to the edges and centers of the frame and of other objects, with guides. Align and distribute objects.
- Opacity per object; eyedropper; color palette per project.
- Composition guides (thirds, safe areas, 9:16 included) and ghost of the previous shot: on screen only, never exported.
- Image import, with cropping inside the frame; several images at once, one per shot; paste images, text and files from the clipboard.
- 130 presets to drag into frames: characters, arrows, frames, scenery, and top-view items for floor plans. They stay editable, and any selection can become a preset of your own.
- Masters, as in InDesign: objects drawn once (a set, a character) and shared by several shots. Change the master and every shot that uses it follows. A shot can take several masters, each placed, scaled and flipped on its own (wide shot or close-up). ⇧⌘+click releases a master object in one shot only; "Restore" links it again; "Detach from Master" turns everything into ordinary objects. A master can be based on another one (loops are refused).
- Floor plan per sequence (one for the whole project otherwise), drawn with the same tools: cameras with their field of view, oriented characters, movements, walls, doors, windows, furniture, lights. A camera linked to a shot shows its number, which follows the numbering; clicking it goes to the shot. The 180° line between two characters flags, on screen, the cameras that cross it. Printed in the PDF, as an option, before the shots of the sequence.
- Perspective grid per shot: one, two or three vanishing points, which can sit outside the frame. Pen, line, rectangle and moves snap to the vanishing lines (Cmd suspends it). Copy the grid to other shots or to the whole sequence; density and opacity are adjustable. Never exported.
- Personal presets in folders, kept in a folder you can open in the Finder. Import SVG, AI and PDF (as editable paths when possible), PNG, JPG and other images; share them as a single `.storypresets` file.

### Files
- Several projects open at once, each in its own tab, with its own undo history, selection and view.
- `.storycraft` projects, autosave with an adjustable delay, recovery, version history stored in the project file, recent projects with thumbnails. Imported images are stored in the file too.
- Vector PDF export that matches the preview, all pages or a selection.
- Presentation PDF: cover, logo, technical fields hidden.
- DaVinci Resolve timeline (FCPXML or EDL): one image per shot at its duration, sequences as markers.
- PNG or JPG export of the shots. CSV shot list, exported and imported.

### Workspace
- Panels (Properties, Shot, Page, Fields, Presets, Layers, Masters and the shot list) can be moved, grouped as tabs, stacked, resized, collapsed and closed; the Window menu reopens them.
- Floating panels, as in Illustrator or Photoshop, kept inside the app window. Dragging one to an edge or onto another panel docks it again, with a preview of where it will land.
- Workspaces: save, rename, delete, reset, choose from the Window menu or with a shortcut (⌥⌘1 to ⌥⌘4 for the built-in ones). Built in: Default, Drawing, Breakdown, Shooting. The layout is kept from one launch to the next.

### Settings
- Dark or light theme, accent color of your choice, default folders, presets, customizable keyboard shortcuts, interface language.
- Update check, off by default: the app tells you about a new version and installs it only when you click. See [Privacy](#privacy).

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

The second command exports about 110 PDFs (every page format, portrait, landscape, every ratio, 1 to 9 frames, masters and floor plans) with their previews. `packaging/verif/pdfcheck.swift` compares them with the macOS PDF engine.

## Getting started

- **Shots**: list on the left, drag to reorder. Click a field on the page to type, Tab to move to the next one.
- **Presets**: bottom right. Drag one into a frame, or double-click to add it to the active shot. "Save as Preset" keeps a selection under "My presets".
- **Tools**: selection V, direct selection A, pen P, line \, rectangle M, ellipse L, polygon O, text T, eyedropper I, hand H, zoom Z. Double-click to enter a group, a text or an image crop.
- **Layout**: the "Page" and "Fields" tabs.
- **Sequences**: select shots in the list, then "Shot › New Sequence…". Double-click its name to rename it, drag it to move all its shots.
- **Snapping**: the magnet at the bottom right. Hold Cmd (Ctrl) while dragging to suspend it.
- **Shooting schedule**: the calendar icon at the bottom right, or ⌥⌘P. Drag shots to a day or a location; "Print list…" exports the table.
- **Revisions**: in the PDF export window, tick "Send as V1". Then "File › Revisions…" compares and restores.
- **Check the project**: "File › Check Project…".
- **Guides and ghost**: the grid icon at the bottom right, next to the grid view.
- **Copy shots**: ⌘K, then ⇧⌘K in this project or another. "File › Import" also takes shots from another project, a CSV shot list or several images.
- **Find and replace**: ⌘F.
- **Settings**: ⌘, or the gear: theme and accent color, languages, saving, presets, shortcuts, defaults, AI agents.
- **Images**: toolbar icon, or drag a file from the Finder onto a frame.
- **Panels and workspaces**: drag a tab to move it, group it or float it; right-click a tab to close it or float it; ▼ collapses a stack. "Window" reopens panels and holds the workspaces.
- **Masters**: the "Masters" panel. "From selection" turns selected objects into a master applied to the shot. Drag a master onto a shot (onto the selection, or onto a sequence header for the whole sequence); double-click it to draw in it, "Done" to go back to the pages. Placement per shot (position, size, flip) is in the "Shot" tab.
- **Floor plan**: the plan icon at the bottom right, or ⌥⌘B, opens the floor plan of the active shot's sequence (right-click it for the others). Use the "Top view" presets. With a camera selected, "Properties" links it to a shot; with two characters selected, it sets the 180° line. In the PDF export, tick "Floor plans before their sequence".
- **Perspective grid**: "Shot" tab, 1, 2 or 3 points; drag the vanishing points on the page. ⌥⌘R shows or hides the grids.
- **Tabs**: "New" and "Open" add a tab; the tab bar appears with the second project. ⌥⌘→ and ⌥⌘← move between tabs, "Window" lists them, ⌘W closes the one shown (middle click or the cross for another). When you leave a tab, its changes are written to its file if autosave is on, otherwise to a recovery copy. Opening a file that is already open shows its tab. The house shows the home screen without closing anything.

## AI agents (MCP)

StoryCraft contains an MCP server. Claude, Claude Code, Codex, Cursor, VS Code, Windsurf, Gemini CLI or LM Studio can create and draw a storyboard in the open app while you watch. The app opens by itself at the first call. With several tabs, the agent works on the one shown; a project it creates or opens gets a new tab.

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
| Export | `export_pdf`, `export_images`, `export_csv`, `export_timeline`, `export_shot_list` |
| Import | `import_csv`, `import_images`, `import_shots` |
| Layout and fields | `list_templates`, `set_layout`, `set_fields` |
| Shots | `get_shot`, `add_shots`, `update_shots`, `move_shot`, `duplicate_shot`, `delete_shots`, `set_sequences`, `set_schedule`, `find_replace` |
| Drawing | `list_presets`, `draw`, `update_items`, `delete_items` (in a shot, a master or a floor plan) |
| Masters, floor plans, perspective | `add_master`, `update_master`, `apply_master`, `floor_plan`, `set_perspective` |
| Checking | `render` (PNG of a shot or a page), `check_project`, `get_changes`, `undo` |

### Safety

- Nothing is written to an agent's settings without your consent (the window or the command below), except to update StoryCraft's own entry if you move the app. The rest of the file is kept.
- Every change made by the agent to the open project can be undone with ⌘Z.
- By default, the tools refuse to replace an existing file or a project with unsaved changes that has never been saved.
- The channel between the agent and the app is local (`127.0.0.1`) and protected by a token. StoryCraft itself sends nothing from your projects over the network, but a connected agent reads the open project and may pass it to its AI service.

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
| `.storycraft` project | zip: `project.json` + `images/` + `past/` (version history and revisions) |
| Settings, panel layout and workspaces (`layout.json`), templates, personal presets (folder of your choice), recovery | `~/Library/Application Support/StoryCraft` (macOS), `%APPDATA%\StoryCraft` (Windows), `~/.local/share/StoryCraft` (Linux) |

Autosave writes to the project file four seconds after the last change (the delay can be changed, and autosave turned off, in the settings). A project that was never saved is copied to `recuperation` and offered at the next launch.

A version of the project is kept when you save, then every ten minutes of work ("File › Version History…"). The history and the revisions are in the project file: they follow it when it is moved or sent. "File › Copy to Send, Without History…" saves a copy without them. The history that version 0.3 kept on the computer moves into the file the first time you save.

A project opened in version 0.5 or later is saved in a new format (masters, floor plans, perspective grids) that earlier versions cannot read. Projects from versions 0.1 to 0.4 open as they are. A project from a newer version is not opened: the app says so and offers to look for the update.

Imported images larger than 4096 px are reduced, and some formats are converted: keep your originals.

## Privacy

StoryCraft works offline. Its only network access is the update check, off by default: if you turn it on (once a day) or click "Check Now", the app asks GitHub for the latest version, with the system's `curl`. It only tells you: nothing is downloaded or installed until you click "Install and Restart" (macOS). The file then comes from this repository's releases, and its checksum, signature, identifier and version are checked before the app is replaced. The request carries nothing about you or your projects; as with any request, GitHub sees your IP address.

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
