//! Tests de bout en bout : la vraie interface, pilotée à la souris et au clavier.

use crate::app::StoryApp;
use crate::commands::Cmd;
use crate::state::*;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use std::path::PathBuf;
use storycraft_core::*;

/// Dossier de données isolé, commun à tous les tests.
fn home() -> PathBuf {
    use std::sync::OnceLock;
    static H: OnceLock<PathBuf> = OnceLock::new();
    H.get_or_init(|| {
        let d = std::env::temp_dir().join(format!("storycraft-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // SAFETY: fait une seule fois, avant toute lecture de la variable par les tests.
        unsafe {
            std::env::set_var("STORYCRAFT_HOME", &d);
            std::env::set_var("STORYCRAFT_LANG", "fr");
        };
        d
    })
    .clone()
}

type H = Harness<'static, StoryApp>;

fn harness() -> H {
    home();
    let mut h = Harness::builder()
        .with_size(vec2(1440.0, 900.0))
        .with_pixels_per_point(1.0)
        .with_max_steps(30)
        .with_step_dt(1.0 / 60.0)
        .wgpu()
        .build_eframe(|cc| StoryApp::new(&cc.egui_ctx, Vec::new(), false));
    h.state_mut().recoveries.clear();
    // Les gestes de ces tests visent des positions exactes.
    h.state_mut().settings.snap = false;
    h.run_steps(3);
    h
}

fn project() -> H {
    let mut h = harness();
    h.state_mut().new_project(Setup::default());
    h.run_steps(4);
    h
}

fn shot(h: &mut H, name: &str) {
    if let Ok(dir) = std::env::var("STORYCRAFT_SHOTS") {
        std::fs::create_dir_all(&dir).unwrap();
        h.render().unwrap().save(format!("{dir}/{name}.png")).unwrap();
    }
}

fn run(h: &mut H, c: Cmd) {
    let ctx = h.ctx.clone();
    h.state_mut().run(&ctx, c);
    h.run_steps(3);
}

fn key(h: &mut H, k: Key) {
    h.key_press(k);
    h.run_steps(3);
}

fn button(h: &mut H, p: Pos2, pressed: bool, m: Modifiers) {
    h.event_modifiers(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: m }, m);
    h.step();
}

fn drag_mod(h: &mut H, a: Pos2, b: Pos2, m: Modifiers) {
    h.event_modifiers(Event::PointerMoved(a), m);
    h.step();
    button(h, a, true, m);
    for i in 1..=6 {
        h.event_modifiers(Event::PointerMoved(a + (b - a) * (i as f32 / 6.0)), m);
        h.step();
    }
    button(h, b, false, m);
    h.run_steps(2);
}

fn drag(h: &mut H, a: Pos2, b: Pos2) {
    drag_mod(h, a, b, Modifiers::NONE);
}

fn click(h: &mut H, p: Pos2) {
    h.event(Event::PointerMoved(p));
    h.step();
    button(h, p, true, Modifiers::NONE);
    button(h, p, false, Modifiers::NONE);
    // Au-delà du délai du double-clic.
    h.run_steps(25);
}

fn double_click(h: &mut H, p: Pos2) {
    h.event(Event::PointerMoved(p));
    h.step();
    for _ in 0..2 {
        button(h, p, true, Modifiers::NONE);
        button(h, p, false, Modifiers::NONE);
    }
    h.run_steps(25);
}

fn type_text(h: &mut H, t: &str) {
    h.event(Event::Text(t.into()));
    h.run_steps(2);
}

/// Position à l'écran d'un point de la case du plan `i` (0 à 1).
fn at(h: &H, i: usize, u: f64, v: f64) -> Pos2 {
    let app = h.state();
    let f = app.project.frame_rect();
    app.test_screen(app.project.shots[i].id, kurbo::Point::new(f.width() * u, f.height() * v))
}

fn items(h: &H, i: usize) -> &[Node] {
    &h.state().project.shots[i].items
}

#[test]
fn accueil_puis_nouveau_projet() {
    let mut h = harness();
    shot(&mut h, "01-accueil");
    run(&mut h, Cmd::New);
    shot(&mut h, "02-nouveau");
    assert!(h.query_by_label("Modèle 9 cases 16:9, page\u{a0}paysage").is_some());
    key(&mut h, Key::Enter);
    assert!(h.state().open);
    assert_eq!(h.state().project.shots.len(), 2);
    shot(&mut h, "03-projet-vide");
}

#[test]
fn outils_de_dessin() {
    let mut h = project();
    // Rectangle, ellipse, ligne, polygone.
    for (k, n) in [(Key::M, 1), (Key::L, 2), (Key::Backslash, 3), (Key::O, 4)] {
        key(&mut h, k);
        let x = 0.05 + 0.22 * (n - 1) as f64;
        let (a, b) = (at(&h, 0, x, 0.1), at(&h, 0, x + 0.18, 0.4));
        drag(&mut h, a, b);
        assert_eq!(items(&h, 0).len(), n, "{:?}", h.state().tool);
    }
    assert_eq!(h.state().tool, Tool::Polygon, "l'outil reste actif");
    let b = items(&h, 0)[0].bounds().unwrap();
    assert!((b.width() - 288.0).abs() < 8.0 && (b.height() - 270.0).abs() < 8.0, "{b:?}");
    // Maj : cercle.
    key(&mut h, Key::L);
    let (a, b) = (at(&h, 0, 0.1, 0.5), at(&h, 0, 0.3, 0.6));
    drag_mod(&mut h, a, b, Modifiers::SHIFT);
    let b = items(&h, 0)[4].bounds().unwrap();
    assert!((b.width() - b.height()).abs() < 1e-6);
    // Plume : deux angles, une courbe, fermeture sur le premier point.
    key(&mut h, Key::P);
    let (a, b, c, d) = (at(&h, 0, 0.5, 0.6), at(&h, 0, 0.7, 0.6), at(&h, 0, 0.7, 0.9), at(&h, 0, 0.6, 0.95));
    click(&mut h, a);
    click(&mut h, b);
    drag(&mut h, c, d);
    assert_eq!(h.state().pen.as_ref().unwrap().anchors.len(), 3);
    shot(&mut h, "04-plume");
    click(&mut h, a);
    assert!(h.state().pen.is_none());
    let Kind::Path { paths, .. } = &items(&h, 0)[5].kind else { panic!() };
    assert!(paths[0].closed && paths[0].anchors.len() == 3 && paths[0].anchors[2].hout.is_some());
    // Tracé ouvert terminé par Entrée.
    let (a, b) = (at(&h, 0, 0.75, 0.6), at(&h, 0, 0.9, 0.9));
    click(&mut h, a);
    click(&mut h, b);
    key(&mut h, Key::Enter);
    assert_eq!(items(&h, 0).len(), 7);
    // Texte.
    key(&mut h, Key::T);
    let p = at(&h, 0, 0.3, 0.8);
    click(&mut h, p);
    type_text(&mut h, "Été à Noël");
    shot(&mut h, "05-texte");
    key(&mut h, Key::Escape);
    assert!(matches!(&items(&h, 0)[7].kind, Kind::Text(t) if t.text == "Été à Noël"));
    // Un texte vide ne laisse rien.
    key(&mut h, Key::T);
    click(&mut h, p + vec2(-100.0, 0.0));
    key(&mut h, Key::Escape);
    assert_eq!(items(&h, 0).len(), 8);
    shot(&mut h, "06-dessin");
}

#[test]
fn selection_deplacement_echelle_rotation() {
    let mut h = project();
    key(&mut h, Key::M);
    let (a, b) = (at(&h, 0, 0.3, 0.3), at(&h, 0, 0.5, 0.6));
    drag(&mut h, a, b);
    key(&mut h, Key::V);
    let before = items(&h, 0)[0].bounds().unwrap();
    // Déplacer par le bord.
    let (p, q) = (at(&h, 0, 0.3, 0.45), at(&h, 0, 0.4, 0.55));
    drag(&mut h, p, q);
    let moved = items(&h, 0)[0].bounds().unwrap();
    assert!((moved.x0 - before.x0 - 160.0).abs() < 5.0, "{before:?} {moved:?}");
    // Redimensionner par le coin bas droit.
    let c = h.state().test_handle(1.0, 1.0);
    drag(&mut h, c, c + vec2(40.0, 20.0));
    let big = items(&h, 0)[0].bounds().unwrap();
    assert!(big.width() > moved.width() + 100.0 && (big.x0 - moved.x0).abs() < 1e-6);
    // Pivoter d'un quart de tour avec Maj.
    let r = h.state().test_rotation();
    let o = h.state().selection_box().unwrap();
    let center = h.state().test_handle(0.5, 0.5);
    drag_mod(&mut h, r, center + vec2(200.0, 3.0), Modifiers::SHIFT);
    let rot = h.state().selection_box().unwrap();
    assert!((rot.rot - std::f64::consts::FRAC_PI_2).abs() < 1e-9, "{}", rot.rot);
    assert!((rot.rect.width() - o.rect.width()).abs() < 1e-6);
    shot(&mut h, "07-rotation");
    // Trois annulations, trois rétablissements.
    let done = h.state().project.clone();
    for _ in 0..3 {
        run(&mut h, Cmd::Undo);
    }
    let b = items(&h, 0)[0].bounds().unwrap();
    assert!((b.x0 - before.x0).abs() < 1e-9 && (b.width() - before.width()).abs() < 1e-9);
    for _ in 0..3 {
        run(&mut h, Cmd::Redo);
    }
    assert_eq!(h.state().project, done);
    // Alt+Glisser duplique.
    let p = center + vec2(0.0, 0.0);
    let edge = h.state().test_handle(0.25, 0.0);
    let _ = p;
    drag_mod(&mut h, edge, edge + vec2(-60.0, 0.0), Modifiers::ALT);
    assert_eq!(items(&h, 0).len(), 2);
    // Cadre de sélection puis suppression.
    run(&mut h, Cmd::Deselect);
    let (a, b) = (at(&h, 0, 0.005, 0.02), at(&h, 0, 0.99, 0.98));
    drag(&mut h, a, b);
    assert_eq!(h.state().selection.len(), 2);
    key(&mut h, Key::Delete);
    assert!(items(&h, 0).is_empty());
}

#[test]
fn saisir_un_objet_sans_viser_son_trait() {
    let mut h = project();
    let id = h.state().project.shots[0].id;
    let i = presets::search("femme debout face", None)[0];
    h.state_mut().drop_preset(&PresetRef::Builtin(i), id, kurbo::Point::new(500.0, 450.0));
    run(&mut h, Cmd::Deselect);
    let scr = |h: &H, p: kurbo::Point| h.state().test_screen(id, p);
    let unit = |h: &H| 1.0 / (scr(h, kurbo::Point::new(1.0, 0.0)).x - scr(h, kurbo::Point::ZERO).x) as f64;
    // N'importe quel point de la boîte, même vide et sans sélection préalable, déplace le personnage.
    for (u, v) in [(0.5, 0.5), (0.1, 0.35), (0.9, 0.35), (0.5, 0.85), (0.15, 0.85), (0.5, 0.2)] {
        run(&mut h, Cmd::Deselect);
        let b = items(&h, 0)[0].bounds().unwrap();
        let p = scr(&h, kurbo::Point::new(b.x0 + b.width() * u, b.y0 + b.height() * v));
        drag(&mut h, p, p + vec2(30.0, 0.0));
        let n = items(&h, 0)[0].bounds().unwrap();
        assert!((n.x0 - b.x0 - 30.0 * unit(&h)).abs() < 1.0 && (n.width() - b.width()).abs() < 1e-6, "{u},{v} : {b:?} {n:?}");
        assert_eq!(h.state().selection, vec![items(&h, 0)[0].id]);
        run(&mut h, Cmd::Undo);
        // Déjà sélectionné : pareil.
        let p2 = scr(&h, kurbo::Point::new(b.x0 + b.width() * u, b.y0 + b.height() * v));
        click(&mut h, p2);
        drag(&mut h, p2, p2 + vec2(30.0, 0.0));
        assert!(items(&h, 0)[0].bounds().unwrap().x0 > b.x0 + 1.0, "{u},{v} sélectionné");
        run(&mut h, Cmd::Undo);
    }
    shot(&mut h, "40-saisie-preset");
    // Rectangle sans fond : l'intérieur suffit. Cmd part d'un vide pour un cadre de sélection.
    key(&mut h, Key::M);
    let (a, b) = (at(&h, 0, 0.6, 0.2), at(&h, 0, 0.9, 0.5));
    drag(&mut h, a, b);
    key(&mut h, Key::V);
    run(&mut h, Cmd::Deselect);
    let was = items(&h, 0)[1].bounds().unwrap();
    let c = at(&h, 0, 0.75, 0.35);
    drag_mod(&mut h, c, c + vec2(10.0, 10.0), Modifiers::COMMAND);
    assert_eq!(items(&h, 0)[1].bounds().unwrap(), was, "Cmd ne saisit pas un vide");
    run(&mut h, Cmd::Deselect);
    drag(&mut h, c, c + vec2(0.0, 25.0));
    assert!(items(&h, 0)[1].bounds().unwrap().y0 > was.y0 + 1.0);
    // Ligne horizontale : le milieu déplace, il n'y a pas de poignée à cet endroit.
    key(&mut h, Key::Backslash);
    let (a, b) = (at(&h, 0, 0.6, 0.9), at(&h, 0, 0.9, 0.9));
    drag(&mut h, a, b);
    key(&mut h, Key::V);
    let was = items(&h, 0)[2].bounds().unwrap();
    assert!(was.height() < 0.5, "afficher une ligne plate ne l'étire pas : {was:?}");
    let m = at(&h, 0, 0.75, 0.9);
    drag(&mut h, m + vec2(0.0, 6.0), m + vec2(0.0, -24.0));
    let now = items(&h, 0)[2].bounds().unwrap();
    assert!(now.y0 < was.y0 - 1.0 && (now.width() - was.width()).abs() < 1e-6, "{was:?} {now:?}");
    // Petit objet sélectionné : son centre déplace au lieu de redimensionner.
    key(&mut h, Key::L);
    let o = at(&h, 0, 0.5, 0.1);
    drag(&mut h, o, o + vec2(10.0, 10.0));
    key(&mut h, Key::V);
    let was = items(&h, 0)[3].bounds().unwrap();
    drag(&mut h, o + vec2(6.0, 6.0), o + vec2(30.0, 6.0));
    let now = items(&h, 0)[3].bounds().unwrap();
    assert!(now.x0 > was.x0 + 1.0 && (now.width() - was.width()).abs() < 1e-6, "{was:?} {now:?}");
    shot(&mut h, "41-saisie-formes");
    // Cliquer dans le vide désélectionne toujours, et un grand cadre laisse passer le cadre de sélection.
    let empty = at(&h, 0, 0.04, 0.96);
    click(&mut h, empty);
    assert!(h.state().selection.is_empty());
    key(&mut h, Key::M);
    let (a, b) = (at(&h, 0, 0.02, 0.02), at(&h, 0, 0.98, 0.98));
    drag(&mut h, a, b);
    key(&mut h, Key::V);
    // Sélectionné, il se déplace par l'intérieur ; un clic simple le lâche.
    let e = at(&h, 0, 0.55, 0.75);
    click(&mut h, e);
    assert!(h.state().selection.is_empty());
    drag(&mut h, e, e + vec2(8.0, 8.0));
    assert_eq!(items(&h, 0)[4].bounds().unwrap().x0.round(), (0.02f64 * 1600.0).round());
}

#[test]
fn grouper_ordre_copier_retourner() {
    let mut h = project();
    for x in [0.1, 0.3, 0.5] {
        key(&mut h, Key::M);
        let (a, b) = (at(&h, 0, x, 0.3), at(&h, 0, x + 0.1, 0.5));
        drag(&mut h, a, b);
    }
    key(&mut h, Key::V);
    let ids: Vec<u64> = items(&h, 0).iter().map(|n| n.id).collect();
    h.state_mut().selection = vec![ids[0]];
    run(&mut h, Cmd::ToFront);
    assert_eq!(items(&h, 0).iter().map(|n| n.id).collect::<Vec<_>>(), [ids[1], ids[2], ids[0]]);
    run(&mut h, Cmd::Backward);
    assert_eq!(items(&h, 0)[1].id, ids[0]);
    run(&mut h, Cmd::ToBack);
    assert_eq!(items(&h, 0)[0].id, ids[0]);
    run(&mut h, Cmd::Forward);
    run(&mut h, Cmd::ToBack);
    // Grouper les deux premiers.
    h.state_mut().selection = vec![ids[0], ids[1]];
    run(&mut h, Cmd::Group);
    assert_eq!(items(&h, 0).len(), 2);
    assert!(items(&h, 0)[0].is_group(), "le groupe garde sa place sous le troisième");
    // Cliquer un membre sélectionne le groupe ; double-cliquer, le membre.
    run(&mut h, Cmd::Deselect);
    let p = at(&h, 0, 0.1, 0.4);
    click(&mut h, p);
    assert_eq!(h.state().selection, vec![items(&h, 0)[0].id]);
    double_click(&mut h, p);
    assert_eq!(h.state().selection, vec![ids[0]]);
    // Couper, coller, coller sur place.
    h.state_mut().selection = vec![ids[2]];
    run(&mut h, Cmd::Copy);
    run(&mut h, Cmd::PasteInPlace);
    let n = items(&h, 0);
    assert_eq!(n.len(), 3);
    assert_eq!(n[1].bounds(), n[2].bounds());
    assert_ne!(n[1].id, n[2].id);
    run(&mut h, Cmd::Paste);
    assert_ne!(items(&h, 0)[1].bounds(), items(&h, 0)[3].bounds());
    run(&mut h, Cmd::Cut);
    assert_eq!(items(&h, 0).len(), 3);
    // Copier d'un plan à l'autre.
    let second = h.state().project.shots[1].id;
    h.state_mut().activate(Some(second));
    run(&mut h, Cmd::PasteInPlace);
    assert_eq!(items(&h, 1).len(), 1);
    // Retourner deux fois rend la géométrie.
    let orig = items(&h, 1)[0].clone();
    run(&mut h, Cmd::FlipH);
    run(&mut h, Cmd::FlipH);
    assert_eq!(items(&h, 1)[0].bounds(), orig.bounds());
    // Dégrouper.
    let first = h.state().project.shots[0].id;
    h.state_mut().activate(Some(first));
    h.state_mut().selection = vec![items(&h, 0)[0].id];
    run(&mut h, Cmd::Ungroup);
    assert_eq!(items(&h, 0).len(), 4);
    assert_eq!(h.state().selection, vec![ids[0], ids[1]]);
}

#[test]
fn selection_directe() {
    let mut h = project();
    key(&mut h, Key::M);
    let (a, b) = (at(&h, 0, 0.3, 0.3), at(&h, 0, 0.5, 0.6));
    drag(&mut h, a, b);
    key(&mut h, Key::A);
    let edge = at(&h, 0, 0.3, 0.45);
    click(&mut h, edge);
    // Le rectangle est tracé depuis (a) : son premier point est le coin haut gauche.
    drag(&mut h, a, a + vec2(-30.0, -20.0));
    let Kind::Path { paths, .. } = &items(&h, 0)[0].kind else { panic!() };
    let p = paths[0].anchors[0].p;
    assert!(p.x < 0.3 * 1600.0 - 50.0, "{p:?}");
    let q = h.state().test_screen(h.state().project.shots[0].id, p);
    double_click(&mut h, q);
    let Kind::Path { paths, .. } = &items(&h, 0)[0].kind else { panic!() };
    assert!(paths[0].anchors[0].hin.is_some(), "double-clic : angle → courbe");
    shot(&mut h, "08-selection-directe");
    h.state_mut().anchors = vec![(items(&h, 0)[0].id, 0, 0)];
    key(&mut h, Key::Delete);
    let Kind::Path { paths, .. } = &items(&h, 0)[0].kind else { panic!() };
    assert_eq!(paths[0].anchors.len(), 3);
}

#[test]
fn presets_glisser_rechercher_enregistrer() {
    let mut h = project();
    h.state_mut().preset_query = "femme course profil".into();
    h.run_steps(3);
    shot(&mut h, "09-recherche");
    let found = presets::search("femme course profil", None);
    assert_eq!(found.len(), 1);
    let from = {
        let n = h.get_by_label("Femme course, de profil");
        n.rect().center()
    };
    let to = at(&h, 1, 0.6, 0.5);
    drag(&mut h, from, to);
    assert_eq!(items(&h, 1).len(), 1, "déposé dans la case 2");
    let c = items(&h, 1)[0].bounds().unwrap().center();
    assert!((c.x - 960.0).abs() < 6.0 && (c.y - 450.0).abs() < 6.0, "{c:?}");
    assert_eq!(h.state().active, Some(h.state().project.shots[1].id));
    // Couleur : le trait et les cheveux suivent.
    h.state_mut().set_stroke(Some(Rgba::rgb(0x25, 0x63, 0xeb)));
    let mut inks = 0;
    items(&h, 1)[0].walk(&mut |n| {
        if let Kind::Path { style, .. } = &n.kind {
            inks += (style.stroke == Some(Rgba::INK) || style.fill == Some(Rgba::INK)) as usize;
        }
    });
    assert_eq!(inks, 0);
    // Miroir et taille.
    run(&mut h, Cmd::FlipH);
    let hd = h.state().test_handle(1.0, 1.0);
    drag(&mut h, hd, hd + vec2(20.0, 20.0));
    shot(&mut h, "10-preset");
    // Preset personnel depuis la sélection.
    run(&mut h, Cmd::SavePreset);
    if let Some(Dialog::Name { text, .. }) = h.state_mut().dialogs.last_mut() {
        *text = "Coureuse bleue".into();
    }
    h.run_steps(2);
    shot(&mut h, "11-nommer");
    key(&mut h, Key::Enter);
    let i = h.state().user_presets.iter().position(|p| p.1.name == "Coureuse bleue").expect("enregistré");
    h.state_mut().preset_query.clear();
    h.run_steps(3);
    shot(&mut h, "12-mes-presets");
    let first = h.state().project.shots[0].id;
    h.state_mut().drop_preset(&PresetRef::User(i), first, kurbo::Point::new(400.0, 400.0));
    assert_eq!(items(&h, 0).len(), 1);
}

/// Pastille du panneau Apparence (la plus à droite : la barre d'outils en a aussi).
fn well(h: &H, label: &str) -> Pos2 {
    h.get_all_by_role_and_label(egui::accesskit::Role::ColorWell, label).map(|n| n.rect().center()).max_by(|a, b| a.x.total_cmp(&b.x)).unwrap()
}

/// Champ hexadécimal de la palette ouverte.
fn hex_field(h: &H) -> Option<egui::Rect> {
    h.query_all_by_role(egui::accesskit::Role::TextInput).find(|n| n.value().is_some_and(|v| v.starts_with('#'))).map(|n| n.rect())
}

#[test]
fn apparence_d_un_preset() {
    let mut h = project();
    let find = |q: &str| presets::search(q, None)[0];
    let s = h.state().project.shots[0].id;
    h.state_mut().tab = Tab::Properties;
    h.state_mut().drop_preset(&PresetRef::Builtin(find("femme debout face")), s, kurbo::Point::new(500.0, 450.0));
    h.run_steps(3);
    let shown = |h: &H| h.state().shown_style();
    assert_eq!((shown(&h).fill, shown(&h).stroke), (Some(Rgba::WHITE), Some(Rgba::INK)), "fond blanc, trait noir");
    shot(&mut h, "30-apparence");
    // Fond de la couleur du trait, puis autre trait : les deux restent distincts.
    let pick = |h: &mut H, label: &str, hex: &str| {
        let p = well(h, label);
        click(h, p);
        let f = hex_field(h).expect("palette ouverte").center();
        click(h, f);
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.run_steps(2);
        type_text(h, hex);
        // Clic dans le vide du panneau : referme la palette sans désélectionner.
        click(h, pos2(1400.0, 98.0));
        assert_eq!((hex_field(h), h.state().selection.len()), (None, 1));
    };
    pick(&mut h, "Fond", "#161616");
    assert_eq!((shown(&h).fill, shown(&h).stroke), (Some(Rgba::INK), Some(Rgba::INK)));
    pick(&mut h, "Trait", "#2563eb");
    assert_eq!((shown(&h).fill, shown(&h).stroke), (Some(Rgba::INK), Rgba::parse("#2563eb")));
    pick(&mut h, "Fond", "#facc15");
    assert_eq!((shown(&h).fill, shown(&h).stroke), (Rgba::parse("#facc15"), Rgba::parse("#2563eb")));
    h.state_mut().set_width(16.0);
    h.run_steps(3);
    shot(&mut h, "31-apparence");
    h.state_mut().swap_paint();
    assert_eq!((shown(&h).stroke, shown(&h).fill), (Rgba::parse("#facc15"), Rgba::parse("#2563eb")));
    // Couleur personnalisée : le nuancier règle le dessin sans refermer la palette.
    let p = well(&h, "Trait");
    click(&mut h, p);
    shot(&mut h, "32-palette");
    let hue = h.get_by_label("Teinte").rect();
    click(&mut h, pos2(hue.min.x + hue.width() / 3.0, hue.center().y));
    let sv = h.get_by_label("Saturation et luminosité").rect();
    drag(&mut h, sv.center(), sv.right_top() + vec2(-1.0, 1.0));
    let c = shown(&h).stroke.unwrap().0;
    assert!(c[1] > 240 && c[0] < 30 && c[2] < 30, "vert vif : {c:?}");
    shot(&mut h, "33-personnalisee");
    assert!(hex_field(&h).is_some(), "la palette reste ouverte");
    // Le dessin lui-même : robe (fond) et cheveux (trait), plus aucune trace des couleurs d'origine sauf les mèches.
    let mut seen = Vec::new();
    items(&h, 0)[0].walk(&mut |n| {
        if let Kind::Path { style, .. } = &n.kind {
            seen.push((n.name.clone(), style.fill, style.stroke));
        }
    });
    let part = |name: &str| seen.iter().find(|p| p.0 == name).unwrap().clone();
    assert_eq!((part("Forme").1, part("Cheveux").1.unwrap().0), (Rgba::parse("#2563eb"), c));
    assert!(seen.iter().all(|p| p.1 != Some(Rgba::INK) && p.2 != Some(Rgba::INK)));
}

#[test]
fn cadre_de_fin_verrouille() {
    let mut h = project();
    let i = presets::search("cadre de fin", Some("Cadres")).into_iter().find(|i| presets::library()[*i].nodes.iter().any(|n| n.end_frame)).unwrap();
    let s = h.state().project.shots[0].id;
    h.state_mut().drop_preset(&PresetRef::Builtin(i), s, kurbo::Point::new(800.0, 450.0));
    h.run_steps(3);
    let ratio = |h: &H| {
        let b = items(h, 0)[0].obb().unwrap().rect;
        b.width() / b.height()
    };
    for (u, v) in [(1.0, 1.0), (1.0, 0.5), (0.5, 0.0), (0.0, 0.0)] {
        let p = h.state().test_handle(u, v);
        drag(&mut h, p, p + vec2(-25.0, 12.0));
        assert!((ratio(&h) - 16.0 / 9.0).abs() < 1e-6, "{u},{v} : {}", ratio(&h));
    }
    for (k, r) in Ratio::PRESETS.iter().enumerate() {
        run(&mut h, Cmd::Ratio(k));
        assert!((ratio(&h) - r.value()).abs() < 1e-6, "{}", r.label());
    }
    run(&mut h, Cmd::Ratio(0));
    shot(&mut h, "13-cadre-de-fin");
}

#[test]
fn champs_saisis_sur_la_page() {
    let mut h = project();
    let id = h.state().project.shots[0].id;
    let z = |h: &H, f: &str| h.state().test_zone(&page::Slot::Field(id, f.into())).unwrap().center();
    let p = z(&h, "action");
    click(&mut h, p);
    assert!(h.state().field_edit.is_some());
    type_text(&mut h, "Léa entre, hésite, puis s'assoit.");
    shot(&mut h, "14-champ");
    key(&mut h, Key::Tab);
    type_text(&mut h, "« Ça va ? »");
    key(&mut h, Key::Enter);
    assert!(h.state().field_edit.is_none());
    let s = &h.state().project.shots[0];
    assert_eq!(s.value("action"), "Léa entre, hésite, puis s'assoit.");
    assert_eq!(s.value("texte"), "« Ça va ? »");
    // Liste : suggestion au clic, puis saisie libre.
    let p = z(&h, "valeur");
    click(&mut h, p);
    shot(&mut h, "15-suggestions");
    let opt = h.get_by_label("Gros plan").rect().center();
    click(&mut h, opt);
    assert_eq!(h.state().project.shots[0].value("valeur"), "Gros plan");
    let p = z(&h, "focale");
    click(&mut h, p);
    type_text(&mut h, "40 mm anamorphique");
    key(&mut h, Key::Enter);
    assert_eq!(h.state().project.shots[0].value("focale"), "40 mm anamorphique");
    // Durée et numéro.
    let d = h.state().test_zone(&page::Slot::Duration(id)).unwrap().center();
    click(&mut h, d);
    type_text(&mut h, "2,5");
    key(&mut h, Key::Enter);
    let n = h.state().test_zone(&page::Slot::Num(id)).unwrap().left_center() + vec2(4.0, 0.0);
    click(&mut h, n);
    type_text(&mut h, "1A");
    key(&mut h, Key::Enter);
    let t = h.state().test_zone(&page::Slot::Title).unwrap().left_center() + vec2(10.0, 0.0);
    click(&mut h, t);
    type_text(&mut h, "Forêt d'été");
    key(&mut h, Key::Enter);
    let pr = &h.state().project;
    assert_eq!((pr.shot_number(0).as_str(), pr.shot_number(1).as_str()), ("1A", "2"));
    assert_eq!(pr.total_seconds(), 2.5);
    assert_eq!(pr.title, "Forêt d'été");
    h.run_steps(3);
    shot(&mut h, "16-champs-remplis");
    // Une frappe = une seule étape d'annulation.
    run(&mut h, Cmd::Undo);
    assert_eq!(h.state().project.title, "");
    assert_eq!(h.state().project.shot_number(0), "1A");
}

#[test]
fn plans_ajouter_dupliquer_reordonner() {
    let mut h = project();
    let ids: Vec<u64> = h.state().project.shots.iter().map(|s| s.id).collect();
    // Glisser la vignette du plan 1 sous celle du plan 2.
    let a = h.get_by_label("Vignette plan 1").rect().center();
    let b = h.get_by_label("Vignette plan 2").rect();
    drag(&mut h, a, pos2(b.center().x, b.max.y - 4.0));
    let now: Vec<u64> = h.state().project.shots.iter().map(|s| s.id).collect();
    assert_eq!(now, [ids[1], ids[0]]);
    // Et par la poignée, sur la page : le premier plan passe après le second.
    let r0 = h.state().test_screen(now[0], kurbo::Point::ZERO);
    let layout = h.state().layout.clone();
    let grip = r0 - vec2((layout.frame.x0 as f32) * h.state().zoom + 9.0, (layout.frame.y0 as f32) * h.state().zoom - 8.0);
    let target = at(&h, 1, 0.5, 0.9);
    drag(&mut h, grip, target);
    let now: Vec<u64> = h.state().project.shots.iter().map(|s| s.id).collect();
    assert_eq!(now, ids);
    run(&mut h, Cmd::AddShot);
    run(&mut h, Cmd::DuplicateShot);
    assert_eq!(h.state().project.shots.len(), 4);
    run(&mut h, Cmd::ShotUp);
    run(&mut h, Cmd::DeleteShot);
    assert_eq!(h.state().project.shots.len(), 3);
    assert_eq!(h.state().project.page_count(), 2);
    for _ in 0..5 {
        run(&mut h, Cmd::DeleteShot);
    }
    assert_eq!(h.state().project.shots.len(), 1, "il reste toujours un plan");
    // L'emplacement libre de la page ajoute un plan.
    let s = h.state().project.shots[0].id;
    let cell = h.state().layout.cells.clone();
    let dy = (cell[1].y0 - cell[0].y0) as f32 * h.state().zoom;
    let p = h.state().test_screen(s, kurbo::Point::new(800.0, 450.0)) + vec2(0.0, dy);
    click(&mut h, p);
    assert_eq!(h.state().project.shots.len(), 2);
}

#[test]
fn champs_personnalises() {
    let mut h = project();
    h.state_mut().tab = Tab::Fields;
    h.run_steps(3);
    let eye = h.get_by_label("Masquer Voix off").rect().center();
    click(&mut h, eye);
    assert!(!h.state().project.setup.fields[2].visible);
    let id = h.state().project.shots[0].id;
    assert!(h.state().test_zone(&page::Slot::Field(id, "voix".into())).is_none());
    let open = h.get_by_label("Options de Texte").rect().center();
    click(&mut h, open);
    shot(&mut h, "17-champs");
    // Réordonner : Action sous Texte, par sa poignée.
    let row = |h: &H, l: &str| h.get_by_label(l).rect();
    let a = row(&h, "Masquer Action");
    let b = row(&h, "Masquer Texte");
    drag(&mut h, pos2(a.min.x - 12.0, a.center().y), pos2(b.min.x - 4.0, b.max.y - 2.0));
    let ids: Vec<&str> = h.state().project.setup.fields.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(&ids[..2], ["texte", "action"]);
    // Ajouter puis renommer.
    let add = h.get_all_by_label("+ Ajouter un champ").next().unwrap().rect().center();
    click(&mut h, add);
    let f = h.state().project.setup.fields.last().unwrap().clone();
    assert_eq!((f.label.as_str(), f.place, f.kind), ("Nouveau champ", Place::Below, FieldKind::Text));
    h.state_mut().mutate("", |p| p.setup.fields.last_mut().unwrap().label = "Lumière".into());
    h.run_steps(3);
    assert!(h.state().test_zone(&page::Slot::Field(id, f.id.clone())).is_some());
    shot(&mut h, "18-champ-ajoute");
    // Modèle : enregistrer, changer, réappliquer.
    let setup = h.state().project.setup.clone();
    h.state_mut().save_template("Mon modèle d'été".into());
    run(&mut h, Cmd::Template(1));
    assert_ne!(h.state().project.setup, setup);
    let i = h.state().templates.iter().position(|t| t.name == "Mon modèle d'été").unwrap();
    run(&mut h, Cmd::Template(i));
    assert_eq!(h.state().project.setup, setup);
    h.state_mut().tab = Tab::Page;
    h.run_steps(3);
    shot(&mut h, "19-page");
}

fn test_png(w: u32, h: u32) -> Vec<u8> {
    let mut p = resvg::tiny_skia::Pixmap::new(w, h).unwrap();
    for (i, px) in p.pixels_mut().iter_mut().enumerate() {
        let (x, y) = (i as u32 % w, i as u32 / w);
        *px = resvg::tiny_skia::ColorU8::from_rgba((x * 255 / w) as u8, (y * 255 / h) as u8, 120, 255).premultiply();
    }
    p.encode_png().unwrap()
}

#[test]
fn image_importer_recadrer() {
    let mut h = project();
    let f = home().join("photo été.png");
    std::fs::write(&f, test_png(800, 800)).unwrap();
    h.state_mut().import_image_path(&f, None);
    h.run_steps(3);
    let img = |h: &H| match &items(h, 0)[0].kind {
        Kind::Image(i) => i.clone(),
        _ => panic!(),
    };
    let b = items(&h, 0)[0].bounds().unwrap();
    assert!((b.width() - 1600.0).abs() < 1e-6 && (b.height() - 900.0).abs() < 1e-6, "remplit la case : {b:?}");
    run(&mut h, Cmd::Crop);
    assert!(h.state().crop.is_some());
    let p = h.state().test_handle(1.0, 0.5);
    drag(&mut h, p, p + vec2(-80.0, 0.0));
    let b2 = items(&h, 0)[0].bounds().unwrap();
    assert!(b2.width() < 1400.0 && (b2.x0 - b.x0).abs() < 1e-6, "{b2:?}");
    // Glisser dans l'image la fait coulisser sous le cadre.
    let before = img(&h);
    let c = h.state().test_handle(0.5, 0.5);
    drag(&mut h, c, c + vec2(0.0, 25.0));
    let after = img(&h);
    assert!(after.crop.y0 < before.crop.y0 - 5.0);
    let b3 = items(&h, 0)[0].bounds().unwrap();
    assert!((b3.y0 - b2.y0).abs() < 1e-6 && (b3.height() - b2.height()).abs() < 1e-6, "le cadre ne bouge pas");
    shot(&mut h, "20-recadrage");
    key(&mut h, Key::Enter);
    assert!(h.state().crop.is_none());
    run(&mut h, Cmd::FitFrame);
    let b = items(&h, 0)[0].bounds().unwrap();
    assert!((b.height() - 900.0).abs() < 1e-6 && (b.width() - 900.0).abs() < 1e-6);
}

#[test]
fn enregistrer_rouvrir_autosave_recuperation() {
    let mut h = project();
    key(&mut h, Key::M);
    let (a, b) = (at(&h, 0, 0.3, 0.3), at(&h, 0, 0.5, 0.6));
    drag(&mut h, a, b);
    let f = home().join("img.png");
    std::fs::write(&f, test_png(64, 48)).unwrap();
    h.state_mut().import_image_path(&f, None);
    h.state_mut().set_slot(&page::Slot::Title, "Œuvre n° 1".into());
    let path = home().join("essai.storycraft");
    assert!(h.state_mut().save_to(&path));
    assert!(!h.state().dirty);
    let saved = h.state().project.clone();
    // Sauvegarde automatique dans le fichier.
    h.state_mut().set_slot(&page::Slot::Title, "Œuvre n° 2".into());
    h.state_mut().autosave();
    assert!(!h.state().dirty);
    assert_eq!(store::load(&path).unwrap().0.title, "Œuvre n° 2");
    run(&mut h, Cmd::Undo);
    assert!(h.state().dirty, "annuler après une sauvegarde rend le projet modifié");
    assert_eq!(h.state().project, saved);
    h.state_mut().save();
    // Rouvrir dans une autre instance.
    let mut g = harness();
    g.state_mut().open_path(&path);
    g.run_steps(3);
    assert_eq!(g.state().project, saved);
    assert_eq!(g.state().assets.0.len(), 1);
    assert_eq!(g.state().settings.recent[0], path);
    // Projet sans nom : copie de récupération.
    let mut n = project();
    n.state_mut().set_slot(&page::Slot::Title, "Perdu".into());
    n.state_mut().autosave();
    let rec = store::recoveries();
    let r = rec.iter().find(|r| store::load(r).is_ok_and(|p| p.0.title == "Perdu")).expect("récupération écrite").clone();
    let mut m = harness();
    m.state_mut().open_path(&r);
    m.run_steps(2);
    assert_eq!(m.state().project.title, "Perdu");
    assert!(m.state().dirty && m.state().path.is_none());
    // Quitter sans enregistrer : la question est posée.
    run(&mut m, Cmd::Close);
    assert!(matches!(m.state().dialogs.last(), Some(Dialog::Unsaved(After::Home))));
    shot(&mut m, "21-enregistrer");
    key(&mut m, Key::Escape);
    assert!(m.state().open);
}

#[test]
fn export_et_json_refuse() {
    let mut h = project();
    let pdf = home().join("out.pdf");
    assert!(h.state_mut().export_pdf_to(&pdf, ""));
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
    // L'import JSON n'existe plus : un tel fichier ne remplace pas le projet ouvert.
    let f = home().join("proto.json");
    std::fs::write(&f, r#"{"title":"Prototype","shots":[{"num":"1"}]}"#).unwrap();
    h.state_mut().open_path(&f);
    h.run_steps(3);
    assert!(matches!(h.state().dialogs.last(), Some(Dialog::Message { .. })));
    assert_ne!(h.state().project.title, "Prototype");
}

#[test]
fn toutes_les_mises_en_page_s_affichent() {
    let mut h = project();
    for o in [Orientation::Portrait, Orientation::Landscape] {
        run(&mut h, Cmd::Orientation(o));
        for n in PER_PAGE {
            run(&mut h, Cmd::PerPage(n));
            for k in [0, 1, 5] {
                run(&mut h, Cmd::Ratio(k));
                assert_eq!(h.state().layout.dropped, (0, 0));
            }
        }
    }
    run(&mut h, Cmd::Ratio(0));
    run(&mut h, Cmd::PerPage(6));
    shot(&mut h, "23-paysage-6");
    h.state_mut().lower = LowerTab::Layers;
    h.state_mut().tab = Tab::Shot;
    h.run_steps(3);
    shot(&mut h, "24-plan-calques");
    run(&mut h, Cmd::Shortcuts);
    shot(&mut h, "25-raccourcis");
    key(&mut h, Key::Escape);
    run(&mut h, Cmd::About);
    shot(&mut h, "26-apropos");
}

/// Les pages affichées ont les proportions et les cases de la mise en page courante.
fn pages_a_jour(h: &H, what: &str) {
    let pages = h.state().test_pages();
    assert!(!pages.is_empty(), "{what}");
    for (tex, rect, fresh, _) in pages {
        assert!((tex - rect).abs() < 0.01, "{what} : image {tex}, cadre {rect}");
        assert!(fresh, "{what} : page périmée");
    }
}

/// Réglages changés à la souris : la commande part pendant l'image en cours, pas entre deux images.
#[test]
fn boutons_de_mise_en_page() {
    let mut h = project();
    for (tip, name) in [("Page paysage", "27-bouton-paysage"), ("Page portrait", "28-bouton-portrait"), ("Page paysage", "")] {
        let p = h.get_by_label(tip).rect().center();
        click(&mut h, p);
        pages_a_jour(&h, tip);
        assert!(h.state().test_pages()[0].3, "{tip} : page mal cadrée");
        if !name.is_empty() {
            shot(&mut h, name);
        }
    }
    // Annuler et rétablir.
    for k in [Modifiers::COMMAND, Modifiers::COMMAND | Modifiers::SHIFT] {
        h.key_press_modifiers(k, Key::Z);
        h.run_steps(4);
        assert!(h.state().test_pages().iter().all(|p| (p.0 - p.1).abs() < 0.01));
    }
}

#[test]
fn nombre_de_cases_a_la_souris() {
    let mut h = project();
    run(&mut h, Cmd::PerPage(1));
    run(&mut h, Cmd::ZoomFit);
    // De 1 à 4 cases avec deux plans : plus de plans par page que de cases dans l'ancienne mise en page.
    for (from, to) in [("1 case", "4 cases"), ("4 cases", "1 case")] {
        let p = h.get_all_by_value(from).next().unwrap().rect().center();
        click(&mut h, p);
        let p = h.get_all_by_label(to).next().unwrap().rect().center();
        click(&mut h, p);
        assert_eq!(h.state().project.setup.per_page.to_string(), to[..1]);
        pages_a_jour(&h, to);
    }
}

#[test]
fn raccourcis_clavier() {
    let mut h = project();
    key(&mut h, Key::M);
    let (a, b) = (at(&h, 0, 0.3, 0.3), at(&h, 0, 0.5, 0.6));
    drag(&mut h, a, b);
    h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    h.run_steps(3);
    assert_eq!(items(&h, 0).len(), 2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    assert_eq!(items(&h, 0).len(), 1);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    h.run_steps(3);
    assert_eq!(items(&h, 0).len(), 2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(3);
    assert_eq!(h.state().selection.len(), 2);
    h.event(Event::Copy);
    h.run_steps(2);
    h.event(Event::Paste(String::new()));
    h.run_steps(2);
    assert_eq!(items(&h, 0).len(), 4);
    h.key_press_modifiers(Modifiers::COMMAND, Key::G);
    h.run_steps(3);
    assert_eq!(items(&h, 0).len(), 3);
    let z = h.state().zoom;
    h.key_press_modifiers(Modifiers::COMMAND, Key::Plus);
    h.run_steps(3);
    assert!(h.state().zoom > z);
    // Les lettres tapées dans un champ ne changent pas d'outil.
    key(&mut h, Key::V);
    run(&mut h, Cmd::ZoomFit);
    let id = h.state().project.shots[0].id;
    let p = h.state().test_zone(&page::Slot::Field(id, "action".into())).unwrap().center();
    click(&mut h, p);
    h.key_press(Key::P);
    type_text(&mut h, "p");
    assert_eq!(h.state().tool, Tool::Select);
    assert_eq!(h.state().project.shots[0].value("action"), "p");
    h.key_press(Key::Backspace);
    h.run_steps(3);
    assert_eq!(items(&h, 0).len(), 3, "Retour arrière dans un champ ne supprime pas d'objet");
}

// --- Agents IA -----------------------------------------------------------------------------------

fn agent(h: &mut H, tool: &str, args: serde_json::Value) -> Result<serde_json::Value, String> {
    let r = h.state_mut().agent_call(tool, &args);
    h.run_steps(4);
    r.map(|c| match &c[0] {
        storycraft_mcp::Content::Json(v) => v.clone(),
        storycraft_mcp::Content::Png(b) => b.len().into(),
    })
}

#[test]
fn agent_pilote_l_app() {
    use serde_json::json;
    let mut h = harness();
    assert_eq!(agent(&mut h, "get_project", json!({})).unwrap()["open"], false);
    agent(&mut h, "new_project", json!({"title": "Agent", "per_page": 4})).unwrap();
    assert!(h.state().open && h.state().dirty);
    let r = agent(&mut h, "add_shots", json!({"shots": [{"duration": "3", "values": {"action": "Léa entre"}}, {}, {}]})).unwrap();
    let id = r["shots"][0]["shot_id"].as_u64().unwrap();
    agent(&mut h, "draw", json!({"shot_id": id, "items": [
        {"type": "rect", "x": 0, "y": 600, "w": 1600, "h": 300, "fill": "#e4e4e4"},
        {"type": "preset", "preset": "Homme debout, de face", "x": 500, "y": 460},
        {"type": "text", "text": "CAFÉ", "x": 1000, "y": 200, "size": 120},
    ]})).unwrap();
    assert_eq!(items(&h, 0).len(), 3);
    shot(&mut h, "agent");

    // Les modifications de l'agent s'annulent une à une, jamais celles de l'utilisateur.
    agent(&mut h, "undo", json!({})).unwrap();
    assert!(items(&h, 0).is_empty());
    run(&mut h, Cmd::Redo);
    assert_eq!(items(&h, 0).len(), 3);
    assert!(agent(&mut h, "undo", json!({})).is_err());
    agent(&mut h, "update_shots", json!({"shots": [{"shot_id": id, "duration": "5"}]})).unwrap();
    run(&mut h, Cmd::AddShot);
    assert!(agent(&mut h, "undo", json!({})).is_err());
    run(&mut h, Cmd::Undo);
    run(&mut h, Cmd::Undo);
    assert_eq!(h.state().project.shots[0].duree, "3");

    // Un champ ouvert que l'agent change se referme, un champ d'un autre plan reste ouvert.
    h.state_mut().field_edit = Some(FieldEdit { slot: page_slot(id), text: "Léa entre".into(), focus: true, popup: false });
    agent(&mut h, "update_shots", json!({"shots": [{"shot_id": id, "duration": "6"}]})).unwrap();
    assert!(h.state().field_edit.is_some());
    agent(&mut h, "update_shots", json!({"shots": [{"shot_id": id, "values": {"action": "Léa sort"}}]})).unwrap();
    assert!(h.state().field_edit.is_none());

    // Supprimer le plan actif, la sélection et le tracé en cours ne laisse rien en suspens.
    h.state_mut().activate(Some(id));
    run(&mut h, Cmd::SelectAll);
    h.state_mut().pen = Some(PenState { shot: id, anchors: vec![Anchor::corner(0.0, 0.0), Anchor::corner(9.0, 9.0)] });
    agent(&mut h, "delete_shots", json!({"shot_ids": [id]})).unwrap();
    assert!(h.state().pen.is_none() && h.state().selection.is_empty());
    assert!(h.state().active.is_some_and(|a| a != id));

    // Un travail jamais enregistré n'est pas remplacé.
    assert!(agent(&mut h, "new_project", json!({})).unwrap_err().contains("enregistr"));
    let file = home().join("agent.storycraft");
    agent(&mut h, "save_project", json!({"path": file})).unwrap();
    assert!(!h.state().dirty && h.state().path.as_ref() == Some(&file));
    h.state_mut().settings.autosave = false;
    agent(&mut h, "set_layout", json!({"title": "Autre"})).unwrap();
    assert!(agent(&mut h, "new_project", json!({})).is_err(), "sans enregistrement automatique, l'utilisateur décide");
    h.state_mut().settings.autosave = true;
    agent(&mut h, "new_project", json!({})).unwrap();
    assert_eq!(agent(&mut h, "open_project", json!({"path": file})).unwrap()["title"], "Autre");
}

fn page_slot(id: u64) -> storycraft_core::page::Slot {
    storycraft_core::page::Slot::Field(id, "action".into())
}

#[test]
fn fenetre_agents() {
    use crate::agents::Row;
    let mut h = harness();
    let d = home().join("faux-home");
    std::fs::create_dir_all(d.join(".codex")).unwrap();
    std::fs::write(d.join(".claude.json"), "{\"a\": 1}").unwrap();
    let rows: Vec<Row> = storycraft_mcp::connect::agents_in(&d, &d.join("conf"))
        .into_iter()
        .filter(|a| a.detected())
        .map(|agent| Row { agent, was: false, on: true })
        .collect();
    h.state_mut().dialogs.push(Dialog::Agents(rows));
    h.run_steps(4);
    shot(&mut h, "agents");
    h.get_by_label("Codex").click();
    h.run_steps(3);
    h.get_by_label("Connecter").click();
    h.run_steps(4);
    let on: Vec<bool> = storycraft_mcp::connect::agents_in(&d, &d.join("conf")).iter().filter(|a| a.detected()).map(|a| a.command().is_some()).collect();
    assert_eq!(on, [true, false], "Claude Code connecté, Codex décoché");
    assert!(std::fs::read_to_string(d.join(".claude.json")).unwrap().contains("\"a\": 1"));
    shot(&mut h, "agents-connectes");
}

// --- V0.2 ----------------------------------------------------------------------------------------

fn numbers(h: &H) -> String {
    let p = &h.state().project;
    (0..p.shots.len()).map(|i| p.shot_number(i)).collect::<Vec<_>>().join(" ")
}

#[test]
fn nouveau_projet_regle() {
    let mut h = harness();
    run(&mut h, Cmd::New);
    let t = h.get_by_label("Modèle 6 cases 16:9, page\u{a0}paysage").rect().center();
    click(&mut h, t);
    let p = h.get_by_label("4 cases").rect().center();
    click(&mut h, p);
    if let Some(Dialog::NewProject(d)) = h.state_mut().dialogs.last_mut() {
        assert_eq!((d.setup.per_page, d.setup.orientation), (4, Orientation::Landscape));
        d.title = "Nuit d'été".into();
        d.shots = 10;
        d.naming = Some("Pub TV".into());
    }
    h.run_steps(3);
    shot(&mut h, "50-nouveau");
    // Entrée enregistre le modèle sans fermer la fenêtre.
    key(&mut h, Key::Enter);
    assert!(h.state().user_templates.iter().any(|t| t.1.name == "Pub TV"));
    assert!(matches!(h.state().dialogs.last(), Some(Dialog::NewProject(_))));
    shot(&mut h, "51-nouveau-modele");
    key(&mut h, Key::Enter);
    let p = &h.state().project;
    assert_eq!((p.title.as_str(), p.shots.len(), p.page_count()), ("Nuit d'été", 10, 3));
    assert!(h.state().dirty, "un titre saisi ne se perd pas");
    // Petite fenêtre : les boutons restent visibles.
    h.state_mut().dirty = false;
    h.set_size(vec2(960.0, 600.0));
    run(&mut h, Cmd::New);
    shot(&mut h, "52-nouveau-petit");
    let b = h.get_by_label("Créer").rect();
    assert!(b.max.x < 960.0 && b.max.y < 600.0, "{b:?}");
}

#[test]
fn interface_en_anglais() {
    let mut h = project();
    h.state_mut().set_ui_lang(Some(Lang::EN));
    h.run_steps(3);
    assert_eq!(h.state().menu_state().lang, Lang::EN);
    assert_eq!(h.state().project.lang, Lang::FR, "le projet garde sa langue");
    assert!(h.state().templates[0].name.starts_with("2 frames"));
    h.state_mut().preset_query = "woman running side".into();
    h.run_steps(3);
    shot(&mut h, "53-anglais");
    let from = h.get_by_label("Woman running, side view").rect().center();
    let to = at(&h, 0, 0.5, 0.5);
    drag(&mut h, from, to);
    assert_eq!(items(&h, 0)[0].name, "Woman running, side view");
    // Le projet en anglais : pages et champs, en une étape d'annulation.
    h.state_mut().tab = Tab::Page;
    h.state_mut().mutate("", |p| p.set_lang(Lang::EN));
    h.run_steps(3);
    assert_eq!(h.state().project.setup.fields[6].label, "Shot size");
    shot(&mut h, "54-projet-anglais");
    run(&mut h, Cmd::Undo);
    assert_eq!(h.state().project.lang, Lang::FR);
    // Chaque écran, sans texte oublié.
    for (c, name) in [(Cmd::Settings, "55-settings"), (Cmd::Agents, "56-agents-en"), (Cmd::New, "57-new"), (Cmd::Export, "58-export"), (Cmd::Shortcuts, "59-shortcuts"), (Cmd::About, "60-about")] {
        run(&mut h, c);
        shot(&mut h, name);
        key(&mut h, Key::Escape);
    }
    for t in [Tab::Properties, Tab::Shot, Tab::Page, Tab::Fields] {
        h.state_mut().tab = t;
        h.run_steps(3);
        shot(&mut h, &format!("61-{t:?}"));
    }
    run(&mut h, Cmd::Close);
    h.state_mut().dialogs.clear();
    h.state_mut().open = false;
    h.run_steps(3);
    shot(&mut h, "62-home");
    h.state_mut().set_ui_lang(None);
}

#[test]
fn parametres() {
    let mut h = harness();
    h.state_mut().settings = store::Settings { recent: Vec::new(), snap: true, ..Default::default() };
    run(&mut h, Cmd::Settings);
    shot(&mut h, "63-parametres");
    let p = h.get_by_label("Magnétisme : bords, centres et objets").rect().center();
    click(&mut h, p);
    assert!(!h.state().settings.snap);
    let p = h.get_by_label("Valeurs par défaut").rect().center();
    click(&mut h, p);
    let p = h.get_by_label("Focale").rect().center();
    click(&mut h, p);
    shot(&mut h, "64-parametres-defaut");
    let (id, text) = h.state().settings_field.clone().unwrap();
    assert_eq!((id.as_str(), text.lines().count()), ("focale", 6));
    h.state_mut().settings.suggestions.entry("fr".into()).or_default().insert("focale".into(), vec!["18 mm".into(), "anamorphique".into()]);
    h.state_mut().settings.template = "9-16:9-landscape".into();
    let p = h.get_by_label("Agents IA (MCP)").rect().center();
    click(&mut h, p);
    h.state_mut().agent_rows.clear();
    h.run_steps(2);
    shot(&mut h, "65-parametres-agents");
    key(&mut h, Key::Escape);
    assert!(h.state().dialogs.is_empty());
    run(&mut h, Cmd::New);
    key(&mut h, Key::Enter);
    let s = &h.state().project.setup;
    assert_eq!((s.per_page, s.fields.iter().find(|f| f.id == "focale").unwrap().options.len()), (9, 2));
    // Le bouton de l'accueil et celui de la barre ouvrent la même fenêtre.
    let b = h.get_by_label("Paramètres…").rect().center();
    click(&mut h, b);
    assert!(matches!(h.state().dialogs.last(), Some(Dialog::Settings(_))));
}

#[test]
fn plusieurs_plans_et_sequences() {
    let mut h = project();
    for _ in 0..4 {
        run(&mut h, Cmd::AddShot);
    }
    run(&mut h, Cmd::PerPage(4));
    let ids: Vec<u64> = h.state().project.shots.iter().map(|s| s.id).collect();
    let tile = |h: &H, n: &str| h.get_by_label(&format!("Vignette plan {n}")).rect().center();
    // Clic, puis Maj+clic : une plage.
    let a = tile(&h, "1");
    click(&mut h, a);
    h.state_mut().click_shot(2, Modifiers::SHIFT);
    h.run_steps(2);
    assert_eq!(h.state().selected_shots(), ids[..3]);
    // Cmd retire puis ajoute.
    h.state_mut().click_shot(1, Modifiers::COMMAND);
    assert_eq!(h.state().selected_shots(), [ids[0], ids[2]]);
    h.state_mut().click_shot(1, Modifiers::COMMAND);
    h.state_mut().tab = Tab::Shot;
    h.run_steps(3);
    shot(&mut h, "66-plusieurs-plans");
    // Un champ changé l'est partout, en une étape.
    let q = h.get_all_by_role(egui::accesskit::Role::MultilineTextInput).next().unwrap().rect().center();
    click(&mut h, q);
    type_text(&mut h, "Pluie");
    assert!(h.state().project.shots[..3].iter().all(|s| s.value("action") == "Pluie") && h.state().project.shots[3].value("action").is_empty());
    run(&mut h, Cmd::Undo);
    assert!(h.state().project.shots[0].value("action").is_empty());
    // Séquence nommée.
    h.state_mut().project.shots[0].duree = "4".into();
    run(&mut h, Cmd::NewSequence);
    if let Some(Dialog::Name { text, .. }) = h.state_mut().dialogs.last_mut() {
        *text = "Cuisine".into();
    }
    key(&mut h, Key::Enter);
    assert_eq!(numbers(&h), "1A 1B 1C 1 2 3");
    h.state_mut().activate(Some(ids[4]));
    run(&mut h, Cmd::NewSequence);
    key(&mut h, Key::Enter);
    assert_eq!(numbers(&h), "1A 1B 1C 1 2A 2", "une séquence sans nom est permise");
    h.run_steps(3);
    shot(&mut h, "67-sequences");
    // Glisser l'en-tête déplace toute la séquence.
    let head = h.get_by_label("Séquence 1 : Cuisine").rect().center();
    let last = h.get_by_label("Vignette plan 2").rect();
    drag(&mut h, head, pos2(last.center().x, last.max.y - 3.0));
    assert_eq!(numbers(&h), "1 1A 2 2A 2B 2C");
    assert_eq!(h.state().project.sequences[1].name, "Cuisine");
    run(&mut h, Cmd::Undo);
    // Glisser un plan dans une séquence l'y ajoute.
    let from = tile(&h, "2");
    let into = h.get_by_label("Vignette plan 1A").rect();
    drag(&mut h, from, pos2(into.center().x, into.max.y - 3.0));
    assert_eq!(numbers(&h), "1A 1B 1C 1D 1 2A");
    run(&mut h, Cmd::Undo);
    // Supprimer, dupliquer et décaler à plusieurs.
    h.state_mut().activate(Some(ids[0]));
    h.state_mut().click_shot(1, Modifiers::SHIFT);
    run(&mut h, Cmd::DuplicateShot);
    assert_eq!((numbers(&h).as_str(), h.state().selected_shots().len()), ("1A 1B 1C 1D 1E 1 2A 2", 2));
    run(&mut h, Cmd::DeleteShot);
    assert_eq!(numbers(&h), "1A 1B 1C 1 2A 2");
    h.state_mut().activate(Some(ids[0]));
    h.state_mut().click_shot(1, Modifiers::SHIFT);
    run(&mut h, Cmd::ShotDown);
    assert_eq!(h.state().project.shots.iter().take(3).map(|s| s.id).collect::<Vec<_>>(), [ids[2], ids[0], ids[1]]);
    run(&mut h, Cmd::ShotUp);
    run(&mut h, Cmd::ShotUp);
    assert_eq!(h.state().project.shots[0].id, ids[0]);
    // La page suit : numéro et séquence du premier plan.
    let t = page::sequence_head(&h.state().project, 0).unwrap();
    assert_eq!(t, "Séquence 1 : Cuisine · 4 s");
    run(&mut h, Cmd::DissolveSequence);
    assert_eq!(h.state().project.sequences.len(), 1);
    run(&mut h, Cmd::SelectAllShots);
    run(&mut h, Cmd::DeleteShot);
    assert_eq!(h.state().project.shots.len(), 1);
}

#[test]
fn magnetisme_aligner_repartir() {
    let mut h = project();
    h.state_mut().settings.snap = true;
    key(&mut h, Key::M);
    let (a, b) = (at(&h, 0, 0.1, 0.1), at(&h, 0, 0.3, 0.4));
    drag(&mut h, a, b);
    let first = items(&h, 0)[0].bounds().unwrap();
    // Tracer près du bord droit du premier s'y accroche.
    let (a, b) = (at(&h, 0, 0.302, 0.6), at(&h, 0, 0.498, 0.8));
    drag(&mut h, a, b);
    let second = items(&h, 0)[1].bounds().unwrap();
    assert!((second.x0 - first.x1).abs() < 1e-6 && (second.x1 - 800.0).abs() < 1e-6, "bord puis centre de la case : {second:?}");
    // Déplacer : accroché au bord gauche du premier, repères visibles pendant le geste.
    key(&mut h, Key::V);
    let grab = at(&h, 0, 0.4, 0.7);
    let target = grab + (at(&h, 0, 0.103, 0.7) - at(&h, 0, 0.3, 0.7));
    h.event(Event::PointerMoved(grab));
    h.step();
    button(&mut h, grab, true, Modifiers::NONE);
    for i in 1..=6 {
        h.event(Event::PointerMoved(grab + (target - grab) * (i as f32 / 6.0)));
        h.step();
    }
    let now = items(&h, 0)[1].bounds().unwrap();
    assert!((now.x0 - first.x0).abs() < 1e-2, "{first:?} {now:?} {:?}", h.state().guides);
    assert!(!h.state().guides.is_empty());
    shot(&mut h, "68-magnetisme");
    button(&mut h, target, false, Modifiers::NONE);
    h.run_steps(2);
    assert!(h.state().guides.is_empty());
    // Cmd pendant le geste suspend l'accroche ; réglage coupé aussi.
    run(&mut h, Cmd::ToggleSnap);
    let was = items(&h, 0)[1].bounds().unwrap();
    let c = h.state().test_handle(0.5, 0.5);
    drag(&mut h, c, c + vec2(2.0, 0.0) + vec2(3.0, 0.0));
    assert!((items(&h, 0)[1].bounds().unwrap().x0 - was.x0).abs() > 1.0);
    // Aligner et répartir trois objets.
    key(&mut h, Key::M);
    let (a, b) = (at(&h, 0, 0.8, 0.15), at(&h, 0, 0.95, 0.3));
    drag(&mut h, a, b);
    key(&mut h, Key::V);
    run(&mut h, Cmd::SelectAll);
    h.run_steps(2);
    h.state_mut().tab = Tab::Properties;
    h.run_steps(2);
    shot(&mut h, "69-aligner");
    run(&mut h, Cmd::Align(None, Some(0.0)));
    let tops: Vec<f64> = items(&h, 0).iter().map(|n| n.bounds().unwrap().y0).collect();
    assert!(tops.iter().all(|t| (t - tops[0]).abs() < 1e-6) && (tops[0] - first.y0).abs() < 1e-6, "{tops:?}");
    let b = h.get_by_label("Répartir horizontalement").rect().center();
    click(&mut h, b);
    let mut x: Vec<kurbo::Rect> = items(&h, 0).iter().map(|n| n.bounds().unwrap()).collect();
    x.sort_by(|a, b| a.center().x.total_cmp(&b.center().x));
    assert!(((x[1].x0 - x[0].x1) - (x[2].x0 - x[1].x1)).abs() < 1e-6, "{x:?}");
    // Dans la case : d'un bloc, les écarts ne changent pas.
    h.state_mut().align_frame = true;
    run(&mut h, Cmd::Align(Some(0.5), None));
    let y: Vec<kurbo::Rect> = items(&h, 0).iter().map(|n| n.bounds().unwrap()).collect();
    let all = y.iter().copied().reduce(|a, b| a.union(b)).unwrap();
    assert!((all.center().x - 800.0).abs() < 1e-6);
    run(&mut h, Cmd::Undo);
    run(&mut h, Cmd::Undo);
    run(&mut h, Cmd::Undo);
    assert_eq!(items(&h, 0)[0].bounds().unwrap(), first);
}

#[test]
fn exports() {
    let mut h = project();
    for _ in 0..3 {
        run(&mut h, Cmd::AddShot);
    }
    h.state_mut().set_slot(&page::Slot::Title, "Film".into());
    run(&mut h, Cmd::Export);
    h.run_steps(2);
    shot(&mut h, "70-export");
    if let Some(Dialog::Export(a)) = h.state_mut().dialogs.last_mut() {
        a.pages = "7".into();
    }
    h.run_steps(2);
    key(&mut h, Key::Enter);
    assert!(matches!(h.state().dialogs.last(), Some(Dialog::Export(_))), "pages impossibles : rien ne part");
    for (l, name) in [("PNG", "71-export-png"), ("CSV", "72-export-csv")] {
        let b = h.get_by_label(l).rect().center();
        click(&mut h, b);
        shot(&mut h, name);
    }
    key(&mut h, Key::Escape);
    let d = home().join("images");
    let args = ExportArgs { format: Format::Image(export::ImageKind::Png), pages: String::new(), selected: false, width: 320, sep: ';' };
    assert!(h.state_mut().export_images_to(&d, &args));
    let mut names: Vec<String> = std::fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    assert_eq!(names, ["Film-01-1.png", "Film-02-2.png", "Film-03-3.png", "Film-04-4.png", "Film-05-5.png"]);
    h.state_mut().click_shot(3, Modifiers::NONE);
    h.state_mut().click_shot(4, Modifiers::SHIFT);
    let d2 = home().join("images2");
    assert!(h.state_mut().export_images_to(&d2, &ExportArgs { selected: true, ..args }));
    assert_eq!(std::fs::read_dir(&d2).unwrap().count(), 2);
    let csv = home().join("plans.csv");
    assert!(h.state_mut().export_csv_to(&csv, ';'));
    assert_eq!(std::fs::read_to_string(&csv).unwrap().lines().count(), 6);
    let pdf = home().join("deux.pdf");
    assert!(h.state_mut().export_pdf_to(&pdf, "2-3"));
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
}

#[test]
fn accueil_vignettes() {
    let mut h = project();
    let i = presets::search("femme debout face", None)[0];
    let id = h.state().project.shots[0].id;
    h.state_mut().drop_preset(&PresetRef::Builtin(i), id, kurbo::Point::new(800.0, 450.0));
    let f = home().join("Vignette.storycraft");
    assert!(h.state_mut().save_to(&f));
    let gone = home().join("disparu.storycraft");
    h.state_mut().settings.recent = vec![f.clone(), gone.clone()];
    run(&mut h, Cmd::Close);
    for _ in 0..100 {
        h.run_steps(2);
        if h.state().recents.cards.len() == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.run_steps(2);
    let cards = &h.state().recents.cards;
    assert!(cards[&f].tex.is_some() && !cards[&gone].exists);
    shot(&mut h, "73-accueil");
    let p = h.get_by_label("Vignette").rect().center();
    click(&mut h, p);
    assert!(h.state().open && h.state().path.as_ref() == Some(&f));
}
