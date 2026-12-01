//! Fenêtre « Nouveau projet » : modèles, aperçu et réglages.

use crate::app::StoryApp;
use crate::commands::{Cmd, cases, label};
use crate::panels::lang_combo;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{Align2, Color32, DragValue, RichText, ScrollArea, Sense, Stroke, TextureOptions, Ui, pos2, vec2};
use storycraft_core::page;
use storycraft_core::store::{self, Template};
use storycraft_core::*;

pub const MAX_SHOTS: usize = 500;

pub struct NewDoc {
    pub template: Option<usize>,
    pub setup: Setup,
    pub title: String,
    pub shots: usize,
    /// Durée visée, telle que saisie.
    pub target: String,
    pub lang: Lang,
    /// Nom du modèle à enregistrer, si l'utilisateur le saisit.
    pub naming: Option<String>,
}

impl NewDoc {
    pub fn project(&self) -> Project {
        let mut p = Project::create(self.setup.clone(), self.lang, self.shots.clamp(1, MAX_SHOTS));
        p.title = self.title.trim().into();
        if parse_duration(&self.target).is_some() {
            p.target = self.target.trim().into();
        }
        p
    }
}

impl StoryApp {
    pub fn new_dialog(&mut self, template: Option<usize>) {
        let i = template.unwrap_or_else(|| self.default_template());
        let lang = self.settings.new_lang();
        let setup = self.settings.setup(&self.templates[i], lang);
        let shots = setup.per_page.min(2) as usize;
        self.dialogs.push(Dialog::NewProject(Box::new(NewDoc { template: Some(i), setup, title: String::new(), shots, target: String::new(), lang, naming: None })));
    }

    /// `true` : créer le projet.
    pub fn newdoc_body(&mut self, ui: &mut Ui, d: &mut NewDoc, enter: bool) -> (bool, bool) {
        ui.heading(tr("Nouveau projet"));
        ui.add_space(6.0);
        let h = (ui.ctx().content_rect().height() - 190.0).clamp(280.0, 520.0);
        let w = ui.available_width();
        let (left, right) = (256.0, 270.0);
        let mut create = false;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            column(ui, "new-templates", left, h, |ui| create |= self.newdoc_templates(ui, d));
            let (r, _) = ui.allocate_exact_size(vec2(w - left - right - 28.0, h), Sense::hover());
            self.newdoc_preview(ui, d, r);
            column(ui, "new-options", right, h, |ui| self.newdoc_options(ui, d));
        });
        ui.add_space(12.0);
        let mut cancel = false;
        ui.horizontal(|ui| {
            let mut saved = false;
            match &mut d.naming {
                None => {
                    if ui.button(label(&Cmd::SaveTemplate)).clicked() {
                        d.naming = Some(String::new());
                    }
                }
                Some(name) => {
                    let e = ui.add(egui::TextEdit::singleline(name).id(egui::Id::unique("new-template-name")).hint_text(tr("Nom du modèle")).desired_width(180.0));
                    if name.is_empty() && !e.has_focus() && !e.lost_focus() {
                        e.request_focus();
                    }
                    let exists = self.user_templates.iter().any(|t| t.1.name == name.trim());
                    let ok = !name.trim().is_empty();
                    let b = ui.add_enabled(ok, egui::Button::new(if exists { tr("Remplacer") } else { tr("Enregistrer") }));
                    saved = ok && (b.clicked() || enter);
                    if ui.button(tr("Annuler")).clicked() {
                        d.naming = None;
                    }
                }
            }
            if saved && let Some(name) = d.naming.take() {
                self.store_template(Template { name: name.trim().into(), setup: d.setup.clone(), lang: d.lang, id: String::new() });
                d.template = self.templates.iter().position(|t| !t.builtin() && t.name == name.trim());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                create |= crate::dialogs::primary(ui, tr("Créer")) || enter && d.naming.is_none() && !saved;
                cancel = ui.button(tr("Annuler")).clicked();
            });
        });
        (create, cancel)
    }

    fn newdoc_templates(&mut self, ui: &mut Ui, d: &mut NewDoc) -> bool {
        let mut create = false;
        let some = |keep: &dyn Fn(&Template) -> bool| self.templates.iter().enumerate().filter(|(_, t)| keep(t)).map(|(i, _)| i).collect::<Vec<_>>();
        let groups = [
            (tr("Par usage"), some(&|t| t.by_use())),
            (tr("Mises en page"), some(&|t| t.builtin() && !t.by_use())),
            (tr("Mes modèles"), some(&|t| !t.builtin())),
        ];
        for (title, range) in groups {
            if range.is_empty() {
                continue;
            }
            section(ui, title);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for i in range {
                    let (name, setup) = (self.templates[i].name.clone(), &self.templates[i].setup);
                    let (r, resp) = ui.allocate_exact_size(vec2(114.0, 128.0), Sense::click());
                    let on = d.template == Some(i);
                    let bg = if on { theme::selected() } else if resp.hovered() { theme::hover() } else { theme::sunken() };
                    ui.painter().rect(r, 7.0, bg, Stroke::new(1.0, if on { theme::accent() } else { theme::divider() }), egui::StrokeKind::Inside);
                    crate::home::page_icon(ui, egui::Rect::from_center_size(r.center() - vec2(0.0, 16.0), vec2(76.0, 78.0)), setup);
                    let lr = egui::Rect::from_min_max(pos2(r.min.x + 4.0, r.max.y - 36.0), r.max - vec2(4.0, 4.0));
                    text_rows(ui, lr, &name, 11.5, theme::text(), Align2::CENTER_CENTER, 2);
                    let l = tf!("Modèle {nom}", nom = name);
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, &l));
                    if resp.clicked() {
                        d.template = Some(i);
                        d.setup = self.settings.setup(&self.templates[i], d.lang);
                    }
                    create |= resp.double_clicked();
                }
            });
        }
        create
    }

    fn newdoc_preview(&mut self, ui: &mut Ui, d: &NewDoc, r: egui::Rect) {
        ui.painter().rect_filled(r, 7.0, theme::canvas());
        let mut p = d.project();
        let pages = p.page_count();
        if p.title.is_empty() {
            p.title = d.lang.tr("Titre du projet").into();
        }
        let l = storycraft_core::layout(&p.setup);
        let area = r.shrink2(vec2(16.0, 22.0)).translate(vec2(0.0, -8.0));
        let k = (area.width() / l.page_w as f32).min(area.height() / l.page_h as f32);
        let size = vec2(l.page_w as f32, l.page_h as f32) * k;
        if self.preview.as_ref().is_none_or(|x| x.0 != p || x.1 != size) {
            let scale = (k * ui.ctx().pixels_per_point()) as f64;
            let scene = page::build(&p, &l, &Assets::default(), 0, None).scene;
            if let Some(pix) = raster::render_page(&scene, &Assets::default(), scale) {
                let img = egui::ColorImage::from_rgba_premultiplied([pix.width() as usize, pix.height() as usize], pix.data());
                let tex = ui.ctx().load_texture("new-preview", img, TextureOptions::LINEAR);
                self.preview = Some((p, size, tex));
            }
        }
        let at = egui::Rect::from_center_size(area.center(), size);
        if let Some((_, _, t)) = &self.preview {
            ui.painter().image(t.id(), at, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        let (b, t) = l.dropped;
        let note = if b + t > 0 {
            tn!(b + t, "{n} champ sans place : moins de cases ou de champs", "{n} champs sans place : moins de cases ou de champs")
        } else {
            let shots = tn!(d.shots, "{n} plan", "{n} plans");
            format!("{shots}  ·  {}", tn!(pages, "{n} page", "{n} pages"))
        };
        let nr = egui::Rect::from_min_max(pos2(r.min.x + 8.0, r.max.y - 26.0), r.max - vec2(8.0, 4.0));
        text_in(ui, nr, &note, 11.5, if b + t > 0 { theme::warn() } else { theme::faint() }, Align2::CENTER_CENTER);
    }

    fn newdoc_options(&mut self, ui: &mut Ui, d: &mut NewDoc) {
        section(ui, tr("Titre du projet"));
        ui.add(egui::TextEdit::singleline(&mut d.title).id(egui::Id::unique("new-title")).desired_width(f32::INFINITY).hint_text(tr("Sans titre")));
        section(ui, tr("Langue du projet"));
        if let Some(l) = lang_combo(ui, "new-doc-lang", d.lang) {
            d.setup.translate(d.lang, l);
            d.lang = l;
        }
        section(ui, tr("Format de page"));
        ui.horizontal_wrapped(|ui| {
            for f in PageFormat::ALL {
                if ui.selectable_label(d.setup.page == f, f.label()).clicked() {
                    d.setup.page = f;
                }
            }
        });
        ui.horizontal(|ui| {
            for o in [Orientation::Portrait, Orientation::Landscape] {
                if ui.selectable_label(d.setup.orientation == o, label(&Cmd::Orientation(o))).clicked() {
                    d.setup.orientation = o;
                }
            }
        });
        section(ui, tr("Ratio de l'image"));
        ui.horizontal_wrapped(|ui| {
            for r in Ratio::PRESETS {
                if ui.selectable_label(d.setup.ratio == r, r.label()).clicked() {
                    d.setup.ratio = r;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Personnalisé")).color(theme::faint()));
            ui.add(DragValue::new(&mut d.setup.ratio.w).speed(0.02).range(0.1..=10000.0).max_decimals(2));
            ui.label(":");
            ui.add(DragValue::new(&mut d.setup.ratio.h).speed(0.02).range(0.1..=10000.0).max_decimals(2));
        });
        section(ui, tr("Cases par page"));
        ui.horizontal(|ui| {
            for n in PER_PAGE {
                let b = ui.add(egui::Button::selectable(d.setup.per_page == n, n.to_string()).min_size(vec2(34.0, 24.0)));
                b.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, d.setup.per_page == n, cases(n)));
                if b.clicked() {
                    d.setup.per_page = n;
                }
            }
        });
        section(ui, tr("Nombre de plans"));
        let e = ui.add(DragValue::new(&mut d.shots).speed(0.1).range(1..=MAX_SHOTS));
        e.on_hover_text(tr("Glisser pour changer, ou cliquer pour taper"));
        section(ui, tr("Durée visée"));
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut d.target).id(egui::Id::unique("new-target")).desired_width(130.0).hint_text(tr("ex. 30 s")));
            if !d.target.trim().is_empty() && parse_duration(&d.target).is_none() {
                ui.label(RichText::new(tr("durée non reconnue")).color(theme::warn()).size(11.5));
            }
        });
        for (place, title) in [(Place::Below, tr("Champs sous l'image")), (Place::Technical, tr("Champs techniques"))] {
            section(ui, title);
            for f in d.setup.fields.iter_mut().filter(|f| f.place == place) {
                ui.checkbox(&mut f.visible, f.label.as_str());
            }
        }
        faint(ui, tr("Tout reste modifiable ensuite, champs compris."));
    }

    /// Enregistre un modèle et recharge la liste.
    pub fn store_template(&mut self, t: Template) {
        let name = t.name.clone();
        match store::save_template(&t) {
            Ok(_) => {
                self.reload_libraries();
                self.toast(tf!("Modèle « {nom} » enregistré.", nom = name));
            }
            Err(e) => self.error(tr("Enregistrement impossible"), e),
        }
    }
}

pub fn column(ui: &mut Ui, id: &str, w: f32, h: f32, body: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(w, h), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_min_size(vec2(w, h));
        ui.set_max_width(w);
        ScrollArea::vertical().id_salt(id).max_height(h).auto_shrink(false).show(ui, |ui| {
            ui.set_width(w - 12.0);
            body(ui);
        });
    });
}
