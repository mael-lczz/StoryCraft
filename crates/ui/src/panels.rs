//! Panneaux : propriétés, plan, page, champs, presets, calques et liste des plans.

use crate::app::StoryApp;
use crate::commands::Cmd;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{Align2, Color32, CursorIcon, DragValue, Frame, Margin, Panel, RichText, ScrollArea, Sense, Stroke, TextureOptions, Ui, pos2, vec2};
use kurbo::{Affine, Rect};
use storycraft_core::page::Slot;
use storycraft_core::*;

const PRESET_COLORS: [Rgba; 6] = [
    Rgba::RED,
    Rgba::rgb(0x25, 0x63, 0xeb),
    Rgba::rgb(0x16, 0x95, 0x5a),
    Rgba::rgb(0xf0, 0x8c, 0x00),
    Rgba::INK,
    Rgba::rgb(0x71, 0x46, 0xdc),
];

/// Choix d'une langue ; renvoie celle qui vient d'être choisie.
pub fn lang_combo(ui: &mut Ui, id: &str, current: Lang) -> Option<Lang> {
    let mut pick = None;
    egui::ComboBox::from_id_salt(id).width(150.0).selected_text(current.name()).show_ui(ui, |ui| {
        for l in Lang::all() {
            if ui.selectable_label(l == current, l.name()).clicked() && l != current {
                pick = Some(l);
            }
        }
    });
    pick
}

fn card() -> Frame {
    Frame::new().fill(theme::panel()).inner_margin(Margin::symmetric(10, 6))
}

impl StoryApp {
    pub fn right_dock(&mut self, ui: &mut Ui) {
        Panel::right("dock").default_size(306.0).size_range(280.0..=460.0).resizable(true).frame(Frame::new().fill(theme::border())).show(ui, |ui| {
            let h = ui.available_height();
            Panel::top("dock-upper").default_size(h * 0.5).size_range(150.0..=(h - 140.0).max(160.0)).resizable(true).frame(card()).show(ui, |ui| {
                let mut tab = self.tab;
                tabs(ui, &mut tab, &[(Tab::Properties, tr("Propriétés")), (Tab::Shot, tr("Plan")), (Tab::Page, tr("Page")), (Tab::Fields, tr("Champs"))]);
                self.tab = tab;
                ScrollArea::vertical().id_salt(("upper", tab as u8)).auto_shrink(false).show(ui, |ui| {
                    ui.set_width(ui.available_width() - 4.0);
                    match self.tab {
                        Tab::Properties => self.properties(ui),
                        Tab::Shot => self.shot_panel(ui),
                        Tab::Page => self.page_panel(ui),
                        Tab::Fields => self.fields_panel(ui),
                    }
                    ui.add_space(10.0);
                });
            });
            egui::CentralPanel::default().frame(card()).show(ui, |ui| {
                let mut tab = self.lower;
                tabs(ui, &mut tab, &[(LowerTab::Presets, tr("Presets")), (LowerTab::Layers, tr("Calques"))]);
                self.lower = tab;
                match tab {
                    LowerTab::Presets => self.presets_panel(ui),
                    LowerTab::Layers => self.layers_panel(ui),
                }
            });
        });
    }

    // --- Propriétés ------------------------------------------------------------------------------

    fn properties(&mut self, ui: &mut Ui) {
        let n = self.selection.len();
        let title = match n {
            0 => tr("Rien de sélectionné").to_string(),
            1 => self.selected_nodes().first().map(|n| n.name.clone()).unwrap_or_default(),
            n => tf!("{n} objets", n = n),
        };
        faint(ui, &title);
        if n > 0 {
            self.transform_props(ui);
            divider(ui);
        } else {
            faint(ui, tr("Le style choisi ici s'applique aux prochains objets."));
        }
        self.appearance_props(ui);
        if n == 0 {
            return;
        }
        self.text_props(ui);
        let image = self.selected_image();
        if image.is_some() {
            divider(ui);
            section(ui, tr("Image"));
            ui.horizontal_wrapped(|ui| {
                let crop = self.crop.is_some();
                if ui.selectable_label(crop, tr("Recadrer")).clicked() {
                    self.run(&ui.ctx().clone(), Cmd::Crop);
                }
                for c in [Cmd::FillFrame, Cmd::FitFrame] {
                    if ui.button(crate::commands::label(&c)).clicked() {
                        self.run(&ui.ctx().clone(), c);
                    }
                }
                if ui.button(tr("Image entière")).clicked() {
                    self.edit_selection("", |n| {
                        if let Kind::Image(i) = &mut n.kind {
                            i.crop = Rect::new(0.0, 0.0, i.w, i.h);
                        }
                    });
                }
            });
        }
        divider(ui);
        section(ui, tr("Aligner et répartir"));
        if n > 1 {
            ui.horizontal(|ui| {
                for (on, l) in [(false, tr("Entre eux")), (true, tr("Dans la case"))] {
                    if ui.selectable_label(self.align_frame == on, l).clicked() {
                        self.align_frame = on;
                    }
                }
            });
        } else {
            faint(ui, tr("Dans la case"));
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let icons = ["dc-al-left", "dc-al-hcenter", "dc-al-right", "dc-al-top", "dc-al-vcenter", "dc-al-bottom"];
            for (icon, c) in icons.into_iter().zip(crate::commands::ALIGN) {
                if self.icon_button(ui, icon, 18.0, false, crate::commands::label(&c)).clicked() {
                    self.run(&ui.ctx().clone(), c);
                }
            }
            if n > 2 {
                ui.add_space(6.0);
                for (icon, c) in [("sc-dist-h", Cmd::Distribute(true)), ("sc-dist-v", Cmd::Distribute(false))] {
                    if self.icon_button(ui, icon, 18.0, false, crate::commands::label(&c)).clicked() {
                        self.run(&ui.ctx().clone(), c);
                    }
                }
            }
        });
        divider(ui);
        section(ui, tr("Actions"));
        ui.horizontal_wrapped(|ui| {
            for c in [Cmd::Group, Cmd::Ungroup, Cmd::ToFront, Cmd::ToBack] {
                if ui.button(crate::commands::label(&c)).clicked() {
                    self.run(&ui.ctx().clone(), c);
                }
            }
        });
        if ui.add(egui::Button::new(tr("Enregistrer comme preset…")).min_size(vec2(ui.available_width(), 26.0))).clicked() {
            self.run(&ui.ctx().clone(), Cmd::SavePreset);
        }
    }

    fn transform_props(&mut self, ui: &mut Ui) {
        let Some(o) = self.selection_box() else { return };
        section(ui, tr("Transformation"));
        // Position du coin haut gauche de l'étendue, taille et angle de la boîte.
        let b = if o.rot == 0.0 {
            o.rect
        } else {
            let c = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(u, v)| o.at(u, v));
            c[1..].iter().fold(Rect::from_points(c[0], c[0]), |r, p| r.union_pt(*p))
        };
        let (mut x, mut y) = (b.x0, b.y0);
        let (mut w, mut h) = (o.rect.width(), o.rect.height());
        let field = |ui: &mut Ui, label: &str, v: &mut f64, min: f64| {
            ui.label(RichText::new(label).color(theme::faint()));
            // Sans quoi l'affichage seul étirerait une ligne presque plate jusqu'au minimum.
            let field = DragValue::new(v).speed(2.0).max_decimals(0).range(min..=20000.0).clamp_existing_to_range(false);
            ui.add_sized(vec2(78.0, 22.0), field).changed()
        };
        let mut moved = false;
        let mut sized = (false, false);
        egui::Grid::new("xywh").num_columns(4).spacing(vec2(6.0, 5.0)).show(ui, |ui| {
            moved |= field(ui, "X", &mut x, -20000.0);
            sized.0 = field(ui, "L", &mut w, 1.0);
            ui.end_row();
            moved |= field(ui, "Y", &mut y, -20000.0);
            sized.1 = field(ui, "H", &mut h, 1.0);
            ui.end_row();
        });
        if moved {
            self.transform_selection("prop:pos", Affine::translate((x - b.x0, y - b.y0)), RotChange::Keep);
        }
        if sized.0 || sized.1 {
            let mut sx = if o.rect.width() > 0.5 { w / o.rect.width() } else { 1.0 };
            let mut sy = if o.rect.height() > 0.5 { h / o.rect.height() } else { 1.0 };
            let keep = self.selected_nodes().iter().any(|n| n.end_frame || matches!(n.kind, Kind::Text(_) | Kind::Image(_)));
            if keep {
                let k = if sized.0 { sx } else { sy };
                (sx, sy) = (k, k);
            }
            self.transform_selection("prop:size", o.scale_about(0.0, 0.0, sx, sy), RotChange::Keep);
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Angle")).color(theme::faint()));
            let mut deg = o.rot.to_degrees();
            if ui.add_sized(vec2(70.0, 22.0), DragValue::new(&mut deg).speed(1.0).suffix("°").max_decimals(1)).changed() {
                let d = deg.to_radians() - o.rot;
                self.transform_selection("prop:rot", Affine::rotate_about(d, o.center()), RotChange::Add(d));
            }
            for (icon, c) in [("flip-vertical-2", Cmd::FlipH), ("flip-horizontal-2", Cmd::FlipV), ("rotate-ccw", Cmd::RotateMinus90), ("rotate-cw", Cmd::Rotate90)] {
                if self.icon_button(ui, icon, 15.0, false, crate::commands::label(&c)).clicked() {
                    self.run(&ui.ctx().clone(), c);
                }
            }
        });
    }

    fn appearance_props(&mut self, ui: &mut Ui) {
        section(ui, tr("Apparence"));
        let (st, has_path, heads) = match self.shown_look() {
            Some(l) => (l.style, l.has_path, l.heads),
            None if self.selection.is_empty() => (self.style.clone(), true, true),
            None => {
                ui.horizontal(|ui| self.opacity_field(ui));
                faint(ui, tr("Une image n'a ni fond ni trait."));
                return;
            }
        };
        ui.horizontal(|ui| {
            if let Some(c) = self.color_well(ui, tr("Fond"), st.fill, Some(PickTarget::Fill)) {
                self.set_fill(c);
            }
            ui.label(tr("Fond"));
            ui.add_space(14.0);
            if has_path {
                if let Some(c) = self.color_well(ui, tr("Trait"), st.stroke, Some(PickTarget::Stroke)) {
                    self.set_stroke(c);
                }
                ui.label(tr("Trait"));
            }
            ui.add_space(10.0);
            self.opacity_field(ui);
        });
        if has_path {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("Épaisseur")).color(theme::faint()));
                let mut w = st.width;
                // Un groupe réduit à zéro perdrait les proportions de ses traits.
                let min = if self.selected_nodes().iter().any(|n| n.is_group()) { 0.1 } else { 0.0 };
                if ui.add(DragValue::new(&mut w).speed(0.2).range(min..=200.0).max_decimals(1)).changed() {
                    self.set_width(w);
                }
                ui.add_space(6.0);
                let solid = st.dash.is_none();
                let dotted = st.dash.is_some_and(|d| d[0] < 1.0);
                let name = if solid { tr("Plein") } else if dotted { tr("Points") } else { tr("Tirets") };
                egui::ComboBox::from_id_salt("dash").width(82.0).selected_text(name).show_ui(ui, |ui| {
                    let w = st.width.max(1.0);
                    for (l, d, on) in [(tr("Plein"), None, solid), (tr("Tirets"), Some([w * 4.0, w * 2.9]), !solid && !dotted), (tr("Points"), Some([0.1, w * 2.2]), dotted)] {
                        if ui.selectable_label(on, l).clicked() {
                            self.set_dash("", d);
                        }
                    }
                });
            });
            if let Some(d) = st.dash {
                ui.horizontal(|ui| {
                    let (mut a, mut b) = (d[0], d[1]);
                    ui.label(RichText::new(tr("Tiret")).color(theme::faint()));
                    let c1 = ui.add(DragValue::new(&mut a).speed(0.5).range(0.1..=400.0).max_decimals(1)).changed();
                    ui.label(RichText::new(tr("Espace")).color(theme::faint()));
                    let c2 = ui.add(DragValue::new(&mut b).speed(0.5).range(0.5..=400.0).max_decimals(1)).changed();
                    if c1 || c2 {
                        self.set_dash("prop:dash", Some([a, b]));
                    }
                });
            }
            if heads {
                ui.horizontal(|ui| {
                    let (mut s0, mut e0) = (st.head_start, st.head_end);
                    if ui.checkbox(&mut s0, tr("Pointe au début")).changed() {
                        self.set_heads(Some(s0), None);
                    }
                    if ui.checkbox(&mut e0, tr("Pointe à la fin")).changed() {
                        self.set_heads(None, Some(e0));
                    }
                });
            }
        }
        if self.tool == Tool::Polygon {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("Côtés du polygone")).color(theme::faint()));
                ui.add(DragValue::new(&mut self.sides).range(3..=24));
            });
        }
        if self.tool == Tool::Text && self.selection.is_empty() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("Taille du texte")).color(theme::faint()));
                ui.add(DragValue::new(&mut self.text_size).range(8.0..=400.0));
            });
        }
    }

    /// Opacité des objets sélectionnés.
    fn opacity_field(&mut self, ui: &mut Ui) {
        let Some(o) = self.shown_opacity() else { return };
        ui.label(RichText::new(tr("Opacité")).color(theme::faint()));
        let mut pc = o * 100.0;
        if ui.add(DragValue::new(&mut pc).speed(0.5).range(0.0..=100.0).max_decimals(0).suffix(" %")).changed() {
            self.set_opacity(pc / 100.0);
        }
    }

    fn text_props(&mut self, ui: &mut Ui) {
        let Some((id, t)) = self.selected_nodes().iter().find_map(|n| if let Kind::Text(t) = &n.kind { Some((n.id, t.clone())) } else { None }) else { return };
        divider(ui);
        section(ui, tr("Texte"));
        let mut text = t.text.clone();
        let editing = self.text_edit.is_some();
        ui.add_enabled_ui(!editing, |ui| {
            if ui.add(egui::TextEdit::multiline(&mut text).id(egui::Id::unique(("prop-text", id))).desired_rows(2).desired_width(f32::INFINITY)).changed() {
                self.edit_selection("type:prop-text", |n| {
                    if let Kind::Text(b) = &mut n.kind {
                        b.text = text.clone();
                    }
                });
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Taille")).color(theme::faint()));
            let mut size = t.size;
            if ui.add(DragValue::new(&mut size).speed(0.5).range(4.0..=600.0).max_decimals(0)).changed() {
                self.edit_selection("prop:tsize", |n| {
                    if let Kind::Text(b) = &mut n.kind {
                        b.size = size;
                    }
                });
            }
            let mut bold = t.bold;
            if ui.checkbox(&mut bold, tr("Gras")).changed() {
                self.edit_selection("", |n| {
                    if let Kind::Text(b) = &mut n.kind {
                        b.bold = bold;
                    }
                });
            }
            egui::ComboBox::from_id_salt("talign")
                .width(76.0)
                .selected_text(match t.align {
                    TextAlign::Left => tr("Gauche"),
                    TextAlign::Center => tr("Centré"),
                    TextAlign::Right => tr("Droite"),
                })
                .show_ui(ui, |ui| {
                    for (a, l) in [(TextAlign::Left, tr("Gauche")), (TextAlign::Center, tr("Centré")), (TextAlign::Right, tr("Droite"))] {
                        if ui.selectable_label(t.align == a, l).clicked() {
                            self.edit_selection("", |n| {
                                if let Kind::Text(b) = &mut n.kind {
                                    b.align = a;
                                }
                            });
                        }
                    }
                });
        });
    }

    // --- Page ------------------------------------------------------------------------------------

    fn page_panel(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        section(ui, tr("Titre du projet"));
        let mut t = self.project.title.clone();
        if ui.add(egui::TextEdit::singleline(&mut t).id(egui::Id::unique("panel-title")).desired_width(f32::INFINITY).hint_text(tr("Titre"))).changed() {
            self.set_slot(&Slot::Title, t);
        }
        section(ui, tr("Durée visée"));
        ui.horizontal(|ui| {
            let mut t = self.project.target.clone();
            if ui.add(egui::TextEdit::singleline(&mut t).id(egui::Id::unique("panel-target")).hint_text(tr("ex. 30 s, 1:20 ; vide : aucune")).desired_width(150.0)).changed() {
                self.mutate("type:target", |p| p.target = t.clone());
            }
            if !t.trim().is_empty() && parse_duration(&t).is_none() {
                ui.label(RichText::new(tr("durée non reconnue")).color(theme::warn()).size(11.5));
            } else if self.project.target_seconds().is_some() {
                let (d, over) = crate::checks::duration_text(self.project.total_seconds(), self.project.target_seconds());
                ui.label(RichText::new(d).color(if over { theme::warn() } else { theme::faint() }).size(12.0));
            }
        });
        section(ui, tr("Débit de la voix"));
        ui.horizontal(|ui| {
            let rate = self.project.voice_rate;
            let mut new = rate;
            for (r, l) in speech::RATES.into_iter().zip([tr("Lent"), tr("Normal##débit"), tr("Rapide")]) {
                if ui.selectable_label(rate == r, l).clicked() {
                    new = r;
                }
            }
            ui.add(DragValue::new(&mut new).range(40..=600));
            ui.label(RichText::new(tr("mots/min")).color(theme::faint()).size(12.0));
            if new != rate {
                self.mutate("prop:voice", |p| p.voice_rate = new);
            }
        });
        section(ui, tr("Langue du projet"));
        if let Some(l) = lang_combo(ui, "project-lang", self.project.lang) {
            self.mutate("", |p| p.set_lang(l));
            self.toast(tr("Champs et pages traduits. Tes propres textes ne changent pas."));
        }
        if !self.project.sequences.is_empty() {
            let mut on = self.project.seq_numbers;
            if ui.checkbox(&mut on, tr("Numéroter par séquence (1A, 1B…)")).changed() {
                self.mutate("", |p| p.seq_numbers = on);
            }
        }
        section(ui, tr("Format de page"));
        ui.horizontal_wrapped(|ui| {
            for f in PageFormat::ALL {
                if ui.selectable_label(self.project.setup.page == f, f.label()).clicked() {
                    self.run(&ctx, Cmd::PageFormat(f));
                }
            }
        });
        ui.horizontal(|ui| {
            for o in [Orientation::Portrait, Orientation::Landscape] {
                if ui.selectable_label(self.project.setup.orientation == o, crate::commands::label(&Cmd::Orientation(o))).clicked() {
                    self.run(&ctx, Cmd::Orientation(o));
                }
            }
        });
        section(ui, tr("Cases par page"));
        ui.horizontal(|ui| {
            for n in PER_PAGE {
                if ui.add(egui::Button::selectable(self.project.setup.per_page == n, n.to_string()).min_size(vec2(34.0, 24.0))).clicked() {
                    self.run(&ctx, Cmd::PerPage(n));
                }
            }
        });
        section(ui, tr("Ratio de l'image"));
        ui.horizontal_wrapped(|ui| {
            for (i, r) in Ratio::PRESETS.iter().enumerate() {
                if ui.selectable_label(self.project.setup.ratio == *r, r.label()).clicked() {
                    self.run(&ctx, Cmd::Ratio(i));
                }
            }
        });
        ui.horizontal(|ui| {
            let r = self.project.setup.ratio;
            let (mut w, mut h) = (r.w, r.h);
            ui.label(RichText::new(tr("Personnalisé")).color(theme::faint()));
            let a = ui.add(DragValue::new(&mut w).speed(0.02).range(0.1..=10000.0).max_decimals(2)).changed();
            ui.label(":");
            let b = ui.add(DragValue::new(&mut h).speed(0.02).range(0.1..=10000.0).max_decimals(2)).changed();
            if a || b {
                let r = Ratio { w, h };
                self.mutate("prop:ratio", |p| p.set_ratio(r));
            }
        });
        divider(ui);
        section(ui, tr("Modèles de mise en page"));
        let mut apply = None;
        let mut del = None;
        let builtin = self.templates.len() - self.user_templates.len();
        for (i, t) in self.templates.clone().iter().enumerate() {
            ui.horizontal(|ui| {
                let w = ui.available_width() - if i >= builtin { 34.0 } else { 0.0 };
                if ui.add(egui::Button::new(t.name.as_str()).min_size(vec2(w, 24.0)).truncate()).on_hover_text(tr("Appliquer ce modèle")).clicked() {
                    apply = Some(i);
                }
                if i >= builtin && self.icon_button(ui, "trash-2", 13.0, false, tr("Supprimer ce modèle")).clicked() {
                    del = Some(i - builtin);
                }
            });
        }
        if let Some(i) = apply {
            self.run(&ctx, Cmd::Template(i));
        }
        if let Some((path, t)) = del.and_then(|d| self.user_templates.get(d)) {
            self.dialogs.push(Dialog::Confirm {
                title: tr("Supprimer ce modèle ?").into(),
                text: tf!("Le modèle « {nom} » sera définitivement supprimé.", nom = t.name),
                ok: tr("Supprimer"),
                what: ConfirmWhat::DeleteFile(path.clone()),
            });
        }
        if ui.add(egui::Button::new(tr("Enregistrer la mise en page comme modèle…")).min_size(vec2(ui.available_width(), 26.0))).clicked() {
            self.run(&ctx, Cmd::SaveTemplate);
        }
    }

    // --- Champs ----------------------------------------------------------------------------------

    fn fields_panel(&mut self, ui: &mut Ui) {
        for (place, title) in [(Place::Below, tr("Sous l'image")), (Place::Technical, tr("Techniques"))] {
            section(ui, title);
            let list: Vec<usize> = self.project.setup.fields.iter().enumerate().filter(|(_, f)| f.place == place).map(|(i, _)| i).collect();
            for i in list {
                self.field_row(ui, i);
            }
            if ui.button(tr("+ Ajouter un champ")).clicked() {
                let id = self.mutate("", |p| {
                    let id = p.setup.new_field_id();
                    let f = FieldDef { id: id.clone(), label: p.lang.tr("Nouveau champ").into(), place, kind: FieldKind::Text, options: Vec::new(), visible: true, lines: 1, spoken: None };
                    p.setup.fields.push(f);
                    id
                });
                self.field_open = Some(id);
            }
        }
        ui.add_space(6.0);
        if ui.button(tr("Rétablir les champs d'origine")).clicked() {
            self.mutate("", |p| p.setup.fields = Setup::new(p.lang).fields);
            self.toast(tr("Champs d'origine rétablis. Les textes saisis sont conservés."));
        }
    }

    fn field_row(&mut self, ui: &mut Ui, i: usize) {
        let Some(f) = self.project.setup.fields.get(i).cloned() else { return };
        let open = self.field_open.as_deref() == Some(f.id.as_str());
        let row = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let (gr, grip) = ui.allocate_exact_size(vec2(16.0, 24.0), Sense::drag());
            self.icons.paint(ui.painter(), "sc-grip", gr.center(), 13.0, if grip.hovered() { theme::accent() } else { theme::disabled() });
            let grip = grip.on_hover_cursor(CursorIcon::Grab).on_hover_text(tr("Glisser pour réordonner"));
            if grip.drag_started() {
                grip.dnd_set_drag_payload(Payload::Field(i));
            }
            let eye = if f.visible { "eye" } else { "eye-off" };
            let tip = if f.visible { tf!("Masquer {champ}", champ = f.label) } else { tf!("Afficher {champ}", champ = f.label) };
            if self.icon_button(ui, eye, 14.0, false, &tip).clicked() {
                self.mutate("", |p| p.setup.fields[i].visible = !f.visible);
            }
            let mut label = f.label.clone();
            let w = (ui.available_width() - 56.0).max(60.0);
            let col = if f.visible { theme::text() } else { theme::disabled() };
            if ui.add(egui::TextEdit::singleline(&mut label).id(egui::Id::unique(("field-label", &f.id))).text_color(col).desired_width(w)).changed() {
                self.mutate(&format!("type:label{}", f.id), |p| p.setup.fields[i].label = label);
            }
            let chev = if open { "chevron-down" } else { "chevron-right" };
            if self.icon_button(ui, chev, 14.0, false, &tf!("Options de {champ}", champ = f.label)).clicked() {
                self.field_open = (!open).then(|| f.id.clone());
            }
            if self.icon_button(ui, "trash-2", 13.0, false, &tf!("Supprimer {champ}", champ = f.label)).clicked() {
                let used = self.project.shots.iter().filter(|s| !s.value(&f.id).trim().is_empty()).count();
                if used > 0 {
                    self.dialogs.push(Dialog::Confirm {
                        title: tf!("Supprimer « {nom} » ?", nom = f.label),
                        text: tn!(used, "Ce champ est rempli dans {n} plan. Le masquer garde les textes.", "Ce champ est rempli dans {n} plans. Le masquer garde les textes."),
                        ok: tr("Supprimer"),
                        what: ConfirmWhat::DeleteField(i),
                    });
                } else {
                    self.mutate("", |p| {
                        p.setup.fields.remove(i);
                    });
                }
            }
        });
        // Dépôt d'un champ déplacé.
        let r = row.response;
        if let Some(pos) = ui.input(|i| i.pointer.hover_pos()).filter(|p| r.rect.expand2(vec2(0.0, 3.0)).contains(*p))
            && let Some(Payload::Field(from)) = egui::DragAndDrop::payload::<Payload>(ui.ctx()).map(|p| (*p).clone())
        {
            let after = pos.y > r.rect.center().y;
            let y = if after { r.rect.max.y + 2.0 } else { r.rect.min.y - 2.0 };
            ui.painter().hline(r.rect.x_range(), y, Stroke::new(2.0, theme::accent()));
            if ui.input(|i| i.pointer.any_released()) {
                egui::DragAndDrop::clear_payload(ui.ctx());
                let to = i + after as usize;
                let place = f.place;
                if from != i {
                    self.mutate("", |p| {
                        let mut x = p.setup.fields.remove(from);
                        x.place = place;
                        let to = if to > from { to - 1 } else { to };
                        p.setup.fields.insert(to.min(p.setup.fields.len()), x);
                    });
                }
            }
        }
        if !open || self.project.setup.fields.get(i).is_none_or(|x| x.id != f.id) {
            return;
        }
        Frame::new().fill(theme::sunken()).corner_radius(5.0).inner_margin(Margin::same(8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("Type")).color(theme::faint()));
                for (k, l) in [(FieldKind::Text, tr("Texte libre")), (FieldKind::List, tr("Liste"))] {
                    if ui.selectable_label(f.kind == k, l).clicked() {
                        self.mutate("", |p| p.setup.fields[i].kind = k);
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("Place")).color(theme::faint()));
                for (k, l) in [(Place::Below, tr("Sous l'image")), (Place::Technical, tr("Technique"))] {
                    if ui.selectable_label(f.place == k, l).clicked() {
                        self.mutate("", |p| p.setup.fields[i].place = k);
                    }
                }
            });
            let mut spoken = f.is_spoken();
            if ui.checkbox(&mut spoken, tr("Texte lu à voix haute")).on_hover_text(tr("Compte dans le temps de voix du plan. Ce qui est entre crochets ne se lit pas.")).changed() {
                self.mutate("", |p| p.setup.fields[i].spoken = Some(spoken));
            }
            if f.place == Place::Below {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("Lignes réservées")).color(theme::faint()));
                    let mut n = f.lines;
                    if ui.add(DragValue::new(&mut n).range(1..=8)).changed() {
                        self.mutate("prop:lines", |p| p.setup.fields[i].lines = n);
                    }
                });
            }
            if f.kind == FieldKind::List {
                ui.label(RichText::new(tr("Suggestions, une par ligne")).color(theme::faint()));
                let id = egui::Id::unique(("field-options", &f.id));
                let mut t = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| f.options.join("\n"));
                let e = ui.add(egui::TextEdit::multiline(&mut t).id(id.with("edit")).desired_rows(4).desired_width(f32::INFINITY));
                if e.changed() {
                    let opts: Vec<String> = t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
                    self.mutate(&format!("type:opts{}", f.id), |p| p.setup.fields[i].options = opts);
                }
                if e.has_focus() {
                    ui.data_mut(|d| d.insert_temp(id, t));
                } else {
                    ui.data_mut(|d| d.remove::<String>(id));
                }
            }
        });
    }

    // --- Presets ---------------------------------------------------------------------------------

    fn presets_panel(&mut self, ui: &mut Ui) {
        self.presets.rect = ui.max_rect();
        let lib = presets::library();
        let mine = presets::CATEGORIES.len();
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(16.0, 22.0), Sense::hover());
            self.icons.paint(ui.painter(), "search", r.center(), 14.0, theme::faint());
            ui.add(egui::TextEdit::singleline(&mut self.preset_query).id(egui::Id::unique("preset-search")).hint_text(tr("Rechercher un preset")).desired_width(ui.available_width() - 8.0));
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
            let mut cats: Vec<(Option<usize>, &str)> = vec![(None, tr("Tous"))];
            cats.extend(presets::CATEGORIES.iter().enumerate().map(|(i, c)| (Some(i), tr(c))));
            cats.push((Some(mine), tr("Mes presets")));
            for (c, l) in cats {
                if ui.selectable_label(self.preset_cat == c, RichText::new(l).size(12.0)).clicked() {
                    self.preset_cat = c;
                }
            }
        });
        let searching = !self.preset_query.trim().is_empty();
        // La recherche par couleur (« flèche bleu ») ignore le filtre de couleur.
        let arrows = self.preset_cat.is_none_or(|c| c == 1) && !searching;
        if arrows {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                faint(ui, tr("Flèches"));
                for (i, c) in PRESET_COLORS.iter().enumerate() {
                    let (r, s) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                    paint_swatch(ui, r, Some(*c), s.hovered() || self.preset_color == i);
                    if self.preset_color == i {
                        ui.painter().rect_stroke(r.expand(2.0), 5.0, Stroke::new(1.5, theme::accent()), egui::StrokeKind::Outside);
                    }
                    if s.clicked() {
                        self.preset_color = i;
                    }
                }
            });
        }
        let cat = self.preset_cat.and_then(|c| presets::CATEGORIES.get(c).copied());
        let mut items: Vec<PresetRef> = Vec::new();
        if self.preset_cat != Some(mine) {
            let color = PRESET_COLORS[self.preset_color];
            items.extend(
                presets::search(&self.preset_query, cat)
                    .into_iter()
                    .filter(|i| searching || lib[*i].category != presets::CATEGORIES[1] || lib[*i].color.is_none_or(|c| c == color))
                    .map(PresetRef::Builtin),
            );
        }
        if self.preset_cat == Some(mine) {
            self.library_bar(ui);
        }
        if self.preset_cat.is_none() || self.preset_cat == Some(mine) {
            let words = presets::fold(&self.preset_query);
            let hit = |n: &str| words.split_whitespace().all(|w| presets::fold(n).contains(w));
            // La recherche regarde dans tous les dossiers.
            let inside = |f: &std::path::Path| searching || self.preset_cat != Some(mine) || self.presets.shows(f);
            items.extend(self.user_presets.iter().enumerate().filter(|(_, p)| hit(&p.1.name) && inside(&p.0)).map(|(i, _)| PresetRef::User(i)));
        }
        if items.is_empty() {
            ui.add_space(8.0);
            faint(ui, if self.preset_cat == Some(mine) && !searching { tr("Aucun preset ici. Sélectionne des objets puis « Enregistrer comme preset », ou glisse des fichiers SVG, AI, PNG, JPG…") } else { tr("Aucun preset trouvé.") });
            return;
        }
        faint(ui, tr("Glisse un preset dans une case, ou double-clique pour l'ajouter au plan actif."));
        ScrollArea::vertical().id_salt("presets").auto_shrink(false).show(ui, |ui| {
            let cols = ((ui.available_width() - 4.0) / 86.0).floor().max(2.0) as usize;
            let gap = 5.0;
            let side = (ui.available_width() - 4.0 - gap * (cols - 1) as f32) / cols as f32;
            let row_h = side + 30.0;
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            for row in items.chunks(cols) {
                ui.horizontal(|ui| {
                    for r in row {
                        self.preset_tile(ui, r, vec2(side, row_h));
                    }
                });
            }
        });
    }

    fn preset_tile(&mut self, ui: &mut Ui, r: &PresetRef, size: egui::Vec2) {
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let Some((name, nodes)) = self.preset_nodes(r) else { return };
        let tile = egui::Rect::from_min_size(rect.min, vec2(size.x, size.x));
        let hover = resp.hovered() || resp.dragged();
        ui.painter().rect(tile, 5.0, Color32::from_rgb(0xfa, 0xfa, 0xf8), Stroke::new(if hover { 2.0 } else { 1.0 }, if hover { theme::accent() } else { theme::divider() }), egui::StrokeKind::Inside);
        let key = match r {
            PresetRef::Builtin(i) => format!("preset-{i}"),
            PresetRef::User(i) => format!("user-{i}"),
        };
        let b = nodes.iter().filter_map(Node::bounds).reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
        let px = (tile.width() - 12.0) as f64;
        let k = px / b.width().max(b.height()).max(1.0);
        let m = Affine::translate((px / 2.0, px / 2.0)) * Affine::scale(k) * Affine::translate(-b.center().to_vec2());
        let tex = self.thumb(ui.ctx(), key, &nodes, m, px, px);
        ui.painter().image(tex, tile.shrink(6.0), egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        let label = egui::Rect::from_min_max(pos2(rect.min.x, tile.max.y + 1.0), rect.max);
        text_rows(ui, label, &name, 10.5, if hover { theme::text() } else { theme::faint() }, Align2::CENTER_CENTER, 2);
        let n2 = name.clone();
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &n2));
        if resp.drag_started() {
            resp.dnd_set_drag_payload(Payload::Preset(r.clone()));
        }
        if resp.dragged()
            && let Some(p) = ui.input(|i| i.pointer.interact_pos())
        {
            // Aperçu qui suit le pointeur.
            let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("drag-preset")));
            painter.image(tex, egui::Rect::from_center_size(p, vec2(84.0, 84.0)), egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(190));
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        if resp.double_clicked() {
            self.insert_preset_centered(r);
        }
        resp.context_menu(|ui| {
            if ui.button(tr("Ajouter au plan actif")).clicked() {
                self.insert_preset_centered(r);
                ui.close();
            }
            if let PresetRef::User(i) = r {
                self.user_preset_menu(ui, *i);
            }
        });
        let tip = match r {
            PresetRef::User(i) => self.preset_tip(*i),
            _ => None,
        };
        resp.on_hover_text(match tip {
            Some(t) => format!("{name}\n{t}"),
            None => name,
        });
    }

    pub fn insert_preset_centered(&mut self, r: &PresetRef) {
        let Some(shot) = self.active.or(self.project.shots.first().map(|s| s.id)) else { return };
        let c = self.project.frame_rect().center();
        self.drop_preset(r, shot, c);
    }

    /// Miniature d'objets, refaite seulement si leur contenu change.
    pub fn thumb(&mut self, ctx: &egui::Context, key: String, nodes: &[Node], m: Affine, w: f64, h: f64) -> egui::TextureId {
        let assets = std::mem::take(&mut self.assets);
        let id = self.thumb_with(ctx, key, nodes, m, w, h, &assets);
        self.assets = assets;
        id
    }

    #[allow(clippy::too_many_arguments)]
    pub fn thumb_with(&mut self, ctx: &egui::Context, key: String, nodes: &[Node], m: Affine, w: f64, h: f64, assets: &Assets) -> egui::TextureId {
        let scale = ctx.pixels_per_point() as f64;
        let want = w * 1000.0 + h + scale;
        if let Some((n, s, t)) = self.thumbs.get(&key)
            && *s == want
            && n == nodes
        {
            return t.id();
        }
        let mut scene = scene::Scene { w, h, ops: Vec::new() };
        for n in nodes {
            n.draw(m, &mut scene, assets);
        }
        let img = raster::render_page(&scene, assets, scale)
            .map(|p| egui::ColorImage::from_rgba_premultiplied([p.width() as usize, p.height() as usize], p.data()))
            .unwrap_or_else(|| egui::ColorImage::filled([1, 1], Color32::TRANSPARENT));
        let tex = ctx.load_texture(&key, img, TextureOptions::LINEAR);
        let id = tex.id();
        self.thumbs.insert(key, (nodes.to_vec(), want, tex));
        id
    }

    // --- Calques ---------------------------------------------------------------------------------

    fn layers_panel(&mut self, ui: &mut Ui) {
        let Some(i) = self.active_index() else {
            faint(ui, tr("Sélectionne un plan."));
            return;
        };
        faint(ui, &tf!("Plan {n}", n = self.project.shot_number(i)));
        let items = self.project.shots[i].items.clone();
        if items.is_empty() {
            faint(ui, tr("Ce plan est vide."));
            return;
        }
        ScrollArea::vertical().id_salt("layers").auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for n in items.iter().rev() {
                self.layer_row(ui, n, 0);
            }
        });
    }

    fn layer_row(&mut self, ui: &mut Ui, n: &Node, depth: usize) {
        let sel = self.selection.contains(&n.id);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click_and_drag());
        if sel || resp.hovered() {
            ui.painter().rect_filled(r, 4.0, if sel { theme::selected() } else { theme::hover() });
        }
        let x = r.min.x + 4.0 + depth as f32 * 14.0;
        let y = r.center().y;
        let mini = |ui: &mut Ui, app: &mut StoryApp, at: f32, icon: &str, on: bool, tip: &str, salt: &str| {
            let b = egui::Rect::from_center_size(pos2(at, y), vec2(20.0, 22.0));
            let s = ui.interact(b, ui.scope_id().with((salt, n.id)), Sense::click());
            let c = if s.hovered() { theme::accent() } else if on { theme::faint() } else { theme::disabled() };
            app.icons.paint(ui.painter(), icon, b.center(), 13.0, c);
            s.on_hover_text(tip).clicked()
        };
        if mini(ui, self, x + 8.0, if n.visible { "eye" } else { "eye-off" }, n.visible, tr("Afficher ou masquer"), "eye") {
            self.edit_node(n.id, |n| n.visible = !n.visible);
        }
        if mini(ui, self, r.max.x - 12.0, if n.locked { "lock" } else { "lock-open" }, n.locked, tr("Verrouiller ou déverrouiller"), "lock") {
            self.edit_node(n.id, |n| n.locked = !n.locked);
        }
        let icon = match &n.kind {
            Kind::Group { .. } => "group",
            Kind::Text(_) => "type",
            Kind::Image(_) => "image",
            Kind::Path { .. } => "shapes",
        };
        self.icons.paint(ui.painter(), icon, pos2(x + 29.0, y), 13.0, theme::faint());
        let name_r = egui::Rect::from_min_max(pos2(x + 42.0, r.min.y + 2.0), pos2(r.max.x - 26.0, r.max.y - 2.0));
        match self.layer_rename.clone() {
            Some((id, mut t)) if id == n.id => {
                let e = ui.put(name_r, egui::TextEdit::singleline(&mut t));
                let done = e.lost_focus();
                if !e.has_focus() && !done {
                    e.request_focus();
                }
                if done {
                    self.layer_rename = None;
                    if !t.trim().is_empty() && t != n.name {
                        self.edit_node(n.id, |n| n.name = t.trim().to_string());
                    }
                } else {
                    self.layer_rename = Some((id, t));
                }
            }
            _ => text_in(ui, name_r, &n.name, 12.5, if n.visible { theme::text() } else { theme::disabled() }, Align2::LEFT_CENTER),
        }
        if resp.clicked() {
            self.crop = None;
            let shift = ui.input(|i| i.modifiers.shift || i.modifiers.command);
            match (shift, self.selection.iter().position(|x| *x == n.id)) {
                (true, Some(i)) => {
                    self.selection.remove(i);
                }
                (true, None) => self.selection.push(n.id),
                _ => self.selection = vec![n.id],
            }
        }
        if resp.double_clicked() {
            self.layer_rename = Some((n.id, n.name.clone()));
        }
        if depth == 0 {
            if resp.drag_started() {
                resp.dnd_set_drag_payload(Payload::Layer(n.id));
            }
            if let Some(h) = resp.dnd_hover_payload::<Payload>()
                && let Payload::Layer(from) = &*h
                && *from != n.id
                && let Some(p) = ui.input(|i| i.pointer.hover_pos())
            {
                // La liste montre le dessus en premier.
                let above = p.y < r.center().y;
                ui.painter().hline(r.x_range(), if above { r.min.y } else { r.max.y }, Stroke::new(2.0, theme::accent()));
                if resp.dnd_release_payload::<Payload>().is_some() {
                    let (from, target) = (*from, n.id);
                    if let Some(a) = self.active {
                        self.mutate("", |p| {
                            let Some(s) = p.shot_mut(a) else { return };
                            let Some(i) = s.items.iter().position(|n| n.id == from) else { return };
                            let x = s.items.remove(i);
                            let t = s.items.iter().position(|n| n.id == target).unwrap_or(0);
                            s.items.insert(if above { t + 1 } else { t }, x);
                        });
                    }
                }
            }
        }
        for c in n.children().iter().rev() {
            self.layer_row(ui, c, depth + 1);
        }
    }

    fn edit_node(&mut self, id: NodeId, f: impl FnOnce(&mut Node)) {
        let Some(a) = self.active else { return };
        self.mutate("", |p| {
            if let Some(n) = p.shot_mut(a).and_then(|s| find_mut(&mut s.items, id)) {
                f(n);
            }
        });
    }
}
