//! Gabarits et plans au sol : panneau des gabarits, édition à la place des pages, placement des
//! gabarits dans les plans, caméras et axe des 180°.

use crate::app::StoryApp;
use crate::state::*;
use crate::theme;
use crate::widgets::*;
use egui::{Align2, Color32, CursorIcon, DragValue, RichText, ScrollArea, Sense, Stroke, Ui, pos2, vec2};
use kurbo::{Affine, Point, Rect, Shape};
use storycraft_core::page::{Cell, Page, frame_affine};
use storycraft_core::scene::{Op, Scene, Stroke as SStroke};
use storycraft_core::*;

/// Échelle de la page d'un gabarit ou d'un plan au sol : points par unité de case.
const BOARD_SCALE: f64 = 0.5;
const BOARD_MARGIN: f64 = 28.0;
const BOARD_HEAD: f64 = 30.0;

impl StoryApp {
    // --- Édition ---------------------------------------------------------------------------------

    pub fn editing(&self) -> Option<u64> {
        self.editing.as_ref().map(|e| e.board)
    }
    pub fn editing_floor(&self) -> Option<&Floor> {
        self.project.floor(self.editing()?)
    }
    pub fn editing_master(&self) -> Option<&Master> {
        self.project.master(self.editing()?)
    }

    /// Ouvre un gabarit ou un plan au sol à la place des pages.
    pub fn edit_board(&mut self, id: u64) {
        if self.project.master(id).is_none() && self.project.floor(id).is_none() {
            return;
        }
        self.finish_edits();
        let back = match &self.editing {
            Some(e) => e.back,
            None => self.active.filter(|a| self.project.shot(*a).is_some()),
        };
        self.editing = Some(Editing { board: id, back });
        self.active = Some(id);
        self.shot_sel.clear();
        self.selection.clear();
        self.anchors.clear();
        self.crop = None;
        self.field_edit = None;
        self.grid = false;
        self.schedule = false;
        self.pages.clear();
        self.board_key = None;
        self.fit = true;
    }

    /// Revient aux pages, sur le plan actif d'avant.
    pub fn leave_board(&mut self) {
        let Some(e) = self.editing.take() else { return };
        self.end_text_edit();
        self.end_pen(false);
        let back = e.back.filter(|b| self.project.shot(*b).is_some()).or(self.project.shots.first().map(|s| s.id));
        self.active = back;
        self.shot_sel = back.into_iter().collect();
        self.selection.clear();
        self.anchors.clear();
        self.crop = None;
        self.pages.clear();
        self.board_key = None;
        self.fit = true;
    }

    /// Plan au sol de la séquence du plan actif (du projet hors séquence), créé au besoin.
    pub fn open_floor(&mut self) {
        let shot = match &self.editing {
            Some(e) => e.back,
            None => self.active,
        };
        let seq = shot.and_then(|s| self.project.shot(s)).and_then(|s| s.seq);
        self.open_floor_of(seq);
    }

    pub fn open_floor_of(&mut self, seq: Option<u64>) {
        let id = match self.project.floor_of(seq) {
            Some(f) => f.id,
            None => self.mutate("", |p| p.ensure_floor(seq)),
        };
        self.edit_board(id);
    }

    /// La surface éditée a disparu (annulation) : retour aux pages.
    pub fn check_board(&mut self) {
        if let Some(e) = &self.editing
            && self.project.board(e.board).is_none()
        {
            let back = e.back;
            self.editing = None;
            self.active = back.filter(|b| self.project.shot(*b).is_some());
            self.pages.clear();
            self.fit = true;
        }
    }

    /// Mise en page de la page d'édition : un titre et la surface.
    pub fn board_layout(&self, id: u64) -> Layout {
        let r = self.project.board_rect(id);
        let (w, h) = (r.width() * BOARD_SCALE, r.height() * BOARD_SCALE);
        let mut l = self.layout.clone();
        l.page_w = w + 2.0 * BOARD_MARGIN;
        l.page_h = h + 2.0 * BOARD_MARGIN + BOARD_HEAD;
        l.cells = vec![Rect::new(0.0, 0.0, l.page_w, l.page_h)];
        l.frame = Rect::new(BOARD_MARGIN, BOARD_MARGIN + BOARD_HEAD, BOARD_MARGIN + w, BOARD_MARGIN + BOARD_HEAD + h);
        l
    }

    /// Titre de la surface éditée.
    pub fn board_title(&self, id: u64) -> String {
        if let Some(m) = self.project.master(id) {
            return tf!("Gabarit « {nom} »", nom = m.name);
        }
        self.project.floor(id).map(|f| self.project.floor_title(f, i18n::ui())).unwrap_or_default()
    }

    /// Page d'édition : les bases d'un gabarit (estompées, intouchables) puis ses objets ; ou le plan
    /// au sol et le numéro de ses caméras.
    pub fn board_page(&self, id: u64, hide: Option<NodeId>) -> Page {
        let l = &self.view;
        let mut s = Scene { w: l.page_w, h: l.page_h, ops: Vec::new() };
        s.fill(Rect::new(0.0, 0.0, l.page_w, l.page_h).to_path(0.1), Rgba::WHITE);
        let title = self.board_title(id);
        let t = fonts::ellipsize(fonts::FontId::SemiBold, 13.0, &title, l.page_w - 2.0 * BOARD_MARGIN);
        s.text(BOARD_MARGIN, BOARD_MARGIN + 12.0, 13.0, fonts::FontId::SemiBold, Rgba::INK, t);
        let frame = l.frame;
        let m = frame_affine(frame);
        let shown = |items: &[Node]| -> Vec<Node> {
            let mut v = items.to_vec();
            if let Some(h) = hide
                && let Some(n) = find_mut(&mut v, h)
            {
                n.visible = false;
            }
            v
        };
        s.ops.push(Op::PushClip(frame.to_path(0.1)));
        if let Some(mst) = self.project.master(id) {
            let under = self.project.master_under(id);
            if !under.is_empty() {
                s.ops.push(Op::PushLayer { opacity: 0.45, bounds: frame });
                for n in &under {
                    n.draw(m, &mut s, &self.assets);
                }
                s.ops.push(Op::PopLayer);
            }
            for n in &shown(&mst.items) {
                n.draw(m, &mut s, &self.assets);
            }
        } else if let Some(f) = self.project.floor(id) {
            let f = Floor { items: shown(&f.items), ..f.clone() };
            storycraft_core::floor::draw_floor(&self.project, &f, m, &mut s, &self.assets);
        }
        s.ops.push(Op::PopClip);
        s.ops.push(Op::Path { path: frame.to_path(0.1), fill: None, stroke: Some(SStroke { color: Rgba::INK, width: 0.9, dash: None, round: false }) });
        Page { scene: s, zones: Vec::new(), cells: vec![Cell { shot: id, rect: l.cells[0], frame }] }
    }

    /// Bandeau de la page d'édition : titre et « Terminé ».
    pub fn board_bar(&mut self, ui: &mut Ui) {
        let Some(id) = self.editing() else { return };
        let r = self.canvas_rect;
        let bar = egui::Rect::from_min_size(r.min + vec2(12.0, 10.0), vec2((r.width() - 24.0).min(520.0), 34.0));
        egui::Area::new(egui::Id::unique("board-bar")).fixed_pos(bar.min).order(egui::Order::Middle).show(ui.ctx(), |ui| {
            egui::Frame::new().fill(theme::control()).corner_radius(7.0).stroke(Stroke::new(1.0, theme::outline())).inner_margin(egui::Margin::symmetric(10, 5)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let icon = if self.project.floor(id).is_some() { "sc-floor" } else { "sc-master" };
                    let (ir, _) = ui.allocate_exact_size(vec2(18.0, 20.0), Sense::hover());
                    self.icons.paint(ui.painter(), icon, ir.center(), 16.0, theme::accent());
                    ui.label(RichText::new(self.board_title(id)).font(theme::semibold(13.0)));
                    if let Some(m) = self.project.master(id) {
                        let n = self.project.master_users(m.id).len();
                        faint(ui, &tn!(n, "{n} plan l'utilise", "{n} plans l'utilisent"));
                    }
                    if crate::dialogs::primary(ui, tr("Terminé")) {
                        self.leave_board();
                    }
                });
            });
        });
    }

    /// Axe des 180°, caméras du mauvais côté et liens vers les plans : à l'écran seulement.
    pub fn board_overlays(&mut self, ui: &mut Ui) {
        let Some(f) = self.editing_floor().cloned() else { return };
        let Some(screen) = self.board_screen() else { return };
        let to = |p: Point| {
            let q = screen * p;
            pos2(q.x as f32, q.y as f32)
        };
        let frame = egui::Rect::from_two_pos(to(Point::ZERO), to(Point::new(FLOOR_W, FLOOR_H)));
        let painter = ui.painter().with_clip_rect(frame.intersect(self.canvas_rect));
        if let Some((a, b)) = self.project.axis_line(&f) {
            let d = (b - a).normalize() * 4000.0;
            painter.extend(egui::Shape::dashed_line(&[to(a - d), to(b + d)], Stroke::new(2.0, theme::bad()), 9.0, 6.0));
            for c in [a, b] {
                painter.circle_stroke(to(c), 6.0, Stroke::new(2.0, theme::bad()));
            }
        }
        for id in self.project.wrong_side(&f) {
            if let Some(b) = f.items.iter().find(|n| n.id == id).and_then(Node::bounds) {
                let r = egui::Rect::from_two_pos(to(b.origin()), to(Point::new(b.x1, b.y1))).expand(6.0);
                painter.rect_stroke(r, 6.0, Stroke::new(2.5, theme::bad()), egui::StrokeKind::Outside);
                self.icons.paint(&painter, "sc-warn", r.right_top() + vec2(2.0, -2.0), 16.0, theme::bad());
                let tip = tr("Cette caméra franchit l'axe des 180° : le regard des personnages s'inverse au montage.");
                ui.interact(r, ui.scope_id().with(("axis", id)), Sense::hover()).on_hover_text(tip);
            }
        }
        // Le numéro d'une caméra liée mène à son plan.
        let mut go = None;
        for (cam, shot) in &f.cameras {
            let (Some(shot), Some(at)) = (shot, f.items.iter().find(|n| n.id == *cam).and_then(storycraft_core::floor::badge_at)) else { continue };
            let r = egui::Rect::from_center_size(to(at), vec2(26.0, 26.0) * self.zoom.max(0.6));
            let resp = ui.interact(r, ui.scope_id().with(("cam-link", cam)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            if resp.hovered() {
                painter.circle_stroke(r.center(), r.width() / 2.0, Stroke::new(2.0, theme::accent()));
            }
            let n = self.project.shot_index(*shot).map(|i| self.project.shot_number(i)).unwrap_or_default();
            if resp.on_hover_text(tf!("Aller au plan {n}", n = n)).clicked() {
                go = Some(*shot);
            }
        }
        if let Some(s) = go {
            self.leave_board();
            self.activate(Some(s));
            self.reveal_shot(s);
        }
    }

    /// Surface éditée → écran.
    pub fn board_screen(&self) -> Option<Affine> {
        self.frame_screen(self.editing()?)
    }

    // --- Panneau des gabarits --------------------------------------------------------------------

    pub fn masters_panel(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("+ Nouveau")).on_hover_text(tr("Gabarit vide, à dessiner")).clicked() {
                self.dialogs.push(Dialog::Name { title: tr("Nouveau gabarit"), text: String::new(), what: NameWhat::NewMaster(false), focus: true });
            }
            let can = !self.selection.is_empty() && self.active_shot().is_some();
            if ui.add_enabled(can, egui::Button::new(tr("Depuis la sélection"))).on_hover_text(tr("Les objets sélectionnés deviennent un gabarit, appliqué à ce plan")).clicked() {
                self.dialogs.push(Dialog::Name { title: tr("Nouveau gabarit"), text: String::new(), what: NameWhat::NewMaster(true), focus: true });
            }
        });
        if self.project.masters.is_empty() {
            ui.add_space(6.0);
            faint(ui, tr("Un gabarit réunit des objets communs à plusieurs plans : un décor, un personnage. Modifie-le, et tous ses plans suivent."));
            return;
        }
        faint(ui, tr("Glisse un gabarit sur un plan, ou double-clique pour le dessiner."));
        let masters = self.project.masters.clone();
        let mut open = None;
        ScrollArea::vertical().id_salt("masters").auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for m in &masters {
                if let Some(id) = self.master_row(ui, &ctx, m) {
                    open = Some(id);
                }
            }
        });
        if let Some(id) = open {
            self.edit_board(id);
        }
    }

    /// Une ligne du panneau ; renvoie le gabarit à ouvrir.
    fn master_row(&mut self, ui: &mut Ui, ctx: &egui::Context, m: &Master) -> Option<u64> {
        let w = ui.available_width();
        let (r, resp) = ui.allocate_exact_size(vec2(w, 48.0), Sense::click_and_drag());
        let editing = self.editing() == Some(m.id);
        if editing || resp.hovered() {
            ui.painter().rect_filled(r, 5.0, if editing { theme::selected() } else { theme::hover() });
        }
        let ratio = self.project.setup.ratio.value() as f32;
        let th = 40.0;
        let tw = (th * ratio).min(76.0);
        let thumb = egui::Rect::from_min_size(r.min + vec2(4.0, (r.height() - th) / 2.0), vec2(tw, th));
        ui.painter().rect_filled(thumb, 2.0, Color32::WHITE);
        let nodes = self.project.master_nodes(m.id);
        let k = tw as f64 / FRAME_W;
        let tex = self.thumb(ctx, format!("master-{}", m.id), &nodes, Affine::scale(k), tw as f64, (tw / ratio) as f64);
        ui.painter().image(tex, egui::Rect::from_center_size(thumb.center(), vec2(tw, tw / ratio)), egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        ui.painter().rect_stroke(thumb, 2.0, Stroke::new(1.0, theme::border()), egui::StrokeKind::Outside);
        let text = egui::Rect::from_min_max(pos2(thumb.max.x + 8.0, r.min.y + 4.0), pos2(r.max.x - 26.0, r.center().y + 2.0));
        let users = self.project.master_users(m.id).len();
        let name = if m.name.trim().is_empty() { tr("Sans nom").to_string() } else { m.name.clone() };
        text_in(ui, text, &name, 12.5, theme::text(), Align2::LEFT_CENTER);
        let mut info = tn!(users, "{n} plan", "{n} plans");
        if let Some(b) = m.base.and_then(|b| self.project.master(b)) {
            info = format!("{info} · {}", tf!("basé sur « {nom} »", nom = b.name));
        }
        let sub = egui::Rect::from_min_max(pos2(text.min.x, r.center().y), pos2(text.max.x, r.max.y - 4.0));
        text_in(ui, sub, &info, 11.0, theme::faint(), Align2::LEFT_CENTER);
        let menu_r = egui::Rect::from_center_size(pos2(r.max.x - 13.0, r.center().y), vec2(22.0, 24.0));
        let label = name.clone();
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
        if resp.drag_started() {
            resp.dnd_set_drag_payload(Payload::Master(m.id));
        }
        if resp.dragged()
            && let Some(p) = ui.input(|i| i.pointer.interact_pos())
        {
            let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("drag-master")));
            painter.image(tex, egui::Rect::from_center_size(p, vec2(tw, tw / ratio) * 1.3), egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(200));
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        let mut open = resp.double_clicked().then_some(m.id);
        let menu = ui.interact(menu_r, ui.scope_id().with(("master-menu", m.id)), Sense::click());
        self.icons.paint(ui.painter(), "menu", menu_r.center(), 13.0, if menu.hovered() { theme::accent() } else { theme::faint() });
        let menu = menu.on_hover_text(tr("Options du gabarit"));
        let mut show = |app: &mut StoryApp, ui: &mut Ui| app.master_menu(ui, m, &mut open);
        egui::Popup::menu(&menu).show(|ui| show(self, ui));
        resp.context_menu(|ui| show(self, ui));
        open
    }

    fn master_menu(&mut self, ui: &mut Ui, m: &Master, open: &mut Option<u64>) {
        if ui.button(tr("Dessiner le gabarit")).clicked() {
            *open = Some(m.id);
            ui.close();
        }
        let ids = self.selected_shots();
        if ui.add_enabled(!ids.is_empty() && self.editing().is_none(), egui::Button::new(tn!(ids.len(), "Appliquer au plan sélectionné", "Appliquer aux {n} plans sélectionnés"))).clicked() {
            self.apply_master_to(m.id, &ids);
            ui.close();
        }
        let seq = self.active_shot().and_then(|s| s.seq);
        if let Some(q) = seq
            && ui.button(tr("Appliquer à toute la séquence")).clicked()
        {
            let all: Vec<u64> = self.project.shots.iter().filter(|s| s.seq == Some(q)).map(|s| s.id).collect();
            self.apply_master_to(m.id, &all);
            ui.close();
        }
        ui.separator();
        if ui.button(tr("Renommer…")).clicked() {
            self.dialogs.push(Dialog::Name { title: tr("Renommer le gabarit"), text: m.name.clone(), what: NameWhat::RenameMaster(m.id), focus: true });
            ui.close();
        }
        if ui.button(tr("Dupliquer")).clicked() {
            let name = tf!("{nom} (copie)", nom = m.name);
            self.mutate("", |p| p.duplicate_master(m.id, &name));
            ui.close();
        }
        ui.menu_button(tr("Basé sur"), |ui| {
            if ui.selectable_label(m.base.is_none(), tr("Aucun##gabarit")).clicked() {
                self.mutate("", |p| p.master_mut(m.id).into_iter().for_each(|x| x.base = None));
                ui.close();
            }
            for b in self.project.masters.clone().iter().filter(|b| b.id != m.id) {
                let ok = self.project.can_base(m.id, b.id);
                let r = ui.add_enabled(ok, egui::Button::selectable(m.base == Some(b.id), b.name.as_str()));
                let r = if ok { r } else { r.on_disabled_hover_text(tr("Impossible : ce gabarit s'appuie déjà sur celui-ci.")) };
                if r.clicked() {
                    self.mutate("", |p| p.master_mut(m.id).into_iter().for_each(|x| x.base = Some(b.id)));
                    ui.close();
                }
            }
        });
        ui.separator();
        if ui.button(tr("Supprimer…")).clicked() {
            self.ask_delete_master(m.id);
            ui.close();
        }
    }

    pub fn ask_delete_master(&mut self, id: u64) {
        let used = !self.project.master_users(id).is_empty() || self.project.masters.iter().any(|m| m.base == Some(id));
        if used {
            self.dialogs.push(Dialog::DeleteMaster(id));
        } else {
            if self.editing() == Some(id) {
                self.leave_board();
            }
            self.mutate("", |p| p.delete_master(id, Unlink::Remove));
        }
    }

    pub fn delete_master(&mut self, id: u64, how: Unlink) {
        if self.editing() == Some(id) {
            self.leave_board();
        }
        self.mutate("", |p| p.delete_master(id, how));
        self.toast(match how {
            Unlink::Remove => tr("Gabarit supprimé ; ses objets ont quitté les plans."),
            Unlink::Detach => tr("Gabarit supprimé ; ses objets restent dans les plans."),
        });
    }

    /// Nouveau gabarit, vide ou fait de la sélection (qui le reçoit aussitôt).
    pub fn new_master(&mut self, name: String, from_selection: bool) {
        let name = if name.trim().is_empty() { tr("Gabarit").to_string() } else { name };
        if !from_selection {
            let id = self.mutate("", |p| p.add_master(&name, Vec::new()));
            self.edit_board(id);
            return;
        }
        let (Some(shot), nodes) = (self.active_shot().map(|s| s.id), self.ordered_selection()) else { return };
        if nodes.is_empty() {
            return;
        }
        let ids: Vec<NodeId> = self.selection.clone();
        self.mutate("", |p| {
            let m = p.add_master(&name, nodes);
            if let Some(s) = p.board_mut(shot) {
                for id in &ids {
                    remove(s, *id);
                }
            }
            p.apply_master(m, &[shot]);
        });
        self.selection.clear();
        self.toast(tf!("Gabarit « {nom} » créé et appliqué à ce plan.", nom = name));
    }

    /// Applique un gabarit à des plans.
    pub fn apply_master_to(&mut self, master: u64, ids: &[u64]) {
        let n = self.mutate("", |p| p.apply_master(master, ids));
        let name = self.project.master(master).map(|m| m.name.clone()).unwrap_or_default();
        self.toast(if n == 0 { tr("Ces plans ont déjà ce gabarit.").to_string() } else { tn!(n, "Gabarit « {nom} » appliqué à {n} plan.", "Gabarit « {nom} » appliqué à {n} plans.").replace("{nom}", &name) });
    }

    /// Gabarit lâché sur un plan : sur toute la sélection si le plan en fait partie.
    pub fn drop_master(&mut self, master: u64, shot: u64) {
        let ids = if self.shot_sel.contains(&shot) && self.shot_sel.len() > 1 { self.selected_shots() } else { vec![shot] };
        self.apply_master_to(master, &ids);
        self.activate(Some(shot));
    }

    /// ⇧⌘+clic : l'objet du gabarit sous le pointeur devient modifiable dans ce plan.
    pub fn release_at(&mut self, shot: u64, p: Point, tol: f64) -> bool {
        let Some(s) = self.project.shot(shot) else { return false };
        let Some((m, node)) = self.project.master_hit(s, p, tol) else { return false };
        let local = self.mutate("", |p| p.release(shot, m, node));
        if let Some(l) = local {
            self.activate(Some(shot));
            self.selection = vec![l];
            self.toast(tr("Objet libéré : il se modifie dans ce plan seulement."));
        }
        true
    }

    // --- Onglet Plan : gabarits du plan ---------------------------------------------------------

    pub fn shot_masters(&mut self, ui: &mut Ui, shot: &Shot) {
        section(ui, tr("Gabarits"));
        if shot.masters.is_empty() {
            faint(ui, if self.project.masters.is_empty() { tr("Aucun. Crée-en un dans le panneau Gabarits.") } else { tr("Aucun. Glisse un gabarit du panneau sur le plan.") });
        }
        for u in shot.masters.clone() {
            let Some(m) = self.project.master(u.master).cloned() else { continue };
            egui::Frame::new().fill(theme::sunken()).corner_radius(5.0).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&m.name).font(theme::semibold(12.5)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.icon_button(ui, "x", 12.0, false, tr("Retirer ce gabarit du plan")).clicked() {
                            self.mutate("", |p| p.unapply_master(shot.id, m.id));
                        }
                        if self.icon_button(ui, "pen-tool", 12.0, false, tr("Dessiner le gabarit")).clicked() {
                            self.edit_board(m.id);
                        }
                    });
                });
                let mut v = u.clone();
                let mut changed = false;
                ui.horizontal(|ui| {
                    ui.label(RichText::new("X").color(theme::faint()));
                    changed |= ui.add(DragValue::new(&mut v.dx).speed(2.0).max_decimals(0)).changed();
                    ui.label(RichText::new("Y").color(theme::faint()));
                    changed |= ui.add(DragValue::new(&mut v.dy).speed(2.0).max_decimals(0)).changed();
                    ui.label(RichText::new(tr("Taille")).color(theme::faint()));
                    let mut pc = v.scale * 100.0;
                    if ui.add(DragValue::new(&mut pc).speed(0.5).range(5.0..=1000.0).max_decimals(0).suffix(" %")).changed() {
                        v.scale = pc / 100.0;
                        changed = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    changed |= ui.checkbox(&mut v.flip, tr("Retourné")).changed();
                    if v.is_placed() && ui.small_button(tr("Recentrer")).clicked() {
                        (v.dx, v.dy, v.scale, v.flip) = (0.0, 0.0, 1.0, false);
                        changed = true;
                    }
                    if !u.released.is_empty() && ui.small_button(tn!(u.released.len(), "Rétablir {n} objet libéré", "Rétablir {n} objets libérés")).clicked() {
                        self.mutate("", |p| p.restore_all(shot.id, m.id));
                    }
                    if ui.small_button(tr("Détacher du gabarit")).on_hover_text(tr("Ses objets deviennent des objets ordinaires de ce plan.")).clicked() {
                        self.mutate("", |p| p.detach_master(shot.id, m.id));
                    }
                });
                if changed {
                    self.mutate(&format!("prop:use{}", m.id), |p| {
                        if let Some(x) = p.shot_mut(shot.id).and_then(|s| s.masters.iter_mut().find(|x| x.master == m.id)) {
                            (x.dx, x.dy, x.scale, x.flip) = (v.dx, v.dy, v.scale.max(0.05), v.flip);
                        }
                    });
                }
            });
        }
        if !shot.masters.is_empty() {
            faint(ui, tr("⇧⌘+clic sur un objet du gabarit le libère : il se modifie alors dans ce plan seulement."));
        }
    }

    // --- Propriétés ------------------------------------------------------------------------------

    /// Objet libéré d'un gabarit : d'où il vient, et « Rétablir ».
    pub fn released_props(&mut self, ui: &mut Ui) {
        let (Some(shot), [id]) = (self.active_shot().map(|s| s.id), self.selection.as_slice()) else { return };
        let id = *id;
        let Some((m, _)) = self.project.released_from(shot, id) else { return };
        let name = self.project.master(m).map(|m| m.name.clone()).unwrap_or_default();
        divider(ui);
        section(ui, tr("Gabarit"));
        faint(ui, &tf!("Libéré du gabarit « {nom} » : il ne suit plus ses changements.", nom = name));
        if ui.button(tr("Rétablir")).on_hover_text(tr("Relie de nouveau l'objet au gabarit ; ses modifications ici sont perdues.")).clicked() {
            self.mutate("", |p| p.restore(shot, id));
            self.selection.clear();
        }
    }

    /// Plan au sol : caméra liée à un plan, axe des 180°.
    pub fn floor_props(&mut self, ui: &mut Ui) {
        let Some(f) = self.editing_floor().cloned() else { return };
        let top: Vec<NodeId> = self.selection.iter().copied().filter(|id| f.items.iter().any(|n| n.id == *id)).collect();
        divider(ui);
        section(ui, tr("Plan au sol"));
        if let [id] = top.as_slice() {
            let id = *id;
            let mut cam = f.cameras.contains_key(&id);
            if ui.checkbox(&mut cam, tr("C'est une caméra")).changed() {
                self.mutate("", |p| {
                    if let Some(x) = p.floor_mut(f.id) {
                        if cam {
                            x.cameras.insert(id, None);
                        } else {
                            x.cameras.remove(&id);
                        }
                    }
                });
            }
            if cam {
                let current = f.cameras.get(&id).copied().flatten();
                let label = |app: &StoryApp, s: Option<u64>| match s.and_then(|s| app.project.shot_index(s)) {
                    Some(i) => tf!("Plan {n}", n = app.project.shot_number(i)),
                    None => tr("Aucun##plan").to_string(),
                };
                ui.horizontal(|ui| {
                    ui.label(tr("Plan filmé"));
                    let mut pick = None;
                    egui::ComboBox::from_id_salt("cam-shot").width(130.0).selected_text(label(self, current)).show_ui(ui, |ui| {
                        if ui.selectable_label(current.is_none(), tr("Aucun##plan")).clicked() {
                            pick = Some(None);
                        }
                        // Les plans de la séquence d'abord ; tous si le plan au sol est celui du projet.
                        let list: Vec<u64> = self.project.shots.iter().filter(|s| f.seq.is_none() || s.seq == f.seq).map(|s| s.id).collect();
                        for s in list {
                            if ui.selectable_label(current == Some(s), label(self, Some(s))).clicked() {
                                pick = Some(Some(s));
                            }
                        }
                    });
                    if let Some(s) = pick {
                        self.mutate("", |p| {
                            if let Some(x) = p.floor_mut(f.id) {
                                x.cameras.insert(id, s);
                            }
                        });
                    }
                });
                faint(ui, tr("Son numéro suit la numérotation des plans ; un clic dessus mène au plan."));
            }
        }
        if let [a, b] = top.as_slice() {
            let (a, b) = (*a, *b);
            if ui.button(tr("Définir l'axe des 180° entre ces deux objets")).clicked() {
                self.mutate("", |p| p.floor_mut(f.id).into_iter().for_each(|x| x.axis = Some([a, b])));
            }
        }
        if f.axis.is_some() {
            let wrong = self.project.wrong_side(&f).len();
            if wrong > 0 {
                ui.label(RichText::new(tn!(wrong, "{n} caméra franchit l'axe des 180°.", "{n} caméras franchissent l'axe des 180°.")).color(theme::bad()).size(12.0));
            }
            if ui.button(tr("Retirer l'axe des 180°")).clicked() {
                self.mutate("", |p| p.floor_mut(f.id).into_iter().for_each(|x| x.axis = None));
            }
        } else if top.len() != 2 {
            faint(ui, tr("Sélectionne deux personnages pour tracer l'axe des 180°."));
        }
    }

    /// Choix du plan au sol : séquences, projet, plans au sol sans séquence.
    pub fn floor_menu(&mut self, ui: &mut Ui) {
        let mut open = None;
        if ui.button(tr("Tout le projet")).clicked() {
            open = Some(None);
        }
        for (k, q) in self.project.sequences.clone().iter().enumerate() {
            let has = self.project.floor_of(Some(q.id)).is_some_and(|f| !f.items.is_empty());
            let t = self.project.sequence_title(k, i18n::ui());
            if ui.button(if has { format!("{t}  ●") } else { t }).clicked() {
                open = Some(Some(q.id));
            }
        }
        let orphans: Vec<Floor> = self.project.floors.iter().filter(|f| self.project.floor_orphan(f)).cloned().collect();
        if !orphans.is_empty() {
            ui.separator();
            faint(ui, tr("Sans séquence"));
            for f in orphans {
                ui.horizontal(|ui| {
                    if ui.button(self.project.floor_title(&f, i18n::ui())).clicked() {
                        self.edit_board(f.id);
                        ui.close();
                    }
                    ui.menu_button(tr("Rattacher"), |ui| {
                        for (k, q) in self.project.sequences.clone().iter().enumerate() {
                            let free = self.project.floor_of(Some(q.id)).is_none();
                            if ui.add_enabled(free, egui::Button::new(self.project.sequence_title(k, i18n::ui()))).clicked() {
                                self.mutate("", |p| p.attach_floor(f.id, Some(q.id)));
                                ui.close();
                            }
                        }
                    });
                    if self.icon_button(ui, "trash-2", 12.0, false, tr("Supprimer ce plan au sol")).clicked() {
                        if self.editing() == Some(f.id) {
                            self.leave_board();
                        }
                        self.mutate("", |p| p.floors.retain(|x| x.id != f.id));
                        ui.close();
                    }
                });
            }
        }
        if let Some(seq) = open {
            self.open_floor_of(seq);
            ui.close();
        }
    }
}
