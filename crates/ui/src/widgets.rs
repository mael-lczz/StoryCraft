//! Petits composants : boutons à icône, pastilles de couleur, champs avec suggestions.

use crate::app::StoryApp;
use crate::state::PickTarget;
use crate::theme;
use egui::ecolor::{Hsva, HsvaGamma};
use egui::{Align2, Color32, CornerRadius, FontId, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};
use storycraft_core::{Rgba, Status, tr};

pub const SWATCHES: [Rgba; 12] = [
    Rgba::INK,
    Rgba::rgb(0x6b, 0x72, 0x80),
    Rgba::rgb(0xc9, 0xcd, 0xd4),
    Rgba::WHITE,
    Rgba::RED,
    Rgba::rgb(0xf0, 0x8c, 0x00),
    Rgba::rgb(0xfa, 0xcc, 0x15),
    Rgba::rgb(0x16, 0x95, 0x5a),
    Rgba::rgb(0x14, 0xa9, 0xc4),
    Rgba::rgb(0x25, 0x63, 0xeb),
    Rgba::rgb(0x71, 0x46, 0xdc),
    Rgba::rgb(0xe0, 0x36, 0x8f),
];

impl StoryApp {
    pub fn icon_button(&mut self, ui: &mut Ui, icon: &str, size: f32, active: bool, tip: &str) -> Response {
        self.icon_button_at(ui, icon, vec2(size + 10.0, size + 10.0), size, active, tip)
    }

    pub fn icon_button_at(&mut self, ui: &mut Ui, icon: &str, area: Vec2, size: f32, active: bool, tip: &str) -> Response {
        let (r, resp) = ui.allocate_exact_size(area, Sense::click());
        let on = ui.is_enabled();
        if active {
            ui.painter().rect_filled(r, 5.0, theme::selected());
        } else if resp.hovered() && on {
            ui.painter().rect_filled(r, 5.0, theme::hover());
        }
        let c = if !on {
            theme::disabled()
        } else if active {
            theme::accent()
        } else if resp.hovered() {
            theme::text()
        } else {
            theme::muted()
        };
        self.icons.paint(ui.painter(), icon, r.center(), size, c);
        let label = tip.to_string();
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, &label));
        if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
    }

    /// Pastille de couleur avec palette. Renvoie la nouvelle couleur choisie (`Some(None)` = aucune).
    /// `pick` : ce que la pipette règle, si elle est proposée.
    pub fn color_well(&mut self, ui: &mut Ui, label: &str, color: Option<Rgba>, pick: Option<PickTarget>) -> Option<Option<Rgba>> {
        let mut out = None;
        let (r, resp) = ui.allocate_exact_size(vec2(30.0, 22.0), Sense::click());
        paint_swatch(ui, r, color, resp.hovered());
        let l = label.to_string();
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ColorWell, true, &l));
        let resp = resp.on_hover_text(label);
        egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(168.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(label).color(theme::faint()).size(11.0));
                if let Some(t) = pick {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.icon_button(ui, "sc-pipette", 14.0, false, tr("Prendre une couleur dans un dessin")).clicked() {
                            self.start_picking(t);
                            ui.close();
                        }
                    });
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                let (r, s) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                paint_swatch(ui, r, None, s.hovered() || color.is_none());
                if s.on_hover_text(tr("Aucune couleur")).clicked() {
                    out = Some(None);
                }
                for c in SWATCHES {
                    let (r, s) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                    paint_swatch(ui, r, Some(c), s.hovered() || color == Some(c));
                    if s.on_hover_text(c.hex()).clicked() {
                        out = Some(Some(c));
                    }
                }
            });
            if self.open {
                ui.label(egui::RichText::new(tr("Palette du projet")).color(theme::faint()).size(11.0));
                self.palette_swatches(ui, color, &mut out);
            }
            ui.add_space(4.0);
            if let Some(c) = color_picker(ui, color.unwrap_or(Rgba::INK)) {
                out = Some(Some(c));
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let id = ui.scope_id().with("hex");
                let mut hex = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| color.map_or(String::new(), Rgba::hex));
                let e = ui.add(egui::TextEdit::singleline(&mut hex).desired_width(84.0).hint_text(tr("#rrvvbb")));
                if e.changed()
                    && let Some(c) = Rgba::parse(&hex)
                {
                    out = Some(Some(c));
                }
                if e.has_focus() {
                    ui.data_mut(|d| d.insert_temp(id, hex));
                } else {
                    ui.data_mut(|d| d.remove::<String>(id));
                }
                let mut pc = color.map_or(100.0, |c| c.0[3] as f64 / 2.55).round();
                let op = egui::DragValue::new(&mut pc).range(0.0..=100.0).max_decimals(0).suffix(" %");
                if ui.add(op).on_hover_text(tr("Opacité")).changed() {
                    let [r, g, b, _] = color.unwrap_or(Rgba::INK).0;
                    out = Some(Some(Rgba([r, g, b, (pc * 2.55).round() as u8])));
                }
            });
        });
        out
    }

    /// Couleur opaque : nuancier et code hexadécimal.
    pub fn accent_well(&mut self, ui: &mut Ui, color: Rgba) -> Option<Option<Rgba>> {
        let mut out = None;
        let (r, resp) = ui.allocate_exact_size(vec2(44.0, 24.0), Sense::click());
        paint_swatch(ui, r, Some(color), resp.hovered());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ColorWell, true, tr("Couleur d'accentuation")));
        egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(168.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for c in SWATCHES {
                    let (r, s) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                    paint_swatch(ui, r, Some(c), s.hovered() || color == c);
                    if s.on_hover_text(c.hex()).clicked() {
                        out = Some(Some(c));
                    }
                }
            });
            ui.add_space(4.0);
            if let Some(c) = color_picker(ui, color) {
                out = Some(Some(c));
            }
        });
        let id = egui::Id::unique("accent-hex");
        let mut hex = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| color.hex());
        let e = ui.add(egui::TextEdit::singleline(&mut hex).id(id.with("edit")).desired_width(84.0).hint_text(tr("#rrvvbb")));
        if e.changed()
            && let Some(c) = Rgba::parse(&hex)
        {
            out = Some(Some(Rgba::rgb(c.0[0], c.0[1], c.0[2])));
        }
        if e.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, hex));
        } else {
            ui.data_mut(|d| d.remove::<String>(id));
        }
        out
    }

    /// Couleurs du projet : clic pour choisir, clic droit pour retirer, « + » pour ajouter la couleur courante.
    fn palette_swatches(&mut self, ui: &mut Ui, color: Option<Rgba>, out: &mut Option<Option<Rgba>>) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for c in self.project.palette.clone() {
                let (r, s) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                paint_swatch(ui, r, Some(c), s.hovered() || color == Some(c));
                let l = format!("{} {}", tr("Palette du projet"), c.hex());
                s.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &l));
                if s.clicked() {
                    *out = Some(Some(c));
                }
                if s.secondary_clicked() {
                    self.remove_from_palette(c);
                }
                s.on_hover_text(format!("{}\n{}", c.hex(), tr("Clic droit pour retirer")));
            }
            if let Some(c) = color.filter(|c| !self.project.palette.contains(c))
                && self.icon_button_at(ui, "plus", vec2(22.0, 22.0), 13.0, false, tr("Ajouter cette couleur à la palette")).clicked()
            {
                self.add_to_palette(c);
            }
        });
    }
}

/// Pastille de statut.
pub fn status_dot(ui: &mut Ui, s: Status) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.5, theme::to_egui(s.color()));
    resp
}

/// Nuancier dans la palette : un popup imbriqué (celui d'egui) refermerait la palette.
fn color_picker(ui: &mut Ui, color: Rgba) -> Option<Rgba> {
    let id = ui.scope_id().with("hsv");
    // La teinte d'un gris est indéfinie : on garde la dernière choisie tant que la couleur est la même.
    let kept = ui.data(|d| d.get_temp::<(Rgba, [f32; 3])>(id)).filter(|k| k.0 == color);
    let hsv = |h: f32, s: f32, v: f32| Hsva::from(HsvaGamma { h, s, v, a: 1.0 });
    let [h0, s0, v0] = kept.map_or_else(
        || {
            let c = HsvaGamma::from(Hsva::from_srgb([color.0[0], color.0[1], color.0[2]]));
            [c.h, c.s, c.v]
        },
        |k| k.1,
    );
    let (mut h, mut s, mut v) = (h0, s0, v0);
    let w = ui.available_width();
    let (area, sv) = ui.allocate_exact_size(vec2(w, 96.0), Sense::click_and_drag());
    sv.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, tr("Saturation et luminosité")));
    let (bar, hue) = ui.allocate_exact_size(vec2(w, 14.0), Sense::click_and_drag());
    hue.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, tr("Teinte")));
    let mut changed = false;
    if let Some(p) = sv.interact_pointer_pos().filter(|_| sv.clicked() || sv.dragged()) {
        s = ((p.x - area.min.x) / area.width()).clamp(0.0, 1.0);
        v = 1.0 - ((p.y - area.min.y) / area.height()).clamp(0.0, 1.0);
        changed = true;
    }
    if let Some(p) = hue.interact_pointer_pos().filter(|_| hue.clicked() || hue.dragged()) {
        h = ((p.x - bar.min.x) / bar.width()).clamp(0.0, 1.0);
        changed = true;
    }
    let paint = ui.painter();
    grid(paint, area, 12, 12, |x, y| hsv(h, x, 1.0 - y).into());
    grid(paint, bar, 24, 1, |x, _| hsv(x, 1.0, 1.0).into());
    for (c, r) in [(pos2(area.min.x + s * area.width(), area.max.y - v * area.height()), 5.0), (pos2(bar.min.x + h * bar.width(), bar.center().y), 6.0)] {
        paint.circle_stroke(c, r, Stroke::new(3.0, Color32::BLACK));
        paint.circle_stroke(c, r, Stroke::new(1.5, Color32::WHITE));
    }
    if !changed {
        return None;
    }
    let [r, g, b] = hsv(h, s, v).to_srgb();
    let c = Rgba([r, g, b, color.0[3]]);
    ui.data_mut(|d| d.insert_temp(id, (c, [h, s, v])));
    Some(c)
}

fn grid(p: &egui::Painter, r: egui::Rect, nx: u32, ny: u32, color: impl Fn(f32, f32) -> Color32) {
    let mut m = egui::Mesh::default();
    for j in 0..=ny {
        for i in 0..=nx {
            let (x, y) = (i as f32 / nx as f32, j as f32 / ny as f32);
            m.colored_vertex(pos2(r.min.x + x * r.width(), r.min.y + y * r.height()), color(x, y));
            if i < nx && j < ny {
                let a = j * (nx + 1) + i;
                m.add_triangle(a, a + 1, a + nx + 1);
                m.add_triangle(a + 1, a + nx + 1, a + nx + 2);
            }
        }
    }
    p.add(m);
}

pub fn paint_swatch(ui: &Ui, r: egui::Rect, c: Option<Rgba>, hover: bool) {
    let p = ui.painter();
    match c {
        Some(c) => {
            if c.0[3] < 255 {
                p.rect_filled(r, 4.0, Color32::WHITE);
            }
            p.rect_filled(r, 4.0, theme::to_egui(c));
        }
        None => {
            p.rect_filled(r, 4.0, Color32::WHITE);
            p.line_segment([r.left_bottom() + vec2(3.0, -3.0), r.right_top() + vec2(-3.0, 3.0)], Stroke::new(2.0, theme::bad()));
        }
    }
    let st = if hover { Stroke::new(1.5, theme::accent()) } else { Stroke::new(1.0, theme::outline()) };
    p.rect_stroke(r, 4.0, st, egui::StrokeKind::Inside);
}

pub fn section(ui: &mut Ui, title: &str) {
    ui.add_space(6.0);
    ui.label(egui::RichText::new(title).font(theme::semibold(13.0)).color(theme::text()));
    ui.add_space(2.0);
}

pub fn divider(ui: &mut Ui) {
    ui.add_space(6.0);
    let r = ui.available_rect_before_wrap();
    ui.painter().hline(r.x_range(), ui.cursor().min.y, Stroke::new(1.0, theme::divider()));
    ui.add_space(4.0);
}

pub fn faint(ui: &mut Ui, t: &str) {
    ui.label(egui::RichText::new(t).color(theme::faint()).size(12.0));
}

/// Champ texte avec une liste de suggestions ; la saisie reste libre.
pub fn suggest(ui: &mut Ui, id: egui::Id, text: &mut String, options: &[String], width: f32, hint: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let w = if options.is_empty() { width } else { width - 24.0 };
        changed |= if options.is_empty() {
            ui.add(egui::TextEdit::multiline(text).id(id).hint_text(hint).desired_rows(1).desired_width(w)).changed()
        } else {
            ui.add(egui::TextEdit::singleline(text).id(id).hint_text(hint).desired_width(w)).changed()
        };
        if !options.is_empty() {
            let b = ui.add(egui::Button::new("").min_size(vec2(22.0, 22.0)));
            let c = b.rect.center();
            let tri = vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)];
            ui.painter().add(egui::Shape::convex_polygon(tri, theme::muted(), Stroke::NONE));
            b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr("Suggestions")));
            egui::Popup::menu(&b).show(|ui| {
                ui.set_min_width(180.0);
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    for o in options {
                        if ui.selectable_label(o == text, o.as_str()).clicked() {
                            *text = o.clone();
                            changed = true;
                        }
                    }
                });
            });
        }
    });
    changed
}

/// Onglets d'un panneau, dans le style de la suite.
pub fn tabs<T: PartialEq + Copy>(ui: &mut Ui, cur: &mut T, items: &[(T, &str)]) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for (t, label) in items {
            let on = cur == t;
            let font = if on { theme::semibold(12.5) } else { FontId::proportional(12.5) };
            let g = ui.painter().layout_no_wrap(label.to_string(), font, if on { theme::text() } else { theme::faint() });
            let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 16.0, 26.0), Sense::click());
            if on {
                ui.painter().rect_filled(r, CornerRadius::same(5), theme::control());
            } else if resp.hovered() {
                ui.painter().rect_filled(r, CornerRadius::same(5), theme::hover());
            }
            ui.painter().galley(r.center() - g.size() / 2.0, g, theme::text());
            let l = label.to_string();
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, &l));
            if resp.clicked() {
                *cur = *t;
            }
        }
    });
    divider(ui);
}

pub fn text_in(ui: &Ui, r: egui::Rect, t: &str, size: f32, color: Color32, align: Align2) {
    text_rows(ui, r, t, size, color, align, 1);
}

pub fn text_rows(ui: &Ui, r: egui::Rect, t: &str, size: f32, color: Color32, align: Align2, rows: usize) {
    let mut job = egui::text::LayoutJob::single_section(t.into(), egui::TextFormat::simple(FontId::proportional(size), color));
    job.wrap = egui::text::TextWrapping { max_width: r.width(), max_rows: rows, break_anywhere: rows == 1, overflow_character: Some('…') };
    job.halign = egui::Align::LEFT;
    if rows > 1 {
        job.halign = egui::Align::Center;
    }
    let g = ui.painter().layout_job(job);
    if rows > 1 {
        // Un paragraphe centré se place par son milieu.
        ui.painter().galley(pos2(r.center().x, r.center().y - g.size().y / 2.0), g, color);
        return;
    }
    let pos = align.align_size_within_rect(g.size(), r).min;
    ui.painter().galley(pos, g, color);
}
