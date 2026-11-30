//! Planche-contact des presets : `cargo run --example planche_presets -- DOSSIER [recherche] [colonnes]`.

use kurbo::{Affine, BezPath, Rect, Shape};
use storycraft_core::fonts::{self, FontId};
use storycraft_core::presets::{self, CATEGORIES};
use storycraft_core::scene::Scene;
use storycraft_core::{Assets, Rgba, raster};

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().map(Into::into).unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&dir).unwrap();
    match args.next() {
        Some(q) => {
            let cols = args.next().and_then(|c| c.parse().ok()).unwrap_or(4);
            sheet(&presets::search(&q, None), cols, 480.0).save_png(dir.join("recherche.png")).unwrap();
        }
        None => {
            for (c, cols, file) in [(0, 6, "personnages"), (1, 10, "fleches"), (2, 4, "cadres"), (3, 4, "decor")] {
                let path = dir.join(format!("{file}.png"));
                sheet(&presets::search("", Some(CATEGORIES[c])), cols, if c == 1 { 190.0 } else { 300.0 }).save_png(&path).unwrap();
                println!("{}", path.display());
            }
        }
    }
}

fn sheet(ids: &[usize], cols: usize, cell: f64) -> tiny_skia::Pixmap {
    let lib = presets::library();
    let label = 34.0;
    let rows = ids.len().div_ceil(cols).max(1);
    let mut scene = Scene { w: cols as f64 * cell, h: rows as f64 * (cell + label), ops: Vec::new() };
    scene.fill(rect(0.0, 0.0, scene.w, scene.h), Rgba::rgb(0xee, 0xee, 0xec));
    for (i, &id) in ids.iter().enumerate() {
        let p = &lib[id];
        let (x, y) = ((i % cols) as f64 * cell, (i / cols) as f64 * (cell + label));
        scene.fill(rect(x + 4.0, y + 4.0, x + cell - 4.0, y + cell), Rgba::rgb(0xfa, 0xfa, 0xf8));
        let b = p.nodes[0].bounds().unwrap();
        // Les personnages en pied gardent la même échelle entre eux.
        let reach = if p.category == CATEGORIES[0] && b.height() < 450.0 { 470.0 } else { b.width().max(b.height()) };
        let at = Affine::translate((x + cell / 2.0, y + cell / 2.0)) * Affine::scale((cell - 50.0) / reach);
        p.nodes[0].draw(at, &mut scene, &Assets::default());
        let size = (cell / 17.0).min(17.0);
        let w = fonts::width(FontId::Regular, size, &p.name);
        scene.text(x + (cell - w) / 2.0, y + cell + 22.0, size, FontId::Regular, Rgba::INK, p.name.as_str());
    }
    raster::render_page(&scene, &Assets::default(), 1.0).unwrap()
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> BezPath {
    Rect::new(x0, y0, x1, y1).to_path(0.1)
}
