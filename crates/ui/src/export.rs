//! Fenêtre « Exporter » : PDF, images des plans, liste de plans.

use crate::app::StoryApp;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{DragValue, RichText, Ui};
use std::path::{Path, PathBuf};
use storycraft_core::export::{self, ImageKind};
use storycraft_core::timeline;
use storycraft_core::*;

impl StoryApp {
    pub fn export_dialog(&mut self) {
        self.finish_edits();
        let args = self.export_args.clone().unwrap_or_else(|| ExportArgs::new(&self.project));
        // Le choix de pages dépend du projet : il ne se garde pas.
        let selected = args.selected && self.shot_sel.len() > 1;
        // La liste et l'envoi aussi.
        let list = args.list.is_some().then(|| list::Options::new(&self.project));
        self.dialogs.push(Dialog::Export(ExportArgs { pages: String::new(), selected, list, send: None, ..args }));
    }

    /// Fenêtre d'export, sur la liste de plans imprimable.
    pub fn export_list_dialog(&mut self) {
        let args = self.export_args.clone().unwrap_or_else(|| ExportArgs::new(&self.project));
        self.export_args = Some(ExportArgs { format: Format::Pdf, present: None, list: Some(list::Options::new(&self.project)), ..args });
        self.export_dialog();
    }

    /// (exporter, annuler)
    pub fn export_body(&mut self, ui: &mut Ui, a: &mut ExportArgs, enter: bool) -> (bool, bool) {
        ui.heading(tr("Exporter"));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for (f, l) in [
                (Format::Pdf, "PDF"),
                (Format::Image(ImageKind::Png), "PNG"),
                (Format::Image(ImageKind::Jpeg), "JPG"),
                (Format::Csv, "CSV"),
                (Format::Timeline(timeline::Kind::Fcpxml), "DaVinci Resolve"),
            ] {
                if ui.add(egui::Button::selectable(std::mem::discriminant(&a.format) == std::mem::discriminant(&f) && (!matches!(f, Format::Image(_)) || a.format == f), l).min_size(egui::vec2(56.0, 26.0))).clicked() {
                    a.format = f;
                }
            }
        });
        ui.add_space(6.0);
        let mut ok = true;
        match a.format {
            Format::Pdf => {
                let was = if a.list.is_some() { 2 } else { a.present.is_some() as u8 };
                let mut kind = was;
                ui.horizontal(|ui| {
                    ui.radio_value(&mut kind, 0, tr("Pages de travail"));
                    ui.radio_value(&mut kind, 1, tr("Présentation"));
                    ui.radio_value(&mut kind, 2, tr("Liste de plans"));
                });
                if kind != was {
                    a.present = (kind == 1).then(Default::default);
                    a.list = (kind == 2).then(|| list::Options::new(&self.project));
                }
                if let Some(o) = &mut a.list {
                    self.list_options(ui, o);
                }
                if let Some(o) = &mut a.present {
                    self.presentation_options(ui, o);
                }
                if a.list.is_none() {
                    ok = self.pages_choice(ui, &mut a.pages);
                    let floors = self.project.floor_pages().len();
                    if floors > 0 {
                        let mut on = self.settings.print_floors;
                        let label = tn!(floors, "Plan au sol avant sa séquence ({n})", "Plans au sol avant leur séquence ({n})");
                        if ui.checkbox(&mut on, label).changed() {
                            self.settings.print_floors = on;
                            let _ = self.settings.save();
                        }
                    }
                    divider(ui);
                    self.send_options(ui, &mut a.send);
                    ok &= a.send.as_ref().is_none_or(|s| !s.name.trim().is_empty());
                }
            }
            Format::Image(_) => {                faint(ui, tr("Une image par plan, sans la page ni les champs."));
                let (all, some) = (self.project.shots.len(), self.selected_shots().len());
                ui.radio_value(&mut a.selected, false, tn!(all, "Tous les plans ({n})", "Tous les plans ({n})"));
                ui.radio_value(&mut a.selected, true, tn!(some, "Plan sélectionné", "Plans sélectionnés ({n})"));
                let fh = self.project.frame_h() / FRAME_W;
                ui.horizontal(|ui| {
                    ui.label(tr("Largeur"));
                    for w in [1280, 1920, 3840] {
                        if ui.selectable_label(a.width == w, w.to_string()).clicked() {
                            a.width = w;
                        }
                    }
                    ui.add(DragValue::new(&mut a.width).range(64..=export::MAX_PX as u32).suffix(" px"));
                });
                let k = (export::MAX_PX / (a.width as f64 * fh).max(1.0)).min(1.0);
                faint(ui, &format!("{:.0} × {:.0} px", a.width as f64 * k, a.width as f64 * fh * k));
            }
            Format::Timeline(kind) => {
                faint(ui, tr("Une timeline avec une image par plan, à sa durée. Les séquences deviennent des marqueurs."));
                ui.horizontal(|ui| {
                    for (k, l) in [(timeline::Kind::Fcpxml, "FCPXML"), (timeline::Kind::Edl, "EDL")] {
                        if ui.selectable_label(kind == k, l).clicked() {
                            a.format = Format::Timeline(k);
                        }
                    }
                    faint(ui, if kind == timeline::Kind::Fcpxml { tr("recommandé") } else { tr("images à relier à la main") });
                });
                ui.horizontal(|ui| {
                    ui.label(tr("Cadence"));
                    egui::ComboBox::from_id_salt("rate").width(84.0).selected_text(a.rate.label(i18n::ui())).show_ui(ui, |ui| {
                        for r in timeline::RATES {
                            ui.selectable_value(&mut a.rate, r, r.label(i18n::ui()));
                        }
                    });
                    ui.label(RichText::new(tr("images par seconde")).color(theme::faint()));
                });
                ui.horizontal(|ui| {
                    ui.label(tr("Largeur"));
                    for w in [1280, 1920, 3840] {
                        if ui.selectable_label(a.width == w, w.to_string()).clicked() {
                            a.width = w;
                        }
                    }
                    let (w, h) = timeline::size(&self.project, &timeline_options(a, kind));
                    faint(ui, &format!("{w} × {h} px"));
                });
                let n = timeline::missing_durations(&self.project);
                if n > 0 {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tn!(n, "{n} plan sans durée :", "{n} plans sans durée :")).color(theme::warn()));
                        ui.add(DragValue::new(&mut a.fallback).range(0.1..=600.0).speed(0.1).max_decimals(1).suffix(" s"));
                    });
                }
                faint(ui, tr("Dans Resolve : Fichier › Importer › Timeline."));
            }
            Format::Csv => {
                faint(ui, tr("Liste de plans pour un tableur : un plan par ligne, tous les champs du projet."));
                ui.horizontal(|ui| {
                    ui.label(tr("Séparateur"));
                    for (c, l) in [(';', tr("Point-virgule")), (',', tr("Virgule")), ('\t', tr("Tabulation"))] {
                        if ui.selectable_label(a.sep == c, l).clicked() {
                            a.sep = c;
                        }
                    }
                });
            }
        }
        ui.add_space(8.0);
        self.check_hint(ui);
        ui.add_space(8.0);
        let (mut go, mut cancel) = (false, false);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let b = ui.add_enabled_ui(ok, |ui| crate::dialogs::primary(ui, tr("Exporter…"))).inner;
            go = ok && (b || enter);
            cancel = ui.button(tr("Annuler")).clicked();
        });
        (go, cancel)
    }

    fn pages_choice(&mut self, ui: &mut Ui, pages: &mut String) -> bool {
        let count = self.project.page_count();
        ui.horizontal(|ui| {
            ui.label(tr("Pages"));
            let hint = tf!("toutes (1-{n})", n = count);
            ui.add(egui::TextEdit::singleline(pages).id(egui::Id::unique("export-pages")).hint_text(hint).desired_width(150.0));
            ui.label(RichText::new(tr("ex. 1-3, 5")).color(theme::faint()));
        });
        match export::parse_pages(pages, count) {
            Some(v) => {
                faint(ui, &tn!(v.len(), "{n} page à exporter", "{n} pages à exporter"));
                true
            }
            None => {
                ui.label(RichText::new(tf!("Pages entre 1 et {n} attendues.", n = count)).color(theme::warn()));
                false
            }
        }
    }

    fn list_options(&mut self, ui: &mut Ui, o: &mut list::Options) {
        faint(ui, tr("Un tableau à imprimer, au format de page du projet."));
        ui.horizontal(|ui| {
            ui.radio_value(&mut o.shooting, false, tr("Ordre de l'histoire"));
            ui.add_enabled_ui(!self.project.days.is_empty(), |ui| ui.radio_value(&mut o.shooting, true, tr("Ordre du tournage")));
        });
        if o.shooting {
            ui.checkbox(&mut o.day_pages, tr("Une page par jour"));
        }
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut o.checkbox, tr("Cases à cocher"));
            ui.checkbox(&mut o.thumbs, tr("Vignettes"));
            ui.add_enabled_ui(!o.shooting, |ui| ui.checkbox(&mut o.place, tr("Lieu de tournage")));
            ui.checkbox(&mut o.status, tr("Statut"));
        });
        ui.label(RichText::new(tr("Champs")).color(theme::faint()));
        ui.horizontal_wrapped(|ui| {
            for f in self.project.setup.fields.clone() {
                let on = o.fields.contains(&f.id);
                if ui.selectable_label(on, &f.label).clicked() {
                    if on {
                        o.fields.retain(|x| *x != f.id);
                    } else {
                        o.fields.push(f.id.clone());
                    }
                }
            }
        });
        // Dans l'ordre du projet.
        o.fields.sort_by_key(|id| self.project.setup.fields.iter().position(|f| f.id == *id));
        let n = list::dropped(&self.project, o);
        if n > 0 {
            ui.label(RichText::new(tn!(n, "{n} champ sans place", "{n} champs sans place")).color(theme::warn()));
        }
    }

    /// Demande où écrire, puis exporte.
    pub fn export_ask(&mut self, a: ExportArgs) {
        self.export_args = Some(a.clone());
        let stem = self.file_stem();
        match a.format {
            Format::Pdf => {
                let name = match (&a.list, &a.send) {
                    (Some(_), _) => format!("{stem} {}.pdf", tr("liste de plans")),
                    (_, Some(s)) => format!("{stem} {}.pdf", s.name.trim().replace(['/', ':', '\\'], "-")),
                    _ => format!("{stem}.pdf"),
                };
                if let Some(p) = self.dialog_export().set_file_name(name).add_filter("PDF", &["pdf"]).save_file() {
                    let p = with_ext(p, "pdf");
                    match (&a.list, &a.send) {
                        (Some(o), _) => self.export_list_to(&p, o),
                        (_, Some(s)) => self.send_pdf_to(&p, &a.pages, a.present, s),
                        _ => self.export_pdf_to(&p, &a.pages, a.present),
                    };
                }
            }
            Format::Csv => {
                if let Some(p) = self.dialog_export().set_file_name(format!("{stem}.csv")).add_filter("CSV", &["csv"]).save_file() {
                    self.export_csv_to(&with_ext(p, "csv"), a.sep);
                }
            }
            Format::Timeline(kind) => {
                let ext = kind.ext();
                if let Some(p) = self.dialog_export().set_file_name(format!("{stem}.{ext}")).add_filter("DaVinci Resolve", &[ext]).save_file() {
                    let p = with_ext(p, ext);
                    // Le dialogue du système a déjà demandé pour la timeline elle-même.
                    let n = timeline::files(&self.project, &p, &timeline_options(&a, kind)).iter().skip(1).filter(|f| f.exists()).count();
                    if n > 0 {
                        self.dialogs.push(Dialog::Confirm {
                            title: tr("Remplacer les images existantes ?").into(),
                            text: tn!(n, "{n} fichier de ce dossier porte le même nom et sera remplacé.", "{n} fichiers de ce dossier portent le même nom et seront remplacés."),
                            ok: tr("Remplacer"),
                            what: ConfirmWhat::OverwriteTimeline(p, a),
                        });
                    } else {
                        self.export_timeline_to(&p, &a);
                    }
                }
            }
            Format::Image(_) => {
                if let Some(dir) = self.dialog_export().pick_folder() {
                    let n = self.image_files(&dir, &a).iter().filter(|f| f.1.exists()).count();
                    if n > 0 {
                        self.dialogs.push(Dialog::Confirm {
                            title: tr("Remplacer les images existantes ?").into(),
                            text: tn!(n, "{n} fichier de ce dossier porte le même nom et sera remplacé.", "{n} fichiers de ce dossier portent le même nom et seront remplacés."),
                            ok: tr("Remplacer"),
                            what: ConfirmWhat::OverwriteImages(dir, a),
                        });
                    } else {
                        self.export_images_to(&dir, &a);
                    }
                }
            }
        }
    }

    fn presentation_options(&mut self, ui: &mut Ui, o: &mut page::Presentation) {
        ui.checkbox(&mut o.cover, tr("Couverture"));
        let cover = self.project.cover.clone();
        if o.cover {
            let mut c = cover.clone();
            ui.indent("cover", |ui| {
                ui.add(egui::TextEdit::singleline(&mut c.subtitle).id(egui::Id::unique("cover-subtitle")).hint_text(tr("Sous-titre")).desired_width(f32::INFINITY));
                let credits = egui::TextEdit::multiline(&mut c.credits).id(egui::Id::unique("cover-credits")).hint_text(tr("Client, équipe, date : une ligne par information"));
                ui.add(credits.desired_rows(3).desired_width(f32::INFINITY).return_key(Some(egui::KeyboardShortcut::new(egui::Modifiers::NONE, egui::Key::Enter))));
            });
            if c != cover {
                self.mutate("type:cover", |p| p.cover = c);
            }
        }
        ui.horizontal(|ui| {
            match &cover.logo {
                None => {
                    if ui.button(tr("Choisir un logo…")).clicked()
                        && let Some(p) = self.dialog().add_filter(tr("Image"), &crate::transfer::IMAGE_EXTS).pick_file()
                    {
                        self.remember_dir(&p);
                        self.set_logo(&p);
                    }
                }
                Some(k) => {
                    let name = self.assets.get(k).map_or(String::new(), |a| format!("{} × {} px", a.w, a.h));
                    ui.label(tf!("Logo : {taille}", taille = name));
                    if ui.button(tr("Retirer")).clicked() {
                        self.mutate("", |p| p.cover.logo = None);
                    }
                }
            }
        });
        ui.add_enabled_ui(cover.logo.is_some(), |ui| ui.checkbox(&mut o.logo, tr("Logo au bas des pages")));
        ui.checkbox(&mut o.hide_technical, tr("Masquer les champs techniques"));
    }

    pub fn set_logo(&mut self, p: &Path) {
        match std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| self.assets.import(&b)) {
            Ok(k) => self.mutate("", |p| p.cover.logo = Some(k)),
            Err(e) => self.error(tr("Import impossible"), e),
        }
    }

    pub fn export_timeline_to(&mut self, p: &Path, a: &ExportArgs) -> bool {
        self.finish_edits();
        let Format::Timeline(kind) = a.format else { return false };
        let res = timeline::export(&self.project, &self.assets, p, &timeline_options(a, kind));
        let n = *res.as_ref().unwrap_or(&0);
        self.exported(p, res.map(|_| ()), tn!(n, "Timeline exportée : {n} plan.", "Timeline exportée : {n} plans."))
    }

    pub fn export_pdf_to(&mut self, p: &Path, pages: &str, present: Option<page::Presentation>) -> bool {
        self.finish_edits();
        let Some(list) = export::parse_pages(pages, self.project.page_count()) else { return false };
        let x = revision::Extras { floors: self.settings.print_floors, ..Default::default() };
        let data = page::export_sent(&self.project, &self.assets, &list, present.as_ref(), &x, Vec::new());
        let res = data.and_then(|b| store::write_atomic(p, &b));
        self.exported(p, res, tn!(list.len(), "PDF exporté : {n} page.", "PDF exporté : {n} pages."))
    }

    pub fn export_list_to(&mut self, p: &Path, o: &list::Options) -> bool {
        self.finish_edits();
        let res = list::export(&self.project, &self.assets, o).and_then(|b| store::write_atomic(p, &b));
        self.exported(p, res, tn!(self.project.shots.len(), "Liste exportée : {n} plan.", "Liste exportée : {n} plans."))
    }

    /// Exporte un PDF et garde cet état comme révision.
    pub fn send_pdf_to(&mut self, p: &Path, pages: &str, present: Option<page::Presentation>, s: &Send) -> bool {
        self.finish_edits();
        let Some(list) = export::parse_pages(pages, self.project.page_count()) else { return false };
        let (x, tail) = self.send_extras(s, past::now());
        let res = page::export_sent(&self.project, &self.assets, &list, present.as_ref(), &x, tail).and_then(|b| store::write_atomic(p, &b));
        let done = self.exported(p, res, tf!("PDF exporté et {version} gardée dans le projet.", version = s.name.trim()));
        if done {
            self.record_send(s);
        }
        done
    }

    pub fn export_csv_to(&mut self, p: &Path, sep: char) -> bool {
        self.finish_edits();
        let res = store::write_atomic(p, &export::csv(&self.project, sep));
        self.exported(p, res, tn!(self.project.shots.len(), "Liste exportée : {n} plan.", "Liste exportée : {n} plans."))
    }

    /// Plans à exporter et leurs fichiers.
    fn image_files(&self, dir: &Path, a: &ExportArgs) -> Vec<(usize, PathBuf)> {
        let Format::Image(kind) = a.format else { return Vec::new() };
        let some = self.selected_shots();
        let stem = self.file_stem();
        let want = |i: &usize| !a.selected || some.contains(&self.project.shots[*i].id);
        (0..self.project.shots.len()).filter(want).map(|i| (i, dir.join(export::shot_file(&stem, &self.project, i, kind)))).collect()
    }

    pub fn export_images_to(&mut self, dir: &Path, a: &ExportArgs) -> bool {
        self.finish_edits();
        let Format::Image(kind) = a.format else { return false };
        let files = self.image_files(dir, a);
        let mut res = Ok(());
        for (i, f) in &files {
            res = export::shot_image(&self.project, &self.assets, *i, a.width as f64, kind).and_then(|b| store::write_atomic(f, &b));
            if res.is_err() {
                break;
            }
        }
        self.exported(&dir.join("x"), res, tn!(files.len(), "{n} image exportée.", "{n} images exportées."))
    }

    fn exported(&mut self, p: &Path, res: Result<(), String>, done: String) -> bool {
        match res {
            Ok(()) => {
                self.remember_dir(p);
                self.toast(done);
                true
            }
            Err(e) => {
                self.error(tr("Export impossible"), e);
                false
            }
        }
    }
}

fn timeline_options(a: &ExportArgs, kind: timeline::Kind) -> timeline::Options {
    timeline::Options { kind, rate: a.rate, fallback: a.fallback, width: a.width }
}

fn with_ext(p: PathBuf, ext: &str) -> PathBuf {
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) { p } else { PathBuf::from(format!("{}.{ext}", p.display())) }
}
