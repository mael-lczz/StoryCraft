//! Fenêtre « Exporter » : PDF, images des plans, liste de plans.

use crate::app::StoryApp;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{DragValue, RichText, Ui};
use std::path::{Path, PathBuf};
use storycraft_core::export::{self, ImageKind};
use storycraft_core::timeline::{self, Rate};
use storycraft_core::*;

impl StoryApp {
    pub fn export_dialog(&mut self) {
        self.finish_edits();
        let args = self.export_args.clone().unwrap_or(ExportArgs { format: Format::Pdf, pages: String::new(), selected: false, width: 1920, sep: self.project.lang.csv(), present: None, rate: Rate::DEFAULT, fallback: 3.0 });
        // Le choix de pages dépend du projet : il ne se garde pas.
        let selected = args.selected && self.shot_sel.len() > 1;
        self.dialogs.push(Dialog::Export(ExportArgs { pages: String::new(), selected, ..args }));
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
                faint(ui, tr("Pages vectorielles, identiques à l'aperçu."));
                let mut on = a.present.is_some();
                ui.horizontal(|ui| {
                    ui.radio_value(&mut on, false, tr("Pages de travail"));
                    ui.radio_value(&mut on, true, tr("Présentation"));
                });
                if on != a.present.is_some() {
                    a.present = on.then(Default::default);
                }
                if let Some(o) = &mut a.present {
                    self.presentation_options(ui, o);
                }
                let count = self.project.page_count();
                ui.horizontal(|ui| {
                    ui.label(tr("Pages"));
                    let hint = tf!("toutes (1-{n})", n = count);
                    ui.add(egui::TextEdit::singleline(&mut a.pages).id(egui::Id::unique("export-pages")).hint_text(hint).desired_width(150.0));
                    ui.label(RichText::new(tr("ex. 1-3, 5")).color(theme::faint()));
                });
                match export::parse_pages(&a.pages, count) {
                    Some(v) => faint(ui, &tn!(v.len(), "{n} page à exporter", "{n} pages à exporter")),
                    None => {
                        ok = false;
                        ui.label(RichText::new(tf!("Pages entre 1 et {n} attendues.", n = count)).color(theme::warn()));
                    }
                }
            }
            Format::Image(_) => {
                faint(ui, tr("Une image par plan, sans la page ni les champs."));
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
        ui.add_space(14.0);
        let (mut go, mut cancel) = (false, false);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let b = ui.add_enabled_ui(ok, |ui| crate::dialogs::primary(ui, tr("Exporter…"))).inner;
            go = ok && (b || enter);
            cancel = ui.button(tr("Annuler")).clicked();
        });
        (go, cancel)
    }

    /// Demande où écrire, puis exporte.
    pub fn export_ask(&mut self, a: ExportArgs) {
        self.export_args = Some(a.clone());
        let stem = self.file_stem();
        match a.format {
            Format::Pdf => {
                if let Some(p) = self.dialog_export().set_file_name(format!("{stem}.pdf")).add_filter("PDF", &["pdf"]).save_file() {
                    self.export_pdf_to(&with_ext(p, "pdf"), &a.pages, a.present);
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
        let data = match &present {
            Some(o) => page::export_presentation(&self.project, &self.assets, &list, o),
            None => page::export_pdf_pages(&self.project, &self.assets, &list),
        };
        let res = data.and_then(|b| store::write_atomic(p, &b));
        self.exported(p, res, tn!(list.len(), "PDF exporté : {n} page.", "PDF exporté : {n} pages."))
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
