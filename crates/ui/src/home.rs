//! Accueil : nouveau projet, ouverture, récents et récupération.

use crate::app::StoryApp;
use crate::commands::Cmd;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::SystemTime;
use storycraft_core::{page, raster, store, tf, tr};
use egui::{Align2, Color32, Frame, Margin, RichText, ScrollArea, Sense, Stroke, Ui, vec2};

impl StoryApp {
    pub fn home(&mut self, ui: &mut Ui) {
        let frame = Frame::new().fill(theme::canvas()).inner_margin(Margin::same(28));
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let w = ui.available_width().min(920.0);
                let side = ((ui.available_width() - w) / 2.0).max(0.0);
                ui.horizontal_top(|ui| {
                    ui.add_space(side);
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        self.home_body(ui);
                    });
                });
            });
        });
    }

    fn home_body(&mut self, ui: &mut Ui) {
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            let brand = self.icons.brand(ui.ctx());
            let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
            ui.painter().image(brand, r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new("StoryCraft").font(theme::semibold(26.0)));
                faint(ui, tr("Storyboards vectoriels, prêts à imprimer."));
            });
        });
        ui.add_space(16.0);
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            let primary = egui::Button::new(RichText::new(tr("Nouveau projet")).color(theme::on_accent()).font(theme::semibold(13.0))).fill(theme::accent()).min_size(vec2(150.0, 32.0));
            if ui.add(primary).clicked() {
                self.run(&ctx, Cmd::New);
            }
            if ui.add(egui::Button::new(tr("Ouvrir…")).min_size(vec2(110.0, 32.0))).clicked() {
                self.run(&ctx, Cmd::Open);
            }
            if ui.add(egui::Button::new(tr("Importer un découpage (CSV)…")).min_size(vec2(110.0, 32.0))).clicked() {
                self.run(&ctx, Cmd::ImportCsv);
            }
            if ui.add(egui::Button::new(crate::commands::label(&Cmd::Settings)).min_size(vec2(110.0, 32.0))).clicked() {
                self.run(&ctx, Cmd::Settings);
            }
        });
        self.updates_offer(ui);
        if !self.recoveries.is_empty() {
            ui.add_space(20.0);
            section(ui, tr("Projets non enregistrés à récupérer"));
            let mut act = None;
            for p in &self.recoveries {
                ui.horizontal(|ui| {
                    let when = p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map_or(String::new(), ago);
                    let title = storycraft_core::store::load(p).map(|x| x.0.title).unwrap_or_default();
                    let title = if title.trim().is_empty() { tr("Sans titre").to_string() } else { title };
                    ui.label(format!("{title}  ·  {when}"));
                    if ui.button(tr("Récupérer")).clicked() {
                        act = Some((p.clone(), true));
                    }
                    if ui.button(tr("Supprimer")).clicked() {
                        act = Some((p.clone(), false));
                    }
                });
            }
            match act {
                Some((p, true)) => self.open_path(&p),
                Some((p, false)) => self.dialogs.push(Dialog::Confirm {
                    title: tr("Supprimer cette récupération ?").into(),
                    text: tr("Le projet non enregistré sera définitivement perdu.").into(),
                    ok: tr("Supprimer"),
                    what: ConfirmWhat::DeleteFile(p),
                }),
                None => {}
            }
        }
        if !self.settings.recent.is_empty() {
            self.recent_grid(ui);
        }
        ui.add_space(20.0);
        section(ui, tr("Démarrer avec un modèle"));
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            // Les modèles par usage d'abord : ils parlent à qui découvre l'app.
            let mut order: Vec<usize> = (0..self.templates.len()).collect();
            order.sort_by_key(|i| !self.templates[*i].by_use());
            for i in order {
                let t = &self.templates[i];
                let (r, resp) = ui.allocate_exact_size(vec2(150.0, 150.0), Sense::click());
                let bg = if resp.hovered() { theme::hover() } else { theme::panel() };
                ui.painter().rect(r, 8.0, bg, Stroke::new(1.0, if resp.hovered() { theme::accent() } else { theme::divider() }), egui::StrokeKind::Inside);
                page_icon(ui, egui::Rect::from_center_size(r.center() - vec2(0.0, 16.0), vec2(96.0, 96.0)), &t.setup);
                let label = egui::Rect::from_min_max(egui::pos2(r.min.x + 8.0, r.max.y - 40.0), r.max - vec2(8.0, 4.0));
                text_rows(ui, label, &t.name, 12.0, theme::text(), Align2::CENTER_CENTER, 2);
                let name = t.name.clone();
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                if resp.on_hover_text(&t.name).clicked() {
                    pick = Some(i);
                }
            }
        });
        if let Some(i) = pick {
            let setup = self.settings.setup(&self.templates[i], self.settings.new_lang());
            self.new_project(setup);
        }
        ui.add_space(20.0);
    }

    /// Projets récents, avec leur première page.
    fn recent_grid(&mut self, ui: &mut Ui) {
        ui.add_space(20.0);
        section(ui, tr("Projets récents"));
        let ctx = ui.ctx().clone();
        self.recents.load(&ctx, &self.settings.recent);
        let (mut open, mut forget, mut show) = (None, None, None);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
            for (i, p) in self.settings.recent.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(174.0, 206.0), Sense::click());
                let card = self.recents.cards.get(p);
                let missing = !matches!(card, Some(c) if c.exists) && card.is_some();
                let hover = resp.hovered() && !missing;
                let edge = if hover { theme::accent() } else { theme::divider() };
                ui.painter().rect(r, 8.0, if hover { theme::hover() } else { theme::panel() }, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
                let pic = egui::Rect::from_min_size(r.min + vec2(8.0, 8.0), vec2(158.0, 146.0));
                ui.painter().rect_filled(pic, 5.0, theme::sunken());
                match card.and_then(|c| c.tex.as_ref()) {
                    Some(t) => {
                        let s = t.size_vec2();
                        let at = egui::Rect::from_center_size(pic.center(), s * (134.0 / s.y).min(146.0 / s.x));
                        ui.painter().image(t.id(), at, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    None => self.icons.paint(ui.painter(), if missing { "circle-off" } else { "sc-shot" }, pic.center(), 26.0, theme::disabled()),
                }
                let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let line = |k: f32| egui::Rect::from_min_size(egui::pos2(r.min.x + 10.0, pic.max.y + 6.0 + k * 19.0), vec2(154.0, 18.0));
                text_in(ui, line(0.0), &name, 13.0, if missing { theme::disabled() } else { theme::text() }, Align2::LEFT_CENTER);
                let dir = p.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy().into_owned();
                let sub = match card {
                    Some(c) if !c.exists => tr("Introuvable").to_string(),
                    Some(Card { when: Some(t), .. }) => format!("{}  ·  {dir}", ago(t.elapsed().unwrap_or_default())),
                    _ => dir,
                };
                text_in(ui, line(1.0), &sub, 11.5, theme::faint(), Align2::LEFT_CENTER);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                if resp.clicked() {
                    open = Some(i);
                }
                resp.context_menu(|ui| {
                    if !missing && ui.button(tr("Afficher dans le dossier")).clicked() {
                        show = Some(p.clone());
                        ui.close();
                    }
                    if ui.button(tr("Retirer de la liste")).clicked() {
                        forget = Some(p.clone());
                        ui.close();
                    }
                });
                resp.on_hover_text(p.display().to_string());
            }
        });
        if let Some(p) = show {
            reveal(&p);
        }
        if let Some(p) = forget {
            self.settings.recent.retain(|r| *r != p);
            let _ = self.settings.save();
        }
        if let Some(i) = open {
            self.run(&ctx, Cmd::OpenRecent(i));
        }
    }
}

/// Ouvre un dossier dans le Finder ou l'explorateur.
pub fn open_dir(dir: &Path) {
    let cmd = match std::env::consts::OS {
        "macos" => "open",
        "windows" => "explorer",
        _ => "xdg-open",
    };
    let _ = std::process::Command::new(cmd).arg(dir).spawn();
}

/// Montre un fichier dans le Finder ou l'explorateur.
pub fn reveal(p: &Path) {
    let dir = p.parent().unwrap_or(p);
    let mut c = match std::env::consts::OS {
        "macos" => {
            let mut c = std::process::Command::new("open");
            c.arg("-R").arg(p);
            c
        }
        "windows" => {
            let mut c = std::process::Command::new("explorer");
            c.arg(dir);
            c
        }
        _ => {
            let mut c = std::process::Command::new("xdg-open");
            c.arg(dir);
            c
        }
    };
    let _ = c.spawn();
}

/// Vignette d'un projet récent.
pub struct Card {
    pub exists: bool,
    pub when: Option<SystemTime>,
    pub tex: Option<egui::TextureHandle>,
}

struct Loaded {
    path: PathBuf,
    when: Option<SystemTime>,
    image: Option<egui::ColorImage>,
}

/// Vignettes, dessinées dans un autre fil : un gros projet ne bloque pas l'accueil.
#[derive(Default)]
pub struct Recents {
    pub cards: HashMap<PathBuf, Card>,
    asked: Vec<PathBuf>,
    rx: Option<Receiver<Loaded>>,
}

impl Recents {
    /// À l'arrivée sur l'accueil : les fichiers ont pu changer.
    pub fn refresh(&mut self) {
        self.asked.clear();
        self.rx = None;
    }

    fn load(&mut self, ctx: &egui::Context, list: &[PathBuf]) {
        while let Some(l) = self.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            let tex = l.image.map(|i| ctx.load_texture(format!("recent-{}", l.path.display()), i, egui::TextureOptions::LINEAR));
            self.cards.insert(l.path, Card { exists: l.when.is_some(), when: l.when, tex });
        }
        if self.asked == list {
            return;
        }
        self.asked = list.to_vec();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let known: HashMap<PathBuf, Option<SystemTime>> = self.cards.iter().map(|(p, c)| (p.clone(), c.when)).collect();
        let (list, ctx) = (list.to_vec(), ctx.clone());
        let scale = ctx.pixels_per_point() as f64;
        std::thread::spawn(move || {
            for path in list {
                let when = path.metadata().and_then(|m| m.modified()).ok();
                if known.get(&path).is_some_and(|w| *w == when) {
                    continue;
                }
                let image = when.and_then(|_| thumbnail(&path, scale));
                if tx.send(Loaded { path, when, image }).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
    }
}

/// Première page d'un projet.
fn thumbnail(path: &Path, scale: f64) -> Option<egui::ColorImage> {
    // Un fichier abîmé ne doit coûter que sa vignette.
    std::panic::catch_unwind(|| {
        let (p, assets) = store::load(path).ok()?;
        let l = storycraft_core::layout(&p.setup);
        let scene = page::build(&p, &l, &assets, 0, None).scene;
        let k = (134.0 / scene.h).min(146.0 / scene.w) * scale.max(1.0) * 1.5;
        let pix = raster::render_page(&scene, &assets, k)?;
        Some(egui::ColorImage::from_rgba_premultiplied([pix.width() as usize, pix.height() as usize], pix.data()))
    })
    .ok()?
}

pub fn ago(d: std::time::Duration) -> String {
    let m = d.as_secs() / 60;
    match m {
        0 => tr("à l'instant").into(),
        1..60 => tf!("il y a {n} min", n = m),
        60..1440 => tf!("il y a {n} h", n = m / 60),
        _ => tf!("il y a {n} j", n = m / 1440),
    }
}

/// Miniature schématique d'une mise en page, calculée par le vrai moteur.
pub fn page_icon(ui: &Ui, r: egui::Rect, s: &storycraft_core::Setup) {
    let l = storycraft_core::layout(s);
    let k = (r.width() / l.page_w as f32).min(r.height() / l.page_h as f32);
    let page = egui::Rect::from_center_size(r.center(), vec2(l.page_w as f32, l.page_h as f32) * k);
    let p = ui.painter();
    p.rect_filled(page, 1.5, Color32::WHITE);
    let map = |q: kurbo::Rect| egui::Rect::from_min_max(page.min + vec2(q.x0 as f32, q.y0 as f32) * k, page.min + vec2(q.x1 as f32, q.y1 as f32) * k);
    for c in &l.cells {
        let o = c.origin().to_vec2();
        p.rect_filled(map(l.frame + o), 0.0, Color32::from_rgb(0xff, 0xc9, 0x9c));
        for area in [l.tech, l.below] {
            let a = map(area + o);
            let mut y = a.min.y + 2.0;
            while y < a.max.y - 1.0 && a.width() > 2.0 {
                p.hline(a.x_range(), y, Stroke::new(0.8, Color32::from_gray(190)));
                y += 4.0;
            }
        }
    }
}
