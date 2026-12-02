//! Projets, modèles, presets, durées et ratios.

use kurbo::{Affine, Point, Rect, Vec2};
use std::collections::BTreeMap;
use std::io::{Cursor, Write};
use std::path::PathBuf;
use storycraft_core::store::*;
use storycraft_core::*;

fn png() -> Vec<u8> {
    let img = image::RgbaImage::from_fn(64, 48, |x, y| image::Rgba([x as u8 * 4, y as u8 * 5, 90, (x * 4) as u8]));
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}
fn jpeg() -> Vec<u8> {
    let img = image::RgbImage::from_fn(160, 90, |x, y| image::Rgb([x as u8, y as u8 * 2, 120]));
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Jpeg).unwrap();
    out.into_inner()
}
fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("storycraft-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn end_frame(r: Rect) -> Node {
    let mut n = Node::path("Cadre de fin", rect_path(r), Style { dash: Some([28.0, 20.0]), ..Default::default() });
    n.end_frame = true;
    n
}

fn rich() -> (Project, Assets) {
    let mut assets = Assets::default();
    let (kp, kj) = (assets.import(&png()).unwrap(), assets.import(&jpeg()).unwrap());
    let mut setup = Setup { orientation: Orientation::Landscape, per_page: 6, ratio: Ratio { w: 1.85, h: 1.0 }, ..Default::default() };
    let id = setup.new_field_id();
    setup.fields.insert(2, FieldDef { id: id.clone(), label: "Décor & œil → 🎬".into(), place: Place::Below, kind: FieldKind::List, options: vec!["Intérieur".into(), "Extérieur".into()], visible: true, lines: 4, spoken: None });
    setup.fields[5].visible = false;
    let mut p = Project::new(setup);
    p.title = "Été — « Ça commence » 🎥 e\u{301}".into();
    let image = |key: &str, rot: f64| {
        let a = assets.get(key).unwrap();
        let m = Affine::translate((123.456789, -7.1)) * Affine::rotate(rot) * Affine::scale_non_uniform(3.3, -2.7);
        let mut n = Node::new("Image", Kind::Image(ImageBody { asset: key.into(), w: a.w as f64, h: a.h as f64, m, crop: Rect::new(3.3, 4.4, 50.5, 40.1) }));
        n.rot = rot;
        n
    };
    let mut text = Node::new(
        "Texte",
        Kind::Text(TextBody { text: "Œuvre\n« là »\n\n👩‍🎨 日本".into(), size: 51.3, bold: true, align: TextAlign::Right, color: Rgba([1, 2, 3, 77]), m: Affine::rotate(0.1) * Affine::translate((0.1, 0.2)) }),
    );
    text.rot = 0.1;
    let mut hidden = Node::path(
        "Courbe",
        vec![SubPath { anchors: vec![Anchor { p: Point::new(0.1, 0.2), hin: None, hout: Some(Point::new(1.0 / 3.0, 2.0)) }, Anchor { p: Point::new(1e-7, 1e7), hin: Some(Point::new(-5.5, 6.0)), hout: None }], closed: true }, SubPath::default()],
        Style { stroke: None, fill: Some(Rgba([9, 8, 7, 6])), width: 0.1 + 0.2, dash: Some([1.5, 0.1]), head_start: true, head_end: true },
    );
    (hidden.visible, hidden.locked) = (false, true);
    let group = Node::group("Groupe", vec![image(&kp, 0.7), Node::group("Sous-groupe", vec![text, end_frame(Rect::new(100.0, 50.0, 900.0, 50.0 + 800.0 / 1.85))])]);
    let mut items = vec![image(&kj, -1.2), group, hidden];
    p.refresh_ids(&mut items);
    p.shots[0].items = items;
    p.shots[0].num = Some("12 bis".into());
    p.shots[0].duree = "1 min 5 s".into();
    p.shots[0].set_value(&id, "Ligne 1\nLigne 2 → fin".into());
    p.shots[0].set_value("action", "« Ça » œ æ ’ … 🎬 e\u{301}".into());
    p.duplicate_shot(0);
    (p, assets)
}

#[test]
fn projet_enregistre_puis_rouvert_identique() {
    let (p, assets) = rich();
    let dir = tmp("projet");
    let path = dir.join("Mon été 🎬.storycraft");
    save(&path, &p, &assets).unwrap();
    let (q, back) = load(&path).unwrap();
    assert_eq!(p, q);
    assert_eq!(assets.0.len(), 2);
    assert_eq!(assets.0.keys().collect::<Vec<_>>(), back.0.keys().collect::<Vec<_>>());
    for (k, a) in &assets.0 {
        let b = back.get(k).unwrap();
        assert!(a.bytes == b.bytes && a.jpeg == b.jpeg && (a.w, a.h) == (b.w, b.h));
    }
    assert_eq!(encode(&p, &assets).unwrap(), encode(&q, &back).unwrap(), "ré-encodage identique");
    assert_eq!(page::export_pdf(&p, &assets).unwrap().len(), page::export_pdf(&q, &back).unwrap().len());
    // Réécriture par-dessus, sans fichier temporaire oublié.
    save(&path, &q, &back).unwrap();
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn images_inutilisees_non_enregistrees() {
    let (mut p, assets) = rich();
    p.shots.iter_mut().for_each(|s| s.items.clear());
    let (_, back) = decode(&encode(&p, &assets).unwrap()).unwrap();
    assert!(back.0.is_empty());
}

fn zip_with(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (n, d) in files {
        z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(d).unwrap();
    }
    z.finish().unwrap().into_inner()
}

#[test]
fn fichiers_invalides_refuses_sans_panique() {
    let (p, assets) = rich();
    let good = encode(&p, &assets).unwrap();
    assert!(decode(b"").is_err());
    assert!(decode(b"pas un zip").is_err());
    assert!(decode(&zip_with(&[("autre.txt", b"x")])).is_err());
    assert!(decode(&zip_with(&[("project.json", b"{")])).is_err());
    assert!(decode(&zip_with(&[("project.json", b"[]")])).is_err());
    assert!(decode(&zip_with(&[("project.json", &[0xff, 0xfe])])).is_err());
    let mut v = serde_json::to_value(&p).unwrap();
    v["format"] = 99.into();
    let e = decode(&zip_with(&[("project.json", v.to_string().as_bytes())])).err().unwrap();
    assert!(e.contains("plus récente") && store::is_newer(&e), "{e}");
    // Une version future dont la structure a changé est reconnue aussi.
    let e = decode(&zip_with(&[("project.json", br#"{"format": 6, "autre": true}"#)])).err().unwrap();
    assert!(e.contains("plus récente") && store::is_newer(&e), "{e}");
    // Image illisible dans l'archive.
    let json = serde_json::to_vec(&p).unwrap();
    assert!(decode(&zip_with(&[("project.json", &json), ("images/abc.png", b"rien")])).is_err());
    // Troncatures et octets abîmés : jamais de panique.
    for i in (0..good.len()).step_by((good.len() / 200).max(1)) {
        assert!(decode(&good[..i]).is_err(), "tronqué à {i}");
        let mut bad = good.clone();
        bad[i] ^= 0x5a;
        let _ = decode(&bad);
    }
    assert!(load(&tmp("absent").join("rien.storycraft")).is_err());
}

#[test]
fn projet_retouche_a_la_main_repare() {
    let (p, _) = rich();
    let mut v = serde_json::to_value(&p).unwrap();
    v["setup"]["per_page"] = 5.into();
    v["setup"]["ratio"]["h"] = 0.into();
    v["next_id"] = 0.into();
    let (q, _) = decode(&zip_with(&[("project.json", v.to_string().as_bytes())])).unwrap();
    assert_eq!(q.setup.per_page, 2);
    assert_eq!(q.setup.ratio, Ratio::PRESETS[0]);
    let mut ids: Vec<u64> = q.shots.iter().map(|s| s.id).collect();
    q.shots.iter().flat_map(|s| &s.items).for_each(|n| n.walk(&mut |n| ids.push(n.id)));
    assert!(q.next_id > *ids.iter().max().unwrap());
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n, "identifiants uniques");
}

#[test]
fn geometrie_non_finie_ne_rend_pas_le_fichier_illisible() {
    let (mut p, assets) = rich();
    let before = p.shots[0].items.len();
    let mut bad = Node::path("NaN", line_path(Point::new(f64::NAN, 0.0), Point::new(1.0, f64::INFINITY)), Style::default());
    bad.id = p.id();
    p.shots[0].items.push(Node::group("G", vec![bad.clone()]));
    p.shots[0].items.push(bad);
    let (q, _) = decode(&encode(&p, &assets).unwrap()).expect("projet relisible");
    assert_eq!(q.shots[0].items.len(), before);
    assert!(page::export_pdf(&p, &assets).is_ok());
}

// --- Images --------------------------------------------------------------------------------------

#[test]
fn images_normalisees() {
    let mut a = Assets::default();
    let enc = |img: image::DynamicImage, f: image::ImageFormat| {
        let mut o = Cursor::new(Vec::new());
        img.write_to(&mut o, f).unwrap();
        o.into_inner()
    };
    use image::{DynamicImage, ImageFormat::*};
    let g = DynamicImage::new_luma8(10, 12);
    let g16 = DynamicImage::new_rgba16(10, 12);
    let rgb = DynamicImage::new_rgb8(10, 12);
    let cases = [
        enc(g.clone(), Png), enc(g.clone(), Jpeg), enc(g16, Png), enc(rgb.clone(), Gif), enc(rgb.clone(), Bmp), enc(rgb.clone(), WebP), enc(rgb.clone(), Tiff),
        enc(DynamicImage::new_luma_a8(10, 12), Png), enc(rgb, Png), jpeg(), png(),
    ];
    for c in cases {
        let k = a.import(&c).unwrap();
        let x = a.get(&k).unwrap().clone();
        assert!(!x.mips().is_empty());
        let color = image::load_from_memory(&x.bytes).unwrap().color();
        assert!(matches!(color, image::ColorType::Rgb8 | image::ColorType::Rgba8), "{color:?}");
        let scene = scene::Scene { w: 100.0, h: 100.0, ops: vec![scene::Op::Image { asset: k, m: Affine::IDENTITY }] };
        pdf::write("t", Lang::FR, &[scene], &a).unwrap();
    }
    assert!(a.import(b"rien").is_err());
    assert!(a.import(&png()[..40]).is_err());
    assert!(a.import(b"").is_err());
}

#[test]
fn grande_image_reduite() {
    let mut a = Assets::default();
    let img = image::RgbImage::new(6000, 1500);
    let mut o = Cursor::new(Vec::new());
    img.write_to(&mut o, image::ImageFormat::Png).unwrap();
    let k = a.import(&o.into_inner()).unwrap();
    let x = a.get(&k).unwrap();
    assert_eq!((x.w, x.h), (4096, 1024));
}

// --- Durées --------------------------------------------------------------------------------------

#[test]
fn durees() {
    let ok = [
        ("3", 3.0), ("2,5 s", 2.5), ("2.5s", 2.5), (" 12 sec ", 12.0), ("1:20", 80.0), ("1:02:03", 3723.0), ("0:03", 3.0), ("1 min 5 s", 65.0),
        ("1min5", 65.0), ("2 mn", 120.0), ("500 ms", 0.5), ("1 h 2 min 3 s", 3723.0), ("1'20\"", 80.0), ("3 secondes", 3.0), ("0", 0.0), ("3\u{a0}s", 3.0), ("1 MIN", 60.0),
        ("1h30", 5400.0), ("1 h 30", 5400.0), ("1’20”", 80.0),
    ];
    for (t, v) in ok {
        assert!(parse_duration(t).is_some_and(|x| (x - v).abs() < 1e-9), "« {t} » : {:?}", parse_duration(t));
    }
    for t in ["", "   ", "abc", "-3", "3 images", "1:xx", ":", "1.5.2", "s", "∞", "nan", "inf", "1:-5"] {
        assert_eq!(parse_duration(t), None, "« {t} »");
    }
    assert_eq!(format_duration(2.5, Lang::FR), "2,5 s");
    assert_eq!(format_duration(59.96, Lang::FR), "1 min 0 s");
    assert_eq!(format_duration(3723.0, Lang::FR), "1 h 2 min 3 s");
    assert_eq!(display_duration("3"), "3 s");
    assert_eq!(display_duration("0:03"), "0:03");
    let mut p = Project::default();
    p.shots[0].duree = "1:20".into();
    p.shots[1].duree = "2,5".into();
    assert!((p.total_seconds() - 82.5).abs() < 1e-9);
}

// --- Ratio ---------------------------------------------------------------------------------------

fn points(n: &Node) -> Vec<Point> {
    let mut v = Vec::new();
    n.walk(&mut |n| {
        match &n.kind {
            Kind::Path { paths, .. } => v.extend(paths.iter().flat_map(|s| &s.anchors).flat_map(|a| [Some(a.p), a.hin, a.hout]).flatten()),
            Kind::Text(t) => v.extend([t.m * Point::ORIGIN, t.m * Point::new(1.0, 1.0)]),
            Kind::Image(i) => v.extend([i.m * Point::ORIGIN, i.m * Point::new(i.w, i.h)]),
            Kind::Group { .. } => {}
        }
    });
    v
}

#[test]
fn changer_de_ratio_aller_retour() {
    let (mut p, _) = rich();
    p.set_ratio(Ratio::PRESETS[0]);
    let items = &mut p.shots[0].items;
    items.push(end_frame(Rect::new(300.0, 100.0, 1300.0, 662.5)));
    let mut turned = end_frame(Rect::new(0.0, 0.0, 800.0, 450.0));
    turned.transform(Affine::translate((500.0, 300.0)) * Affine::rotate(0.3), RotChange::Add(0.3), false);
    items.push(turned);
    let before: Vec<Vec<Point>> = p.shots[0].items.iter().map(points).collect();
    let mid = |p: &Project| p.shots[0].items[3].bounds().unwrap().center() - p.frame_rect().center();
    let m0: Vec2 = mid(&p);
    for r in [Ratio::PRESETS[1], Ratio::PRESETS[3], Ratio::PRESETS[5], Ratio { w: 1.85, h: 1.0 }] {
        p.set_ratio(r);
        assert!((mid(&p) - m0).hypot() < 1e-6, "contenu centré en {}", r.label());
        let mut n = 0;
        for it in &p.shots[0].items {
            it.walk(&mut |it| {
                if it.end_frame {
                    let o = it.obb().unwrap();
                    assert!((o.rect.width() / o.rect.height() / r.value() - 1.0).abs() < 1e-6, "cadre de fin en {}", r.label());
                    n += 1;
                }
            });
        }
        assert_eq!(n, 3);
        if r == Ratio::PRESETS[1] {
            p.set_ratio(Ratio::PRESETS[0]);
            for (a, b) in before.iter().flatten().zip(p.shots[0].items.iter().map(points).collect::<Vec<_>>().iter().flatten()) {
                assert!(a.distance(*b) < 1e-6, "{a:?} {b:?}");
            }
        }
    }
    p.set_ratio(Ratio::PRESETS[0]);
    for (a, b) in before.iter().flatten().zip(p.shots[0].items.iter().map(points).collect::<Vec<_>>().iter().flatten()) {
        assert!(a.distance(*b) < 1e-6, "après plusieurs ratios : {a:?} {b:?}");
    }
}

// --- Plans ---------------------------------------------------------------------------------------

#[test]
fn plans() {
    let mut p = Project::default();
    let (a, b) = (p.shots[0].id, p.shots[1].id);
    let c = p.add_shot(99);
    p.move_shot(0, 3);
    assert_eq!(p.shots.iter().map(|s| s.id).collect::<Vec<_>>(), vec![b, c, a]);
    p.move_shot(2, 0);
    assert_eq!(p.shots.iter().map(|s| s.id).collect::<Vec<_>>(), vec![a, b, c]);
    p.move_shot(9, 0);
    p.shots[1].num = Some("1 bis".into());
    assert_eq!((0..3).map(|i| p.shot_number(i)).collect::<Vec<_>>(), vec!["1", "1 bis", "3"]);
    let d = p.duplicate_shot(1).unwrap();
    assert_eq!(p.shot_index(d), Some(2));
    assert_eq!(p.page_count(), 2);
    p.shots.clear();
    assert_eq!(p.page_count(), 1);
    assert!(page::export_pdf(&p, &Assets::default()).unwrap().starts_with(b"%PDF"));
}

// --- Dossier de données --------------------------------------------------------------------------

/// STORYCRAFT_HOME est commun au processus : un seul test à la fois s'en sert.
static HOME: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn modeles_presets_reglages() {
    let _home = HOME.lock().unwrap_or_else(|e| e.into_inner());
    let home = tmp("home");
    // SAFETY : aucun autre test de ce binaire ne lit ou n'écrit l'environnement.
    unsafe { std::env::set_var("STORYCRAFT_HOME", &home) };
    assert!(templates().is_empty() && user_presets().is_empty() && recoveries().is_empty());
    assert_eq!(Settings::load(), Settings::default());

    let t = Template { name: "Été / scope : « 2,39 »".into(), setup: rich().0.setup, lang: Lang::FR, id: "user:Été / scope : « 2,39 »".into() };
    let path = save_template(&t).unwrap();
    assert!(path.starts_with(home.join("modeles")) && path.parent() == Some(templates_dir().as_path()));
    let long = Template { name: "é".repeat(400), setup: Setup::default(), lang: Lang::FR, id: String::new() };
    save_template(&long).unwrap();
    let read: BTreeMap<String, Setup> = templates().into_iter().map(|(_, t)| (t.name, t.setup)).collect();
    assert_eq!(read.len(), 2);
    assert_eq!(read[&t.name], t.setup);
    // Même nom : remplacé.
    save_template(&Template { setup: Setup::default(), ..t.clone() }).unwrap();
    assert_eq!(templates().len(), 2);
    for t in builtin_templates() {
        assert_eq!(layout(&t.setup).dropped, (0, 0), "{}", t.name);
    }

    let (p, assets) = rich();
    let u = UserPreset::new("Mon preset ★".into(), p.shots[0].items.clone(), &assets);
    assert_eq!(u.images.len(), 2);
    let a = save_user_preset(&u).unwrap();
    let b = save_user_preset(&u).unwrap();
    assert_ne!(a, b, "pas d'écrasement");
    std::fs::write(presets_dir().join("casse.json"), b"{").unwrap();
    let list = user_presets();
    assert_eq!(list.len(), 2, "fichier illisible ignoré");
    assert_eq!(list[0].1.nodes, u.nodes);
    let mut fresh = Assets::default();
    list[0].1.restore_images(&mut fresh);
    assert_eq!(fresh.0.len(), 2);
    for (k, x) in &fresh.0 {
        assert_eq!(x.bytes, assets.get(k).unwrap().bytes);
    }

    let mut s = Settings { autosave: false, ..Default::default() };
    for i in 0..15 {
        s.push_recent(&home.join(format!("{i}.storycraft")));
    }
    s.push_recent(&home.join("14.storycraft"));
    s.save().unwrap();
    let back = Settings::load();
    assert_eq!(back, s);
    assert_eq!(back.recent.len(), 10);

    save(&recovery_dir().join("a.storycraft"), &p, &assets).unwrap();
    std::fs::write(recovery_dir().join("b.txt"), b"x").unwrap();
    assert_eq!(recoveries().len(), 1);
    assert_eq!(load(&recoveries()[0]).unwrap().0, p);
    let _ = std::fs::remove_dir_all(home);
}

/// Un projet de la V0.1 (format 1) s'ouvre : français, sans séquence, inchangé par ailleurs.
#[test]
fn projet_v1() {
    let (p, assets) = rich();
    let mut v = serde_json::to_value(&p).unwrap();
    let o = v.as_object_mut().unwrap();
    for k in ["lang", "seq_numbers", "sequences"] {
        o.remove(k);
    }
    o.insert("format".into(), 1.into());
    let mut files = vec![("project.json".to_string(), v.to_string().into_bytes())];
    files.extend(assets.0.iter().map(|(k, a)| (format!("images/{k}.{}", a.ext()), a.bytes.clone())));
    let list: Vec<(&str, &[u8])> = files.iter().map(|f| (f.0.as_str(), f.1.as_slice())).collect();
    let (q, _) = decode(&zip_with(&list)).unwrap();
    assert_eq!((q.format, q.lang, q.seq_numbers, q.sequences.len()), (FORMAT_VERSION, Lang::FR, true, 0));
    assert_eq!(q, p);
}

#[test]
fn sequences_enregistrees() {
    let (mut p, assets) = rich();
    let id = p.shots[0].id;
    p.make_sequence(&[id], "Intérieur nuit");
    p.set_lang(Lang::EN);
    let (q, _) = decode(&encode(&p, &assets).unwrap()).unwrap();
    assert_eq!(q, p);
    // Une séquence absente de la liste ne laisse pas de plan orphelin.
    p.sequences.clear();
    let (q, _) = decode(&encode(&p, &assets).unwrap()).unwrap();
    assert!(q.shots.iter().all(|s| s.seq.is_none()));
    let pdf = page::export_pdf_pages(&p, &assets, &[0]).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
}

#[test]
fn modeles_et_suggestions() {
    let mut s = Settings::default();
    s.suggestions.entry("en".into()).or_default().insert("focale".into(), vec!["18 mm".into()]);
    let t = &builtin_templates_in(Lang::EN)[0];
    assert!(t.name.starts_with("2 frames"), "{}", t.name);
    let en = s.setup(t, Lang::EN);
    assert_eq!(en.fields.iter().find(|f| f.id == "focale").map(|f| (f.label.as_str(), f.options.len())), Some(("Lens", 1)));
    assert_eq!(s.setup(t, Lang::FR), t.setup, "les suggestions sont propres à chaque langue");
    // Un modèle personnel garde ses listes, mais se traduit.
    let mine = Template { name: "x".into(), setup: Setup::new(Lang::FR), lang: Lang::FR, id: "user:x".into() };
    assert_eq!(s.setup(&mine, Lang::EN).fields.iter().find(|f| f.id == "focale").map(|f| f.options.len()), Some(6));
    assert_eq!(s.setup(&mine, Lang::EN).fields[0].label, "Action");
}

/// De vrais fichiers, écrits par la V0.1 et la V0.2.
#[test]
fn projets_des_versions_precedentes() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/temoins");
    for (v, lang, seqs) in [("0.1", Lang::FR, 0), ("0.2", Lang::EN, 1)] {
        let (p, a) = load(&dir.join(format!("v{v}.storycraft"))).unwrap();
        assert_eq!((p.format, p.lang, p.sequences.len()), (FORMAT_VERSION, lang, seqs), "{v}");
        assert_eq!((p.title.as_str(), p.shots.len(), p.setup.page), (format!("Témoin V{v}").as_str(), 3, PageFormat::A4));
        assert!(p.palette.is_empty() && p.cover == Cover::default());
        assert_eq!((p.shots[0].duree.as_str(), p.shots[0].value("action")), ("2,5 s", "Elle entre."));
        assert_eq!(p.shots[0].value("valeur"), if lang == Lang::FR { "Gros plan" } else { "Close-up" });
        assert_eq!(p.shots[1].num.as_deref(), Some("12B"));
        assert!(p.shots.iter().all(|s| s.status == Status::Todo));
        assert!(!p.shots[0].items.is_empty() && p.shots[1].items.len() == 2);
        for n in p.shots.iter().flat_map(|s| &s.items) {
            n.walk(&mut |n| assert_eq!(n.opacity, 1.0));
        }
        assert!(p.used_assets().iter().all(|k| a.get(k).is_some()) && !p.used_assets().is_empty());
        // Réécrit au nouveau format, le projet reste le même.
        assert_eq!(decode(&encode(&p, &a).unwrap()).unwrap().0, p);
        assert!(page::export_pdf(&p, &a).unwrap().starts_with(b"%PDF"));
    }
}

/// Ce que le format 3 ajoute s'enregistre et se relit.
#[test]
fn format_3() {
    let mut p = Project::default();
    p.setup.page = PageFormat::Screen;
    p.shots[0].status = Status::Approved;
    p.palette = vec![Rgba::RED, Rgba::rgb(1, 2, 3)];
    let mut a = Assets::default();
    p.cover = Cover { subtitle: "Teaser".into(), credits: "Client".into(), logo: Some(a.import(&png()).unwrap()) };
    let mut n = vec![Node::path("R", rect_path(Rect::new(0.0, 0.0, 100.0, 100.0)), Style::default())];
    n[0].opacity = 0.4;
    p.refresh_ids(&mut n);
    p.shots[0].items = n;
    let (q, b) = decode(&encode(&p, &a).unwrap()).unwrap();
    assert_eq!(q, p);
    assert!(b.get(p.cover.logo.as_ref().unwrap()).is_some(), "le logo suit le projet");
    p.shots[0].items[0].opacity = f64::NAN;
    assert!(decode(&encode(&p, &a).unwrap()).unwrap().0.shots[0].items.is_empty());
    p.shots[0].items[0].opacity = 7.0;
    assert_eq!(decode(&encode(&p, &a).unwrap()).unwrap().0.shots[0].items[0].opacity, 1.0);
}

/// Ce que le format 4 ajoute s'enregistre et se relit.
#[test]
fn format_4() {
    let (mut p, a) = rich();
    let ids: Vec<u64> = p.shots.iter().map(|s| s.id).collect();
    p.make_sequence(&ids[..1], "A");
    p.sequences[0].target = "10 s".into();
    p.target = "1:30".into();
    p.voice_rate = 180;
    p.setup.fields[0].spoken = Some(true);
    p.shots[0].place = "Studio".into();
    let d = p.add_day("Mardi");
    p.schedule(&ids, Some(d), None);
    let (q, _) = decode(&encode(&p, &a).unwrap()).unwrap();
    assert_eq!(q, p);
    assert_eq!((q.target_seconds(), q.sequence_target(q.sequences[0].id)), (Some(90.0), Some(10.0)));
    // Un planning abîmé se répare.
    p.days.push(Day { id: 9999, name: "B".into(), date: String::new(), shots: vec![ids[0], 123_456] });
    let (mut q, _) = decode(&encode(&p, &a).unwrap()).unwrap();
    assert!(q.days[1].shots.is_empty());
    assert!(q.id() > 9999);
    p.voice_rate = 0;
    assert_eq!(decode(&encode(&p, &a).unwrap()).unwrap().0.voice_rate, VOICE_RATE);
}

/// Un vrai fichier, écrit par la V0.3.
#[test]
fn projet_de_la_version_3() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/temoins");
    let (p, a) = load(&dir.join("v0.3.storycraft")).unwrap();
    assert_eq!((p.format, p.title.as_str(), p.setup.page), (FORMAT_VERSION, "Témoin V0.3", PageFormat::Letter));
    assert_eq!((p.shots[0].status, p.shots[2].status), (Status::Approved, Status::Done));
    assert_eq!((p.palette.len(), p.cover.subtitle.as_str(), p.sequences.len()), (2, "Teaser", 1));
    assert_eq!(p.shots[2].items.last().unwrap().opacity, 0.4);
    assert!(p.used_assets().iter().all(|k| a.get(k).is_some()) && p.used_assets().len() == 2);
    assert!(a.1.is_empty() && p.days.is_empty() && p.target.is_empty());
    let read: Vec<&str> = p.setup.fields.iter().filter(|f| f.is_spoken()).map(|f| f.id.as_str()).collect();
    assert_eq!(read, ["voix"]);
    assert_eq!(decode(&encode(&p, &a).unwrap()).unwrap().0, p);
    assert!(page::export_pdf(&p, &a).unwrap().starts_with(b"%PDF"));
}

/// L'historique et les révisions sont dans le fichier du projet.
#[test]
fn passe_dans_le_fichier() {
    let (mut p, mut a) = rich();
    let none = std::time::Duration::ZERO;
    let first = p.clone();
    assert!(a.1.keep(&p, none, 5));
    assert!(!a.1.keep(&p, none, 5), "rien n'a changé");
    p.title = "Autre".into();
    assert!(!a.1.keep(&p, past::GAP_SAVE, 5), "trop tôt");
    assert!(a.1.keep(&p, none, 5));
    a.1.send(&p, "V1", "Pour le client").unwrap();
    // Le projet n'utilise plus d'image ; son passé, si.
    p.shots.iter_mut().for_each(|s| s.items.clear());
    p.cover.logo = None;
    let data = encode(&p, &a).unwrap();
    let (q, b) = decode(&data).unwrap();
    assert_eq!((&q, &b.1), (&p, &a.1));
    let (old, images) = b.1.versions[1].load(&b).unwrap();
    assert_eq!(old, first);
    assert!(!first.used_assets().is_empty() && first.used_assets().iter().all(|k| images.get(k).is_some()), "images comprises");
    let r = &b.1.revisions[0];
    assert_eq!((r.name.as_str(), r.note.as_str(), r.state.project().unwrap().title.as_str()), ("V1", "Pour le client", "Autre"));
    // Sans passé, le fichier ne garde que ce que le projet utilise.
    let clean = Assets(b.0.clone(), Default::default());
    let (_, c) = decode(&encode(&q, &clean).unwrap()).unwrap();
    assert!(c.1.is_empty() && c.0.is_empty());
    // Les versions se raréfient ; la plus ancienne reste.
    for i in 0..8 {
        p.title = format!("T{i}");
        a.1.keep(&p, none, 5);
    }
    assert_eq!(a.1.versions.len(), 5);
    assert_eq!(a.1.versions[0].project().unwrap().title, "T7");
    assert_eq!(a.1.versions[4].project().unwrap(), first);
    assert!(!a.1.keep(&q, none, 0));
    // Un passé abîmé n'empêche pas d'ouvrir le projet.
    for bad in [&b"{"[..], b"{\"versions\":[{\"file\":\"../../x\",\"when\":1}],\"revisions\":[{\"file\":\"project.json\",\"id\":3}]}"] {
        let json = serde_json::to_vec(&q).unwrap();
        let (r, x) = decode(&zip_with(&[("project.json", &json), ("past.json", bad)])).unwrap();
        assert_eq!(r, q);
        assert!(x.1.versions.is_empty());
        assert!(x.1.revisions.iter().all(|r| r.state.project().is_err()));
    }
}

/// L'historique que la 0.3 gardait à côté est repris une fois.
#[test]
fn historique_de_la_version_3() {
    let _home = HOME.lock().unwrap_or_else(|e| e.into_inner());
    let home = tmp("versions");
    unsafe { std::env::set_var("STORYCRAFT_HOME", &home) };
    let path = home.join("film.storycraft");
    let (p, a) = rich();
    save(&path, &p, &a).unwrap();
    // Le dossier de la 0.3 : FNV-1a du chemin.
    let real = std::fs::canonicalize(&path).unwrap();
    let hash = real.to_string_lossy().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    let dir = home.join("versions").join(format!("{hash:016x}"));
    std::fs::create_dir_all(dir.join("images")).unwrap();
    for (k, x) in &a.0 {
        std::fs::write(dir.join("images").join(format!("{k}.{}", x.ext())), &x.bytes).unwrap();
    }
    for (ms, t) in [(1_000u64, "Un"), (2_000, "Deux")] {
        let q = Project { title: t.into(), ..p.clone() };
        std::fs::write(dir.join(format!("{ms}.storycraft")), encode(&q, &Assets::default()).unwrap()).unwrap();
    }
    std::fs::write(dir.join("3000.storycraft"), b"abime").unwrap();
    let mut b = Assets::default();
    assert!(adopt_legacy(&path, &mut b, 0).is_empty());
    let mut taken = adopt_legacy(&path, &mut b, 40);
    taken.sort();
    assert_eq!(taken, [1_000, 2_000], "une version abîmée est laissée de côté");
    assert_eq!(b.1.versions.iter().map(|v| v.when).collect::<Vec<_>>(), [2_000, 1_000]);
    let (q, images) = b.1.versions[0].load(&b).unwrap();
    assert_eq!(q.title, "Deux");
    assert!(q.used_assets().iter().all(|k| images.get(k).is_some()));
    adopt_legacy(&path, &mut b, 40);
    assert_eq!(b.1.versions.len(), 2, "sans doublon");
    clear_legacy(&path);
    assert!(!dir.exists());
}

/// Un vrai fichier, écrit par la V0.4 : planning, durées visées, historique et révision compris.
#[test]
fn projet_de_la_version_4() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/temoins");
    let (p, a) = load(&dir.join("v0.4.storycraft")).unwrap();
    assert_eq!((p.format, p.title.as_str(), p.setup.page, p.setup.per_page), (FORMAT_VERSION, "Témoin V0.4", PageFormat::A3, 4));
    assert_eq!((p.target_seconds(), p.voice_rate, p.sequences[0].name.as_str()), (Some(90.0), 180, "Cuisine"));
    assert_eq!(p.sequence_target(p.sequences[0].id), Some(12.0));
    assert_eq!((p.days.len(), p.days[0].shots.len(), p.shots[0].place.as_str()), (1, 3, "Studio B"));
    assert_eq!((p.shots[2].status, p.shots[1].value("voix")), (Status::Approved, "Bonjour, [sourire] tout le monde."));
    assert!(p.masters.is_empty() && p.floors.is_empty() && p.shots.iter().all(|s| s.masters.is_empty() && s.persp.is_none()));
    assert!(p.used_assets().iter().all(|k| a.get(k).is_some()) && p.used_assets().len() == 1);
    assert_eq!((a.1.versions.len(), a.1.revisions.len()), (2, 1));
    assert_eq!(a.1.revisions[0].name, "V1");
    let (q, b) = decode(&encode(&p, &a).unwrap()).unwrap();
    assert_eq!((&q, &b.1), (&p, &a.1));
    assert!(page::export_pdf(&p, &a).unwrap().starts_with(b"%PDF"));
}

/// Format 5 : gabarits, plans au sol et grilles de perspective passent par le fichier, et un fichier
/// retouché se répare.
#[test]
fn format_5() {
    let (mut p, a) = rich();
    let key = p.used_assets()[0].clone();
    let img = p.shots[0].items[0].clone();
    let m = p.add_master("Décor", vec![img, Node::path("Sol", rect_path(Rect::new(0.0, 600.0, 1600.0, 700.0)), Style::default())]);
    let b = p.add_master("Perso", vec![end_frame(Rect::new(10.0, 10.0, 500.0, 300.0))]);
    p.master_mut(b).unwrap().base = Some(m);
    let ids: Vec<u64> = p.shots.iter().map(|s| s.id).collect();
    p.apply_master(b, &ids[..2]);
    p.shots[1].masters[0].scale = 1.5;
    p.shots[1].masters[0].flip = true;
    let node = p.master(m).unwrap().items[1].id;
    p.release(ids[1], b, node).unwrap();
    p.shots[0].persp = Some(Perspective::new(2, p.frame_rect()));
    let f = p.ensure_floor(None);
    let mut cam = vec![Node::path("Caméra", rect_path(Rect::new(10.0, 10.0, 50.0, 50.0)), Style::default())];
    p.refresh_ids(&mut cam);
    let cam_id = cam[0].id;
    p.floor_mut(f).unwrap().items = cam;
    p.floor_mut(f).unwrap().cameras.insert(cam_id, Some(ids[0]));
    p.shots[0].items.clear();
    // L'image n'est plus que dans le gabarit : elle reste dans le fichier.
    assert!(p.used_assets().contains(&key));
    let (q, b2) = decode(&encode(&p, &a).unwrap()).unwrap();
    assert_eq!(q, p);
    assert!(b2.get(&key).is_some());
    assert!(q.next_id > cam_id);
    // Le gabarit se dessine dans le PDF et dans les images.
    let plain = { let mut x = p.clone(); x.shots.iter_mut().for_each(|s| s.masters.clear()); x };
    assert_ne!(export::shot_image(&p, &a, 0, 200.0, export::ImageKind::Png).unwrap(), export::shot_image(&plain, &a, 0, 200.0, export::ImageKind::Png).unwrap());
    // Fichier retouché : gabarit inconnu, boucle, doublons, grille et placement abîmés.
    let mut v = serde_json::to_value(&p).unwrap();
    v["shots"][0]["masters"].as_array_mut().unwrap().push(serde_json::json!({"master": 424242}));
    v["shots"][0]["masters"].as_array_mut().unwrap().push(serde_json::json!({"master": b}));
    v["masters"][0]["base"] = b.into();
    v["shots"][0]["persp"]["points"] = serde_json::json!([]);
    v["shots"][1]["masters"][0]["scale"] = (-3.0).into();
    let (r, _) = decode(&zip_with(&[("project.json", v.to_string().as_bytes())])).unwrap();
    assert_eq!(r.shots[0].masters.len(), 1);
    assert!(r.masters.iter().filter(|x| x.base.is_some()).count() <= 1, "plus de boucle");
    assert_eq!(r.shots[0].persp.as_ref().unwrap().points.len(), 1);
    assert_eq!(r.shots[1].masters[0].scale, 1.0);
}

/// Copier des plans dans un autre projet emporte leurs gabarits, sans doublon.
#[test]
fn plans_copies_avec_gabarits() {
    let mut src = Project::create(Setup::default(), Lang::FR, 3);
    let m = src.add_master("Décor", vec![Node::path("Sol", rect_path(Rect::new(0.0, 600.0, 1600.0, 700.0)), Style::default())]);
    let unused = src.add_master("Inutile", Vec::new());
    let ids: Vec<u64> = src.shots.iter().map(|s| s.id).collect();
    src.apply_master(m, &ids);
    let node = src.master(m).unwrap().items[0].id;
    src.release(ids[0], m, node);
    let part = import::extract(&src, &ids[..2]);
    assert_eq!(part.masters.iter().map(|x| x.id).collect::<Vec<_>>(), [m]);
    assert!(part.master(unused).is_none());
    let mut dst = Project::create(Setup::default(), Lang::FR, 1);
    dst.shots[0].duree = "2".into();
    let mut a = Assets::default();
    import::paste(&mut dst, &mut a, &part, &Assets::default(), 1);
    import::paste(&mut dst, &mut a, &part, &Assets::default(), 1);
    assert_eq!(dst.masters.len(), 1, "sans doublon");
    let dm = dst.masters[0].id;
    assert!(dst.shots[1..].iter().all(|s| s.masters.len() == 1 && s.masters[0].master == dm));
    // La copie libérée reste liée à l'objet du gabarit.
    let copied = &dst.shots[1];
    let (orig, local) = copied.masters[0].released.iter().next().map(|(k, v)| (*k, *v)).unwrap();
    assert_eq!(orig, dst.masters[0].items[0].id);
    assert!(copied.items.iter().any(|n| n.id == local));
    assert_eq!(dst.drawn(&dst.shots[2]).len(), 1);
}
