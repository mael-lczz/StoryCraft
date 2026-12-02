//! Le serveur MCP complet, message par message.

use serde_json::{Value, json};
use std::path::PathBuf;
use storycraft_mcp::{Server, Session, tools};

fn server() -> Server {
    // Réglages et bibliothèques de l'utilisateur hors de portée.
    static HOME: std::sync::Once = std::sync::Once::new();
    // SAFETY: fait une seule fois, avant toute lecture de la variable par les tests.
    HOME.call_once(|| unsafe { std::env::set_var("STORYCRAFT_HOME", std::env::temp_dir().join(format!("storycraft-mcp-home-{}", std::process::id()))) });
    // Un test qui passe en anglais ne change pas la langue des autres.
    storycraft_core::i18n::set_ui(storycraft_core::Lang::FR);
    let mut s = Session::default();
    Server::new(Box::new(move |n: &str, a: &Value| tools::call(&mut s, n, a)))
}

fn send(s: &mut Server, method: &str, params: Value) -> Value {
    s.message(json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})).unwrap()
}

/// Résultat d'un outil, ou son message d'erreur.
fn try_call(s: &mut Server, name: &str, args: Value) -> Result<Value, String> {
    let r = send(s, "tools/call", json!({"name": name, "arguments": args}));
    let c = &r["result"]["content"][0];
    if r["result"]["isError"] == json!(true) {
        return Err(c["text"].as_str().unwrap().into());
    }
    Ok(if c["type"] == "image" { c["data"].clone() } else { serde_json::from_str(c["text"].as_str().unwrap()).unwrap() })
}
fn call(s: &mut Server, name: &str, args: Value) -> Value {
    try_call(s, name, args.clone()).unwrap_or_else(|e| panic!("{name} {args} : {e}"))
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("storycraft-mcp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn protocole() {
    let mut s = server();
    let r = send(&mut s, "initialize", json!({"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "t", "version": "0"}}));
    assert_eq!(r["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(r["result"]["serverInfo"]["name"], "storycraft");
    assert_eq!(send(&mut s, "initialize", json!({"protocolVersion": "1999-01-01"}))["result"]["protocolVersion"], "2025-06-18");
    assert!(s.message(json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
    assert_eq!(send(&mut s, "ping", json!({}))["result"], json!({}));
    assert_eq!(send(&mut s, "inconnu", json!({}))["error"]["code"], -32601);
    assert_eq!(send(&mut s, "tools/call", json!({"name": "rm"}))["error"]["code"], -32602);
    let mut out = Vec::new();
    s.serve(&b"\n{pas du json\n{\"jsonrpc\":\"2.0\",\"id\":\"a\",\"method\":\"ping\"}"[..], &mut out).unwrap();
    let lines: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!((lines.len(), lines[0]["error"]["code"].as_i64(), lines[1]["id"].as_str()), (2, Some(-32700), Some("a")));
}

#[test]
fn schemas() {
    let defs = tools::definitions();
    let mut names: Vec<&str> = defs.as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    for t in defs.as_array().unwrap() {
        let props = t["inputSchema"]["properties"].as_object().unwrap();
        for r in t["inputSchema"]["required"].as_array().unwrap() {
            assert!(props.contains_key(r.as_str().unwrap()), "{} : {r}", t["name"]);
        }
        // Chaque outil existe : jamais « Outil inconnu ».
        let mut s = Session::default();
        let e = tools::call(&mut s, t["name"].as_str().unwrap(), &json!({}));
        assert!(!e.is_err_and(|e| e.contains("Outil inconnu")), "{}", t["name"]);
    }
    let n = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), n);
}

#[test]
fn storyboard_complet() {
    let d = dir("complet");
    let mut s = server();
    assert_eq!(call(&mut s, "get_project", json!({}))["open"], false);
    assert!(try_call(&mut s, "add_shots", json!({"shots": [{}]})).unwrap_err().contains("new_project"));
    let p = call(&mut s, "new_project", json!({"title": "Café", "ratio": "2.39:1", "per_page": 4, "orientation": "landscape"}));
    assert_eq!((p["shots"].as_array().unwrap().len(), p["per_page"].as_u64()), (2, Some(4)));
    // Les plans vierges sont remplacés ; champ par libellé, durée numérique.
    let r = call(&mut s, "add_shots", json!({"shots": [
        {"duration": 3, "values": {"Action": "Léa entre", "valeur": "Plan large"}},
        {"duration": "2,5 s", "number": "1B", "values": {"Voix off": "Bonjour"}},
        {}, {}, {},
    ]}));
    assert_eq!(r["shots"][1]["number"], "1B");
    let id = r["shots"][0]["shot_id"].as_u64().unwrap();
    let h = r["frame_height"].as_f64().unwrap();
    assert!((h - 1600.0 / 2.39).abs() < 0.1);
    let p = call(&mut s, "get_project", json!({}));
    assert_eq!((p["shots"].as_array().unwrap().len(), p["pages"].as_u64(), p["total_duration"].as_str()), (5, Some(2), Some("5,5 s")));
    assert_eq!(p["shots"][0]["values"], json!({"action": "Léa entre", "valeur": "Plan large"}));
    assert_eq!(p["shots"][1]["values"], json!({"voix": "Bonjour"}));

    let found = call(&mut s, "list_presets", json!({"query": "femme debout profil"}));
    let preset = found["presets"][0]["name"].as_str().unwrap().to_string();
    std::fs::write(d.join("fond.png"), tiny_png(40, 10)).unwrap();
    let r = call(&mut s, "draw", json!({"shot_id": id, "items": [
        {"type": "rect", "x": 0, "y": 500, "w": 1600, "h": 200, "fill": "#dddddd", "stroke": "none", "name": "Sol"},
        {"type": "preset", "preset": preset, "x": 400, "y": 350, "h": 400, "flip": "h"},
        {"type": "ellipse", "x": 900, "y": 100, "w": 200, "h": 200, "dash": [20, 10]},
        {"type": "polygon", "x": 1200, "y": 100, "w": 200, "h": 200, "sides": 5, "rotate": 30},
        {"type": "line", "x": 500, "y": 300, "x2": 800, "y2": 300, "stroke": "#e8401c", "arrow_end": true},
        {"type": "path", "d": "M 0 0 Q 100 200 300 100 Z"},
        {"type": "path", "points": [[10, 10], [50, 90], [90, 10]], "closed": true},
        {"type": "text", "text": "CAFÉ", "x": 800, "y": 20, "align": "center", "bold": true},
        {"type": "image", "path": d.join("fond.png")},
    ]}));
    let ids: Vec<u64> = r["items"].as_array().unwrap().iter().map(|i| i["id"].as_u64().unwrap()).collect();
    assert_eq!(ids.len(), 9);
    let shot = call(&mut s, "get_shot", json!({"shot_id": id}));
    let items = shot["items"].as_array().unwrap();
    assert_eq!(items[0]["type"], "image", "l'image de fond passe derrière");
    assert_eq!((items[0]["x"].as_f64(), items[0]["w"].as_f64()), (Some(0.0), Some(1600.0)));
    let by = |id: u64| items.iter().find(|i| i["id"] == id).unwrap();
    assert!((by(ids[1])["h"].as_f64().unwrap() - 400.0).abs() < 1.0);
    let text = by(ids[7]);
    assert!((text["x"].as_f64().unwrap() + text["w"].as_f64().unwrap() / 2.0 - 800.0).abs() < 0.2);

    let r = call(&mut s, "update_items", json!({"shot_id": id, "items": [
        {"id": ids[2], "center": [300, 300], "scale": 2, "fill": "#ff0000"},
        {"id": ids[7], "text": "BAR", "size": 100, "order": "back", "locked": true},
    ]}));
    let e = &r["items"][0];
    assert_eq!((e["x"].as_f64(), e["w"].as_f64(), e["fill"].as_str()), (Some(100.0), Some(400.0), Some("#ff0000")));
    assert_eq!(call(&mut s, "get_shot", json!({"shot_id": id}))["items"][0]["text"], "BAR");
    assert!(try_call(&mut s, "update_items", json!({"shot_id": id, "items": [{"id": ids[7], "dx": 5}]})).unwrap_err().contains("verrouillé"));
    assert!(try_call(&mut s, "delete_items", json!({"shot_id": id, "ids": [ids[7]]})).unwrap_err().contains("verrouillé"));
    assert_eq!(call(&mut s, "delete_items", json!({"shot_id": id, "ids": [ids[5], ids[6]]}))["remaining"], 7);

    for args in [json!({"shot_id": id}), json!({"page": 2, "width": 300}), json!({})] {
        let png = call(&mut s, "render", args);
        assert!(png.as_str().unwrap().starts_with("iVBOR"));
    }
    assert!(try_call(&mut s, "render", json!({"page": 3})).is_err());

    let copy = call(&mut s, "duplicate_shot", json!({"shot_id": id}))["shot_id"].as_u64().unwrap();
    let order = call(&mut s, "move_shot", json!({"shot_id": copy, "position": 5}))["order"].clone();
    assert_eq!(order[5], copy);
    assert_eq!(call(&mut s, "move_shot", json!({"shot_id": copy, "position": 0}))["order"][0], copy);
    call(&mut s, "delete_shots", json!({"shot_ids": [copy]}));
    call(&mut s, "undo", json!({}));
    assert_eq!(call(&mut s, "get_project", json!({}))["shots"].as_array().unwrap().len(), 6);

    let f = call(&mut s, "set_fields", json!({"fields": [
        {"id": "SFX", "visible": false}, {"label": "Lumière", "options": ["Jour", "Nuit"], "position": 0}, {"id": "musique", "remove": true},
    ]}));
    assert_eq!(f["fields"][0]["label"], "Lumière");
    let long = "mot ".repeat(400);
    let r = call(&mut s, "update_shots", json!({"shots": [{"shot_id": id, "values": {"lumiere": "Jour", "action": long}}]}));
    assert_eq!(r["overflowing_texts"][0], json!({"shot_id": id, "field": "action"}));
    call(&mut s, "set_layout", json!({"template": "6 cases 16:9, page portrait", "ratio": "4:3"}));

    // Fichiers : extension ajoutée, rien d'écrasé sans accord.
    let path = d.join("projet");
    assert!(try_call(&mut s, "save_project", json!({})).is_err());
    assert!(try_call(&mut s, "new_project", json!({})).unwrap_err().contains("save_project"));
    assert!(call(&mut s, "save_project", json!({"path": path}))["saved"].as_str().unwrap().ends_with("projet.storycraft"));
    call(&mut s, "save_project", json!({}));
    let pdf = d.join("a.pdf");
    call(&mut s, "export_pdf", json!({"path": pdf}));
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
    assert!(try_call(&mut s, "export_pdf", json!({"path": pdf})).unwrap_err().contains("existe déjà"));
    call(&mut s, "export_pdf", json!({"path": pdf, "overwrite": true}));
    assert!(try_call(&mut s, "export_pdf", json!({"path": "relatif.pdf"})).unwrap_err().contains("absolu"));
    call(&mut s, "new_project", json!({"shots": [{"duration": "1"}]}));
    call(&mut s, "save_project", json!({"path": d.join("autre")}));
    let p = call(&mut s, "open_project", json!({"path": d.join("projet.storycraft")}));
    assert_eq!((p["title"].as_str(), p["shots"].as_array().unwrap().len()), (Some("Café"), 6));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn erreurs_sans_effet() {
    let mut s = server();
    call(&mut s, "new_project", json!({}));
    let p = call(&mut s, "get_project", json!({}));
    let id = p["shots"][0]["shot_id"].clone();
    for (tool, args) in [
        ("add_shots", json!({"shots": [{"duration": "3"}, {"duration": "bientôt"}]})),
        ("add_shots", json!({"shots": [{"values": {"couleur": "x"}}]})),
        ("add_shots", json!({"shots": [{"duree": "3"}]})),
        ("update_shots", json!({"shots": [{"shot_id": 999}]})),
        ("draw", json!({"shot_id": id, "items": [{"type": "rect", "x": 0, "y": 0, "w": 5, "h": 5}, {"type": "rect", "x": 0}]})),
        ("draw", json!({"shot_id": id, "items": [{"type": "rect", "x": 0, "y": 0, "w": -5, "h": 5}]})),
        ("draw", json!({"shot_id": id, "items": [{"type": "rect", "x": 0, "y": 0, "w": 5, "h": 5, "color": "red"}]})),
        ("draw", json!({"shot_id": id, "items": [{"type": "rect", "x": 0, "y": 0, "w": 5, "h": 5, "fill": "rouge"}]})),
        ("draw", json!({"shot_id": id, "items": [{"type": "path", "d": "pas un chemin"}]})),
        ("draw", json!({"shot_id": id, "items": [{"type": "path", "d": "M 0 0 L 1e300 0"}]})),
        ("draw", json!({"shot_id": id, "items": [{"type": "path", "points": [[1, 1]]}]})),
        ("draw", json!({"shot_id": id, "items": [{"type": "preset", "preset": "licorne"}]})),
        ("draw", json!({"shot_id": id, "items": [{"type": "image", "data": "AAAA"}]})),
        ("draw", json!({"shot_id": id, "items": [{"type": "image", "path": "/etc/hosts"}]})),
        ("draw", json!({"shot_id": id, "items": [{"type": "sphère"}]})),
        ("update_items", json!({"shot_id": id, "items": [{"id": 12345, "dx": 1}]})),
        ("set_layout", json!({"per_page": 5})),
        ("set_layout", json!({"ratio": "0:9"})),
        ("set_layout", json!({"ratio": "grand"})),
        ("set_layout", json!({"template": "inconnu"})),
        ("set_fields", json!({"fields": [{"id": "inconnu", "visible": true}]})),
        ("delete_items", json!({"shot_id": id})),
        ("render", json!({"shot_id": id, "page": 1})),
        ("get_project", json!({"x": 1})),
    ] {
        assert!(try_call(&mut s, tool, args.clone()).is_err(), "{tool} {args}");
        assert_eq!(call(&mut s, "get_project", json!({})), p, "{tool} {args}");
    }
    // Le dernier plan supprimé laisse un plan vierge.
    let all: Vec<&Value> = p["shots"].as_array().unwrap().iter().map(|s| &s["shot_id"]).collect();
    call(&mut s, "delete_shots", json!({"shot_ids": all}));
    assert_eq!(call(&mut s, "get_project", json!({}))["shots"].as_array().unwrap().len(), 1);
}

#[test]
fn chemins_svg_tordus() {
    let mut s = server();
    let p = call(&mut s, "new_project", json!({}));
    let id = &p["shots"][0]["shot_id"];
    for d in ["", "Z", "M", "M 0 0", "M 0 0 Z", "M 0 0 Z Z", "M 0 0 Z L 5 5", "M 0 0 L 9 9 Z C 1 2 3 4 5 6", "M0 0 A 5 5 0 1 1 9 9 M 4 4", "L 5 5", "M 0 0 M 1 1 T 4 4", "M0,0 l 5,5 z l 3,3 z q 1 1 2 2"] {
        let r = try_call(&mut s, "draw", json!({"shot_id": id, "items": [{"type": "path", "d": d}]}));
        assert!(!r.as_ref().is_err_and(|e| e.contains("interne")), "« {d} » : {r:?}");
    }
    call(&mut s, "render", json!({"shot_id": id}));
}

fn tiny_png(w: u32, h: u32) -> Vec<u8> {
    let mut p = tiny_skia::Pixmap::new(w, h).unwrap();
    p.fill(tiny_skia::Color::from_rgba8(80, 120, 200, 255));
    p.encode_png().unwrap()
}

#[test]
fn sequences_et_exports() {
    let mut s = server();
    call(&mut s, "new_project", json!({"title": "Film", "shots": [
        {"sequence": "Cuisine", "duration": "2"}, {"duration": "3"}, {"sequence": "Rue", "duration": "4"}, {"sequence": "cuisine"},
    ]}));
    let p = call(&mut s, "get_project", json!({}));
    let numbers = |p: &Value| p["shots"].as_array().unwrap().iter().map(|s| s["number"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(numbers(&p), ["1A", "1B", "1C", "2A"], "un plan rejoint sa séquence");
    assert_eq!((p["sequences"][0]["name"].as_str(), p["sequences"][0]["duration"].as_str()), (Some("Cuisine"), Some("5 s")));
    let ids: Vec<u64> = p["shots"].as_array().unwrap().iter().map(|s| s["shot_id"].as_u64().unwrap()).collect();
    assert!(try_call(&mut s, "set_sequences", json!({"sequences": [{"name": "x", "shot_ids": [ids[0], ids[2]]}]})).unwrap_err().contains("se suivre"));
    assert!(try_call(&mut s, "set_sequences", json!({"sequences": [{"shot_ids": [ids[0]]}, {"shot_ids": [ids[0]]}]})).is_err());
    let r = call(&mut s, "set_sequences", json!({"sequences": [{"name": "A", "shot_ids": [ids[2], ids[1]]}]}));
    assert_eq!(numbers(&r), ["1", "1A", "1B", "2"]);
    call(&mut s, "update_shots", json!({"shots": [{"shot_id": ids[1], "sequence": ""}]}));
    assert_eq!(call(&mut s, "get_project", json!({}))["sequences"][0]["shot_ids"], json!([ids[2]]));

    let d = dir("exports");
    let r = call(&mut s, "export_images", json!({"folder": d, "format": "jpg", "width": 320, "shot_ids": [ids[0], ids[3]]}));
    assert_eq!(r["exported"].as_array().unwrap().len(), 2);
    assert!(std::fs::read(r["exported"][0].as_str().unwrap()).unwrap().starts_with(&[0xff, 0xd8]));
    assert!(try_call(&mut s, "export_images", json!({"folder": d, "format": "jpg", "width": 320})).unwrap_err().contains("existe déjà"));
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2, "rien n'est écrit si un fichier existe");
    call(&mut s, "export_csv", json!({"path": d.join("plans")}));
    let t = std::fs::read_to_string(d.join("plans.csv")).unwrap();
    assert_eq!(t.lines().count(), 5);
    assert!(try_call(&mut s, "export_pdf", json!({"path": d.join("a.pdf"), "pages": "9"})).unwrap_err().contains("Pages"));
    assert_eq!(call(&mut s, "export_pdf", json!({"path": d.join("a.pdf"), "pages": "2"}))["pages"], 1);

    let p = call(&mut s, "set_layout", json!({"language": "en", "template": "4 frames 16:9, landscape page"}));
    assert_eq!(p["per_page"], 4);
    let p = call(&mut s, "get_project", json!({}));
    assert_eq!((p["language"].as_str(), p["fields"][1]["label"].as_str()), (Some("en"), Some("Text")));
    call(&mut s, "update_shots", json!({"shots": [{"shot_id": ids[0], "values": {"Shot size": "Close-up"}}]}));
    call(&mut s, "draw", json!({"shot_id": ids[0], "items": [{"type": "preset", "preset": "Speech bubble"}]}));
    assert!(try_call(&mut s, "set_layout", json!({"language": "xx"})).is_err());
    assert_eq!(call(&mut s, "list_presets", json!({"category": "Arrows"}))["presets"].as_array().unwrap().len(), 60);
}

/// En anglais, rien de ce que l'agent lit n'est resté en français.
#[test]
fn outils_en_anglais() {
    use storycraft_core::{Lang, i18n};
    std::thread::spawn(|| {
        let mut s = server();
        i18n::set_ui(Lang::EN);
        let text = tools::definitions().to_string() + &send(&mut s, "initialize", json!({})).to_string();
        // « floor plan » est de l'anglais.
        let text = text.replace("loor plan", "").replace("loor_plan", "");
        let fr: Vec<&str> = text.split(|c: char| !c.is_alphabetic()).filter(|w| ["plan", "plans", "champ", "champs", "fichier", "défaut", "pour", "dans", "avec", "objet"].contains(w)).collect();
        assert!(fr.is_empty(), "{fr:?}");
        assert!(text.contains("Draw") && text.contains("Characters"));
        i18n::set_ui(Lang::FR);
    })
    .join()
    .unwrap();
}

/// Outils de la V0.3.
#[test]
fn nouveautes_v03() {
    let mut s = server();
    let d = dir("v03");
    let r = call(&mut s, "new_project", json!({"title": "Nuit", "page_format": "a3", "palette": ["#ff0000", "#00ff00", "#ff0000"], "subtitle": "Teaser", "shots": [
        {"duration": "2", "status": "approved", "sequence": "Rue", "values": {"action": "Paul entre"}},
        {"values": {"action": "Paul sort"}},
    ]}));
    assert_eq!((r["page_format"].as_str(), r["palette"].as_array().unwrap().len(), r["subtitle"].as_str()), (Some("a3"), 2, Some("Teaser")));
    assert_eq!(r["shots"][0]["status"], "approved");
    let ids: Vec<u64> = r["shots"].as_array().unwrap().iter().map(|x| x["shot_id"].as_u64().unwrap()).collect();
    assert_eq!(call(&mut s, "set_layout", json!({"page_format": "screen", "orientation": "landscape"}))["page_format"], "screen");
    assert!(try_call(&mut s, "set_layout", json!({"palette": ["rouge"]})).is_err());
    call(&mut s, "update_shots", json!({"shots": [{"shot_id": ids[1], "status": "done"}]}));
    // Opacité.
    let r = call(&mut s, "draw", json!({"shot_id": ids[0], "items": [{"type": "rect", "x": 10, "y": 10, "w": 200, "h": 100, "fill": "#ff0000", "opacity": 0.4}]}));
    let id = r["items"][0]["id"].as_u64().unwrap();
    assert_eq!(call(&mut s, "get_shot", json!({"shot_id": ids[0]}))["items"][0]["opacity"], 0.4);
    call(&mut s, "update_items", json!({"shot_id": ids[0], "items": [{"id": id, "opacity": 1}]}));
    assert!(call(&mut s, "get_shot", json!({"shot_id": ids[0]}))["items"][0].get("opacity").is_none());
    // Rechercher et remplacer.
    let r = call(&mut s, "find_replace", json!({"find": "paul"}));
    assert_eq!((r["matches"].as_u64(), r["found"][0]["field"].as_str()), (Some(2), Some("action")));
    assert_eq!(call(&mut s, "find_replace", json!({"find": "Paul", "replace": "Léa", "case_sensitive": true}))["replaced"], 2);
    assert_eq!(call(&mut s, "find_replace", json!({"find": "Paul"}))["matches"], 0);
    assert!(try_call(&mut s, "find_replace", json!({"find": ""})).is_err());
    // Exports.
    for ext in ["fcpxml", "edl"] {
        let p = d.join(format!("Nuit.{ext}"));
        let r = call(&mut s, "export_timeline", json!({"path": p, "fps": 23.976, "width": 320, "overwrite": ext == "edl"}));
        assert_eq!((r["shots"].as_u64(), r["shots_without_duration"].as_u64()), (Some(2), Some(1)));
        assert!(p.exists());
    }
    assert!(try_call(&mut s, "export_timeline", json!({"path": d.join("Nuit.fcpxml"), "width": 320})).is_err(), "images déjà là");
    assert!(try_call(&mut s, "export_timeline", json!({"path": d.join("x.fcpxml"), "fps": 12})).is_err());
    call(&mut s, "export_pdf", json!({"path": d.join("pres.pdf"), "presentation": true}));
    assert!(std::fs::read(d.join("pres.pdf")).unwrap().starts_with(b"%PDF"));
    // Imports.
    let csv = d.join("plans.csv");
    call(&mut s, "export_csv", json!({"path": csv}));
    let r = call(&mut s, "import_csv", json!({"path": csv, "position": 0}));
    assert_eq!((r["shots"].as_array().unwrap().len(), r["new_fields"].as_array().unwrap().len()), (2, 0));
    let png = d.join("a.png");
    std::fs::write(&png, tiny_png(16, 9)).unwrap();
    assert_eq!(call(&mut s, "import_images", json!({"paths": [png, png]}))["shots"].as_array().unwrap().len(), 2);
    let file = d.join("source.storycraft");
    call(&mut s, "save_project", json!({"path": file}));
    call(&mut s, "new_project", json!({"title": "Autre"}));
    let r = call(&mut s, "import_shots", json!({"path": file}));
    assert_eq!(r["shots"].as_array().unwrap().len(), 6);
    let p = call(&mut s, "get_project", json!({}));
    assert_eq!((p["shots"].as_array().unwrap().len(), p["sequences"].as_array().unwrap().len()), (6, 2));
    assert!(p["shots"].as_array().unwrap().iter().any(|x| x["status"] == "done"));
    assert!(try_call(&mut s, "import_shots", json!({"path": file, "shot_ids": [9999]})).is_err());
    call(&mut s, "undo", json!({}));
    assert_eq!(call(&mut s, "get_project", json!({}))["shots"].as_array().unwrap().len(), 2);
}

#[test]
fn nouveautes_v04() {
    let mut s = server();
    let d = dir("v04");
    let r = call(&mut s, "new_project", json!({"title": "Pub", "target_duration": "10 s", "voice_rate": 150, "shots": [
        {"duration": "2", "place": "Studio", "sequence": "Rue", "values": {"voix": "mot ".repeat(20)}},
        {"duration": "20", "sequence": "Fin", "values": {"action": "Paul sort"}},
        {"values": {"action": "Noir"}},
    ]}));
    assert_eq!((r["target_duration"].as_str(), r["voice_rate"].as_u64(), r["shots"][0]["place"].as_str()), (Some("10 s"), Some(150), Some("Studio")));
    let ids: Vec<u64> = r["shots"].as_array().unwrap().iter().map(|x| x["shot_id"].as_u64().unwrap()).collect();
    assert!(try_call(&mut s, "set_layout", json!({"target_duration": "longtemps"})).is_err());
    assert!(try_call(&mut s, "set_layout", json!({"voice_rate": 5})).is_err());
    // Contrôle.
    let r = call(&mut s, "check_project", json!({}));
    let checks: Vec<&str> = r["issues"].as_array().unwrap().iter().map(|x| x["check"].as_str().unwrap()).collect();
    for c in ["empty_frame", "no_duration", "voice", "target"] {
        assert!(checks.contains(&c), "{checks:?}");
    }
    assert_eq!((r["voices"][0]["seconds"].as_f64(), r["voices"][0]["over"].as_f64()), (Some(8.0), Some(6.0)));
    // Durée visée d'une séquence, gardée d'un appel à l'autre.
    let seqs = |t: Option<&str>| {
        let mut a = json!({"name": "Rue", "shot_ids": [ids[0]]});
        if let Some(t) = t {
            a["target_duration"] = t.into();
        }
        json!({"sequences": [a, {"name": "Fin", "shot_ids": [ids[1], ids[2]]}]})
    };
    call(&mut s, "set_sequences", seqs(Some("3 s")));
    let r = call(&mut s, "set_sequences", seqs(None));
    assert_eq!(r["sequences"][0]["target_duration"], "3 s");
    // Plan de tournage et liste.
    let r = call(&mut s, "set_schedule", json!({"days": [{"name": "Mardi", "date": "12 mars", "shot_ids": [ids[1], ids[0]]}, {"shot_ids": []}]}));
    assert_eq!((r["days"][0]["shot_ids"].clone(), r["days"][1]["name"].as_str(), r["unplanned_shot_ids"].clone()), (json!([ids[1], ids[0]]), Some("Jour 2"), json!([ids[2]])));
    assert!(try_call(&mut s, "set_schedule", json!({"days": [{"shot_ids": [ids[0], ids[0]]}]})).is_err());
    assert!(try_call(&mut s, "set_schedule", json!({"days": [{"shot_ids": [9999]}]})).is_err());
    assert_eq!(call(&mut s, "get_project", json!({}))["schedule"]["days"][0]["date"], "12 mars");
    let pdf = d.join("liste.pdf");
    let r = call(&mut s, "export_shot_list", json!({"path": pdf, "fields": ["Action"], "status": true}));
    assert_eq!((r["shots"].as_u64(), r["fields_without_room"].as_u64()), (Some(3), Some(0)));
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
    assert!(try_call(&mut s, "export_shot_list", json!({"path": pdf})).is_err(), "le fichier existe");
    assert!(try_call(&mut s, "export_shot_list", json!({"path": d.join("x.pdf"), "order": "autre"})).is_err());
    // Champ lu.
    call(&mut s, "set_fields", json!({"fields": [{"id": "voix", "spoken": false}]}));
    assert_eq!(call(&mut s, "check_project", json!({}))["voices"], json!([]));
    // Révisions.
    assert!(call(&mut s, "get_changes", json!({}))["hint"].is_string());
    let f = d.join("pub.storycraft");
    call(&mut s, "save_project", json!({"path": f}));
    let (p, mut a) = storycraft_core::store::load(&f).unwrap();
    a.1.send(&p, "V1", "").unwrap();
    storycraft_core::store::save(&f, &p, &a).unwrap();
    call(&mut s, "open_project", json!({"path": f}));
    call(&mut s, "update_shots", json!({"shots": [{"shot_id": ids[1], "duration": "4", "place": "Parc"}]}));
    call(&mut s, "delete_shots", json!({"shot_ids": [ids[2]]}));
    let r = call(&mut s, "get_changes", json!({}));
    assert_eq!((r["since"].as_str(), r["shots"][0]["change"].as_str(), r["shots"][0]["what"].clone(), r["removed"].as_array().unwrap().len()), (Some("V1"), Some("changed"), json!(["durée"]), 1));
    assert!(try_call(&mut s, "get_changes", json!({"revision": "V9"})).is_err());
    // Un agent ne perd pas le passé du projet en l'enregistrant.
    call(&mut s, "save_project", json!({}));
    assert_eq!(storycraft_core::store::load(&f).unwrap().1.1.revisions.len(), 1);
    call(&mut s, "set_schedule", json!({"days": []}));
    assert_eq!(call(&mut s, "get_project", json!({}))["schedule"]["days"], json!([]));
}

#[test]
fn nouveautes_v05() {
    let mut s = server();
    let d = dir("v05");
    let r = call(&mut s, "new_project", json!({"title": "Gabarits", "shots": [{"sequence": "Cuisine"}, {"sequence": "Cuisine"}, {}]}));
    let ids: Vec<u64> = r["shots"].as_array().unwrap().iter().map(|x| x["shot_id"].as_u64().unwrap()).collect();
    // Un décor dessiné une fois, partagé par deux plans.
    let m = call(&mut s, "add_master", json!({"name": "Décor"}))["master_id"].as_u64().unwrap();
    call(&mut s, "draw", json!({"shot_id": m, "items": [{"type": "rect", "x": 0, "y": 600, "w": 1600, "h": 100, "fill": "#cccccc"}]}));
    call(&mut s, "apply_master", json!({"master_id": m, "shot_ids": [ids[0], ids[1]], "scale": 1.5, "flip": true}));
    let p = call(&mut s, "get_project", json!({}));
    assert_eq!(p["masters"][0]["shot_ids"], json!([ids[0], ids[1]]));
    assert_eq!((p["shots"][1]["masters"][0]["scale"].as_f64(), p["shots"][1]["masters"][0]["flip"].as_bool()), (Some(1.5), Some(true)));
    assert!(p["shots"][2].get("masters").is_none());
    // Le gabarit se lit et se voit comme un plan.
    assert_eq!(call(&mut s, "get_shot", json!({"shot_id": m}))["items"].as_array().unwrap().len(), 1);
    assert!(call(&mut s, "render", json!({"shot_id": m})).is_string());
    // Un personnage à partir d'objets d'un plan, basé sur le décor.
    let r = call(&mut s, "draw", json!({"shot_id": ids[2], "items": [{"type": "ellipse", "x": 700, "y": 300, "w": 100, "h": 100}]}));
    let item = r["items"][0]["id"].as_u64().unwrap();
    let c = call(&mut s, "add_master", json!({"name": "Paul", "from_shot_id": ids[2], "item_ids": [item], "base_id": m}))["master_id"].as_u64().unwrap();
    assert_eq!(call(&mut s, "get_shot", json!({"shot_id": ids[2]}))["items"], json!([]));
    assert!(try_call(&mut s, "update_master", json!({"master_id": m, "base_id": c})).is_err(), "boucle");
    call(&mut s, "update_master", json!({"master_id": c, "name": "Paul de face"}));
    // Supprimer le décor en laissant ses objets : le plan 3 garde son apparence.
    let before = call(&mut s, "render", json!({"shot_id": ids[2]}));
    call(&mut s, "update_master", json!({"master_id": m, "delete": "detach"}));
    assert_eq!(call(&mut s, "render", json!({"shot_id": ids[2]})), before);
    assert_eq!(call(&mut s, "get_project", json!({}))["masters"].as_array().unwrap().len(), 1);
    call(&mut s, "apply_master", json!({"master_id": c, "shot_ids": [ids[2]], "detach": true}));
    assert_eq!(call(&mut s, "get_shot", json!({"shot_id": ids[2]}))["items"].as_array().unwrap().len(), 2);
    // Plan au sol de la séquence : caméras liées et axe des 180°.
    let f = call(&mut s, "floor_plan", json!({"sequence": "Cuisine"}))["floor_id"].as_u64().unwrap();
    let r = call(&mut s, "draw", json!({"shot_id": f, "items": [
        {"type": "preset", "preset": "Personnage vu de dessus", "x": 500, "y": 600},
        {"type": "preset", "preset": "Personnage vu de dessus", "x": 1100, "y": 600},
        {"type": "preset", "preset": "Caméra vue de dessus, focale normale", "x": 800, "y": 1000},
        {"type": "preset", "preset": "Caméra vue de dessus, grand angle", "x": 800, "y": 200},
    ]}));
    let it: Vec<u64> = r["items"].as_array().unwrap().iter().map(|x| x["id"].as_u64().unwrap()).collect();
    let r = call(&mut s, "floor_plan", json!({"sequence": "cuisine", "cameras": [{"item_id": it[2], "shot_id": ids[0]}, {"item_id": it[3], "shot_id": ids[1]}], "axis": [it[0], it[1]]}));
    assert_eq!(r["floor_id"].as_u64(), Some(f));
    assert_eq!(r["cameras_across_axis"], json!([it[3]]));
    assert!(try_call(&mut s, "floor_plan", json!({"sequence": "Inconnue"})).is_err());
    assert!(try_call(&mut s, "floor_plan", json!({"axis": [it[0]]})).is_err());
    // Grille de perspective : jamais dans les exports.
    call(&mut s, "set_perspective", json!({"shot_ids": [ids[0], ids[1]], "points": [[-300, 380], [1900, 380]], "density": 30}));
    let p = call(&mut s, "get_project", json!({}));
    assert_eq!(p["shots"][0]["perspective"]["points"], json!([[-300.0, 380.0], [1900.0, 380.0]]));
    assert!(try_call(&mut s, "set_perspective", json!({"shot_ids": [ids[0]], "points": [[0, 0], [1, 1], [2, 2], [3, 3]]})).is_err());
    call(&mut s, "set_perspective", json!({"shot_ids": [ids[1]], "points": []}));
    assert!(call(&mut s, "get_project", json!({}))["shots"][1].get("perspective").is_none());
    // Le PDF avec le plan au sol a une page de plus.
    let (a, b) = (d.join("a.pdf"), d.join("b.pdf"));
    call(&mut s, "export_pdf", json!({"path": a}));
    call(&mut s, "export_pdf", json!({"path": b, "floor_plans": true}));
    // Deux pages de plans, plus le plan au sol devant la séquence.
    let count = |p: &std::path::Path| String::from_utf8_lossy(&std::fs::read(p).unwrap()).contains("/Count 3");
    assert!(!count(&a) && count(&b));
}
