//! Exporte un projet réaliste dans un large échantillon de mises en page : PDF et PNG d'aperçu.
//!
//! `cargo run -p storycraft-core --example export_matrice -- <dossier> [echelle]`

use kurbo::{Affine, Point, Rect};
use std::path::Path;
use storycraft_core::*;

fn png_alpha() -> Vec<u8> {
    // Disque orangé à bord transparent, avec un damier pour juger du recadrage.
    let img = image::RgbaImage::from_fn(600, 400, |x, y| {
        let (dx, dy) = (x as f32 - 300.0, y as f32 - 200.0);
        let d = (dx * dx + dy * dy).sqrt();
        let a = ((230.0 - d) / 60.0).clamp(0.0, 1.0);
        let dark = (x / 50 + y / 50) % 2 == 0;
        image::Rgba([if dark { 220 } else { 250 }, if dark { 120 } else { 190 }, 60, (a * 255.0) as u8])
    });
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn jpeg_ciel() -> Vec<u8> {
    let img = image::RgbImage::from_fn(1280, 720, |x, y| {
        let t = y as f32 / 720.0;
        let hill = 470.0 + 70.0 * (x as f32 / 160.0).sin() + 40.0 * (x as f32 / 61.0).cos();
        if y as f32 > hill { image::Rgb([80, 110, 70]) } else { image::Rgb([(120.0 + 110.0 * t) as u8, (170.0 + 50.0 * t) as u8, 235]) }
    });
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Jpeg).unwrap();
    out.into_inner()
}

fn text(t: &str, size: f64, at: Point, rot: f64, align: TextAlign, bold: bool) -> Node {
    let m = Affine::translate(at.to_vec2()) * Affine::rotate(rot);
    let mut n = Node::new("Texte", Kind::Text(TextBody { text: t.into(), size, bold, align, color: Rgba::INK, m }));
    n.rot = rot;
    n
}

fn image_node(assets: &Assets, key: &str, m: Affine, crop: Rect) -> Node {
    let a = assets.get(key).unwrap();
    Node::new("Image", Kind::Image(ImageBody { asset: key.into(), w: a.w as f64, h: a.h as f64, m, crop }))
}

fn bonhomme(x: f64, y: f64, k: f64, c: Rgba) -> Node {
    let st = Style { stroke: Some(c), width: 9.0 * k, ..Default::default() };
    let l = |a: (f64, f64), b: (f64, f64)| {
        Node::path("Trait", line_path(Point::new(x + a.0 * k, y + a.1 * k), Point::new(x + b.0 * k, y + b.1 * k)), st.clone())
    };
    let tete = Node::path("Tête", ellipse_path(Rect::new(x - 40.0 * k, y - 80.0 * k, x + 40.0 * k, y)), Style { fill: Some(Rgba::WHITE), ..st.clone() });
    Node::group(
        "Personnage",
        vec![
            tete,
            l((0.0, 0.0), (0.0, 170.0)),
            Node::group("Bras", vec![l((0.0, 50.0), (-80.0, 120.0)), l((0.0, 50.0), (80.0, 120.0))]),
            l((0.0, 170.0), (-60.0, 320.0)),
            l((0.0, 170.0), (60.0, 320.0)),
        ],
    )
}

/// Dessins variés, centrés dans une case de hauteur `h`.
fn dessin(i: usize, h: f64, ratio: f64, assets: &Assets, png: &str, jpg: &str) -> Vec<Node> {
    let w = FRAME_W;
    let blue = Rgba::rgb(0x1f, 0x5f, 0xd6);
    let k = (h / 900.0).clamp(0.45, 2.2);
    match i % 5 {
        0 => {
            // Décor JPEG plein cadre, personnage groupé, flèche courbe et cadre de fin.
            let a = assets.get(jpg).unwrap();
            let s = (w / a.w as f64).max(h / a.h as f64);
            let m = Affine::translate(((w - a.w as f64 * s) / 2.0, (h - a.h as f64 * s) / 2.0)) * Affine::scale(s);
            let curve = vec![SubPath {
                anchors: vec![
                    Anchor { p: Point::new(w * 0.2, h * 0.75), hin: None, hout: Some(Point::new(w * 0.35, h * 0.25)) },
                    Anchor { p: Point::new(w * 0.72, h * 0.45), hin: Some(Point::new(w * 0.6, h * 0.2)), hout: None },
                ],
                closed: false,
            }];
            let (cw, ch) = (w * 0.6, w * 0.6 / ratio);
            let mut end = Node::path(
                "Cadre de fin",
                rect_path(Rect::new((w - cw) / 2.0, (h - ch) / 2.0, (w + cw) / 2.0, (h + ch) / 2.0)),
                Style { dash: Some([28.0, 20.0]), ..Default::default() },
            );
            end.end_frame = true;
            vec![
                image_node(assets, jpg, m, Rect::new(0.0, 0.0, a.w as f64, a.h as f64)),
                bonhomme(w * 0.5, h * 0.5, k, Rgba::INK),
                Node::path("Flèche", curve, Style { stroke: Some(Rgba::RED), width: 14.0, head_end: true, ..Default::default() }),
                end,
            ]
        }
        1 => {
            // Image recadrée à fond transparent, tournée, par-dessus un fond plein et des pointillés.
            let m = Affine::translate((w * 0.5, h * 0.5)) * Affine::rotate(0.3) * Affine::scale(1.6 * k) * Affine::translate((-300.0, -200.0));
            let mut img = image_node(assets, png, m, Rect::new(90.0, 40.0, 470.0, 360.0));
            img.rot = 0.3;
            vec![
                Node::path("Fond", rect_path(Rect::new(0.0, h * 0.6, w, h)), Style { stroke: None, fill: Some(Rgba([0x7a, 0x8a, 0x99, 110])), ..Default::default() }),
                img,
                Node::path(
                    "Double flèche",
                    line_path(Point::new(w * 0.12, h * 0.15), Point::new(w * 0.88, h * 0.15)),
                    Style { stroke: Some(blue), width: 12.0, dash: Some([36.0, 22.0]), head_start: true, head_end: true, ..Default::default() },
                ),
                text("Travelling → « œil »", 64.0 * k.min(1.2), Point::new(w * 0.2, h * 0.8), -0.12, TextAlign::Left, true),
            ]
        }
        2 => vec![
            bonhomme(w * 0.3, h * 0.35, k, blue),
            bonhomme(w * 0.65, h * 0.4, k * 0.9, Rgba::RED),
            Node::path("Bulle", rounded_rect_path(Rect::new(w * 0.36, h * 0.06, w * 0.94, h * 0.26), 30.0 * k.min(1.0)), Style { fill: Some(Rgba::WHITE), ..Default::default() }),
            text("Où est-ce qu’il est ?\nÇa, c’était… là‑bas !", 52.0 * k.min(1.1), Point::new(w * 0.4, h * 0.08), 0.0, TextAlign::Center, false),
        ],
        3 => vec![
            Node::path("Polygone", polygon_path(Rect::new(w * 0.1, h * 0.2, w * 0.45, h * 0.8), 6), Style { fill: Some(Rgba([0xff, 0xd0, 0x40, 200])), width: 16.0, ..Default::default() }),
            Node::path("Ellipse", ellipse_path(Rect::new(w * 0.35, h * 0.3, w * 0.9, h * 0.7)), Style { stroke: Some(blue), fill: Some(Rgba([0x1f, 0x5f, 0xd6, 60])), dash: Some([4.0, 24.0]), width: 14.0, ..Default::default() }),
            text("VERTICAL", 80.0 * k, Point::new(w * 0.97, h * 0.1), std::f64::consts::FRAC_PI_2, TextAlign::Left, true),
            // Déborde volontairement : doit être coupé au bord de la case.
            Node::path("Hors cadre", line_path(Point::new(-300.0, h * 0.9), Point::new(w + 300.0, h * 0.95)), Style { width: 30.0, ..Default::default() }),
        ],
        _ => Vec::new(),
    }
}

const TEXTES: [[&str; 11]; 5] = [
    [
        "Élodie s’arrête net devant la porte ; elle hésite, puis pousse le battant du bout des doigts.",
        "« Tu es sûr que c’est ici ? »",
        "Ce matin‑là, tout avait l’air normal. Trop normal, même.",
        "Nappe de cordes, très douce",
        "Grincement, cœur qui bat",
        "Fondu enchaîné",
        "Plan rapproché poitrine",
        "Hauteur des yeux",
        "Panoramique G→D",
        "50 mm",
        "Mouvement",
    ],
    ["Le bœuf traverse le champ → sort à droite.", "", "", "Accordéon", "Cloches", "Cut", "Plan d'ensemble", "Contre-plongée", "Travelling latéral", "24 mm", "Regard"],
    [
        "Elle court. Noël, garçon, maïs, ambiguë, où, çà et là, ÀÉÈÙÇŒ : tout doit rester lisible une fois imprimé.",
        "Là‑bas !",
        "Voix off de l’ingénieur : « 3 € le mètre carré, n’est‑ce pas ? »",
        "Silence",
        "Pas précipités sur le gravier",
        "Match cut",
        "Très gros plan",
        "Ras du sol",
        "Caméra épaule",
        "85 mm",
        "Geste",
    ],
    ["Insert : la clé.", "", "", "", "Clic", "Cut", "Insert", "Plongée", "Fixe", "135 mm", "Objet"],
    ["", "", "", "", "", "", "", "", "", "", ""],
];

fn projet(setup: Setup, shots: usize) -> (Project, Assets) {
    let mut assets = Assets::default();
    let png = assets.import(&png_alpha()).unwrap();
    let jpg = assets.import(&jpeg_ciel()).unwrap();
    let mut p = Project { shots: Vec::new(), title: "L’été où tout a basculé — séquence 3".into(), ..Project::new(setup) };
    let ids: Vec<String> = p.setup.fields.iter().map(|f| f.id.clone()).collect();
    let (h, ratio) = (p.frame_h(), p.setup.ratio.value());
    for i in 0..shots {
        p.add_shot(i);
        let mut items = dessin(i, h, ratio, &assets, &png, &jpg);
        p.refresh_ids(&mut items);
        let s = &mut p.shots[i];
        s.items = items;
        s.duree = ["4", "2,5 s", "12", "0:03", ""][i % 5].into();
        if i == 1 {
            s.num = Some("2 bis".into());
        }
        for (k, id) in ids.iter().enumerate() {
            s.set_value(id, TEXTES[i % 5].get(k).copied().unwrap_or("Valeur libre").into());
        }
    }
    (p, assets)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().unwrap_or_else(|| "matrice".into());
    let scale: f64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(2.0);
    std::fs::create_dir_all(&dir).unwrap();
    let mut ratios: Vec<Ratio> = Ratio::PRESETS.to_vec();
    ratios.push(Ratio { w: 1.85, h: 1.0 });
    println!("{:<24} grille variante corps  image(pt)      remplissage  retirés débords", "cas");
    for o in [Orientation::Portrait, Orientation::Landscape] {
        for r in &ratios {
            for n in PER_PAGE {
                let setup = Setup { orientation: o, ratio: *r, per_page: n, ..Default::default() };
                let (p, assets) = projet(setup, if n == 1 { 3 } else { n as usize + 1 });
                let l = layout(&p.setup);
                let name = format!("{}_{}_{n}", if o == Orientation::Portrait { "portrait" } else { "paysage" }, r.label().replace([':', ','], "-"));
                let overflow: usize =
                    (0..p.page_count()).map(|i| page::build(&p, &l, &assets, i, None).zones.iter().filter(|z| z.overflow).count()).sum();
                let cell = l.cells[0];
                let used = l.frame.area() + l.tech.area() + l.below.area();
                println!(
                    "{name:<24} {}x{}   {:<7} {:>4.1}  {:>5.0}x{:<5.0}  img {:>3.0}% tot {:>3.0}%  {:?} {overflow}",
                    l.rows,
                    l.cols,
                    format!("{:?}", l.variant),
                    l.font,
                    l.frame.width(),
                    l.frame.height(),
                    100.0 * l.frame.area() / cell.area(),
                    100.0 * used / cell.area(),
                    l.dropped
                );
                let base = Path::new(&dir).join(&name);
                std::fs::write(base.with_extension("pdf"), page::export_pdf(&p, &assets).unwrap()).unwrap();
                for (i, s) in page::scenes(&p, &assets).iter().enumerate() {
                    let pix = raster::render_page(s, &assets, scale).unwrap();
                    pix.save_png(format!("{}_apercu{}.png", base.display(), i + 1)).unwrap();
                }
            }
        }
    }
    // Planche de tous les presets : la bibliothèque doit être identique à l'écran et dans le PDF.
    let lib = presets::library();
    if !lib.is_empty() {
        let mut setup = Setup { orientation: Orientation::Landscape, per_page: 9, ..Default::default() };
        setup.fields.iter_mut().for_each(|f| f.visible = f.id == "action");
        let (mut p, mut assets) = projet(setup, 0);
        for (i, chunk) in lib.chunks(4).enumerate() {
            p.add_shot(i);
            let mut items = Vec::new();
            for (k, pr) in chunk.iter().enumerate() {
                let b = pr.nodes.iter().filter_map(|n| n.bounds()).reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
                let z = (340.0 / b.width().max(1.0)).min(700.0 / b.height().max(1.0)).min(1.0);
                let m = Affine::translate((200.0 + 400.0 * k as f64, 450.0)) * Affine::scale(z) * Affine::translate(-b.center().to_vec2());
                for mut n in pr.nodes.clone() {
                    n.transform(m, RotChange::Keep, true);
                    items.push(n);
                }
            }
            p.refresh_ids(&mut items);
            p.shots[i].items = items;
            p.shots[i].set_value("action", chunk.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(" · "));
        }
        assets.0.clear();
        let base = Path::new(&dir).join("presets");
        std::fs::write(base.with_extension("pdf"), page::export_pdf(&p, &assets).unwrap()).unwrap();
        for (i, s) in page::scenes(&p, &assets).iter().enumerate() {
            raster::render_page(s, &assets, scale).unwrap().save_png(format!("{}_apercu{}.png", base.display(), i + 1)).unwrap();
        }
        println!("presets : {} modèles, {} pages", lib.len(), p.page_count());
    }
    // Formats de page, opacités et présentation.
    for page in PageFormat::ALL {
        for o in [Orientation::Portrait, Orientation::Landscape] {
            let (mut p, mut assets) = projet(Setup { page, orientation: o, per_page: 4, ..Default::default() }, 6);
            for (i, n) in p.shots.iter_mut().flat_map(|s| &mut s.items).enumerate() {
                n.opacity = [0.25, 0.5, 0.75, 1.0][i % 4];
            }
            p.cover = Cover { subtitle: "Dossier de présentation".into(), credits: "Client : Maison X\nRéalisation : Y\nNovembre".into(), logo: assets.0.iter().find(|(_, a)| !a.jpeg).map(|x| x.0.clone()) };
            let name = format!("format_{page:?}_{o:?}").to_lowercase();
            let scenes = page::scenes(&p, &assets);
            std::fs::write(format!("{dir}/{name}.pdf"), page::export_pdf(&p, &assets).unwrap()).unwrap();
            let shown = page::presentation(&p, &assets, &[0, 1], &Default::default(), &Default::default());
            std::fs::write(format!("{dir}/{name}_presentation.pdf"), page::export_presentation(&p, &assets, &[0, 1], &Default::default()).unwrap()).unwrap();
            // Liste imprimable et envoi d'une révision.
            let ids: Vec<u64> = p.shots.iter().map(|s| s.id).collect();
            let old = p.clone();
            let mut past = past::Past::default();
            past.send(&old, "V1", "").unwrap();
            for (i, s) in p.shots.iter_mut().enumerate() {
                s.place = ["Studio", "Parc", ""][i % 3].into();
                s.duree = "2,5 s".into();
            }
            let day = p.add_day("Mardi");
            p.schedule(&ids[..4], Some(day), None);
            p.shots.remove(5);
            p.move_shot(4, 0);
            p.add_shot(2);
            let opt = list::Options { status: true, ..list::Options::new(&p) };
            let table = list::scenes(&p, &assets, &opt);
            std::fs::write(format!("{dir}/{name}_liste.pdf"), list::export(&p, &assets, &opt).unwrap()).unwrap();
            let d = revision::diff(&old, &p);
            let x = revision::Extras { label: Some(revision::stamp("V2", 1_796_000_000_000, p.lang)), marks: d.marks(), floors: false };
            let tail = revision::summary(&past.revisions[0], &old, &p, &d, "V2", "Retours du client", 1_796_000_000_000);
            let mut sent: Vec<scene::Scene> = (0..p.page_count())
                .map(|i| {
                    let mut pg = page::build(&p, &layout(&p.setup), &assets, i, None);
                    revision::decorate(&mut pg, p.lang, &x);
                    pg.scene
                })
                .collect();
            sent.extend(tail.clone());
            let all: Vec<usize> = (0..p.page_count()).collect();
            std::fs::write(format!("{dir}/{name}_revision.pdf"), page::export_sent(&p, &assets, &all, None, &x, tail).unwrap()).unwrap();
            // Gabarits (dont un agrandi et retourné) et plans au sol avant chaque séquence.
            let (mut q, qa) = projet(Setup { page, orientation: o, per_page: 4, ..Default::default() }, 6);
            let decor = std::mem::take(&mut q.shots[0].items);
            let m = q.add_master("Décor", decor);
            let ids: Vec<u64> = q.shots.iter().map(|s| s.id).collect();
            q.apply_master(m, &ids);
            let femme = presets::by_name("Femme debout, de face").unwrap().nodes.clone();
            let mut perso: Vec<Node> = femme.into_iter().map(|mut n| {
                n.transform(Affine::translate((1100.0, q.frame_h() * 0.55)) * Affine::scale(0.8), RotChange::Keep, true);
                n
            }).collect();
            q.refresh_ids(&mut perso);
            let c = q.add_master("Personnage", perso);
            q.apply_master(c, &ids[2..5]);
            (q.shots[3].masters[1].scale, q.shots[3].masters[1].flip, q.shots[3].masters[1].dx) = (1.6, true, -300.0);
            let (s1, s2) = (q.make_sequence(&ids[..3], "Salon").unwrap(), q.make_sequence(&ids[3..], "Rue").unwrap());
            for (seq, shots) in [(s1, &ids[..3]), (s2, &ids[3..])] {
                let f = q.ensure_floor(Some(seq));
                let mut items = Vec::new();
                for (name, x, y) in [("Mur", 800.0, 80.0), ("Personnage vu de dessus", 500.0, 600.0), ("Personnage vu de dessus", 1100.0, 600.0), ("Caméra vue de dessus, focale normale", 800.0, 1000.0), ("Table vue de dessus", 800.0, 600.0)] {
                    for mut n in presets::by_name(name).unwrap().nodes.clone() {
                        n.translate(kurbo::Vec2::new(x, y));
                        items.push(n);
                    }
                }
                q.refresh_ids(&mut items);
                let cam = items[3].id;
                let fl = q.floor_mut(f).unwrap();
                fl.items = items;
                fl.cameras.insert(cam, Some(shots[0]));
            }
            let all: Vec<usize> = (0..q.page_count()).collect();
            let fx = revision::Extras { floors: true, ..Default::default() };
            std::fs::write(format!("{dir}/{name}_gabarits.pdf"), page::export_sent(&q, &qa, &all, None, &fx, Vec::new()).unwrap()).unwrap();
            let masters = storycraft_core::floor::with_floors(&q, &qa, &all, page::scenes(&q, &qa));
            for (i, s) in masters.iter().enumerate() {
                raster::render_page(s, &qa, scale).unwrap().save_png(format!("{dir}/{name}_gabarits_apercu{}.png", i + 1)).unwrap();
            }
            for (base, list) in [(name.clone(), &scenes), (format!("{name}_presentation"), &shown), (format!("{name}_liste"), &table), (format!("{name}_revision"), &sent)] {
                for (i, s) in list.iter().enumerate() {
                    raster::render_page(s, &assets, scale).unwrap().save_png(format!("{dir}/{base}_apercu{}.png", i + 1)).unwrap();
                }
            }
            assets.0.clear();
        }
    }
    // Cas particuliers : police de secours, NFD, transparences, découpe vide, profil colorimétrique.
    let (mut p, mut assets) = projet(Setup { per_page: 4, ..Default::default() }, 4);
    p.title = "Cas particuliers : e\u{301}te\u{301}, 日本語, Ω, ★".into();
    p.shots[0].set_value("action", "Emoji 🎬, japonais 日本, grec Ωμέγα, NFD garc\u{327}on a\u{300} Noe\u{308}l".into());
    let png = assets.0.iter().find(|(_, a)| !a.jpeg).unwrap().0.clone();
    let mut empty = image_node(&assets, &png, Affine::scale(2.0), Rect::new(10.0, 10.0, 10.0, 300.0));
    empty.name = "Recadrage vide".into();
    let t = Style { stroke: Some(Rgba([0xe8, 0x40, 0x1c, 120])), fill: Some(Rgba([0x1f, 0x5f, 0xd6, 120])), width: 60.0, ..Default::default() };
    p.shots[0].items = vec![
        Node::path("Transparent", ellipse_path(Rect::new(300.0, 200.0, 900.0, 700.0)), t.clone()),
        Node::path("Étoile", polygon_path(Rect::new(800.0, 150.0, 1400.0, 800.0), 5), Style { dash: Some([0.0, 80.0]), ..t.clone() }),
        Node::path("Flèche", line_path(Point::new(100.0, 820.0), Point::new(1500.0, 820.0)), Style { head_end: true, head_start: true, width: 30.0, ..t }),
        empty,
        text("日本 🎬 ΩμΣ e\u{301}", 90.0, Point::new(100.0, 60.0), 0.05, TextAlign::Left, true),
    ];
    let mut mirror = image_node(&assets, &png, Affine::translate((1500.0, 50.0)) * Affine::scale_non_uniform(-2.0, 2.0) * Affine::skew(0.2, 0.0), Rect::new(0.0, 0.0, 450.0, 400.0));
    mirror.name = "Miroir".into();
    p.shots[1].items = vec![mirror];
    if let Ok(icc) = std::fs::read("/System/Library/ColorSync/Profiles/Display P3.icc") {
        use image::ImageEncoder;
        let img = image::RgbImage::from_fn(400, 225, |x, y| image::Rgb([(x * 255 / 399) as u8, (y * 255 / 224) as u8, 40]));
        let mut out = Vec::new();
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95);
        enc.set_icc_profile(icc).unwrap();
        enc.encode_image(&img).unwrap();
        let k = assets.import(&out).unwrap();
        p.shots[2].items = vec![image_node(&assets, &k, Affine::scale(4.0), Rect::new(0.0, 0.0, 400.0, 225.0))];
    }
    let base = Path::new(&dir).join("particuliers");
    std::fs::write(base.with_extension("pdf"), page::export_pdf(&p, &assets).unwrap()).unwrap();
    raster::render_page(&page::scenes(&p, &assets)[0], &assets, scale).unwrap().save_png(format!("{}_apercu1.png", base.display())).unwrap();

    let t = std::time::Instant::now();
    for per_page in PER_PAGE {
        layout(&Setup { per_page, ..Default::default() });
    }
    println!("layout : {:.2} ms en moyenne", t.elapsed().as_secs_f64() * 1000.0 / 5.0);
}
