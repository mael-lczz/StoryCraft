//! La mise en page tient dans toutes les combinaisons, quel que soit le texte.

use kurbo::{Point, Rect};
use storycraft_core::fonts::{self, FontId};
use storycraft_core::layout::{MIN_FIT, MIN_FONT, page_size};
use storycraft_core::page::{Page, Slot, build};
use storycraft_core::scene::Op;
use storycraft_core::*;

const EPS: f64 = 1e-6;

fn ratios() -> Vec<Ratio> {
    let mut v = Ratio::PRESETS.to_vec();
    v.extend([Ratio { w: 1.85, h: 1.0 }, Ratio { w: 3.0, h: 1.0 }, Ratio { w: 1.0, h: 3.0 }]);
    v
}

fn field_sets() -> Vec<(&'static str, Vec<FieldDef>)> {
    let all = Setup::default().fields;
    let mut few = all.clone();
    few.iter_mut().for_each(|f| f.visible = matches!(f.id.as_str(), "action" | "valeur"));
    let mut none = all.clone();
    none.iter_mut().for_each(|f| f.visible = false);
    let mut below = all.clone();
    below.iter_mut().for_each(|f| f.visible = f.place == Place::Below);
    let mut tech = all.clone();
    tech.iter_mut().for_each(|f| f.visible = f.place == Place::Technical);
    let mut many = all.clone();
    for (i, (label, place, lines)) in [
        ("Commentaires de la réalisatrice", Place::Below, 3),
        ("Décor", Place::Below, 1),
        ("Accessoires et costumes", Place::Below, 2),
        ("Lumière", Place::Technical, 1),
        ("Ouverture du diaphragme", Place::Technical, 1),
    ]
    .into_iter()
    .enumerate()
    {
        many.push(FieldDef { id: format!("champ{i}"), label: label.into(), place, kind: FieldKind::Text, options: vec![], visible: true, lines, spoken: None });
    }
    vec![("tous", all), ("peu", few), ("aucun", none), ("textes", below), ("techniques", tech), ("seize", many)]
}

/// Parcourt toutes les mises en page.
fn each(mut f: impl FnMut(&str, &str, Setup)) {
    for orientation in [Orientation::Portrait, Orientation::Landscape] {
        for ratio in ratios() {
            for per_page in PER_PAGE {
                for (set, fields) in field_sets() {
                    let name = format!("{orientation:?} {} x{per_page} {set}", ratio.label());
                    f(&name, set, Setup { page: PageFormat::A4, orientation, ratio, per_page, fields });
                }
            }
        }
    }
}

fn inside(a: Rect, b: Rect) -> bool {
    a.x0 >= b.x0 - EPS && a.y0 >= b.y0 - EPS && a.x1 <= b.x1 + EPS && a.y1 <= b.y1 + EPS
}
fn overlap(a: Rect, b: Rect) -> bool {
    let i = a.intersect(b);
    i.width() > 1e-3 && i.height() > 1e-3
}

/// Boîtes d'encre (hauteur des capitales, jambages) de tous les textes.
fn texts(page: &Page) -> Vec<(Rect, f64, String)> {
    page.scene
        .ops
        .iter()
        .filter_map(|op| {
            let Op::Text { text, font, size, m, .. } = op else { return None };
            let t = m.translation();
            Some((Rect::new(t.x, t.y - size * 0.73, t.x + fonts::width(*font, *size, text), t.y + size * 0.21), *size, text.clone()))
        })
        .collect()
}

fn check(name: &str, p: &Project, l: &Layout) -> Vec<Page> {
    let paper = Rect::new(0.0, 0.0, l.page_w, l.page_h);
    (0..p.page_count())
        .map(|i| {
            let page = build(p, l, &Assets::default(), i, None);
            for c in &page.cells {
                assert!(inside(c.rect, paper), "{name} : case hors page");
                assert!(inside(c.frame, c.rect), "{name} : image hors case");
                let r = c.frame.width() / c.frame.height();
                assert!((r / p.setup.ratio.value() - 1.0).abs() < 1e-9, "{name} : ratio {r}");
            }
            for (k, a) in page.cells.iter().enumerate() {
                assert!(page.cells[k + 1..].iter().all(|b| !overlap(a.rect, b.rect)), "{name} : cases superposées");
            }
            for (k, z) in page.zones.iter().enumerate() {
                assert!(z.rect.width() > 4.0 && z.rect.height() > 4.0, "{name} : zone {:?} trop petite {:?}", z.slot, z.rect);
                assert!(z.font >= MIN_FIT - EPS, "{name} : corps {} dans {:?}", z.font, z.slot);
                assert!(inside(z.rect, paper), "{name} : zone hors page");
                assert!(page.zones[k + 1..].iter().all(|o| !overlap(z.rect, o.rect)), "{name} : {:?} chevauche une zone", z.slot);
                if z.slot != Slot::Title {
                    assert_eq!(page.cells.iter().filter(|c| inside(z.rect, c.rect)).count(), 1, "{name} : {:?} {:?} sort de sa case", z.slot, z.rect);
                }
                assert!(page.cells.iter().all(|c| !overlap(z.rect, c.frame)), "{name} : {:?} chevauche l'image", z.slot);
            }
            let texts = texts(&page);
            for (k, (r, size, t)) in texts.iter().enumerate() {
                assert!(*size >= MIN_FIT - EPS, "{name} : « {t} » en corps {size}");
                assert!(inside(*r, paper), "{name} : « {t} » sort de la page");
                let header = r.y1 < layout::MARGIN + layout::HEADER;
                assert!(header || page.cells.iter().any(|c| inside(*r, c.rect)), "{name} : « {t} » sort de sa case {r:?}");
                assert!(page.cells.iter().all(|c| !overlap(*r, c.frame)), "{name} : « {t} » sur l'image");
                for (o, _, u) in &texts[k + 1..] {
                    assert!(!overlap(*r, *o), "{name} : « {t} » chevauche « {u} »");
                }
            }
            page
        })
        .collect()
}

fn project(setup: Setup, fill: impl Fn(&FieldDef, usize) -> String) -> Project {
    let n = setup.per_page as usize + 1;
    let mut p = Project { shots: Vec::new(), title: "L’été où tout a basculé".into(), ..Project::new(setup) };
    for i in 0..n {
        p.add_shot(i);
        for f in p.setup.fields.clone() {
            p.shots[i].set_value(&f.id, fill(&f, i));
        }
        p.shots[i].duree = "12,5 s".into();
    }
    p
}

#[test]
fn toutes_les_combinaisons_vides() {
    let mut n = 0;
    each(|name, set, setup| {
        let l = layout(&setup);
        assert_eq!((l.page_w, l.page_h), page_size(setup.page, setup.orientation));
        assert_eq!(l.cells.len(), setup.per_page as usize, "{name}");
        assert!(l.font >= MIN_FONT, "{name} : corps {}", l.font);
        if set != "seize" {
            assert_eq!(l.dropped, (0, 0), "{name} : champs retirés");
        }
        check(name, &project(setup, |_, _| String::new()), &l);
        n += 1;
    });
    assert_eq!(n, 2 * 9 * 5 * 6);
}

#[test]
fn toutes_les_combinaisons_remplies() {
    each(|name, _, setup| {
        let l = layout(&setup);
        let p = project(setup, |f, i| {
            if !f.options.is_empty() {
                return f.options.iter().max_by_key(|o| o.chars().count()).unwrap().clone();
            }
            ["Élodie s’arrête net devant la porte ; elle hésite.", "", "Le bœuf → à droite, « cœur »"][i % 3].into()
        });
        check(name, &p, &l);
    });
}

/// Les champs par défaut tiennent partout ; l'image garde une taille utile et les cases sont remplies.
#[test]
fn compositions_equilibrees() {
    each(|name, set, setup| {
        if set != "tous" {
            return;
        }
        let l = layout(&setup);
        assert_eq!(l.dropped, (0, 0), "{name}");
        let c = l.cells[0];
        let bare = c.width().min((c.height() - layout::head_h(l.font)) * setup.ratio.value());
        assert!(l.frame.width() >= bare * 0.35, "{name} : image de {:.0} pour {:.0} possibles", l.frame.width(), bare);
        let used = (l.frame.area() + l.tech.area() + l.below.area()) / c.area();
        assert!(used > 0.6, "{name} : case remplie à {:.0} %", used * 100.0);
        if setup.per_page <= 2 {
            assert!(l.font >= 8.5, "{name} : corps {}", l.font);
        }
    });
}

#[test]
fn seize_champs_signales() {
    let fields = field_sets().pop().unwrap().1;
    for per_page in [1, 2] {
        for ratio in ratios() {
            let l = layout(&Setup { fields: fields.clone(), per_page, ratio, ..Default::default() });
            assert_eq!(l.dropped, (0, 0), "16 champs tiennent à {per_page} par page en {}", ratio.label());
        }
    }
    // Là où tout ne tient pas, les champs retirés ne sont pas dessinés, les autres le sont.
    each(|name, set, setup| {
        if set != "seize" {
            return;
        }
        let l = layout(&setup);
        let p = project(setup, |_, _| String::new());
        let page = build(&p, &l, &Assets::default(), 0, None);
        let drawn = page.zones.iter().filter(|z| matches!(&z.slot, Slot::Field(id, _) if *id == p.shots[0].id)).count();
        assert_eq!(drawn, 16 - l.dropped.0 - l.dropped.1, "{name}");
    });
}

#[test]
fn textes_tres_longs() {
    let long = "Élodie traverse lentement la pièce, s’arrête, regarde par la fenêtre → puis repart. ".repeat(8);
    let mot = "anticonstitutionnellement".repeat(30);
    let lignes = "Une ligne\n\nUne autre ligne\r\nEncore une\n".repeat(10);
    let nfd = "E\u{301}lodie a\u{300} la fene\u{302}tre, garc\u{327}on, noe\u{308}l. ".repeat(20);
    assert!(long.chars().count() > 500 && nfd.chars().count() > 500);
    for (kind, text) in [("long", &long), ("mot", &mot), ("lignes", &lignes), ("nfd", &nfd)] {
        each(|name, set, setup| {
            // Combinaisons clés : la matrice complète est déjà couverte plus haut.
            if !matches!(set, "tous" | "seize") {
                return;
            }
            let name = format!("{name} {kind}");
            let l = layout(&setup);
            let mut p = project(setup, |_, _| text.clone());
            p.title = text.clone();
            p.shots[0].num = Some(text.clone());
            p.shots[0].duree = text.clone();
            let pages = check(&name, &p, &l);
            let z = &pages[0].zones;
            assert!(z.iter().any(|z| z.slot == Slot::Title && z.overflow), "{name} : titre");
            let (a, b) = (Slot::Num(p.shots[0].id), Slot::Duration(p.shots[0].id));
            assert!(z.iter().any(|z| z.slot == a && z.overflow), "{name} : numéro");
            assert!(z.iter().any(|z| z.slot == b && z.overflow), "{name} : durée");
            for z in z.iter().filter(|z| matches!(z.slot, Slot::Field(..))) {
                assert!(z.overflow || p.setup.per_page <= 2, "{name} : débordement non signalé dans {:?}", z.slot);
            }
            for (_, _, t) in texts(&pages[0]) {
                assert!(!t.contains('\u{301}') && !t.contains('\n'), "{name} : « {t} »");
            }
        });
    }
}

#[test]
fn texte_court_jamais_signale() {
    each(|name, set, setup| {
        if set != "tous" {
            return;
        }
        let l = layout(&setup);
        let p = project(setup, |f, _| if f.place == Place::Technical { "Gros plan".into() } else { "Il entre.".into() });
        for page in check(name, &p, &l) {
            assert!(page.zones.iter().all(|z| !z.overflow), "{name}");
        }
    });
}

#[test]
fn texte_masque_pendant_la_saisie() {
    let p = project(Setup::default(), |f, _| format!("Valeur de {}", f.id));
    let l = layout(&p.setup);
    let slot = Slot::Field(p.shots[0].id, "action".into());
    let page = build(&p, &l, &Assets::default(), 0, Some(&slot));
    assert_eq!(texts(&page).iter().filter(|t| t.2 == "Valeur de action").count(), 1, "seul le 2e plan reste visible");
    assert!(page.zones.iter().any(|z| z.slot == slot));
}

#[test]
fn reglages_aberrants_sans_panique() {
    for per_page in [0, 3, 5, 7, 12, 40, 255] {
        for ratio in [Ratio { w: 0.0, h: 0.0 }, Ratio { w: f64::NAN, h: 1.0 }, Ratio { w: 1000.0, h: 1.0 }, Ratio { w: 1.0, h: 1000.0 }] {
            for (_, fields) in field_sets() {
                let s = Setup { page: PageFormat::A4, per_page, ratio, fields, orientation: Orientation::Landscape };
                let l = layout(&s);
                let p = project(s, |_, _| "x".into());
                for i in 0..p.page_count() {
                    build(&p, &l, &Assets::default(), i, None);
                }
            }
        }
    }
}

// --- Retour à la ligne ---------------------------------------------------------------------------

#[test]
fn retour_a_la_ligne() {
    let w = |t: &str, max: f64| fonts::wrap(FontId::Regular, 10.0, t, max);
    assert_eq!(w("", 50.0), vec![""]);
    assert_eq!(w("a\n\nb", 50.0), vec!["a", "", "b"]);
    for t in ["anticonstitutionnellement".repeat(5), "un deux trois quatre cinq six sept".into(), "mot suivi   d'espaces      multiples".into()] {
        for max in [12.0, 30.0, 77.0, 200.0] {
            let lines = w(&t, max);
            assert!(lines.iter().all(|l| fonts::width(FontId::Regular, 10.0, l) <= max + EPS && !l.starts_with(' ')), "{lines:?}");
            let squash = |s: &str| s.split_whitespace().collect::<String>();
            assert_eq!(squash(&lines.concat()), squash(&t));
        }
    }
    // Pas de « ? », « : » ou « » » seul en début de ligne.
    let t = "« Tu es sûr que c'est ici ? » Oui : certain !";
    for max in (40..200).map(f64::from) {
        for l in w(t, max) {
            assert!(!l.starts_with(['?', '»', ':', '!']) && !l.ends_with('«'), "{max} : « {l} »");
        }
    }
}

#[test]
fn texte_nfd_dessine_comme_nfc() {
    let (nfd, nfc) = ("E\u{301}te\u{301}, garc\u{327}on", "Été, garçon");
    assert_eq!(fonts::width(FontId::Regular, 10.0, nfd), fonts::width(FontId::Regular, 10.0, nfc));
    let (a, b) = (fonts::shape(FontId::Regular, nfd), fonts::shape(FontId::Regular, nfc));
    assert_eq!(a.iter().map(|g| g.gid).collect::<Vec<_>>(), b.iter().map(|g| g.gid).collect::<Vec<_>>());
    // Les plages couvrent le texte d'origine : il reste extractible du PDF.
    assert_eq!(a.iter().map(|g| &nfd[g.range.clone()]).collect::<String>(), nfd);
}

#[test]
fn points_de_suspension() {
    let t = "Élodie s’arrête net devant la porte";
    for max in (0..250).map(f64::from) {
        let s = fonts::ellipsize(FontId::Regular, 10.0, t, max);
        assert!(fonts::width(FontId::Regular, 10.0, &s) <= max + EPS);
        assert!(s == t || s.is_empty() || s.ends_with('…'));
    }
    assert_eq!(fonts::ellipsize(FontId::Regular, 10.0, t, 1e9), t);
    let start = std::time::Instant::now();
    fonts::ellipsize(FontId::Regular, 10.0, &"é".repeat(200_000), 300.0);
    assert!(start.elapsed().as_secs() < 2);
}

/// Chaque format de page : cases dans la page, image et champs lisibles, rien qui se chevauche.
#[test]
fn formats_de_page() {
    for page in PageFormat::ALL {
        for orientation in [Orientation::Portrait, Orientation::Landscape] {
            for per_page in PER_PAGE {
                for ratio in Ratio::PRESETS {
                    let setup = Setup { page, orientation, per_page, ratio, ..Default::default() };
                    let l = layout(&setup);
                    let name = format!("{page:?} {orientation:?} {per_page} {}", ratio.label());
                    assert_eq!((l.page_w, l.page_h), page_size(page, orientation), "{name}");
                    assert_eq!(l.page_w > l.page_h, orientation == Orientation::Landscape, "{name}");
                    assert!(l.font >= MIN_FONT, "{name}");
                    let area = Rect::new(0.0, 0.0, l.page_w, l.page_h);
                    for c in &l.cells {
                        assert!(area.contains_rect(*c), "{name}");
                        for r in [l.frame, l.tech, l.below] {
                            assert!(c.inflate(0.01, 0.01).contains_rect(r + c.origin().to_vec2()), "{name} {r:?}");
                        }
                    }
                    // L'A4 avec tous les champs tient partout ; une page de même taille ou plus grande aussi.
                    if page == PageFormat::A3 {
                        assert_eq!(l.dropped, (0, 0), "{name}");
                    }
                }
            }
        }
    }
    let (a4, a3) = (page_size(PageFormat::A4, Orientation::Portrait), page_size(PageFormat::A3, Orientation::Landscape));
    assert!((a3.0 - 2.0 * a4.0).abs() < 0.01 && (a3.1 - a4.1).abs() < 0.01);
    for t in store::builtin_templates_in(Lang::FR) {
        for page in PageFormat::ALL {
            let l = layout(&Setup { page, ..t.setup.clone() });
            assert_eq!(l.dropped, (0, 0), "{} {page:?}", t.name);
        }
    }
}

/// Couverture, logo, champs techniques masqués ; les pages du projet ne changent pas.
#[test]
fn presentation() {
    use page::{Presentation, presentation};
    for format in PageFormat::ALL {
        let mut p = Project::create(Setup { page: format, ..Default::default() }, Lang::EN, 5);
        p.title = "Un titre très long ".repeat(12);
        p.cover.subtitle = "Film publicitaire".into();
        p.cover.credits = "Client : X\n\nRéalisation : Y".into();
        p.shots[0].duree = "3".into();
        p.shots[0].set_value("valeur", "VALEUR-CACHEE".into());
        let mut a = Assets::default();
        let mut img = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(40, 20, image::Rgb([200, 0, 0])).write_to(&mut img, image::ImageFormat::Png).unwrap();
        p.cover.logo = Some(a.import(&img.into_inner()).unwrap());
        let before = p.clone();
        let all = presentation(&p, &a, &[0, 1, 2], &Presentation::default(), &Default::default());
        assert_eq!(all.len(), 4);
        let has = |s: &scene::Scene, t: &str| s.ops.iter().any(|o| matches!(o, scene::Op::Text { text, .. } if text.contains(t)));
        let images = |s: &scene::Scene| s.ops.iter().filter(|o| matches!(o, scene::Op::Image { .. })).count();
        assert!(has(&all[0], "Film publicitaire") && has(&all[0], "Réalisation") && has(&all[0], "5 shots"));
        assert_eq!(all.iter().map(images).collect::<Vec<_>>(), [1, 1, 1, 1]);
        assert!(!has(&all[1], "VALEUR-CACHEE"));
        for o in &all[0].ops {
            if let scene::Op::Text { m, .. } = o {
                let c = m.as_coeffs();
                assert!(c[4] >= 0.0 && c[5] > 0.0 && c[5] < all[0].h, "{format:?}");
            }
        }
        let plain = presentation(&p, &a, &[1], &Presentation { cover: false, logo: false, hide_technical: false }, &Default::default());
        assert_eq!((plain.len(), images(&plain[0])), (1, 0));
        assert_eq!(p, before);
        assert!(page::export_presentation(&p, &a, &[0], &Presentation::default()).unwrap().starts_with(b"%PDF"));
    }
}

/// Un objet estompé l'est d'un bloc, et l'aperçu garde les découpes.
#[test]
fn opacite_d_un_bloc() {
    let mut p = Project::default();
    let sq = |x: f64, c: Rgba| Node::path("C", rect_path(Rect::new(x, 200.0, x + 400.0, 600.0)), Style { stroke: None, fill: Some(c), ..Default::default() });
    let mut g = Node::group("G", vec![sq(200.0, Rgba::rgb(0, 0, 0)), sq(400.0, Rgba::rgb(0, 0, 255))]);
    g.opacity = 0.5;
    let mut solo = sq(1000.0, Rgba::rgb(255, 0, 0));
    solo.opacity = 0.2;
    p.shots[0].items = vec![g, solo];
    let a = Assets::default();
    let at = |p: &Project, x: f64| export::color_at(p, &a, 0, Point::new(x, 400.0)).unwrap().0;
    let near = |a: [u8; 4], b: [u8; 3]| a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 2);
    assert!(near(at(&p, 300.0), [127, 127, 127]), "{:?}", at(&p, 300.0));
    // Là où les deux carrés se recouvrent, celui du dessous ne transparaît pas.
    assert!(near(at(&p, 500.0), [127, 127, 255]), "{:?}", at(&p, 500.0));
    assert!(near(at(&p, 700.0), [127, 127, 255]));
    assert!(near(at(&p, 1100.0), [255, 204, 204]), "{:?}", at(&p, 1100.0));
    p.shots[0].items[0].opacity = 0.0;
    assert!(near(at(&p, 500.0), [255, 255, 255]));
    // Fond et trait d'un même objet : le fond ne se voit pas sous le trait.
    let mut both = Node::path("B", rect_path(Rect::new(200.0, 200.0, 800.0, 600.0)), Style { stroke: Some(Rgba::rgb(0, 0, 0)), fill: Some(Rgba::rgb(255, 0, 0)), width: 100.0, ..Default::default() });
    both.opacity = 0.5;
    p.shots[0].items = vec![both];
    assert!(near(at(&p, 230.0), [127, 127, 127]) && near(at(&p, 500.0), [255, 127, 127]));
    assert!(page::export_pdf(&p, &a).is_ok());
}

/// La liste imprimable ne déborde jamais, dans tous les formats, et montre tous les plans.
#[test]
fn liste_imprimable() {
    for format in PageFormat::ALL {
        for o in [Orientation::Portrait, Orientation::Landscape] {
            for ratio in [Ratio::PRESETS[0], Ratio::PRESETS[1], Ratio::PRESETS[5]] {
                let setup = Setup { page: format, orientation: o, ratio, ..Setup::default() };
                let mut p = Project::create(setup, Lang::FR, 37);
                p.title = "Un titre de projet assez long pour devoir être raccourci en tête de page, c'est certain".into();
                let ids: Vec<u64> = p.shots.iter().map(|s| s.id).collect();
                p.make_sequence(&ids[2..9], "Cuisine");
                for (i, s) in p.shots.iter_mut().enumerate() {
                    s.duree = "2,5 s".into();
                    s.place = ["Studio", "", "Parc de la Villette, entrée nord"][i % 3].into();
                    s.set_value("action", "Elle entre, hésite, pose son sac et regarde par la fenêtre. ".repeat(1 + i % 5));
                    s.set_value("valeur", "Plan rapproché poitrine".into());
                }
                p.shots[5].set_value("action", "interminable ".repeat(900));
                let (a, b) = (p.add_day("Mardi"), p.add_day(""));
                p.schedule(&ids[..10], Some(a), None);
                p.schedule(&ids[10..20], Some(b), None);
                let mut opt = list::Options::new(&p);
                opt.status = true;
                for shooting in [false, true] {
                    opt.shooting = shooting;
                    let name = format!("{format:?} {o:?} {:?} {shooting}", ratio.value());
                    let pages = list::scenes(&p, &Assets::default(), &opt);
                    let l = layout::page_size(format, o);
                    let mut numbers = std::collections::HashSet::new();
                    for s in &pages {
                        assert_eq!((s.w, s.h), l);
                        for op in &s.ops {
                            match op {
                                scene::Op::Text { text, font, size, m, .. } => {
                                    let c = m.as_coeffs();
                                    let w = fonts::width(*font, *size, text);
                                    assert!(c[4] >= 0.0 && c[4] + w <= s.w + 0.5 && c[5] <= s.h && c[5] >= 0.0, "{name} : « {text} » {c:?} {w}");
                                    if *font == fonts::FontId::SemiBold {
                                        numbers.insert(text.clone());
                                    }
                                }
                                scene::Op::Path { path, .. } => {
                                    let b = kurbo::Shape::bounding_box(path);
                                    assert!(b.x0 >= -0.1 && b.y0 >= -0.1 && b.x1 <= s.w + 0.1 && b.y1 <= s.h + 0.1, "{name} {b:?}");
                                }
                                _ => {}
                            }
                        }
                    }
                    for i in 0..p.shots.len() {
                        assert!(numbers.contains(&p.shot_number(i)), "{name} : plan {}", p.shot_number(i));
                    }
                    assert!(pages.len() >= 3, "{name}");
                }
                assert!(list::export(&p, &Assets::default(), &opt).unwrap().starts_with(b"%PDF"));
            }
        }
    }
    // Trop de champs : ceux qui n'ont pas de place sont signalés.
    let p = Project::create(Setup::default(), Lang::FR, 2);
    let mut o = list::Options::new(&p);
    assert_eq!(list::dropped(&p, &o), 0);
    o.fields = p.setup.fields.iter().map(|f| f.id.clone()).collect();
    assert!(list::dropped(&p, &o) > 0);
    o.fields.clear();
    assert!(!list::scenes(&p, &Assets::default(), &o).is_empty());
}

/// Les repères d'un envoi n'apparaissent que sur demande, et dans la page.
#[test]
fn reperes_de_revision() {
    let p = Project::create(Setup { per_page: 4, ..Setup::default() }, Lang::FR, 4);
    let l = layout(&p.setup);
    let plain = page::build(&p, &l, &Assets::default(), 0, None);
    let mut marked = plain.clone();
    revision::decorate(&mut marked, p.lang, &Default::default());
    assert_eq!(plain.scene.ops.len(), marked.scene.ops.len());
    let x = revision::Extras { label: Some(revision::stamp("V2", 0, p.lang)), marks: [(p.shots[0].id, revision::Kind::New), (p.shots[3].id, revision::Kind::Changed)].into(), floors: false };
    revision::decorate(&mut marked, p.lang, &x);
    assert_eq!(marked.scene.ops.len(), plain.scene.ops.len() + 5);
    for op in &marked.scene.ops[plain.scene.ops.len()..] {
        if let scene::Op::Path { path, .. } = op {
            let b = kurbo::Shape::bounding_box(path);
            assert!(b.x0 > 2.0 && b.x1 < l.page_w && marked.cells.iter().all(|c| c.frame.intersect(b).area() <= 0.0), "{b:?}");
        }
    }
    let pages: Vec<usize> = vec![0];
    let pdf = page::export_sent(&p, &Assets::default(), &pages, Some(&Default::default()), &x, Vec::new()).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
}
