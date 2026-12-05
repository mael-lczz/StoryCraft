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
    // Les tests partagent un fichier de réglages : ceux d'un autre test ne comptent pas.
    let d = store::Settings::default();
    let st = &mut h.state_mut().settings;
    (st.shortcuts, st.guides, st.ghost, st.theme, st.check_updates) = (d.shortcuts, d.guides, d.ghost, d.theme, d.check_updates);
    st.updates_asked = true;
    (st.autosave_delay, st.recovery, st.versions) = (d.autosave_delay, d.recovery, d.versions);
    crate::commands::set_custom(&Default::default());
    let ctx = h.ctx.clone();
    h.state_mut().settings.accent = None;
    crate::theme::set_accent(&ctx, None);
    crate::theme::choose(&ctx, d.theme);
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
    // Ajouter puis renommer, options refermées.
    let open = h.get_by_label("Options de Texte").rect().center();
    click(&mut h, open);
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
    assert!(matches!(m.state().dialogs.last(), Some(Dialog::Unsaved(After::Close))));
    shot(&mut m, "21-enregistrer");
    key(&mut m, Key::Escape);
    assert!(m.state().open);
}

#[test]
fn export_et_json_refuse() {
    let mut h = project();
    let pdf = home().join("out.pdf");
    assert!(h.state_mut().export_pdf_to(&pdf, "", None));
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
    h.state_mut().field_edit = Some(FieldEdit { slot: page_slot(id), text: "Léa entre".into(), focus: true, at: None, popup: false });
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

    // Le travail en cours reste dans son onglet : le nouveau projet en prend un autre.
    let file = home().join("agent.storycraft");
    agent(&mut h, "save_project", json!({"path": file})).unwrap();
    assert!(!h.state().dirty && h.state().path.as_ref() == Some(&file));
    h.state_mut().settings.autosave = false;
    agent(&mut h, "set_layout", json!({"title": "Autre"})).unwrap();
    agent(&mut h, "new_project", json!({"title": "Neuf"})).unwrap();
    assert_eq!((h.state().docs.len(), h.state().front, h.state().project.title.as_str()), (2, Some(1), "Neuf"));
    // Rien n'a été écrit dans le fichier sans l'utilisateur ; ce projet déjà ouvert revient devant.
    assert_ne!(store::load(&file).unwrap().0.title, "Autre");
    assert_eq!(agent(&mut h, "open_project", json!({"path": file})).unwrap()["title"], "Autre");
    assert_eq!((h.state().docs.len(), h.state().front), (2, Some(0)));
    assert!(h.state().dirty);
    h.state_mut().settings.autosave = true;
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
    let t = h.get_by_label("Modèle Clip musical").rect().center();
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
    h.state_mut().go(After::Close);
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
    let args = ExportArgs { format: Format::Image(export::ImageKind::Png), pages: String::new(), selected: false, width: 320, present: None, rate: timeline::Rate::DEFAULT, fallback: 3.0, sep: ';', list: None, send: None };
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
    assert!(h.state_mut().export_pdf_to(&pdf, "2-3", None));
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

// --- V0.3 ----------------------------------------------------------------------------------------

fn click_label(h: &mut H, l: &str) {
    let p = h.get_by_label(l).rect().center();
    click(h, p);
}

/// Un projet rempli, pour les captures.
fn filled() -> H {
    let mut h = project();
    let names = ["femme debout face", "homme marche profil", "maison", "voiture"];
    let mut ids = Vec::new();
    for (i, n) in names.iter().enumerate() {
        if i >= h.state().project.shots.len() {
            run(&mut h, Cmd::AddShot);
        }
        let id = h.state().project.shots[i].id;
        let k = presets::search(n, None)[0];
        h.state_mut().drop_preset(&PresetRef::Builtin(k), id, kurbo::Point::new(500.0 + 200.0 * i as f64, 450.0));
        h.state_mut().mutate("", |p| {
            p.shots[i].duree = format!("{}", i + 2);
            p.shots[i].set_value("action", format!("Action {n} de Paul"));
        });
        ids.push(id);
    }
    h.state_mut().mutate("", |p| p.title = "La nuit".into());
    h.state_mut().mutate("", |p| p.make_sequence(&ids[0..2], "Cuisine"));
    h.state_mut().mutate("", |p| (p.shots[0].status, p.shots[1].status) = (Status::Approved, Status::Done));
    h.run_steps(3);
    h
}

#[test]
fn theme_clair() {
    let mut h = filled();
    let dark = crate::theme::panel();
    run(&mut h, Cmd::Settings);
    click_label(&mut h, "Clair");
    assert_eq!(h.state().settings.theme, store::Theme::Light);
    assert!(crate::theme::is_light() && crate::theme::panel() != dark);
    shot(&mut h, "80-clair-parametres");
    key(&mut h, Key::Escape);
    let id = h.state().project.shots[0].items[0].id;
    let s = h.state().project.shots[0].id;
    h.state_mut().activate(Some(s));
    h.state_mut().selection = vec![id];
    h.run_steps(3);
    shot(&mut h, "81-clair-projet");
    run(&mut h, Cmd::New);
    shot(&mut h, "82-clair-nouveau");
    key(&mut h, Key::Escape);
    h.state_mut().dirty = false;
    run(&mut h, Cmd::Close);
    shot(&mut h, "83-clair-accueil");
    // Le texte se lit sur chaque fond, dans les deux thèmes.
    let lum = |c: egui::Color32| {
        let l = egui::Rgba::from(c);
        0.2126 * l.r() + 0.7152 * l.g() + 0.0722 * l.b()
    };
    let ratio = |a, b| {
        let (x, y): (f32, f32) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    };
    let ctx = h.ctx.clone();
    for t in [store::Theme::Dark, store::Theme::Light] {
        use crate::theme as th;
        th::choose(&ctx, t);
        for bg in [th::panel(), th::background(), th::canvas(), th::sunken(), th::control(), th::hover(), th::selected()] {
            assert!(ratio(th::text(), bg) > 7.0, "{t:?} texte {bg:?} {}", ratio(th::text(), bg));
            assert!(ratio(th::faint(), bg) > 3.4, "{t:?} discret {bg:?} {}", ratio(th::faint(), bg));
        }
        assert!(ratio(th::on_accent(), th::accent()) > 4.5, "{t:?}");
        assert!(ratio(th::accent(), th::panel()) > 4.0, "{t:?}");
    }
}

#[test]
fn raccourcis_modifiables() {
    use crate::commands as c;
    let mut h = project();
    h.state_mut().settings.shortcuts.clear();
    run(&mut h, Cmd::Shortcuts);
    shot(&mut h, "84-raccourcis");
    // Chaque raccourci d'origine est unique, relisible, et aucun n'est réservé.
    let all: Vec<Cmd> = c::bindable();
    for (i, a) in all.iter().enumerate() {
        let Some(s) = c::default_shortcut(a) else { continue };
        assert_eq!(c::read_shortcut(&c::write_shortcut(&s)), Some(s), "{a:?}");
        assert!(!c::reserved(&s), "{a:?}");
        for b in &all[i + 1..] {
            assert!(a == b || c::default_shortcut(b) != Some(s), "{a:?} {b:?}");
        }
    }
    for (i, a) in all.iter().enumerate() {
        assert!(all[i + 1..].iter().all(|b| b != a), "{a:?} en double");
    }
    // La plume passe de P à ⇧⌘J, puis le rectangle prend P.
    h.state_mut().recording = Some(Cmd::Tool(Tool::Pen));
    let m = Modifiers { shift: true, ..Modifiers::COMMAND };
    h.key_press_modifiers(m, Key::J);
    h.run_steps(2);
    assert_eq!(h.state().settings.shortcuts.get("Tool(Pen)").map(String::as_str), Some("Cmd+Shift+J"));
    h.state_mut().recording = Some(Cmd::Tool(Tool::Rect));
    h.key_press(Key::P);
    h.run_steps(2);
    // ⌘S donné au zoom : Enregistrer le perd.
    h.state_mut().recording = Some(Cmd::ZoomFit);
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    h.run_steps(2);
    assert_eq!(c::shortcut(&Cmd::Save), None);
    // Réservé : refusé, l'attente continue.
    h.state_mut().recording = Some(Cmd::ZoomIn);
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert!(h.state().recording.is_some() && matches!(h.state().dialogs.last(), Some(Dialog::Settings(_))));
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(h.state().recording.is_none() && !h.state().dialogs.is_empty(), "Échap annule l'attente, pas la fenêtre");
    h.state_mut().recording = Some(Cmd::ToggleSnap);
    h.key_press(Key::Backspace);
    h.run_steps(2);
    assert_eq!(c::shortcut(&Cmd::ToggleSnap), None);
    shot(&mut h, "85-raccourcis-modifies");
    key(&mut h, Key::Escape);
    key(&mut h, Key::P);
    assert_eq!(h.state().tool, Tool::Rect);
    key(&mut h, Key::M);
    assert_eq!(h.state().tool, Tool::Rect, "M ne fait plus rien");
    h.key_press_modifiers(m, Key::J);
    h.run_steps(2);
    assert_eq!(h.state().tool, Tool::Pen);
    // Gardés d'une session à l'autre.
    let kept: store::Settings = serde_json::from_str(&serde_json::to_string(&h.state().settings).unwrap()).unwrap();
    let kept = kept.shortcuts;
    assert_eq!(kept.get("Tool(Rect)").map(String::as_str), Some("P"));
    run(&mut h, Cmd::Shortcuts);
    click_label(&mut h, "Tout rétablir");
    assert!(h.state().settings.shortcuts.is_empty());
    assert_eq!(c::shortcut(&Cmd::Save), c::default_shortcut(&Cmd::Save));
}

#[test]
fn enregistrement_regle() {
    let mut h = filled();
    h.state_mut().recoveries.clear();
    run(&mut h, Cmd::Settings);
    click_label(&mut h, "Enregistrement");
    shot(&mut h, "86-parametres-enregistrement");
    h.state_mut().settings.autosave_delay = 30;
    key(&mut h, Key::Escape);
    // Trente secondes : rien ne s'écrit au bout de cinq.
    let f = home().join("delai.storycraft");
    assert!(h.state_mut().save_to(&f));
    h.state_mut().mutate("", |p| p.title = "Après".into());
    h.state_mut().last_change = std::time::Instant::now() - std::time::Duration::from_secs(5);
    h.run_steps(3);
    assert!(h.state().dirty);
    h.state_mut().last_change = std::time::Instant::now() - std::time::Duration::from_secs(31);
    h.run_steps(3);
    assert!(!h.state().dirty);
    assert_eq!(store::load(&f).unwrap().0.title, "Après");
    // Sans récupération, un projet jamais enregistré ne laisse rien.
    let n = store::recoveries().len();
    h.state_mut().settings.recovery = false;
    h.state_mut().new_project(Setup::default());
    h.state_mut().mutate("", |p| p.title = "Brouillon".into());
    h.state_mut().autosave();
    assert!(store::recoveries().len() <= n);
    h.state_mut().settings.recovery = true;
    h.state_mut().mutate("", |p| p.title = "Brouillon 2".into());
    h.state_mut().autosave();
    assert!(store::recoveries().iter().any(|r| store::load(r).is_ok_and(|p| p.0.title == "Brouillon 2")));
    // Les réglages de la V0.2 se relisent.
    let old: store::Settings = serde_json::from_str(r#"{"recent": [], "autosave": false, "snap": true}"#).unwrap();
    assert_eq!((old.autosave, old.autosave_delay, old.recovery, old.check_updates, old.theme), (false, 4, true, false, store::Theme::Dark));
}

#[test]
fn formats_et_modeles_par_usage() {
    let mut h = harness();
    run(&mut h, Cmd::New);
    click_label(&mut h, "Modèle Interview");
    click_label(&mut h, "US Letter");
    shot(&mut h, "87-nouveau-interview");
    key(&mut h, Key::Enter);
    let p = &h.state().project;
    assert_eq!(p.setup.page, PageFormat::Letter);
    assert!(p.setup.fields.iter().any(|f| f.id == "question" && f.visible));
    for (f, name) in [(PageFormat::A3, "88-a3"), (PageFormat::Screen, "89-ecran")] {
        run(&mut h, Cmd::PageFormat(f));
        run(&mut h, Cmd::Orientation(Orientation::Landscape));
        h.run_steps(3);
        pages_a_jour(&h, name);
        h.state_mut().tab = Tab::Page;
        h.run_steps(2);
        shot(&mut h, name);
    }
    run(&mut h, Cmd::Undo);
    // Un modèle enregistré garde le format.
    run(&mut h, Cmd::PageFormat(PageFormat::A3));
    h.state_mut().save_template("Grand".into());
    let t = h.state().templates.iter().find(|t| t.name == "Grand").unwrap().clone();
    assert_eq!(t.setup.page, PageFormat::A3);
    assert!(h.state().templates.iter().filter(|t| t.by_use()).count() == 5);
}

#[test]
fn rechercher_remplacer() {
    let mut h = filled();
    let m = Modifiers::COMMAND;
    h.key_press_modifiers(m, Key::F);
    h.run_steps(3);
    assert!(h.state().find.is_some());
    type_text(&mut h, "paul");
    h.run_steps(3);
    shot(&mut h, "90-rechercher");
    // Frappé dans la recherche, « p » ne change pas d'outil.
    assert_eq!(h.state().tool, Tool::Select);
    assert_eq!(h.state().find.as_ref().unwrap().query.text, "paul");
    key(&mut h, Key::Enter);
    let second = h.state().project.shots[1].id;
    assert_eq!(h.state().active, Some(second));
    h.state_mut().find.as_mut().unwrap().with = "Léa".into();
    h.run_steps(2);
    click_label(&mut h, "Remplacer");
    let values: Vec<String> = h.state().project.shots.iter().map(|s| s.value("action").to_string()).collect();
    assert_eq!(values.iter().filter(|v| v.contains("Léa")).count(), 1, "{values:?}");
    click_label(&mut h, "Tout remplacer");
    assert!(h.state().project.shots.iter().all(|s| s.value("action").ends_with("de Léa")));
    run(&mut h, Cmd::Undo);
    assert_eq!(h.state().project.shots.iter().filter(|s| s.value("action").contains("Paul")).count(), 3);
    let p = h.get_by_label("Fermer").rect().center();
    click(&mut h, p);
    assert!(h.state().find.is_none());
}

#[test]
fn plans_copies_entre_projets() {
    let mut h = filled();
    let png = home().join("decor.png");
    std::fs::write(&png, test_png(64, 36)).unwrap();
    h.state_mut().click_shot(1, Modifiers::NONE);
    h.state_mut().import_image_path(&png, None);
    h.state_mut().selection.clear();
    h.state_mut().click_shot(0, Modifiers::NONE);
    h.state_mut().click_shot(1, Modifiers::SHIFT);
    run(&mut h, Cmd::CopyShots);
    let src = home().join("source.storycraft");
    assert!(h.state_mut().save_to(&src));
    // Autre projet, autre ratio.
    h.state_mut().new_project(Setup { ratio: Ratio::PRESETS[1], ..Default::default() });
    h.state_mut().mutate("", |p| p.title = "Autre".into());
    h.run_steps(2);
    let n = h.state().project.shots.len();
    run(&mut h, Cmd::Paste);
    h.run_steps(2);
    let p = &h.state().project;
    assert!(p.shots.len() >= 2 && p.shots.len() <= n + 2);
    assert_eq!((p.sequences.len(), p.sequences[0].name.as_str()), (1, "Cuisine"));
    assert!(p.used_assets().iter().all(|k| h.state().assets.get(k).is_some()) && !p.used_assets().is_empty());
    assert_eq!(h.state().shot_sel.len(), 2);
    run(&mut h, Cmd::Undo);
    assert!(h.state().project.sequences.is_empty());
    // Depuis un fichier, avec un choix.
    h.state_mut().pick_shots_from(&src);
    h.run_steps(3);
    click_label(&mut h, "Aucun");
    click_label(&mut h, "Choisir le plan 2");
    shot(&mut h, "91-plans-autre-projet");
    click_label(&mut h, "Importer");
    let p = &h.state().project;
    assert!(p.shots.iter().any(|s| s.value("action").contains("voiture")) ^ p.shots.iter().any(|s| s.value("action").contains("maison")), "un seul plan choisi");
    // Des objets copiés suivent aussi, avec leur image.
    h.state_mut().open_path(&src);
    h.state_mut().click_shot(1, Modifiers::NONE);
    run(&mut h, Cmd::SelectAll);
    run(&mut h, Cmd::Copy);
    h.state_mut().new_project(Setup::default());
    run(&mut h, Cmd::Paste);
    let k = h.state().project.used_assets();
    assert!(k.len() == 1 && h.state().assets.get(&k[0]).is_some());
}

#[test]
fn statuts() {
    let mut h = filled();
    h.state_mut().click_shot(2, Modifiers::NONE);
    h.state_mut().click_shot(3, Modifiers::SHIFT);
    run(&mut h, Cmd::Status(Status::Done));
    assert_eq!(h.state().project.shots.iter().filter(|s| s.status == Status::Done).count(), 3);
    assert_eq!(h.state().common_status(), Some(Status::Done));
    h.state_mut().tab = Tab::Shot;
    h.run_steps(3);
    shot(&mut h, "92-statuts");
    run(&mut h, Cmd::Undo);
    assert_eq!(h.state().project.shots.iter().filter(|s| s.status == Status::Done).count(), 1);
    // Un double n'est ni validé ni tourné.
    h.state_mut().click_shot(1, Modifiers::NONE);
    run(&mut h, Cmd::DuplicateShot);
    assert_eq!(h.state().project.shots[2].status, Status::Todo);
}

/// Repères et calque fantôme s'affichent, mais n'arrivent dans aucun export.
#[test]
fn reperes_et_fantome() {
    let mut h = filled();
    let s = h.state().project.shots[1].id;
    h.state_mut().activate(Some(s));
    h.state_mut().goto_page(0);
    h.run_steps(3);
    let before = (page::export_pdf(&h.state().project, &h.state().assets).unwrap(), export::shot_image(&h.state().project, &h.state().assets, 1, 400.0, export::ImageKind::Png).unwrap());
    let plain = h.render().unwrap();
    for g in crate::commands::Guide::ALL {
        run(&mut h, Cmd::Guide(g));
    }
    run(&mut h, Cmd::ToggleGhost);
    h.run_steps(3);
    shot(&mut h, "93-reperes-fantome");
    let shown = h.render().unwrap();
    assert!(plain.pixels().zip(shown.pixels()).filter(|(a, b)| a != b).count() > 5000);
    let after = (page::export_pdf(&h.state().project, &h.state().assets).unwrap(), export::shot_image(&h.state().project, &h.state().assets, 1, 400.0, export::ImageKind::Png).unwrap());
    assert_eq!(before.1, after.1);
    assert_eq!(before.0.len(), after.0.len());
    click_label(&mut h, "Repères de composition et calque fantôme");
    shot(&mut h, "94-menu-reperes");
    key(&mut h, Key::Escape);
    // 9:16 : le cadre vertical occupe toute la case, zone sûre comprise.
    use crate::guides::*;
    let f = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(1600.0, 900.0));
    let v = vertical_frame(f);
    assert!((v.width() - 506.25).abs() < 0.01 && v.height() == 900.0 && v.center() == f.center());
    let tall = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 1600.0));
    assert_eq!(vertical_frame(tall), tall);
    assert!(tall.contains_rect(vertical_safe(tall)));
}

#[test]
fn pipette_palette_opacite() {
    let mut h = project();
    key(&mut h, Key::M);
    h.state_mut().style.fill = Some(Rgba::rgb(0x12, 0x34, 0x56));
    let (a, b) = (at(&h, 0, 0.1, 0.2), at(&h, 0, 0.4, 0.8));
    drag(&mut h, a, b);
    h.state_mut().style.fill = None;
    let (a, b) = (at(&h, 0, 0.6, 0.2), at(&h, 0, 0.9, 0.8));
    drag(&mut h, a, b);
    let second = items(&h, 0)[1].id;
    key(&mut h, Key::I);
    assert_eq!(h.state().tool, Tool::Eyedropper);
    h.state_mut().selection = vec![second];
    let p = at(&h, 0, 0.25, 0.5);
    click(&mut h, p);
    let stroke = |h: &H| if let Kind::Path { style, .. } = &items(h, 0)[1].kind { (style.stroke, style.fill) } else { panic!() };
    assert_eq!(stroke(&h).0, Some(Rgba::rgb(0x12, 0x34, 0x56)));
    h.event_modifiers(Event::PointerMoved(p), Modifiers::SHIFT);
    h.step();
    button(&mut h, p, true, Modifiers::SHIFT);
    button(&mut h, p, false, Modifiers::SHIFT);
    h.run_steps(25);
    assert_eq!(stroke(&h).1, Some(Rgba::rgb(0x12, 0x34, 0x56)));
    // Depuis une palette : une seule prise, puis retour à l'outil d'avant.
    key(&mut h, Key::V);
    h.state_mut().selection = vec![second];
    h.state_mut().start_picking(PickTarget::Fill);
    let p = at(&h, 0, 0.5, 0.5);
    click(&mut h, p);
    assert_eq!((stroke(&h).1, h.state().tool), (Some(Rgba::WHITE), Tool::Select));
    // Palette du projet.
    h.state_mut().selection = vec![second];
    h.state_mut().set_fill(Some(Rgba::rgb(9, 99, 199)));
    h.run_steps(2);
    let w = well(&h, "Fond");
    click(&mut h, w);
    click_label(&mut h, "Ajouter cette couleur à la palette");
    assert_eq!(h.state().project.palette, [Rgba::rgb(9, 99, 199)]);
    h.run_steps(3);
    shot(&mut h, "95-palette");
    assert!(h.query_by_label("Palette du projet #0963c7").is_some());
    key(&mut h, Key::Escape);
    // Opacité : un seul pas d'annulation par réglage, aperçu changé.
    h.state_mut().selection = vec![second];
    let img = |h: &H| export::color_at(&h.state().project, &h.state().assets, 0, kurbo::Point::new(1200.0, 450.0)).unwrap();
    let full = img(&h);
    h.state_mut().set_opacity(0.5);
    h.state_mut().set_opacity(0.3);
    assert_ne!(img(&h), full);
    h.state_mut().tab = Tab::Properties;
    h.run_steps(3);
    shot(&mut h, "96-opacite");
    run(&mut h, Cmd::Undo);
    assert_eq!((items(&h, 0)[1].opacity, img(&h)), (1.0, full));
}

#[test]
fn export_resolve_et_presentation() {
    let mut h = filled();
    let png = home().join("logo.png");
    std::fs::write(&png, test_png(120, 40)).unwrap();
    run(&mut h, Cmd::Export);
    click_label(&mut h, "DaVinci Resolve");
    shot(&mut h, "97-export-resolve");
    click_label(&mut h, "PDF");
    click_label(&mut h, "Présentation");
    h.state_mut().set_logo(&png);
    h.run_steps(3);
    shot(&mut h, "98-export-presentation");
    key(&mut h, Key::Escape);
    let pdf = home().join("presentation.pdf");
    assert!(h.state_mut().export_pdf_to(&pdf, "", Some(Default::default())));
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
    let x = home().join("La nuit.fcpxml");
    let a = ExportArgs { format: Format::Timeline(timeline::Kind::Fcpxml), pages: String::new(), selected: false, width: 320, present: None, rate: timeline::Rate::DEFAULT, fallback: 3.0, sep: ';', list: None, send: None };
    assert!(h.state_mut().export_timeline_to(&x, &a));
    assert_eq!(std::fs::read_dir(timeline::image_dir(&x)).unwrap().count(), 4);
    assert!(std::fs::read_to_string(&x).unwrap().contains("Séquence 1 : Cuisine"));
    // Le logo suit le projet enregistré.
    let f = home().join("logo.storycraft");
    assert!(h.state_mut().save_to(&f));
    let (p, assets) = store::load(&f).unwrap();
    assert!(assets.get(p.cover.logo.as_ref().unwrap()).is_some());
}

#[test]
fn collages() {
    use crate::clip::{Clip, Data};
    let mut h = project();
    let set = |h: &mut H, d: Data| h.state_mut().clip = Clip::Memory(d);
    set(&mut h, Data::Image(4, 2, vec![200; 32]));
    run(&mut h, Cmd::Paste);
    assert!(matches!(&items(&h, 0)[0].kind, Kind::Image(i) if i.w == 4.0));
    set(&mut h, Data::Text("Bonjour\ttoi\nligne 2".into()));
    h.event(Event::Paste("Bonjour".into()));
    h.run_steps(2);
    assert!(matches!(&items(&h, 0)[1].kind, Kind::Text(t) if t.text == "Bonjour toi\nligne 2"));
    // Une copie faite ici l'emporte, jusqu'à une copie faite ailleurs.
    run(&mut h, Cmd::Copy);
    run(&mut h, Cmd::Paste);
    assert_eq!(items(&h, 0).len(), 3);
    let files: Vec<PathBuf> = ["plan 10.png", "plan 2.png", "plan 1.png"].iter().map(|n| home().join(n)).collect();
    for (i, f) in files.iter().enumerate() {
        std::fs::write(f, test_png(16 + i as u32, 9)).unwrap();
    }
    set(&mut h, Data::Files(files.clone()));
    run(&mut h, Cmd::Paste);
    // Le premier plan est dessiné : les images vont dans le deuxième (vide), puis dans de nouveaux plans.
    let names: Vec<Vec<String>> = h.state().project.shots.iter().map(|s| s.items.iter().map(|n| n.name.clone()).collect()).collect();
    assert_eq!(names.len(), 4, "{names:?}");
    assert_eq!(names[1..4], [vec!["plan 1".to_string()], vec!["plan 2".into()], vec!["plan 10".into()]], "{names:?}");
    run(&mut h, Cmd::Undo);
    assert_eq!(h.state().project.shots.len(), 2, "un seul pas d'annulation");
    set(&mut h, Data::Files(vec![home().join("inconnu.xyz")]));
    run(&mut h, Cmd::Paste);
    assert_eq!(items(&h, 0).len(), 3);
    // Une image illisible est signalée, les autres passent.
    let bad = home().join("abimee.png");
    std::fs::write(&bad, b"rien").unwrap();
    h.state_mut().import_images(&[files[0].clone(), bad]);
    assert!(matches!(h.state().dialogs.last(), Some(Dialog::Message { .. })));
}

#[test]
fn decoupage_csv() {
    let mut h = filled();
    let f = home().join("decoupage.csv");
    assert!(h.state_mut().export_csv_to(&f, ';'));
    h.state_mut().dirty = false;
    run(&mut h, Cmd::Close);
    // Sans projet ouvert : le découpage en crée un.
    h.state_mut().import_csv_path(&f);
    h.run_steps(3);
    let p = &h.state().project;
    assert!(h.state().open && h.state().dirty);
    assert_eq!((p.shots.len(), p.sequences.len(), p.title.as_str()), (4, 1, "decoupage"));
    assert_eq!(p.shots[1].status, Status::Done);
    shot(&mut h, "99-decoupage");
    let last = h.state().project.shots[3].id;
    h.state_mut().activate(Some(last));
    h.state_mut().import_csv_path(&f);
    assert_eq!(h.state().project.shots.len(), 8);
    run(&mut h, Cmd::Undo);
    assert_eq!(h.state().project.shots.len(), 4);
    std::fs::write(&f, "n'importe quoi").unwrap();
    h.state_mut().import_csv_path(&f);
    assert!(matches!(h.state().dialogs.last(), Some(Dialog::Message { .. })));
}

#[test]
fn vue_grille() {
    let mut h = filled();
    for _ in 0..8 {
        run(&mut h, Cmd::AddShot);
    }
    let order = |h: &H| h.state().project.shots.iter().map(|s| s.id).collect::<Vec<_>>();
    let before = order(&h);
    h.key_press_modifiers(Modifiers { alt: true, ..Modifiers::COMMAND }, Key::G);
    h.run_steps(4);
    assert!(h.state().grid);
    shot(&mut h, "100-grille");
    // La liste de gauche montre aussi ces vignettes : celles de la grille sont au centre.
    let tile = |h: &H, n: &str| {
        let l = format!("Vignette plan {n}");
        h.get_all_by_label(&l).map(|n| n.rect()).find(|r| r.min.x > 225.0).unwrap()
    };
    let (a, b) = (tile(&h, "3"), tile(&h, "1"));
    drag(&mut h, a.center(), pos2(b.min.x + 4.0, b.center().y));
    h.run_steps(2);
    let after = order(&h);
    assert_eq!(after[2], before[4], "le plan 3 passe avant le plan 1");
    run(&mut h, Cmd::Undo);
    assert_eq!(order(&h), before);
    let a = tile(&h, "2");
    click(&mut h, a.center());
    key(&mut h, Key::Delete);
    assert_eq!(h.state().project.shots.len(), before.len() - 1);
    run(&mut h, Cmd::Undo);
    let a = tile(&h, "1");
    double_click(&mut h, a.center());
    assert!(!h.state().grid && h.state().active == Some(before[2]));
    // Petite et grande vignettes, beaucoup de plans.
    run(&mut h, Cmd::ToggleGrid);
    h.state_mut().mutate("", |p| (0..300).for_each(|_| _ = p.add_shot(5)));
    for k in [120.0, 420.0] {
        h.state_mut().grid_size = k;
        h.run_steps(3);
    }
    shot(&mut h, "101-grille-grande");
}

#[test]
fn historique_et_mises_a_jour() {
    let mut h = filled();
    let f = home().join("versions.storycraft");
    assert!(h.state_mut().save_to(&f));
    let n = h.state().project.shots.len();
    h.state_mut().mutate("", |p| p.shots.truncate(2));
    run(&mut h, Cmd::SaveVersion);
    assert_eq!(h.state().assets.1.versions.len(), 2);
    assert!(h.state().dirty, "la version s'enregistre avec le projet");
    assert!(h.state_mut().save_to(&f));
    assert_eq!(store::load(&f).unwrap().1.1, h.state().assets.1, "l'historique est dans le fichier");
    run(&mut h, Cmd::Versions);
    if let Some(Dialog::Versions(d)) = h.state_mut().dialogs.last_mut() {
        d.at = 1;
    }
    h.run_steps(3);
    shot(&mut h, "102-versions");
    click_label(&mut h, "Restaurer");
    assert_eq!((h.state().project.shots.len(), h.state().path.as_ref()), (n, Some(&f)));
    run(&mut h, Cmd::Undo);
    assert_eq!(h.state().project.shots.len(), 2);
    // Une copie n'a pas de fichier.
    h.state_mut().dirty = false;
    run(&mut h, Cmd::Versions);
    if let Some(Dialog::Versions(d)) = h.state_mut().dialogs.last_mut() {
        d.at = d.list.len() - 1;
    }
    h.run_steps(2);
    click_label(&mut h, "Ouvrir une copie");
    assert!(h.state().path.is_none() && h.state().dirty && h.state().project.shots.len() == n);

    // Mises à jour : rien ne part sans accord.
    let mut h = harness();
    fn never() -> Result<Vec<u8>, String> {
        panic!("accès réseau non demandé")
    }
    fn newer() -> Result<Vec<u8>, String> {
        Ok(br#"{"tag_name": "v99.1.0"}"#.to_vec())
    }
    h.state_mut().updates.net.fetch = never;
    assert!(!h.state().settings.check_updates);
    h.run_steps(5);
    assert!(!h.state().checking());
    h.state_mut().updates.net.fetch = || Err("pas de réseau".into());
    // Proposée une seule fois ; la réponse se garde.
    h.state_mut().settings.updates_asked = false;
    h.run_steps(3);
    shot(&mut h, "109-accueil-mises-a-jour");
    click_label(&mut h, "Non merci");
    assert!(!h.state().settings.check_updates && h.state().settings.updates_asked);
    assert!(h.query_by_label("Non merci").is_none());
    h.state_mut().settings.updates_asked = false;
    h.run_steps(3);
    click_label(&mut h, "Oui, me prévenir");
    assert!(h.state().settings.check_updates);
    h.state_mut().settings.check_updates = false;
    for _ in 0..20 {
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.state_mut().updates.net.fetch = newer;
    run(&mut h, Cmd::CheckUpdates);
    for _ in 0..50 {
        h.run_steps(1);
        if h.state().updates.found.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(h.state().updates.found.as_ref().map(|r| r.version.as_str()), Some("99.1.0"));
    assert!(matches!(h.state().dialogs.last(), Some(Dialog::Update)));
    key(&mut h, Key::Escape);
    run(&mut h, Cmd::Settings);
    shot(&mut h, "103-mises-a-jour");
}

/// Les nouveaux écrans, en anglais.
#[test]
fn nouveautes_en_anglais() {
    let mut h = filled();
    h.state_mut().set_ui_lang(Some(Lang::EN));
    h.state_mut().find = Some(Default::default());
    h.state_mut().grid = true;
    h.run_steps(3);
    shot(&mut h, "104-en-grille");
    h.state_mut().grid = false;
    for (page, name) in [(crate::settings::Page::General, "105-en-general"), (crate::settings::Page::Files, "106-en-fichiers"), (crate::settings::Page::Keys, "107-en-raccourcis")] {
        h.state_mut().settings_dialog(page);
        h.run_steps(3);
        shot(&mut h, name);
        key(&mut h, Key::Escape);
    }
    run(&mut h, Cmd::New);
    h.run_steps(2);
    shot(&mut h, "108-en-nouveau");
    key(&mut h, Key::Escape);
    let miss: Vec<String> = i18n::missing().into_iter().filter(|m| !m.ends_with(" mm")).collect();
    assert!(miss.is_empty(), "{miss:?}");
}

/// Installer une mise à jour : téléchargement simulé, échec montré, puis redémarrage sans perdre le projet.
#[test]
fn installer_une_mise_a_jour() {
    use std::sync::Mutex;
    static RELAUNCHED: Mutex<usize> = Mutex::new(0);
    let mut h = filled();
    let wait = |h: &mut H, done: &dyn Fn(&StoryApp) -> bool| {
        for _ in 0..100 {
            h.run_steps(1);
            if done(h.state()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("trop long");
    };
    h.state_mut().updates.net = crate::updates::Net {
        fetch: || {
            let url = "https://github.com/mael-lczz/StoryCraft/releases/download/v99.1.0/StoryCraft-99.1.0.zip";
            let j = serde_json::json!({"tag_name": "v99.1.0", "body": "## Nouveautés\n\n- **Une** chose", "assets": [{"name": "StoryCraft-99.1.0.zip", "browser_download_url": url, "size": 100, "digest": format!("sha256:{}", "a".repeat(64))}]});
            Ok(j.to_string().into_bytes())
        },
        app: || Some(home().join("StoryCraft.app")),
        install: |_, v, a| {
            assert_eq!((v, a.size), ("99.1.0", 100));
            Err("Téléchargement interrompu.".into())
        },
        relaunch: |_| *RELAUNCHED.lock().unwrap() += 1,
    };
    run(&mut h, Cmd::CheckUpdates);
    wait(&mut h, &|a| !a.dialogs.is_empty());
    h.run_steps(2);
    shot(&mut h, "110-mise-a-jour");
    click_label(&mut h, "Installer et redémarrer");
    wait(&mut h, &|a| a.updates.failed.is_some());
    assert!(matches!(h.state().dialogs.last(), Some(Dialog::Update)) && h.state().open);
    shot(&mut h, "111-mise-a-jour-echec");
    h.state_mut().updates.net.install = |_, _, _| Ok(());
    click_label(&mut h, "Installer et redémarrer");
    wait(&mut h, &|a| a.updates.ready.is_some());
    // Projet jamais enregistré : l'app demande avant de redémarrer.
    assert!(matches!(h.state().dialogs.last(), Some(Dialog::Unsaved(After::Restart))));
    assert_eq!(*RELAUNCHED.lock().unwrap(), 0);
    key(&mut h, Key::Escape);
    let f = home().join("avant-maj.storycraft");
    assert!(h.state_mut().save_to(&f));
    h.state_mut().update_dialog();
    h.run_steps(2);
    shot(&mut h, "112-mise-a-jour-prete");
    click_label(&mut h, "Redémarrer");
    assert_eq!(*RELAUNCHED.lock().unwrap(), 1);
}

// --- V0.4 ----------------------------------------------------------------------------------------

/// Sélection du champ ouvert sur la page.
fn caret(h: &H, slot: &page::Slot) -> Option<(usize, usize)> {
    let id = egui::Id::unique(("field-edit", format!("{slot:?}")));
    let r = egui::TextEdit::load_state(&h.ctx, id)?.cursor.char_range()?;
    Some((r.secondary.index.0.min(r.primary.index.0), r.secondary.index.0.max(r.primary.index.0)))
}

#[test]
fn curseur_dans_un_champ() {
    let mut h = project();
    let id = h.state().project.shots[0].id;
    let slot = page::Slot::Field(id, "action".into());
    h.state_mut().mutate("", |p| p.shots[0].set_value("action", "Elle entre dans la cuisine et pose son sac".into()));
    h.run_steps(4);
    let z = h.state().test_zone(&slot).unwrap();
    let a = z.left_top() + vec2(70.0, 8.0);
    // Le premier clic place le curseur où il tombe.
    click(&mut h, a);
    let (s, e) = caret(&h, &slot).unwrap();
    assert!(s == e && s > 5 && s < 20, "{s} {e}");
    type_text(&mut h, "X");
    let v = h.state().project.shots[0].value("action").to_string();
    assert_eq!(v.chars().nth(s), Some('X'), "{v}");
    assert_eq!(v.chars().count(), 43);
    // Les suivants aussi, plus loin, sans refermer le champ.
    click(&mut h, a + vec2(60.0, 0.0));
    let (s2, e2) = caret(&h, &slot).unwrap();
    assert!(s2 == e2 && s2 > s + 5, "{s2}");
    // Glisser sélectionne une partie.
    drag(&mut h, a, a + vec2(50.0, 0.0));
    let (s, e) = caret(&h, &slot).unwrap();
    assert!(e - s > 4 && e - s < 25, "{s} {e}");
    key(&mut h, Key::Backspace);
    assert_eq!(h.state().project.shots[0].value("action").chars().count(), 43 - (e - s));
    // Un double-clic prend un mot.
    h.state_mut().set_slot(&slot, "Elle entre dans la cuisine".into());
    key(&mut h, Key::Escape);
    h.run_steps(30);
    double_click(&mut h, z.left_top() + vec2(12.0, 8.0));
    assert_eq!(caret(&h, &slot), Some((0, 4)));
    // Glisser dès l'ouverture sélectionne aussi une partie.
    key(&mut h, Key::Escape);
    h.run_steps(30);
    drag(&mut h, z.left_top() + vec2(8.0, 8.0), z.left_top() + vec2(58.0, 8.0));
    let (s, e) = caret(&h, &slot).unwrap();
    assert!(e - s > 4 && e < 26, "{s} {e}");
    // Tab sélectionne tout le champ suivant.
    h.state_mut().mutate("", |p| p.shots[0].set_value("texte", "Bonjour".into()));
    key(&mut h, Key::Tab);
    assert_eq!(caret(&h, &page::Slot::Field(id, "texte".into())), Some((0, 7)));
    // Cliquer ailleurs referme.
    let out = at(&h, 0, 0.5, 0.5);
    click(&mut h, out);
    assert!(h.state().field_edit.is_none());
}

#[test]
fn curseur_dans_un_texte_dessine() {
    let mut h = project();
    let p = at(&h, 0, 0.2, 0.3);
    h.state_mut().set_tool(Tool::Text);
    click(&mut h, p);
    type_text(&mut h, "Bonjour tout le monde");
    key(&mut h, Key::Escape);
    h.state_mut().set_tool(Tool::Select);
    let b = items(&h, 0)[0].bounds().unwrap();
    let app = h.state();
    let s = |x: f64| app.test_screen(app.project.shots[0].id, kurbo::Point::new(b.x0 + b.width() * x, b.center().y));
    let (mid, far) = (s(0.45), s(0.95));
    h.state_mut().selection.clear();
    double_click(&mut h, mid);
    assert!(h.state().text_edit.is_some());
    let node = items(&h, 0)[0].id;
    let caret = |h: &H| egui::TextEdit::load_state(&h.ctx, egui::Id::unique(("text-edit", node))).and_then(|s| s.cursor.char_range()).map(|r| r.primary.index.0).unwrap();
    let i = caret(&h);
    assert!(i > 4 && i < 17, "{i}");
    // Un clic plus loin déplace le curseur sans refermer le texte.
    click(&mut h, far);
    assert!(h.state().text_edit.is_some());
    assert!(caret(&h) > i + 3, "{} {i}", caret(&h));
    key(&mut h, Key::Escape);
    assert!(h.state().text_edit.is_none());
}

#[test]
fn message_a_sa_taille() {
    let mut h = project();
    let size = |h: &mut H, t: &str| {
        h.state_mut().toast(t);
        h.run_steps(4);
        h.ctx.memory(|m| m.area_rect(egui::Id::unique(("toast", t)))).unwrap()
    };
    let short = size(&mut h, "Projet enregistré.");
    let long = size(&mut h, "Copier, couper et coller gardent leurs raccourcis, quel que soit le réglage.");
    shot(&mut h, "120-message");
    let again = size(&mut h, "Projet enregistré.");
    let history = size(&mut h, "Cette version est déjà dans l'historique.");
    assert_eq!(short.size(), again.size(), "la taille ne dépend pas du message précédent");
    assert!((long.height() - short.height()).abs() < 1.0 && (history.height() - short.height()).abs() < 1.0, "une seule ligne");
    assert!(long.width() > short.width() * 2.0);
    let huge = size(&mut h, &"mot ".repeat(120));
    assert!(huge.width() < 800.0 && huge.height() > short.height() * 1.5, "{huge:?}");
    assert!((huge.center().x - 720.0).abs() < 2.0);
}

#[test]
fn couleur_d_accentuation() {
    let mut h = project();
    let before = crate::theme::accent();
    h.state_mut().settings_dialog(crate::settings::Page::General);
    h.run_steps(3);
    shot(&mut h, "121-accent-defaut");
    let field = egui::Id::unique("accent-hex").with("edit");
    h.ctx.memory_mut(|m| m.request_focus(field));
    h.run_steps(2);
    key_mod(&mut h, Key::A, Modifiers::COMMAND);
    type_text(&mut h, "#2563eb");
    assert_eq!(h.state().settings.accent, Rgba::parse("#2563eb"));
    assert_ne!(crate::theme::accent(), before);
    shot(&mut h, "122-accent-bleu");
    h.state_mut().settings.theme = store::Theme::Light;
    let ctx = h.ctx.clone();
    crate::theme::choose(&ctx, store::Theme::Light);
    h.run_steps(3);
    shot(&mut h, "123-accent-bleu-clair");
    click_label(&mut h, "Rétablir l'orange");
    assert_eq!(h.state().settings.accent, None);
    crate::theme::choose(&ctx, store::Theme::Dark);
    h.run_steps(2);
    assert_eq!(crate::theme::accent(), before);
}

fn key_mod(h: &mut H, k: Key, m: Modifiers) {
    h.key_press_modifiers(m, k);
    h.run_steps(2);
}

#[test]
fn durees_visees_et_voix() {
    let mut h = filled();
    let ids: Vec<u64> = h.state().project.shots.iter().map(|s| s.id).collect();
    // À la création du projet.
    run(&mut h, Cmd::New);
    h.ctx.memory_mut(|m| m.request_focus(egui::Id::unique("new-target")));
    h.run_steps(2);
    type_text(&mut h, "30 s");
    shot(&mut h, "124-nouveau-duree");
    match h.state().dialogs.last() {
        Some(Dialog::NewProject(d)) => assert_eq!(d.project().target_seconds(), Some(30.0)),
        _ => panic!(),
    }
    key(&mut h, Key::Escape);
    // Durées : 2 + 3 + 4 + 5 s.
    h.state_mut().mutate("", |p| {
        p.target = "12 s".into();
        p.sequences[0].target = "10".into();
        p.shots[0].set_value("voix", "mot ".repeat(20));
    });
    h.state_mut().tab = Tab::Page;
    h.run_steps(3);
    shot(&mut h, "125-duree-visee");
    assert_eq!(h.query_all_by_label_contains("14 s / 12 s, +2 s").count(), 2);
    assert_eq!(crate::checks::duration_text(34.0, Some(30.0)), ("34 s / 30 s, +4 s".into(), true));
    assert_eq!(crate::checks::duration_text(0.0, None), (String::new(), false));
    // La voix déborde sur le plan 2, muet, puis la séquence s'arrête : 8 s pour 5.
    let (t, over) = h.state_mut().voice_tip(ids[0]).unwrap();
    assert!(over && t.contains("8 s") && t.contains("3 s"), "{t}");
    h.state_mut().mutate("", |p| p.voice_rate = 300);
    assert!(!h.state_mut().voice_tip(ids[0]).unwrap().1);
    h.state_mut().mutate("", |p| p.voice_rate = 150);
    h.state_mut().tab = Tab::Shot;
    h.state_mut().activate(Some(ids[0]));
    h.run_steps(3);
    shot(&mut h, "126-voix");
    // Durée visée d'une séquence, par son menu.
    let seq = h.state().project.sequences[0].id;
    h.state_mut().dialogs.push(Dialog::Name { title: "Durée visée de la séquence", text: "n'importe quoi".into(), what: NameWhat::Target(seq), focus: true });
    h.run_steps(2);
    key(&mut h, Key::Enter);
    assert!(!h.state().dialogs.is_empty(), "durée illisible refusée");
    if let Some(Dialog::Name { text, .. }) = h.state_mut().dialogs.last_mut() {
        *text = "1:20".into();
    }
    key(&mut h, Key::Enter);
    assert_eq!(h.state().project.sequence_target(seq), Some(80.0));
    // Champ lu ou non.
    h.state_mut().tab = Tab::Fields;
    h.state_mut().field_open = Some("texte".into());
    h.run_steps(3);
    shot(&mut h, "127-champ-lu");
    click_label(&mut h, "Texte lu à voix haute");
    assert!(h.state().project.setup.fields.iter().find(|f| f.id == "texte").unwrap().is_spoken());
}

#[test]
fn verifier_avant_export() {
    let mut h = filled();
    let ids: Vec<u64> = h.state().project.shots.iter().map(|s| s.id).collect();
    h.state_mut().mutate("", |p| {
        p.shots[1].duree = String::new();
        p.shots[2].duree = "longtemps".into();
        p.shots[3].items.clear();
        p.shots[3].set_value("action", "trop long ".repeat(200));
        p.target = "3".into();
    });
    run(&mut h, Cmd::Export);
    shot(&mut h, "128-export-rappel");
    click_label(&mut h, "Voir");
    assert!(matches!(h.state().dialogs.last(), Some(Dialog::Check)));
    h.run_steps(2);
    shot(&mut h, "129-verifier");
    let n = h.state_mut().issues().len();
    assert_eq!(n, 5);
    // Un contrôle se désactive.
    click_label(&mut h, "Textes coupés (1)");
    assert_eq!(h.state_mut().issues().len(), 4);
    click_label(&mut h, "Textes coupés");
    // Un clic mène au plan et ouvre le champ.
    click_label(&mut h, "Plan 1 : « longtemps »");
    h.run_steps(2);
    assert!(h.state().dialogs.is_empty());
    assert_eq!(h.state().active, Some(ids[2]));
    assert_eq!(h.state().field_edit.as_ref().map(|f| f.slot.clone()), Some(page::Slot::Duration(ids[2])));
    key(&mut h, Key::Escape);
    h.state_mut().settings.checks_off.clear();
}

#[test]
fn plan_de_tournage() {
    let mut h = filled();
    let ids: Vec<u64> = h.state().project.shots.iter().map(|s| s.id).collect();
    let numbers = |h: &H| (0..4).map(|i| h.state().project.shot_number(i)).collect::<Vec<_>>();
    let before = numbers(&h);
    run(&mut h, Cmd::ToggleSchedule);
    assert!(h.state().schedule);
    shot(&mut h, "130-tournage-vide");
    click_label(&mut h, "+ Nouveau jour");
    click_label(&mut h, "+ Nouveau jour");
    h.state_mut().mutate("", |p| {
        p.shots[0].place = "Studio".into();
        p.shots[2].place = "Parc".into();
        p.shots[3].place = "Studio".into();
    });
    h.run_steps(3);
    // Glisser une vignette sur un jour.
    let tile = |h: &H, n: &str| h.get_all_by_label(&format!("Vignette plan {n}")).last().unwrap().rect().center();
    let day = |h: &H, d: &str| h.get_by_label(&format!("Nom de {d}")).rect().center() + vec2(480.0, 0.0);
    for n in ["1A", "2", "1"] {
        let (a, b) = (tile(&h, n), day(&h, "Jour 1"));
        drag(&mut h, a, b);
        h.run_steps(3);
    }
    let d = h.state().project.days[0].shots.clone();
    assert_eq!(d, [ids[0], ids[3], ids[2]], "{d:?}");
    assert_eq!((numbers(&h), h.state().project.shots.iter().map(|s| s.id).collect::<Vec<_>>()), (before, ids.clone()), "l'histoire ne change pas");
    h.run_steps(3);
    shot(&mut h, "131-tournage");
    // Un plan sans lieu, déposé sur une vignette, prend son lieu.
    let (a, b) = (tile(&h, "1B"), tile(&h, "1"));
    drag(&mut h, a, b - vec2(40.0, 0.0));
    h.run_steps(3);
    assert_eq!((h.state().project.shot(ids[1]).unwrap().place.as_str(), h.state().project.days[0].shots.len()), ("Parc", 4));
    // Déposé sur un nom de lieu, il y va.
    let (a, b) = (tile(&h, "1B"), h.get_by_label("Lieu Studio").rect().center());
    drag(&mut h, a, b);
    h.run_steps(3);
    assert_eq!(h.state().project.shot(ids[1]).unwrap().place, "Studio");
    // Statut d'un clic.
    let was = h.state().project.shot(ids[0]).unwrap().status;
    click_label(&mut h, "Statut du plan 1A");
    assert_ne!(h.state().project.shot(ids[0]).unwrap().status, was);
    // Nom et date du jour.
    click_label(&mut h, "Nom de Jour 1");
    type_text(&mut h, "Mardi");
    key(&mut h, Key::Enter);
    assert_eq!(h.state().project.days[0].name, "Mardi");
    click_label(&mut h, "Date de Mardi");
    type_text(&mut h, "12 mars");
    key(&mut h, Key::Enter);
    assert_eq!(h.state().project.days[0].date, "12 mars");
    h.run_steps(3);
    shot(&mut h, "132-tournage-jour");
    click_label(&mut h, "Descendre ce jour : Mardi");
    assert_eq!(h.state().project.days[1].name, "Mardi");
    run(&mut h, Cmd::Undo);
    // Liste imprimable.
    click_label(&mut h, "Imprimer la liste…");
    h.run_steps(2);
    shot(&mut h, "133-export-liste");
    let o = match h.state().dialogs.last() {
        Some(Dialog::Export(a)) => a.list.clone().unwrap(),
        _ => panic!(),
    };
    assert!(o.shooting && o.place);
    key(&mut h, Key::Escape);
    let f = home().join("liste.pdf");
    assert!(h.state_mut().export_list_to(&f, &o));
    assert!(std::fs::read(&f).unwrap().starts_with(b"%PDF"));
    // Supprimer un jour garde ses plans.
    click_label(&mut h, "Supprimer ce jour (ses plans restent) : Mardi");
    assert_eq!((h.state().project.days.len(), h.state().project.shots.len(), h.state().project.unplanned().len()), (1, 4, 4));
    // Onglet « Plan » : lieu et jour.
    let t = tile(&h, "2");
    click(&mut h, t);
    h.state_mut().tab = Tab::Shot;
    h.run_steps(3);
    shot(&mut h, "134-tournage-plan");
    // Double-clic : retour à la page.
    let t = tile(&h, "2");
    double_click(&mut h, t);
    assert!(!h.state().schedule);
}

#[test]
fn revisions_client() {
    let mut h = filled();
    let ids: Vec<u64> = h.state().project.shots.iter().map(|s| s.id).collect();
    let f = home().join("revisions.storycraft");
    run(&mut h, Cmd::Export);
    click_label(&mut h, "Pages de travail");
    click_label(&mut h, "Envoyer comme V1");
    h.run_steps(2);
    shot(&mut h, "135-envoyer");
    let s = match h.state().dialogs.last() {
        Some(Dialog::Export(a)) => a.send.clone().unwrap(),
        _ => panic!(),
    };
    assert_eq!(s.name, "V1");
    key(&mut h, Key::Escape);
    let pdf = home().join("envoi.pdf");
    // Un export ordinaire ne crée rien.
    assert!(h.state_mut().export_pdf_to(&pdf, "", None) && h.state().assets.1.revisions.is_empty());
    assert!(h.state_mut().send_pdf_to(&pdf, "", None, &s));
    assert_eq!(h.state().assets.1.revisions.len(), 1);
    assert!(h.state_mut().save_to(&f));
    assert_eq!(h.state_mut().change_of(ids[0]), None);
    // Les retours.
    h.state_mut().mutate("", |p| {
        p.shots[0].set_value("action", "Elle sort, finalement.".into());
        p.shots[1].items.clear();
        p.shots.remove(3);
        p.add_shot(3);
    });
    let new = h.state().project.shots[3].id;
    use storycraft_core::revision::Kind;
    let kinds: Vec<Option<Kind>> = [ids[0], ids[1], ids[2], new].into_iter().map(|i| h.state_mut().change_of(i)).collect();
    assert_eq!(kinds, [Some(Kind::Changed), Some(Kind::Changed), None, Some(Kind::New)]);
    h.run_steps(3);
    shot(&mut h, "136-marques");
    run(&mut h, Cmd::ToggleChanges);
    assert_eq!(h.state_mut().change_of(ids[0]), None);
    run(&mut h, Cmd::ToggleChanges);
    // Comparer, puis reprendre un plan.
    run(&mut h, Cmd::Revisions);
    h.run_steps(3);
    shot(&mut h, "137-comparer");
    click_label(&mut h, "Plan 1B · Modifié");
    h.run_steps(2);
    shot(&mut h, "138-comparer-dessin");
    click_label(&mut h, "Reprendre l'ancienne version de ce plan");
    assert!(!h.state().project.shots[1].items.is_empty());
    assert_eq!(h.state_mut().change_of(ids[1]), None);
    // Le plan supprimé se remet à sa place.
    h.run_steps(2);
    click_label(&mut h, "Plan 2 · supprimé");
    h.run_steps(2);
    click_label(&mut h, "Remettre ce plan");
    let order: Vec<u64> = h.state().project.shots.iter().map(|s| s.id).collect();
    assert_eq!(order, [ids[0], ids[1], ids[2], ids[3], new]);
    click_label(&mut h, "Fermer");
    run(&mut h, Cmd::Undo);
    run(&mut h, Cmd::Undo);
    assert!(h.state().project.shots[1].items.is_empty() && h.state().project.shot(ids[3]).is_none());
    // Deuxième envoi, avec ses pages en plus.
    run(&mut h, Cmd::Export);
    click_label(&mut h, "Envoyer comme V2");
    h.run_steps(2);
    shot(&mut h, "139-envoyer-v2");
    let s = match h.state().dialogs.last() {
        Some(Dialog::Export(a)) => a.send.clone().unwrap(),
        _ => panic!(),
    };
    key(&mut h, Key::Escape);
    let (x, tail) = h.state_mut().send_extras(&s, past::now());
    assert_eq!((x.marks.len(), tail.len()), (3, 1));
    assert!(h.state_mut().send_pdf_to(&pdf, "", Some(Default::default()), &s));
    assert_eq!(h.state_mut().change_of(ids[0]), None, "on suit depuis le dernier envoi");
    assert!(h.state_mut().save_to(&f));
    // Elles voyagent dans le fichier, sauf dans une copie à envoyer.
    let (_, a) = store::load(&f).unwrap();
    assert_eq!(a.1.revisions.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["V1", "V2"]);
    let g = home().join("copie.storycraft");
    assert!(h.state_mut().save_clean_to(&g));
    let (p, a) = store::load(&g).unwrap();
    assert!(a.1.is_empty() && p == h.state().project);
    assert!(!h.state_mut().save_clean_to(&f), "pas sur le projet ouvert");
    key(&mut h, Key::Escape);
    assert!(!store::load(&f).unwrap().1.1.is_empty());
    // Supprimer une révision.
    run(&mut h, Cmd::Revisions);
    h.run_steps(2);
    click_label(&mut h, "Supprimer cette révision…");
    click_label(&mut h, "Supprimer");
    assert_eq!(h.state().assets.1.revisions.len(), 1);
    assert!(h.state().dirty);
    // Une copie de V1 s'ouvre sans fichier.
    h.state_mut().dirty = false;
    h.run_steps(2);
    click_label(&mut h, "Ouvrir une copie");
    assert!(h.state().path.is_none() && h.state().project.shots.len() == 4);
}

#[test]
fn historique_de_la_03_repris() {
    let mut h = filled();
    let f = home().join("ancien.storycraft");
    assert!(h.state_mut().save_to(&f));
    let real = std::fs::canonicalize(&f).unwrap();
    let hash = real.to_string_lossy().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    let dir = home().join("versions").join(format!("{hash:016x}"));
    std::fs::create_dir_all(&dir).unwrap();
    let old = Project { title: "Ancienne".into(), ..h.state().project.clone() };
    std::fs::write(dir.join("1000.storycraft"), store::encode(&old, &Assets::default()).unwrap()).unwrap();
    // Encore ouvert, le fichier ne serait pas relu : son onglet passerait seulement devant.
    h.state_mut().go(After::Close);
    h.state_mut().open_path(&f);
    assert!(h.state().assets.1.versions.iter().any(|v| v.when == 1000));
    assert!(dir.exists(), "rien ne s'efface avant l'enregistrement");
    assert!(h.state_mut().save_to(&f));
    assert!(!dir.exists());
    let (_, a) = store::load(&f).unwrap();
    assert_eq!(a.1.versions.last().unwrap().project().unwrap().title, "Ancienne");
    // « Enregistrer sous » emmène l'historique, effacer le retire du fichier.
    let g = home().join("ailleurs.storycraft");
    assert!(h.state_mut().save_to(&g));
    assert!(store::load(&g).unwrap().1.1.versions.len() >= 2);
    run(&mut h, Cmd::Versions);
    h.run_steps(2);
    shot(&mut h, "140-historique");
    click_label(&mut h, "Effacer l'historique…");
    click_label(&mut h, "Effacer");
    h.state_mut().settings.versions = 0;
    assert!(h.state_mut().save_to(&g));
    assert!(store::load(&g).unwrap().1.1.versions.is_empty());
    h.state_mut().settings.versions = 40;
}

#[test]
fn presets_personnels() {
    let mut h = project();
    let root = home().join("mes-presets");
    let _ = std::fs::remove_dir_all(&root);
    h.state_mut().set_presets_dir(Some(root.clone()));
    let mine = Some(presets::CATEGORIES.len());
    h.state_mut().preset_cat = mine;
    h.run_steps(3);
    shot(&mut h, "141-presets-vide");
    // Nouveau dossier.
    click_label(&mut h, "Nouveau dossier");
    type_text(&mut h, "Décors");
    key(&mut h, Key::Enter);
    assert!(root.join("Décors").is_dir());
    assert_eq!(h.state().presets.folder.as_deref(), Some("Décors"));
    // Import dans le dossier affiché.
    let src = home().join("a-importer");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join("maison bleue.svg"), "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10'><path d='M0 5L5 0L10 5V10H0Z' fill='#2563eb'/><rect x='4' y='6' width='2' height='4' fill='#fff'/></svg>").unwrap();
    std::fs::write(src.join("logo.png"), test_png(80, 40)).unwrap();
    std::fs::write(src.join("faux.ai"), b"%!PS-Adobe-3.0 Illustrator").unwrap();
    h.state_mut().import_presets(&[src.join("maison bleue.svg"), src.join("logo.png"), src.join("faux.ai")]);
    h.run_steps(2);
    assert!(matches!(h.state().dialogs.last(), Some(Dialog::Message { text, .. }) if text.contains("faux.ai") && text.contains("SVG")), "le fichier refusé est expliqué");
    key(&mut h, Key::Escape);
    h.run_steps(3);
    shot(&mut h, "142-presets-dossier");
    let names: Vec<String> = h.state().user_presets.iter().map(|p| p.1.name.clone()).collect();
    assert_eq!(names, ["logo", "maison bleue"]);
    // Posé dans une case, le SVG est fait de tracés modifiables.
    let first = h.state().project.shots[0].id;
    let i = names.iter().position(|n| n == "maison bleue").unwrap();
    h.state_mut().drop_preset(&PresetRef::User(i), first, kurbo::Point::new(800.0, 450.0));
    assert_eq!(items(&h, 0)[0].children().len(), 2);
    let i = names.iter().position(|n| n == "logo").unwrap();
    h.state_mut().drop_preset(&PresetRef::User(i), first, kurbo::Point::new(300.0, 450.0));
    h.run_steps(3);
    shot(&mut h, "143-presets-poses");
    // L'image suit dans le fichier du projet, même sans le preset.
    let f = home().join("avec-presets.storycraft");
    assert!(h.state_mut().save_to(&f));
    let (p, a) = store::load(&f).unwrap();
    assert!(p.used_assets().iter().all(|k| a.get(k).is_some()) && p.used_assets().len() == 1);
    // Enregistrer une sélection range le preset dans le dossier affiché.
    run(&mut h, Cmd::SavePreset);
    key(&mut h, Key::Enter);
    assert_eq!(h.state().user_presets.iter().filter(|p| p.0.parent() == Some(&root.join("Décors"))).count(), 3);
    // Glisser un preset sur un dossier.
    h.state_mut().presets.folder = None;
    library::create_folder(&root, "Logos").unwrap();
    h.state_mut().reload_presets();
    h.run_steps(3);
    let tile = h.get_all_by_label("logo").last().unwrap().rect().center();
    let to = h.get_by_label("Logos").rect().center();
    shot(&mut h, "142b-presets-dossiers");
    drag(&mut h, tile, to);
    h.run_steps(3);
    assert!(root.join("Logos/logo.png").exists() && !root.join("Décors/logo.png").exists());
    // Filtrer par dossier ; chercher regarde partout.
    click_label(&mut h, "Logos");
    h.run_steps(2);
    assert!(h.query_by_label("maison bleue").is_none());
    h.state_mut().preset_query = "maison".into();
    h.run_steps(2);
    assert!(h.query_by_label("maison bleue").is_some());
    h.state_mut().preset_query.clear();
    // Ce que le Finder change apparaît au retour dans l'app.
    std::fs::write(root.join("depuis le finder.svg"), "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 9 9'><circle cx='4' cy='4' r='3'/></svg>").unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().presets_tick(&ctx);
    for focused in [false, true] {
        h.event(Event::WindowFocused(focused));
        h.input_mut().focused = focused;
        h.run_steps(2);
    }
    for _ in 0..100 {
        h.run_steps(1);
        if h.state().user_presets.iter().any(|p| p.1.name == "depuis le finder") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(h.state().user_presets.iter().any(|p| p.1.name == "depuis le finder"));
    // Partager : tout en un fichier, repris ailleurs.
    let pack = home().join("partage.storypresets");
    let files: Vec<PathBuf> = h.state().user_presets.iter().map(|p| p.0.clone()).collect();
    assert!(h.state_mut().export_presets_to(&pack, &root, &files));
    let other = home().join("autres-presets");
    let _ = std::fs::remove_dir_all(&other);
    h.state_mut().set_presets_dir(Some(other.clone()));
    assert!(h.state().user_presets.is_empty());
    h.state_mut().import_presets(std::slice::from_ref(&pack));
    assert_eq!((h.state().user_presets.len(), h.state().presets.folders.len()), (files.len(), 2));
    // Réglages.
    std::fs::write(other.join("abime.svg"), "<svg").unwrap();
    h.state_mut().settings_dialog(crate::settings::Page::Presets);
    h.run_steps(3);
    shot(&mut h, "144-reglages-presets");
    assert_eq!(h.state().presets.errors.len(), 1);
    key(&mut h, Key::Escape);
    // Supprimer un dossier.
    h.state_mut().delete_preset_folder("Logos");
    assert!(!other.join("Logos").exists() && h.state().user_presets.len() == files.len() - 1);
    h.state_mut().set_presets_dir(None);
    assert!(h.state().presets.root.ends_with("presets"));
}

#[test]
fn v04_en_anglais_et_en_clair() {
    let mut h = filled();
    h.state_mut().set_ui_lang(Some(Lang::EN));
    let ctx = h.ctx.clone();
    h.state_mut().settings.theme = store::Theme::Light;
    crate::theme::choose(&ctx, store::Theme::Light);
    let s = h.state().new_send();
    h.state_mut().record_send(&s);
    let ids: Vec<u64> = h.state().project.shots.iter().map(|s| s.id).collect();
    h.state_mut().mutate("", |p| {
        let d = p.add_day("");
        p.schedule(&ids[..3], Some(d), None);
        p.shots[0].place = "Studio".into();
        p.shots[1].duree = "?".into();
        p.shots[0].set_value("voix", "word ".repeat(40));
        p.target = "5 s".into();
    });
    run(&mut h, Cmd::ToggleSchedule);
    shot(&mut h, "150-en-tournage");
    run(&mut h, Cmd::ToggleSchedule);
    for (c, name) in [(Cmd::Check, "151-en-verifier"), (Cmd::Revisions, "152-en-revisions"), (Cmd::Versions, "153-en-versions"), (Cmd::Export, "154-en-export"), (Cmd::New, "155-en-nouveau")] {
        run(&mut h, c);
        h.run_steps(2);
        if name.contains("export") {
            h.state_mut().dialogs.pop();
            h.state_mut().export_list_dialog();
            h.run_steps(3);
            shot(&mut h, "154b-en-liste");
            h.state_mut().dialogs.pop();
            h.state_mut().export_args = None;
            run(&mut h, Cmd::Export);
            click_label(&mut h, "Send as V2");
            h.run_steps(2);
        }
        shot(&mut h, name);
        key(&mut h, Key::Escape);
    }
    h.state_mut().preset_cat = Some(presets::CATEGORIES.len());
    h.state_mut().tab = Tab::Page;
    h.state_mut().settings_dialog(crate::settings::Page::Presets);
    h.run_steps(3);
    shot(&mut h, "156-en-presets");
    key(&mut h, Key::Escape);
    h.state_mut().tab = Tab::Shot;
    h.state_mut().activate(Some(ids[0]));
    h.run_steps(3);
    shot(&mut h, "157-en-plan");
    let old = Project { lang: Lang::EN, ..h.state().project.clone() };
    let pages = list::scenes(&old, &Assets::default(), &list::Options::new(&old));
    assert!(!pages.is_empty());
    let _ = date::long(past::now(), Lang::EN);
    let miss: Vec<String> = i18n::missing().into_iter().filter(|m| !m.ends_with(" mm")).collect();
    assert!(miss.is_empty(), "{miss:?}");
    crate::theme::choose(&ctx, store::Theme::Dark);
}

// --- V0.5 ----------------------------------------------------------------------------------------

/// Point d'une surface (plan, gabarit ou plan au sol) à l'écran, de 0 à 1.
fn on_board(h: &H, id: u64, u: f64, v: f64) -> Pos2 {
    let r = h.state().project.board_rect(id);
    h.state().test_screen(id, kurbo::Point::new(r.width() * u, r.height() * v))
}

fn name_dialog(h: &mut H, name: &str) {
    if let Some(Dialog::Name { text, .. }) = h.state_mut().dialogs.last_mut() {
        *text = name.into();
    }
    h.run_steps(2);
    key(h, Key::Enter);
}

fn shot_mods(h: &mut H, p: Pos2, m: Modifiers) {
    h.event_modifiers(Event::PointerMoved(p), m);
    h.step();
    button(h, p, true, m);
    button(h, p, false, m);
    h.run_steps(25);
}

#[test]
fn gabarits_dans_l_interface() {
    let mut h = project();
    let ids: Vec<u64> = h.state().project.shots.iter().map(|s| s.id).collect();
    // Un sol dessiné dans le plan 1 devient un gabarit, appliqué à ce plan.
    key(&mut h, Key::M);
    let (a, b) = (at(&h, 0, 0.05, 0.7), at(&h, 0, 0.95, 0.9));
    drag(&mut h, a, b);
    key(&mut h, Key::V);
    run(&mut h, Cmd::NewMaster);
    name_dialog(&mut h, "Cuisine");
    let m = h.state().project.masters[0].id;
    assert!(items(&h, 0).is_empty());
    assert_eq!(h.state().project.shots[0].masters.len(), 1);
    assert_eq!(h.state().project.drawn(&h.state().project.shots[0]).len(), 1);
    // Glisser le gabarit du panneau sur le plan 2.
    h.state_mut().show_pane(crate::docks::Pane::Masters);
    h.run_steps(3);
    shot(&mut h, "140-gabarits-panneau");
    let from = h.get_by_label("Cuisine").rect().center();
    let to = at(&h, 1, 0.5, 0.5);
    drag(&mut h, from, to);
    assert_eq!(h.state().project.master_users(m), ids);
    // Dessiner dans le gabarit : tous ses plans suivent.
    let row = h.get_by_label("Cuisine").rect().center();
    double_click(&mut h, row);
    assert_eq!(h.state().editing(), Some(m));
    key(&mut h, Key::L);
    let (a, b) = (on_board(&h, m, 0.4, 0.2), on_board(&h, m, 0.6, 0.6));
    drag(&mut h, a, b);
    assert_eq!(h.state().project.master(m).unwrap().items.len(), 2);
    assert!(items(&h, 0).is_empty(), "rien dans le plan lui-même");
    shot(&mut h, "141-gabarit-edition");
    key(&mut h, Key::V);
    run(&mut h, Cmd::LeaveBoard);
    assert_eq!(h.state().editing(), None);
    assert_eq!(h.state().active, Some(ids[1]), "le plan actif d'avant");
    assert!(h.state().project.shots.iter().all(|s| h.state().project.drawn(s).len() == 2));
    // Un clic simple ne prend pas l'objet du gabarit (ici, sur le trait de l'ellipse).
    let p = at(&h, 1, 0.5, 0.2);
    click(&mut h, p);
    assert!(h.state().selection.is_empty());
    // ⇧⌘+clic le libère dans ce plan seulement.
    shot_mods(&mut h, p, Modifiers { shift: true, command: true, ..Default::default() });
    assert_eq!(items(&h, 1).len(), 1);
    assert_eq!(h.state().selection, vec![items(&h, 1)[0].id]);
    let local = items(&h, 1)[0].id;
    assert_eq!(h.state().project.released_from(ids[1], local).map(|x| x.0), Some(m));
    h.state_mut().tab = Tab::Properties;
    h.run_steps(3);
    shot(&mut h, "142-objet-libere");
    // Le gabarit change : le plan 1 suit, l'objet libéré du plan 2 non.
    let moved = |h: &H, i: usize| h.state().project.drawn(&h.state().project.shots[i]).iter().map(|n| n.bounds().unwrap().x0).fold(0.0, f64::max);
    let before = (moved(&h, 0), moved(&h, 1));
    h.state_mut().mutate("", |p| p.master_mut(m).unwrap().items[1].translate(kurbo::Vec2::new(100.0, 0.0)));
    h.run_steps(2);
    assert!(moved(&h, 0) > before.0 + 50.0 && (moved(&h, 1) - before.1).abs() < 1e-6);
    // Rétablir (panneau Propriétés) relie de nouveau l'objet.
    click_label(&mut h, "Rétablir");
    assert!(items(&h, 1).is_empty() && h.state().project.shots[1].masters[0].released.is_empty());
    // Placement propre au plan : agrandi et retourné.
    h.state_mut().mutate("", |p| {
        let u = &mut p.shots[1].masters[0];
        (u.scale, u.flip) = (0.5, true);
    });
    h.state_mut().tab = Tab::Shot;
    h.run_steps(3);
    shot(&mut h, "143-gabarit-place");
    // Supprimer le gabarit en gardant ses objets.
    h.state_mut().ask_delete_master(m);
    h.run_steps(2);
    assert!(matches!(h.state().dialogs.last(), Some(Dialog::DeleteMaster(_))));
    shot(&mut h, "144-supprimer-gabarit");
    click_label(&mut h, "Laisser les objets");
    assert!(h.state().project.masters.is_empty());
    assert_eq!((items(&h, 0).len(), items(&h, 1).len()), (2, 2));
    // Tout s'annule.
    run(&mut h, Cmd::Undo);
    assert_eq!(h.state().project.masters.len(), 1);
    // Thème clair : panneau des gabarits et page du gabarit.
    let ctx = h.ctx.clone();
    crate::theme::choose(&ctx, store::Theme::Light);
    h.run_steps(3);
    h.state_mut().edit_board(m);
    h.run_steps(4);
    shot(&mut h, "150-gabarit-clair");
    h.state_mut().leave_board();
    h.state_mut().set_ui_lang(Some(Lang::EN));
    h.run_steps(4);
    shot(&mut h, "151-gabarits-anglais");
    h.state_mut().set_ui_lang(Some(Lang::FR));
    crate::theme::choose(&ctx, store::Theme::Dark);
}

#[test]
fn plan_au_sol_dans_l_interface() {
    let mut h = project();
    let ids: Vec<u64> = h.state().project.shots.iter().map(|s| s.id).collect();
    h.state_mut().mutate("", |p| p.make_sequence(&ids, "Salon"));
    run(&mut h, Cmd::FloorPlan);
    let f = h.state().editing().expect("plan au sol ouvert");
    assert_eq!(h.state().project.floor(f).unwrap().seq, h.state().project.shots[0].seq);
    let preset = |name: &str| PresetRef::Builtin(presets::library().iter().position(|p| p.name == name).unwrap());
    let at_floor = |x: f64, y: f64| kurbo::Point::new(x, y);
    let person = preset("Personnage vu de dessus");
    h.state_mut().drop_preset(&person, f, at_floor(500.0, 600.0));
    h.state_mut().drop_preset(&person, f, at_floor(1100.0, 600.0));
    h.state_mut().drop_preset(&preset("Caméra vue de dessus, focale normale"), f, at_floor(800.0, 1000.0));
    let cam = h.state().selection[0];
    h.state_mut().drop_preset(&preset("Caméra vue de dessus, grand angle"), f, at_floor(800.0, 200.0));
    let cam2 = h.state().selection[0];
    let fl = h.state().project.floor(f).unwrap().clone();
    assert_eq!(fl.items.len(), 4);
    assert_eq!(fl.cameras.len(), 2, "les caméras sont reconnues");
    // Lier les caméras à leurs plans, puis l'axe des 180° entre les deux personnages.
    h.state_mut().mutate("", |p| {
        let x = p.floor_mut(f).unwrap();
        x.cameras.insert(cam, Some(ids[0]));
        x.cameras.insert(cam2, Some(ids[1]));
    });
    h.state_mut().selection = vec![fl.items[0].id, fl.items[1].id];
    h.state_mut().tab = Tab::Properties;
    h.run_steps(3);
    click_label(&mut h, "Définir l'axe des 180° entre ces deux objets");
    assert_eq!(h.state().project.wrong_side(h.state().project.floor(f).unwrap()), [cam2]);
    h.state_mut().selection = vec![cam];
    h.run_steps(3);
    shot(&mut h, "145-plan-au-sol");
    // Le numéro de la caméra mène au plan.
    let n = h.state().project.floor(f).unwrap().items.iter().find(|n| n.id == cam2).unwrap().clone();
    let badge = h.state().test_screen(f, storycraft_core::floor::badge_at(&n).unwrap());
    click(&mut h, badge);
    assert_eq!((h.state().editing(), h.state().active), (None, Some(ids[1])));
    // Imprimé avant la séquence, seulement si demandé.
    let p = &h.state().project;
    let pages: Vec<usize> = (0..p.page_count()).collect();
    let with = page::export_sent(p, &h.state().assets, &pages, None, &revision::Extras { floors: true, ..Default::default() }, Vec::new()).unwrap();
    let without = page::export_pdf(p, &h.state().assets).unwrap();
    assert!(with.len() > without.len());
    // Un plan au sol vide n'est pas proposé à l'export ; la séquence retirée le laisse sans séquence.
    let seq = h.state().project.shots[0].seq.unwrap();
    h.state_mut().mutate("", |p| p.dissolve_sequence(seq));
    assert!(h.state().project.floor_orphan(h.state().project.floor(f).unwrap()));
    run(&mut h, Cmd::Undo);
    assert!(!h.state().project.floor_orphan(h.state().project.floor(f).unwrap()));
}

#[test]
fn grille_de_perspective() {
    let mut h = project();
    let id = h.state().project.shots[0].id;
    h.state_mut().tab = Tab::Shot;
    h.run_steps(3);
    h.get_by_label("2 points").scroll_to_me();
    h.run_steps(3);
    click_label(&mut h, "2 points");
    let g = h.state().project.shots[0].persp.clone().expect("grille");
    assert_eq!(g.points.len(), 2);
    shot(&mut h, "146-perspective");
    // Déplacer le premier point de fuite, même hors de la case.
    let vp = h.state().test_screen(id, g.points[0]);
    drag(&mut h, vp, vp + vec2(30.0, -20.0));
    let moved = h.state().project.shots[0].persp.as_ref().unwrap().points[0];
    assert!((moved - g.points[0]).hypot() > 20.0, "{moved:?}");
    let vp = moved;
    // Une ligne tirée presque vers un point de fuite s'y aligne.
    h.state_mut().settings.snap = true;
    key(&mut h, Key::Backslash);
    let a = kurbo::Point::new(1200.0, 700.0);
    let dir = (vp - a).normalize();
    let b = a + dir * 500.0 + kurbo::Vec2::new(0.0, 6.0);
    let (pa, pb) = (h.state().test_screen(id, a), h.state().test_screen(id, b));
    drag(&mut h, pa, pb);
    let Kind::Path { paths, .. } = &items(&h, 0)[0].kind else { panic!() };
    let (s, e) = (paths[0].anchors[0].p, paths[0].anchors[1].p);
    assert!(((e - s).normalize().cross((vp - s).normalize())).abs() < 0.01, "aligné sur la fuyante");
    // ⌘ suspend le magnétisme.
    drag_mod(&mut h, pa, pb, Modifiers::COMMAND);
    let Kind::Path { paths, .. } = &items(&h, 0)[1].kind else { panic!() };
    let (s, e) = (paths[0].anchors[0].p, paths[0].anchors[1].p);
    assert!(((e - s).normalize().cross((vp - s).normalize())).abs() > 0.002);
    // Jamais exportée.
    let with = export::shot_image(&h.state().project, &h.state().assets, 0, 400.0, export::ImageKind::Png).unwrap();
    h.state_mut().mutate("", |p| p.shots[0].persp = None);
    let without = export::shot_image(&h.state().project, &h.state().assets, 0, 400.0, export::ImageKind::Png).unwrap();
    assert_eq!(with, without);
    run(&mut h, Cmd::Undo);
    // Copier la grille vers toute la séquence (ici : tous les plans).
    h.state_mut().mutate("", |p| {
        let g = p.shots[0].persp.clone();
        p.shots[1].persp = g;
    });
    assert_eq!(h.state().project.shots[1].persp, h.state().project.shots[0].persp);
    run(&mut h, Cmd::TogglePerspective);
    assert!(!h.state().settings.perspective);
    run(&mut h, Cmd::TogglePerspective);
}

#[test]
fn panneaux_modulables() {
    use crate::docks::Pane;
    let mut h = project();
    // Disposition d'origine : la liste à gauche, les panneaux à droite, comme avant.
    let rect = |h: &H, p: Pane| h.state().dock.find_tab(&p).and_then(|t| h.state().dock.leaf(t.node_path()).ok().map(|l| l.rect)).unwrap();
    let (list, props) = (rect(&h, Pane::Shots), rect(&h, Pane::Properties));
    assert!((list.width() - 172.0).abs() < 4.0 && (props.width() - 306.0).abs() < 4.0, "{list:?} {props:?}");
    // Fermer et rouvrir par le menu Fenêtre.
    run(&mut h, Cmd::Pane(Pane::Layers));
    assert!(!h.state().pane_open(Pane::Layers));
    run(&mut h, Cmd::Pane(Pane::Layers));
    assert!(h.state().pane_open(Pane::Layers));
    // Détacher en fenêtre flottante, qui reste dans la fenêtre de l'app.
    let path = h.state().dock.find_tab(&Pane::Presets).unwrap();
    h.state_mut().dock.detach_tab(path, egui::Rect::from_min_size(pos2(1300.0, 700.0), vec2(400.0, 500.0)));
    h.run_steps(4);
    shot(&mut h, "147-fenetre-flottante");
    assert!(h.state().pane_open(Pane::Presets));
    assert!(h.state().dock.iter_surfaces().count() > 1);
    // La zone de travail reste seule : un panneau déposé dessus va à côté.
    let ws = h.state().dock.main_surface().find_tab(&Pane::Workspace).unwrap().0;
    let path = h.state().dock.find_tab(&Pane::Page).unwrap();
    h.state_mut().dock.remove_tab(path);
    if let egui_dock::Node::Leaf(l) = &mut h.state_mut().dock.main_surface_mut()[ws] {
        l.tabs.push(Pane::Page);
    }
    h.run_steps(3);
    let ws = h.state().dock.main_surface().find_tab(&Pane::Workspace).unwrap().0;
    assert_eq!(h.state().dock.main_surface()[ws].tabs().unwrap(), [Pane::Workspace]);
    assert!(h.state().pane_open(Pane::Page));
    // La fenêtre rétrécit : seule la zone de travail perd de la place.
    run(&mut h, Cmd::Workspace(0));
    h.set_size(vec2(1200.0, 820.0));
    h.run_steps(4);
    let (list2, props2) = (rect(&h, Pane::Shots), rect(&h, Pane::Properties));
    assert!((list2.width() - list.width()).abs() < 3.0 && (props2.width() - props.width()).abs() < 3.0, "{list2:?} {props2:?}");
    h.set_size(vec2(1440.0, 900.0));
    h.run_steps(4);
    // Espaces de travail : fournis, enregistrés, rétablis.
    run(&mut h, Cmd::Workspace(1));
    assert!(h.state().pane_open(Pane::Layers) && !h.state().pane_open(Pane::Page));
    shot(&mut h, "148-espace-dessin");
    run(&mut h, Cmd::Pane(Pane::Fields));
    run(&mut h, Cmd::SaveWorkspace);
    name_dialog(&mut h, "Le mien");
    assert_eq!(h.state().space_names().last().map(String::as_str), Some("Le mien"));
    let k = h.state().space_names().len() - 1;
    run(&mut h, Cmd::Workspace(0));
    assert!(!h.state().pane_open(Pane::Fields) || h.state().active_space() == Some(0));
    run(&mut h, Cmd::Workspace(k));
    assert!(h.state().pane_open(Pane::Fields));
    run(&mut h, Cmd::Pane(Pane::Fields));
    run(&mut h, Cmd::ResetWorkspace);
    assert!(h.state().pane_open(Pane::Fields), "rétabli tel qu'enregistré");
    run(&mut h, Cmd::RenameWorkspace);
    name_dialog(&mut h, "Le nôtre");
    assert_eq!(h.state().space_names()[k], "Le nôtre");
    run(&mut h, Cmd::DeleteWorkspace);
    assert_eq!(h.state().space_names().len(), k);
    // Gardée d'un lancement à l'autre ; une disposition abîmée revient à celle par défaut.
    h.state_mut().persist_layout = true;
    run(&mut h, Cmd::Workspace(2));
    h.state_mut().save_layout();
    let file = store::data_dir().join("layout.json");
    let saved = std::fs::read_to_string(&file).unwrap();
    h.state_mut().dock = crate::docks::builtin("default");
    h.state_mut().load_layout();
    assert_eq!(h.state().active_space(), Some(2));
    assert!(h.state().pane_open(Pane::Shot) && !h.state().pane_open(Pane::Properties));
    std::fs::write(&file, saved.replace("\"version\":1", "\"version\":99")).unwrap();
    h.state_mut().load_layout();
    assert!(h.state().pane_open(Pane::Properties), "autre version : disposition par défaut");
    std::fs::write(&file, "{abîmé").unwrap();
    h.state_mut().load_layout();
    assert!(h.state().pane_open(Pane::Properties));
    let _ = std::fs::remove_file(&file);
    h.state_mut().persist_layout = false;
    // Panneaux masqués d'un coup, puis revenus.
    run(&mut h, Cmd::TogglePanels);
    h.run_steps(2);
    assert!(!h.state().show_panels);
    run(&mut h, Cmd::TogglePanels);
}

#[test]
fn fichier_d_une_version_plus_recente() {
    let mut h = project();
    let dir = home().join("plus-recent");
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = serde_json::to_value(&h.state().project).unwrap();
    v["format"] = 99.into();
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    z.start_file("project.json", zip::write::SimpleFileOptions::default()).unwrap();
    std::io::Write::write_all(&mut z, v.to_string().as_bytes()).unwrap();
    let path = dir.join("futur.storycraft");
    std::fs::write(&path, z.finish().unwrap().into_inner()).unwrap();
    h.state_mut().open_path(&path);
    h.run_steps(3);
    assert!(matches!(h.state().dialogs.last(), Some(Dialog::Newer(t)) if t.contains("plus récente")));
    shot(&mut h, "149-version-plus-recente");
    key(&mut h, Key::Escape);
    assert!(h.state().dialogs.is_empty());
}

// --- Onglets -------------------------------------------------------------------------------------

#[test]
fn onglets() {
    let mut h = filled();
    let a = home().join("onglet-a.storycraft");
    h.state_mut().set_slot(&page::Slot::Title, "Premier".into());
    assert!(h.state_mut().save_to(&a));
    // Un seul projet : pas de barre d'onglets, la place reste au travail.
    assert!(!h.state().tabs_shown());
    run(&mut h, Cmd::AddShot);
    let n = h.state().project.shots.len();
    let active = h.state().active;

    // Un nouveau projet prend un onglet ; le premier, modifié, est écrit dans son fichier.
    h.state_mut().new_project(Setup::default());
    h.run_steps(3);
    assert_eq!((h.state().docs.len(), h.state().front), (2, Some(1)));
    assert!(h.state().tabs_shown() && h.state().history.undo.is_empty());
    assert_eq!(store::load(&a).unwrap().0.shots.len(), n, "enregistrement automatique en quittant l'onglet");
    h.state_mut().set_slot(&page::Slot::Title, "Second".into());
    h.run_steps(3);
    shot(&mut h, "150-onglets");

    // Retour au premier : projet, plan actif et historique sont intacts.
    click_label(&mut h, "onglet-a");
    assert_eq!(h.state().front, Some(0));
    assert_eq!((h.state().project.title.as_str(), h.state().project.shots.len(), h.state().active), ("Premier", n, active));
    run(&mut h, Cmd::Undo);
    assert_eq!(h.state().project.shots.len(), n - 1);
    // Le second, sans fichier, a laissé une copie de récupération.
    let rec = h.state().docs[1].recovery_path.clone();
    assert_eq!(store::load(&rec).unwrap().0.title, "Second");
    // ⌥⌘→ : onglet suivant, en boucle.
    h.key_press_modifiers(Modifiers { alt: true, ..Modifiers::COMMAND }, Key::ArrowRight);
    h.run_steps(3);
    assert_eq!(h.state().project.title, "Second");
    run(&mut h, Cmd::NextTab);
    assert_eq!(h.state().project.title, "Premier");
    // Les projets ouverts sont dans le menu Fenêtre.
    let st = h.state().menu_state();
    assert_eq!((st.tabs.clone(), st.tab), (vec!["onglet-a".to_string(), "Second".to_string()], Some(0)));
    run(&mut h, Cmd::GoTab(1));
    assert_eq!(h.state().project.title, "Second");
    // Un fichier déjà ouvert ne s'ouvre pas deux fois : son onglet passe devant.
    h.state_mut().open_path(&a);
    assert_eq!((h.state().docs.len(), h.state().front, h.state().project.title.as_str()), (2, Some(0), "Premier"));

    // L'accueil laisse les projets ouverts ; leurs copies de récupération n'y sont pas proposées.
    h.state_mut().show_home();
    h.run_steps(3);
    assert!(!h.state().open && h.state().tabs_shown());
    assert!(!h.state().recoveries.contains(&rec));
    shot(&mut h, "151-accueil-onglets");
    click_label(&mut h, "Second");
    assert!(h.state().open && h.state().project.title == "Second");

    // Fermer un onglet modifié : la question nomme le projet.
    run(&mut h, Cmd::Close);
    assert!(matches!(h.state().dialogs.last(), Some(Dialog::Unsaved(After::Close))));
    h.get_by_label("« Second » a des modifications qui ne sont pas enregistrées.");
    shot(&mut h, "152-fermer-onglet");
    click_label(&mut h, "Ne pas enregistrer");
    assert_eq!((h.state().docs.len(), h.state().front, h.state().project.title.as_str()), (1, Some(0), "Premier"));
    assert!(!rec.exists(), "la copie de récupération part avec l'onglet");
    assert!(!h.state().tabs_shown());
}

#[test]
fn quitter_avec_plusieurs_onglets() {
    let mut h = project();
    h.state_mut().set_slot(&page::Slot::Title, "Un".into());
    h.state_mut().new_project(Setup::default());
    h.state_mut().set_slot(&page::Slot::Title, "Deux".into());
    h.state_mut().new_project(Setup::default());
    h.run_steps(3);
    // Le troisième, intact, se ferme d'un clic sur sa croix ; l'onglet affiché devient le précédent.
    assert_eq!((h.state().docs.len(), h.state().front), (3, Some(2)));
    let r = h.get_by_label("Sans titre").rect();
    click(&mut h, pos2(r.max.x - 13.0, r.center().y));
    assert_eq!((h.state().docs.len(), h.state().front, h.state().project.title.as_str()), (2, Some(1), "Deux"));
    // Quitter : chaque projet modifié est proposé à l'enregistrement, l'un après l'autre.
    run(&mut h, Cmd::Quit);
    assert!(matches!(h.state().dialogs.last(), Some(Dialog::Unsaved(After::Quit))));
    h.get_by_label("« Deux » a des modifications qui ne sont pas enregistrées.");
    click_label(&mut h, "Ne pas enregistrer");
    assert_eq!((h.state().docs.len(), h.state().project.title.as_str()), (1, "Un"));
    assert!(matches!(h.state().dialogs.last(), Some(Dialog::Unsaved(After::Quit))));
    // Annuler : l'app reste ouverte, avec ce projet.
    click_label(&mut h, "Annuler");
    assert!(h.state().dialogs.is_empty() && h.state().open && h.state().dirty);
    // L'enregistrer, puis quitter : plus rien à demander.
    let f = home().join("onglet-un.storycraft");
    assert!(h.state_mut().save_to(&f));
    run(&mut h, Cmd::Quit);
    assert!(h.state().dialogs.is_empty());
}
