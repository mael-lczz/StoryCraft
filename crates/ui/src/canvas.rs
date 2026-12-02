//! La zone de travail : pages, outils à la souris, poignées et saisie directe sur la page.

use crate::app::StoryApp;
use crate::snap::{self, Targets};
use crate::state::*;
use crate::theme;
use egui::{Align2, Color32, CursorIcon, FontId, Pos2, Sense, Stroke, TextureOptions, pos2, vec2};
use kurbo::{Affine, Point, Rect, Vec2};
use std::time::{Duration, Instant};
use storycraft_core::page::{self, Slot, Zone, frame_affine};
use storycraft_core::*;

const PAGE_GAP: f32 = 26.0;
const HANDLES: [(f64, f64); 8] = [(0.0, 0.0), (0.5, 0.0), (1.0, 0.0), (1.0, 0.5), (1.0, 1.0), (0.5, 1.0), (0.0, 1.0), (0.0, 0.5)];
const ROT_OFFSET: f32 = 24.0;
/// Prise autour des traits, en points d'écran : d'abord au plus juste, puis large si rien n'est dessous.
const GRAB_TIGHT: f64 = 3.0;
const GRAB_NEAR: f64 = 9.0;
/// Côté en dessous duquel les poignées du milieu gênent plus qu'elles n'aident.
const MIN_SIDE: f32 = 28.0;

pub enum HandleHit {
    Scale(f64, f64),
    Rotate,
}

impl StoryApp {
    // --- Repères -----------------------------------------------------------------------------------

    /// Pages affichées : celles du projet, ou la page d'édition d'un gabarit ou d'un plan au sol.
    pub fn view_pages(&self) -> usize {
        if self.editing.is_some() { 1 } else { self.project.page_count() }
    }
    /// Plan (ou surface éditée) de la case `k` de la page `pg`.
    fn cell_shot(&self, pg: usize, k: usize) -> Option<u64> {
        match &self.editing {
            Some(e) => (pg == 0 && k == 0).then_some(e.board),
            None => self.project.shots.get(pg * self.project.setup.per_page.max(1) as usize + k).map(|s| s.id),
        }
    }

    fn page_origin(&self, i: usize) -> Pos2 {
        let h = self.view.page_h as f32 + PAGE_GAP;
        self.canvas_rect.center_top() + self.pan + vec2(-(self.view.page_w as f32) * 0.5, i as f32 * h + PAGE_GAP) * self.zoom
    }
    fn page_rect(&self, i: usize) -> egui::Rect {
        egui::Rect::from_min_size(self.page_origin(i), vec2(self.view.page_w as f32, self.view.page_h as f32) * self.zoom)
    }
    fn to_screen(&self, i: usize, p: Point) -> Pos2 {
        self.page_origin(i) + vec2(p.x as f32, p.y as f32) * self.zoom
    }
    fn rect_screen(&self, i: usize, r: Rect) -> egui::Rect {
        egui::Rect::from_min_max(self.to_screen(i, r.origin()), self.to_screen(i, Point::new(r.x1, r.y1)))
    }
    fn to_page(&self, pos: Pos2) -> Option<(usize, Point)> {
        (0..self.view_pages()).find(|i| self.page_rect(*i).contains(pos)).map(|i| {
            let d = (pos - self.page_origin(i)) / self.zoom;
            (i, Point::new(d.x as f64, d.y as f64))
        })
    }
    /// Page et cadre d'un plan.
    fn shot_frame(&self, shot: u64) -> Option<(usize, Rect)> {
        if let Some(e) = &self.editing {
            return (e.board == shot).then(|| (0, self.view.frame + self.view.cells[0].origin().to_vec2()));
        }
        let i = self.project.shot_index(shot)?;
        let per = self.project.setup.per_page.max(1) as usize;
        let cell = self.view.cells.get(i % per)?;
        Some((i / per, self.view.frame + cell.origin().to_vec2()))
    }
    /// Case (repère dessin) → écran.
    pub(crate) fn frame_screen(&self, shot: u64) -> Option<Affine> {
        let (pg, f) = self.shot_frame(shot)?;
        let o = self.page_origin(pg);
        Some(Affine::translate((o.x as f64, o.y as f64)) * Affine::scale(self.zoom as f64) * frame_affine(f))
    }
    /// Plan dont le cadre est sous `pos`, et position dans la case.
    pub fn frame_at(&self, pos: Pos2) -> Option<(u64, Point)> {
        let (pg, p) = self.to_page(pos)?;
        for (k, cell) in self.view.cells.iter().enumerate() {
            let f = self.view.frame + cell.origin().to_vec2();
            if f.contains(p)
                && let Some(s) = self.cell_shot(pg, k)
            {
                return Some((s, frame_affine(f).inverse() * p));
            }
        }
        None
    }
    fn cell_at(&self, pos: Pos2) -> Option<usize> {
        if self.editing.is_some() {
            return None;
        }
        let (pg, p) = self.to_page(pos)?;
        let per = self.project.setup.per_page.max(1) as usize;
        let k = self.view.cells.iter().position(|c| c.contains(p))?;
        let i = pg * per + k;
        (i < self.project.shots.len()).then_some(i)
    }
    /// Écran → case du plan `shot`, même hors du cadre.
    fn in_frame(&self, shot: u64, pos: Pos2) -> Option<Point> {
        Some(self.frame_screen(shot)?.inverse() * Point::new(pos.x as f64, pos.y as f64))
    }
    fn sp(&self, shot: u64, p: Point) -> Pos2 {
        let q = self.frame_screen(shot).unwrap_or(Affine::IDENTITY) * p;
        pos2(q.x as f32, q.y as f32)
    }
    /// Unités de case par point d'écran.
    fn unit(&self, shot: u64) -> f64 {
        self.frame_screen(shot).map_or(1.0, |a| 1.0 / a.determinant().abs().sqrt())
    }

    pub fn zoom_by(&mut self, k: f32, at: Option<Pos2>) {
        let anchor = at.unwrap_or(self.canvas_rect.center());
        let old = self.zoom;
        self.zoom = (self.zoom * k).clamp(0.1, 8.0);
        let k = self.zoom / old;
        let o = self.canvas_rect.center_top();
        self.pan = (o + self.pan - anchor) * k + (anchor - o);
        self.fit = false;
        self.zoom_changed = Some(Instant::now());
    }

    fn do_fit(&mut self) {
        let a = self.canvas_rect.size() - vec2(48.0, 48.0);
        let (w, h) = (self.view.page_w as f32, self.view.page_h as f32 + PAGE_GAP);
        self.zoom = (a.x / w).min(a.y / (h - PAGE_GAP)).clamp(0.1, 8.0);
        self.goto_page(self.current_page);
        self.fit = false;
        self.zoom_changed = None;
    }

    pub fn goto_page(&mut self, i: usize) {
        let i = i.min(self.view_pages() - 1);
        self.current_page = i;
        let page_h = self.view.page_h as f32 * self.zoom;
        let top = (i as f32 * (self.view.page_h as f32 + PAGE_GAP) + PAGE_GAP) * self.zoom;
        let free = ((self.canvas_rect.height() - page_h) / 2.0).max(16.0);
        self.pan = vec2(0.0, free - top);
    }

    pub fn reveal_shot(&mut self, id: u64) {
        if self.editing.is_some() {
            return;
        }
        self.refresh_layout();
        self.grid_reveal = self.grid.then_some(id);
        if let Some((pg, f)) = self.shot_frame(id) {
            let r = self.rect_screen(pg, f);
            if !self.canvas_rect.intersects(r.shrink(r.height() * 0.3)) || !self.canvas_rect.contains(r.center()) {
                self.goto_page(pg);
            }
        }
    }

    // --- Affichage -----------------------------------------------------------------------------------

    fn cached_page(&mut self, ctx: &egui::Context, i: usize) {
        if let Some(id) = self.editing() {
            let hide = self.text_edit.as_ref().map(|t| t.node);
            let key = (id, self.rev, hide);
            if self.board_key != Some(key) || !self.pages.contains_key(&i) {
                let page = self.board_page(id, hide);
                let old = self.pages.remove(&i);
                let tex = old.as_ref().and_then(|c| c.tex.clone());
                let key0 = old.map(|c| c.key).unwrap_or_else(|| PageKey {
                    setup: self.project.setup.clone(),
                    title: String::new(),
                    shots: Vec::new(),
                    first: 0,
                    pages: 1,
                    total: 0.0,
                    lang: self.project.lang,
                    heads: Vec::new(),
                    hide: None,
                    hide_node: None,
                });
                self.pages.insert(i, PageCache { key: key0, page, tex, scale: 0.0 });
                self.board_key = Some(key);
            }
            return self.paint_cache(ctx, i);
        }
        let per = self.project.setup.per_page.max(1) as usize;
        let hide = self.field_edit.as_ref().map(|f| f.slot.clone());
        let hide_node = self.text_edit.as_ref().map(|t| t.node);
        let first = i * per;
        let shots = &self.project.shots[first.min(self.project.shots.len())..(first + per).min(self.project.shots.len())];
        let pages = self.view_pages();
        let total = self.project.total_seconds();
        let heads: Vec<(String, Option<String>)> = (first..first + shots.len()).map(|k| (self.project.shot_number(k), page::sequence_head(&self.project, k))).collect();
        let fresh = self.pages.get(&i).is_some_and(|c| {
            let k = &c.key;
            k.first == first
                && k.pages == pages
                && k.total == total
                && k.lang == self.project.lang
                && k.heads == heads
                && k.hide == hide
                && k.hide_node == hide_node
                && k.title == self.project.title
                && k.setup == self.project.setup
                && k.shots == shots
        });
        if !fresh {
            let key = PageKey {
                setup: self.project.setup.clone(),
                title: self.project.title.clone(),
                shots: shots.to_vec(),
                first,
                pages,
                total,
                lang: self.project.lang,
                heads,
                hide: hide.clone(),
                hide_node,
            };
            let page = match hide_node {
                // L'objet texte en cours de saisie est dessiné par son champ.
                Some(id) => {
                    let mut p = self.project.clone();
                    for s in &mut p.shots {
                        if let Some(n) = find_mut(&mut s.items, id) {
                            n.visible = false;
                        }
                    }
                    page::build(&p, &self.view, &self.assets, i, hide.as_ref())
                }
                None => page::build(&self.project, &self.view, &self.assets, i, hide.as_ref()),
            };
            let tex = self.pages.remove(&i).and_then(|c| c.tex);
            self.pages.insert(i, PageCache { key, page, tex, scale: 0.0 });
        }
        self.paint_cache(ctx, i);
    }

    /// Image de la page en cache, à la résolution du zoom.
    fn paint_cache(&mut self, ctx: &egui::Context, i: usize) {
        let want = {
            let s = (self.zoom * ctx.pixels_per_point()) as f64;
            let limit = ctx.input(|i| i.max_texture_side).min(8192) as f64;
            s.min(limit / self.view.page_h).min(limit / self.view.page_w)
        };
        let c = self.pages.get_mut(&i).unwrap();
        // Pendant un zoom continu, l'ancienne image est étirée puis refaite au repos.
        let zooming = self.zoom_changed.is_some_and(|t| t.elapsed() < Duration::from_millis(130));
        if c.scale == want || (zooming && c.tex.is_some() && c.scale > 0.0) {
            if c.scale != want {
                ctx.request_repaint_after(Duration::from_millis(140));
            }
            return;
        }
        if let Some(pix) = raster::render_page(&c.page.scene, &self.assets, want) {
            let img = egui::ColorImage::from_rgba_premultiplied([pix.width() as usize, pix.height() as usize], pix.data());
            match &mut c.tex {
                Some(t) => t.set(img, TextureOptions::LINEAR),
                None => c.tex = Some(ctx.load_texture(format!("page-{i}"), img, TextureOptions::LINEAR)),
            }
            c.scale = want;
        }
    }

    pub fn canvas(&mut self, ui: &mut egui::Ui) {
        // Les barres et panneaux, dessinés avant, ont pu changer les réglages pendant cette image.
        self.refresh_layout();
        self.check_board();
        self.view = match self.editing() {
            Some(id) => self.board_layout(id),
            None => self.layout.clone(),
        };
        let frame = egui::Frame::new().fill(theme::canvas());
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            let rect = ui.max_rect();
            let resized = self.canvas_rect != rect;
            self.canvas_rect = rect;
            if self.fit || (resized && self.zoom <= 0.0) {
                self.do_fit();
            }
            let resp = ui.interact(rect, ui.scope_id().with("canvas"), Sense::click_and_drag());
            ui.set_clip_rect(rect);
            self.navigate(ui, &resp);

            let count = self.view_pages();
            self.pages.retain(|i, _| *i < count);
            let mut nearest = (f32::MAX, 0);
            for i in 0..count {
                let r = self.page_rect(i);
                let d = (r.center().y - rect.center().y).abs();
                if d < nearest.0 {
                    nearest = (d, i);
                }
                if !r.intersects(rect) {
                    if let Some(c) = self.pages.get_mut(&i) {
                        c.tex = None;
                        c.scale = 0.0;
                    }
                    continue;
                }
                self.cached_page(ui.ctx(), i);
                let p = ui.painter();
                p.rect_filled(r.expand(1.0).translate(vec2(0.0, 2.0)), 1.0, Color32::from_black_alpha(90));
                if let Some(t) = self.pages.get(&i).and_then(|c| c.tex.as_ref()) {
                    p.image(t.id(), r, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
            }
            self.current_page = nearest.1;

            if self.editing.is_none() {
                self.composition(ui);
                self.shot_overlays(ui);
            } else {
                self.board_overlays(ui);
            }
            self.perspective(ui);
            self.tools(ui, &resp);
            self.selection_overlay(ui);
            self.drop_targets(ui, &resp);
            self.field_editor(ui);
            self.text_editor(ui);
            self.task_bar(ui);
            self.board_bar(ui);
        });
    }

    fn navigate(&mut self, ui: &egui::Ui, resp: &egui::Response) {
        if !resp.contains_pointer() {
            return;
        }
        let (scroll, zoom, pos) = ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta(), i.pointer.hover_pos()));
        if zoom != 1.0 {
            self.zoom_by(zoom, pos);
        } else if scroll != egui::Vec2::ZERO {
            self.pan += scroll;
        }
        if ui.input(|i| i.pointer.middle_down()) {
            self.pan += ui.input(|i| i.pointer.delta());
        }
        // La pile de pages ne sort jamais complètement de la vue.
        let h = (self.view_pages() as f32 * (self.view.page_h as f32 + PAGE_GAP) + PAGE_GAP) * self.zoom;
        let m = 80.0;
        self.pan.y = self.pan.y.clamp(-(h - m).max(0.0), (self.canvas_rect.height() - m).max(0.0));
        let w = (self.view.page_w as f32 * self.zoom + self.canvas_rect.width()) / 2.0 - m;
        self.pan.x = self.pan.x.clamp(-w.max(0.0), w.max(0.0));
    }

    /// Calque fantôme et repères, sur les cases visibles.
    fn composition(&mut self, ui: &egui::Ui) {
        let g = self.settings.guides;
        if !(self.settings.ghost || g.thirds || g.center || g.safe || g.vertical) {
            return;
        }
        let mut frames: Vec<(u64, egui::Rect)> = Vec::new();
        for (pg, c) in self.pages.iter().filter(|(_, c)| c.tex.is_some()) {
            frames.extend(c.page.cells.iter().map(|cell| (cell.shot, self.rect_screen(*pg, cell.frame))));
        }
        for (shot, f) in frames {
            if self.settings.ghost && self.active == Some(shot) {
                self.paint_ghost(ui, f);
            }
            self.paint_guides(ui, f);
        }
    }

    /// Contour du plan actif, poignée de déplacement, avertissements et cases vides.
    fn shot_overlays(&mut self, ui: &mut egui::Ui) {
        let visible: Vec<usize> = self.pages.iter().filter(|(_, c)| c.tex.is_some()).map(|(i, _)| *i).collect();
        for pg in visible {
            let c = &self.pages[&pg];
            let cells = c.page.cells.clone();
            let over: Vec<Zone> = c.page.zones.iter().filter(|z| z.overflow).cloned().collect();
            if self.project.title.trim().is_empty()
                && self.field_edit.as_ref().is_none_or(|f| f.slot != Slot::Title)
                && let Some(z) = c.page.zones.iter().find(|z| z.slot == Slot::Title)
            {
                let r = self.rect_screen(pg, z.rect);
                let font = theme::semibold((14.0 * self.zoom).max(9.0));
                ui.painter().text(r.left_center(), Align2::LEFT_CENTER, tr("Titre du projet"), font, Color32::from_gray(190));
            }
            for z in over {
                let r = self.rect_screen(pg, z.rect);
                let at = pos2(r.max.x - 5.0, r.min.y + 6.0);
                self.icons.paint(ui.painter(), "sc-warn", at, 12.0, theme::warn());
                ui.interact(egui::Rect::from_center_size(at, vec2(14.0, 14.0)), ui.scope_id().with(("over", format!("{:?}", z.slot))), Sense::hover())
                    .on_hover_text(tr("Le texte ne tient pas en entier. Raccourcis-le, ou réduis le nombre de cases ou de champs."));
            }
            for cell in &cells {
                let Some(idx) = self.project.shot_index(cell.shot) else { continue };
                let r = self.rect_screen(pg, cell.rect);
                let active = self.active == Some(cell.shot);
                if active || self.shot_sel.contains(&cell.shot) {
                    let f = self.rect_screen(pg, cell.frame);
                    let c = if active { theme::accent() } else { theme::accent().gamma_multiply(0.55) };
                    ui.painter().rect_stroke(f.expand(1.5), 1.0, Stroke::new(1.5, c), egui::StrokeKind::Outside);
                }
                // Statut, à côté de la case : il ne s'imprime pas.
                if let Some(s) = self.project.shots.get(idx).map(|s| s.status).filter(|s| *s != Status::Todo) {
                    let at = pos2(r.min.x - 9.0, r.min.y + 26.0);
                    ui.painter().circle_filled(at, 5.0, theme::to_egui(s.color()));
                    ui.interact(egui::Rect::from_center_size(at, vec2(14.0, 14.0)), ui.scope_id().with(("status", cell.shot)), Sense::hover()).on_hover_text(s.label(i18n::ui()));
                }
                // Poignée pour réordonner, dans la marge de la case.
                let grip = egui::Rect::from_center_size(pos2(r.min.x - 9.0, r.min.y + 8.0), vec2(16.0, 18.0));
                let g = ui
                    .interact(grip, ui.scope_id().with(("grip", cell.shot)), Sense::click_and_drag())
                    .on_hover_cursor(CursorIcon::Grab)
                    .on_hover_text(tr("Glisser pour déplacer le plan"));
                let hover = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| r.expand(18.0).contains(p));
                if hover || g.dragged() {
                    let c = if g.hovered() || g.dragged() { theme::accent() } else { theme::disabled() };
                    self.icons.paint(ui.painter(), "sc-grip", grip.center(), 14.0, c);
                }
                if g.drag_started() {
                    let ids = if self.shot_sel.contains(&cell.shot) { self.selected_shots() } else { vec![cell.shot] };
                    g.dnd_set_drag_payload(Payload::Shots(ids));
                }
                if g.clicked() {
                    let m = ui.input(|i| i.modifiers);
                    self.click_shot(idx, m);
                }
            }
            // Emplacement libre : bouton pour ajouter un plan.
            let per = self.project.setup.per_page.max(1) as usize;
            let used = cells.len();
            if used < per && pg + 1 == self.view_pages() {
                let cell = self.view.cells[used];
                let f = self.rect_screen(pg, self.view.frame + cell.origin().to_vec2());
                let r = ui.interact(f, ui.scope_id().with(("add", pg)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                let col = if r.hovered() { theme::accent() } else { Color32::from_gray(190) };
                ui.painter().rect_stroke(f, 3.0, Stroke::new(1.0, col), egui::StrokeKind::Inside);
                self.icons.paint(ui.painter(), "plus", f.center() - vec2(0.0, 10.0), 18.0, col);
                ui.painter().text(f.center() + vec2(0.0, 12.0), Align2::CENTER_CENTER, tr("Ajouter un plan"), FontId::proportional(12.0), col);
                if r.clicked() {
                    let n = self.project.shots.len();
                    self.add_shot(n);
                }
            }
        }
    }

    fn zone_at(&self, pos: Pos2) -> Option<(usize, Zone)> {
        let (pg, p) = self.to_page(pos)?;
        let z = self.pages.get(&pg)?.page.zones.iter().find(|z| z.rect.inflate(0.0, 1.0).contains(p))?;
        Some((pg, z.clone()))
    }

    // --- Outils --------------------------------------------------------------------------------------

    fn effective_tool(&self, ui: &egui::Ui) -> Tool {
        if ui.input(|i| i.key_down(egui::Key::Space)) && !ui.ctx().text_edit_focused() { Tool::Hand } else { self.tool }
    }

    fn tools(&mut self, ui: &mut egui::Ui, resp: &egui::Response) {
        let tool = self.effective_tool(ui);
        let (pos, pressed, released, down, mods) = ui.input(|i| {
            (i.pointer.interact_pos().or(i.pointer.hover_pos()), i.pointer.primary_pressed(), i.pointer.primary_released(), i.pointer.primary_down(), i.modifiers)
        });
        self.cursor(ui, resp, tool, pos);
        let Some(pos) = pos else { return };
        // Le champ ouvert garde ses clics : le curseur, la sélection et le double-clic s'y font.
        let typing = self.editor_id().and_then(|id| ui.ctx().read_response(id)).is_some_and(|r| r.interact_rect.contains(pos));
        if pressed && typing {
            return;
        }
        if pressed && resp.contains_pointer() && self.dialogs.is_empty() {
            // Cliquer ailleurs valide la saisie en cours.
            if self.text_edit.is_some() {
                self.end_text_edit();
            }
            self.field_edit = None;
            ui.memory_mut(|m| {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f);
                }
            });
            self.press(tool, pos, mods);
        } else if resp.double_clicked() && !typing && self.dialogs.is_empty() {
            // Le double-clic arrive après le second relâchement.
            self.double_click(tool, pos);
        }
        if down && self.drag.is_some() {
            self.drag_to(ui, pos, mods);
        }
        if (released || !down) && self.drag.is_some() && !pressed {
            self.release(pos, mods);
        }
        if resp.secondary_clicked() {
            self.context_select(pos);
        }
        resp.context_menu(|ui| self.context_menu(ui));
    }

    fn cursor(&mut self, ui: &egui::Ui, resp: &egui::Response, tool: Tool, pos: Option<Pos2>) {
        let Some(pos) = pos.filter(|_| resp.contains_pointer()) else { return };
        let c = match tool {
            Tool::Hand if self.drag.is_some() => CursorIcon::Grabbing,
            Tool::Hand => CursorIcon::Grab,
            Tool::Zoom => CursorIcon::ZoomIn,
            _ if self.frame_at(pos).is_none() && self.handle_at(pos).is_none() => {
                if self.zone_at(pos).is_some() { CursorIcon::Text } else { CursorIcon::Default }
            }
            Tool::Text => CursorIcon::Text,
            Tool::Pen | Tool::Line | Tool::Rect | Tool::Ellipse | Tool::Polygon | Tool::Eyedropper => CursorIcon::Crosshair,
            Tool::Select => match self.handle_at(pos) {
                Some(HandleHit::Rotate) => CursorIcon::Alias,
                Some(HandleHit::Scale(u, v)) => {
                    let rot = self.selection_box().map_or(0.0, |o| o.rot);
                    let a = (Vec2::new(u - 0.5, v - 0.5).atan2() + rot).to_degrees().rem_euclid(180.0);
                    match a {
                        a if !(22.5..157.5).contains(&a) => CursorIcon::ResizeHorizontal,
                        a if a < 67.5 => CursorIcon::ResizeNwSe,
                        a if a < 112.5 => CursorIcon::ResizeVertical,
                        _ => CursorIcon::ResizeNeSw,
                    }
                }
                None if self.movable_at(pos) => CursorIcon::Move,
                None => CursorIcon::Default,
            },
            Tool::Direct => CursorIcon::Default,
        };
        ui.ctx().set_cursor_icon(c);
    }

    fn handle_at(&self, pos: Pos2) -> Option<HandleHit> {
        if self.tool != Tool::Select || self.text_edit.is_some() {
            return None;
        }
        let shot = self.active?;
        let o = self.selection_box()?;
        if self.crop.is_none() {
            let (h, _) = self.rotation_handle(shot, &o);
            if h.distance(pos) < 9.0 {
                return Some(HandleHit::Rotate);
            }
        }
        // Les coins d'abord : ils restent accessibles sur les petits objets.
        let mut order = self.handles(shot, &o);
        order.sort_by_key(|(u, v)| (*u == 0.5) as u8 + (*v == 0.5) as u8);
        // Au plus près du centre, on déplace : les petits objets ne sont pas cachés par leurs poignées.
        let center = self.sp(shot, o.center()).distance(pos);
        order
            .into_iter()
            .find(|(u, v)| {
                let d = self.sp(shot, o.at(*u, *v)).distance(pos);
                d < 7.5 && (d < center || self.crop.is_some())
            })
            .map(|(u, v)| HandleHit::Scale(u, v))
    }

    /// Poignées affichées : celles du milieu disparaissent sur les côtés trop courts.
    fn handles(&self, shot: u64, o: &Obb) -> Vec<(f64, f64)> {
        let k = self.unit(shot) as f32;
        let (w, h) = (o.rect.width() as f32 / k, o.rect.height() as f32 / k);
        let keep = |(u, v): &(f64, f64)| match (*u == 0.5, *v == 0.5) {
            (true, _) => w >= MIN_SIDE && h > 0.5,
            (_, true) => h >= MIN_SIDE && w > 0.5,
            _ => true,
        };
        HANDLES.into_iter().filter(|x| self.crop.is_some() || keep(x)).collect()
    }

    /// Objet visé : ce qui est dessiné sous le pointeur, sinon le trait le plus proche, sinon
    /// l'intérieur d'une forme ou d'un groupe. Rend une feuille, ou un groupe pris par sa boîte.
    fn pick(&self, shot: u64, p: Point, loose: bool) -> Option<NodeId> {
        let items = self.project.board(shot)?;
        let unit = self.unit(shot);
        let hit = |tol: f64| items.iter().rev().find_map(|n| n.hit(p, tol * unit));
        hit(GRAB_TIGHT).or_else(|| hit(GRAB_NEAR)).or_else(|| {
            let max = self.project.board_rect(shot).area() * 0.5;
            let found = items.iter().rev().filter_map(|n| n.hit_loose(p, GRAB_TIGHT * unit, max));
            found.min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1).filter(|_| loose)
        })
    }

    /// `p` est dans la boîte de la sélection, et celle-ci peut bouger.
    fn in_selection(&self, shot: u64, p: Point) -> bool {
        let Some(s) = self.project.board(shot).filter(|_| self.active == Some(shot) && self.crop.is_none()) else { return false };
        let free = self.selection.iter().all(|id| find(s, *id).is_some_and(|n| n.visible && !n.locked));
        free && self.selection_box().is_some_and(|o| o.contains(p, GRAB_NEAR * self.unit(shot)))
    }

    fn movable_at(&self, pos: Pos2) -> bool {
        self.text_edit.is_none() && self.frame_at(pos).is_some_and(|(s, p)| self.in_selection(s, p) || self.pick(s, p, true).is_some())
    }

    fn rotation_handle(&self, shot: u64, o: &Obb) -> (Pos2, Pos2) {
        let top = self.sp(shot, o.at(0.5, 0.0));
        let up = Affine::rotate(o.rot) * Point::new(0.0, -1.0);
        (top + vec2(up.x as f32, up.y as f32) * ROT_OFFSET, top)
    }

    fn press(&mut self, tool: Tool, pos: Pos2, mods: egui::Modifiers) {
        match tool {
            Tool::Hand => {
                self.drag = Some(Drag::Pan);
                return;
            }
            Tool::Zoom => return self.zoom_by(if mods.alt { 0.8 } else { 1.25 }, Some(pos)),
            _ => {}
        }
        if tool == Tool::Select && self.press_handles(pos) {
            return;
        }
        if tool == Tool::Direct && self.press_anchor(pos, mods) {
            return;
        }
        let Some((shot, p)) = self.frame_at(pos) else {
            if self.pen.is_some() {
                self.end_pen(false);
            }
            self.crop = None;
            if let Some((_, z)) = self.zone_at(pos) {
                self.start_field(z.slot, Some(pos));
            } else if let Some(i) = self.cell_at(pos) {
                let id = self.project.shots[i].id;
                self.activate(Some(id));
                self.selection.clear();
            } else {
                self.selection.clear();
                self.anchors.clear();
            }
            return;
        };
        match tool {
            Tool::Select => self.press_select(shot, p, pos, mods),
            Tool::Direct => {
                self.activate(Some(shot));
                self.anchors.clear();
                let hit = self.pick(shot, p, true);
                self.selection = hit.into_iter().collect();
                if hit.is_some() {
                    self.drag = Some(Drag::Move { start: p, orig: self.items(shot), moved: false, clone: false, tap: None });
                }
            }
            Tool::Pen => self.press_pen(shot, p, mods),
            Tool::Line | Tool::Rect | Tool::Ellipse | Tool::Polygon => {
                self.activate(Some(shot));
                self.selection.clear();
                let start = self.snap_targets(shot, &[], mods).map_or(p, |t| t.point(p, snap::REACH * self.unit(shot), (true, true)));
                let start = self.persp_point(shot, start, mods).unwrap_or(start);
                self.drag = Some(Drag::Shape { start, node: None });
            }
            Tool::Text => {
                self.activate(Some(shot));
                let tol = 5.0 * self.unit(shot);
                let hit = self.project.board(shot).and_then(|s| s.iter().rev().find_map(|n| n.hit(p, tol)));
                if let Some(id) = hit
                    && self.is_text(shot, id)
                {
                    return self.start_text(shot, id, false);
                }
                let color = self.style.stroke.unwrap_or(Rgba::INK);
                let body = TextBody {
                    text: String::new(),
                    size: self.text_size,
                    bold: false,
                    align: TextAlign::Left,
                    color,
                    m: Affine::translate((p.x, p.y - self.text_size * 0.6)),
                };
                self.insert(vec![Node::new(tr("Texte"), Kind::Text(body))]);
                let id = self.selection[0];
                self.start_text(shot, id, true);
            }
            Tool::Eyedropper => self.pick_color(shot, p, mods.shift),
            Tool::Hand | Tool::Zoom => {}
        }
    }

    fn items(&self, shot: u64) -> Vec<Node> {
        self.project.board(shot).cloned().unwrap_or_default()
    }

    fn is_text(&self, shot: u64, id: NodeId) -> bool {
        self.project.board(shot).and_then(|s| find(s, id)).is_some_and(|n| matches!(n.kind, Kind::Text(_)))
    }

    /// Poignées de la sélection ou du recadrage.
    fn press_handles(&mut self, pos: Pos2) -> bool {
        let Some(shot) = self.active else { return false };
        let (Some(o), Some(p)) = (self.selection_box(), self.in_frame(shot, pos)) else { return false };
        let orig = self.items(shot);
        match self.handle_at(pos) {
            Some(HandleHit::Rotate) => {
                let start = (p - o.center()).atan2();
                self.checkpoint("");
                self.drag = Some(Drag::Rotate { obb: o, start, orig });
                true
            }
            Some(HandleHit::Scale(u, v)) => {
                self.checkpoint("");
                self.drag =
                    Some(if self.crop.is_some() { Drag::CropHandle { u, v, orig } } else { Drag::Scale { u, v, obb: o, orig } });
                true
            }
            None => {
                if let Some(id) = self.crop {
                    let inside = find(&orig, id).and_then(|n| n.hit(p, 0.0)).is_some();
                    if inside {
                        self.checkpoint("");
                        self.drag = Some(Drag::CropPan { start: p, orig });
                        return true;
                    }
                    self.crop = None;
                }
                false
            }
        }
    }

    fn press_select(&mut self, shot: u64, p: Point, _pos: Pos2, mods: egui::Modifiers) {
        // ⇧⌘+clic : libérer un objet du gabarit.
        if mods.shift && mods.command && self.editing.is_none() && self.release_at(shot, p, GRAB_NEAR * self.unit(shot)) {
            return;
        }
        self.activate(Some(shot));
        let Some(s) = self.project.board(shot) else { return };
        let tight = GRAB_TIGHT * self.unit(shot);
        let drawn = s.iter().rev().find_map(|n| n.hit(p, tight));
        // Cmd ne vise que ce qui est dessiné : le cadre de sélection peut partir d'un vide.
        let leaf = drawn.or_else(|| self.pick(shot, p, !mods.command));
        if drawn.is_none() && !mods.shift && !mods.command && self.in_selection(shot, p) {
            // Un vide de la boîte bleue déplace la sélection ; un simple clic vise ce qui s'y trouve.
            let tap = match leaf {
                Some(l) if self.selection.iter().any(|id| *id == l || find(s, *id).is_some_and(|n| find(n.children(), l).is_some())) => None,
                Some(l) => Some(top_of(s, l).into_iter().collect()),
                None => Some(Vec::new()),
            };
            self.drag = Some(Drag::Move { start: p, orig: s.clone(), moved: false, clone: mods.alt, tap });
            return;
        }
        let Some(leaf) = leaf else {
            let add = if mods.shift { self.selection.clone() } else { Vec::new() };
            self.selection = add.clone();
            self.drag = Some(Drag::Marquee { start: p, add });
            return;
        };
        // Un objet déjà sélectionné dans un groupe le reste ; sinon on prend le groupe entier.
        let inner = self.selection.iter().copied().find(|id| *id == leaf || find(s, *id).is_some_and(|n| find(n.children(), leaf).is_some()));
        let hit = if mods.command { leaf } else { inner.or_else(|| top_of(s, leaf)).unwrap_or(leaf) };
        if mods.shift {
            if let Some(i) = self.selection.iter().position(|x| *x == hit) {
                self.selection.remove(i);
                return;
            }
            self.selection.push(hit);
        } else if !self.selection.contains(&hit) {
            self.selection = vec![hit];
        }
        let orig = self.items(shot);
        self.drag = Some(Drag::Move { start: p, orig, moved: false, clone: mods.alt, tap: None });
    }

    fn double_click(&mut self, tool: Tool, pos: Pos2) {
        if self.pen.is_some() {
            return self.end_pen(false);
        }
        if tool == Tool::Direct {
            return self.toggle_anchor(pos);
        }
        if tool != Tool::Select {
            return;
        }
        let Some((shot, p)) = self.frame_at(pos) else { return };
        let Some(s) = self.project.board(shot) else { return };
        // Un vide du groupe ne désigne aucun de ses membres : la sélection reste.
        let Some(id) = self.pick(shot, p, true).filter(|id| find(s, *id).is_some_and(|n| !n.is_group())) else { return };
        self.drag = None;
        self.selection = vec![id];
        match find(s, id).map(|n| &n.kind) {
            Some(Kind::Text(_)) => self.start_text(shot, id, false),
            Some(Kind::Image(_)) => self.crop = Some(id),
            _ => {}
        }
    }

    /// Lignes d'accroche du plan, ou rien si le magnétisme est coupé (réglage, ou Cmd pendant le geste).
    fn snap_targets(&self, shot: u64, moving: &[NodeId], mods: egui::Modifiers) -> Option<Targets> {
        if !self.settings.snap || mods.command {
            return None;
        }
        Some(Targets::new(self.project.board_rect(shot), self.project.board(shot)?, moving))
    }

    fn selection_bounds(&self) -> Option<Rect> {
        let s = self.board()?;
        self.selection.iter().filter_map(|id| find(s, *id)?.bounds()).reduce(|a, b| a.union(b))
    }

    fn drag_to(&mut self, ui: &egui::Ui, pos: Pos2, mods: egui::Modifiers) {
        let Some(mut drag) = self.drag.take() else { return };
        if let Drag::Pan = drag {
            self.pan += ui.input(|i| i.pointer.delta());
            self.drag = Some(drag);
            return;
        }
        let shot = match &drag {
            Drag::Pen { .. } => self.pen.as_ref().map(|p| p.shot),
            _ => self.active,
        };
        let Some(shot) = shot else { return };
        let Some(p) = self.in_frame(shot, pos) else { return };
        let unit = self.unit(shot);
        let sc = self.settings.scale_strokes;
        let reach = snap::REACH * unit;
        let targets = match &drag {
            Drag::Move { .. } | Drag::Scale { .. } => self.snap_targets(shot, &self.selection, mods),
            Drag::Shape { node, .. } => self.snap_targets(shot, node.as_slice(), mods),
            _ => None,
        };
        self.guides.clear();
        let mut show_guides = false;
        match &mut drag {
            Drag::Pan => {}
            Drag::Move { start, orig, moved, clone, .. } => {
                let mut d = p - *start;
                if !*moved && d.hypot() < 3.0 * unit {
                    self.drag = Some(drag);
                    return;
                }
                if !*moved {
                    *moved = true;
                    self.checkpoint("");
                    if *clone {
                        // Alt+Glisser : on déplace une copie.
                        let sel = self.selection.clone();
                        let mut copies: Vec<Node> = sel.iter().filter_map(|id| find(orig, *id).cloned()).collect();
                        self.project.refresh_ids(&mut copies);
                        self.selection = copies.iter().map(|n| n.id).collect();
                        orig.extend(copies);
                    }
                }
                if mods.shift {
                    d = if d.x.abs() > d.y.abs() { Vec2::new(d.x, 0.0) } else { Vec2::new(0.0, d.y) };
                }
                let sel = self.selection.clone();
                let start_box = sel.iter().filter_map(|id| find(orig, *id)?.bounds()).reduce(|a, b| a.union(b));
                if let (Some(t), Some(b)) = (&targets, start_box) {
                    // Avec Maj, seul l'axe du mouvement s'accroche.
                    d += t.rect(b + d, reach, (!mods.shift || d.x != 0.0, !mods.shift || d.y != 0.0));
                    show_guides = true;
                }
                // Le long d'une fuyante de la grille de perspective.
                if let Some(c) = start_box.map(|b| b.center()).filter(|_| !mods.shift)
                    && let Some(q) = self.persp_dir(shot, c, c + d, mods)
                {
                    d = q - c;
                }
                self.replace_items(shot, orig, |items| {
                    for id in &sel {
                        if let Some(n) = find_mut(items, *id) {
                            n.translate(d);
                        }
                    }
                });
            }
            Drag::Scale { u, v, obb, orig } => {
                let (mut ax, mut ay) = (1.0 - *u, 1.0 - *v);
                if mods.alt {
                    (ax, ay) = (0.5, 0.5);
                }
                let mut p = p;
                if let Some(t) = targets.as_ref().filter(|_| obb.rot == 0.0) {
                    p = t.point(p, reach, (*u != 0.5, *v != 0.5));
                    show_guides = true;
                }
                let loc = obb.to_frame().inverse() * p;
                let r = obb.rect;
                let (ox, oy) = (r.x0 + r.width() * ax, r.y0 + r.height() * ay);
                let (hx, hy) = (r.x0 + r.width() * *u, r.y0 + r.height() * *v);
                let ratio = |now: f64, o: f64, h: f64| if (h - o).abs() < 0.5 { 1.0 } else { (now - o) / (h - o) };
                let mut sx = if *u == 0.5 { 1.0 } else { ratio(loc.x, ox, hx) };
                let mut sy = if *v == 0.5 { 1.0 } else { ratio(loc.y, oy, hy) };
                let sel = self.selection.clone();
                let keep = mods.shift
                    || sel.iter().any(|id| find(orig, *id).is_some_and(|n| n.end_frame || matches!(n.kind, Kind::Text(_) | Kind::Image(_) | Kind::Group { .. }))) && *u != 0.5 && *v != 0.5
                    || sel.iter().any(|id| find(orig, *id).is_some_and(|n| n.end_frame));
                if keep {
                    if *u == 0.5 {
                        sx = sy;
                    } else if *v == 0.5 {
                        sy = sx;
                    } else {
                        let k = if sx.abs() > sy.abs() { sx.abs() } else { sy.abs() };
                        (sx, sy) = (k.copysign(sx), k.copysign(sy));
                    }
                }
                let min = 0.005;
                let safe = |s: f64| if s.abs() < min { min.copysign(s) } else { s };
                // Un bord milieu bloqué en proportion grandit depuis le milieu du côté opposé.
                let (ax, ay) = (if *u == 0.5 { 0.5 } else { ax }, if *v == 0.5 { 0.5 } else { ay });
                let a = obb.scale_about(ax, ay, safe(sx), safe(sy));
                let (val, fh) = (self.project.setup.ratio.value(), self.project.frame_h());
                self.replace_items(shot, orig, |items| {
                    for id in &sel {
                        if let Some(n) = find_mut(items, *id) {
                            n.transform(a, RotChange::Keep, sc);
                            n.walk_mut(&mut |n| fix_end_frame(n, val, fh));
                        }
                    }
                });
            }
            Drag::Rotate { obb, start, orig } => {
                let mut r = (p - obb.center()).atan2() - *start;
                if mods.shift {
                    let step = std::f64::consts::PI / 12.0;
                    r = ((obb.rot + r) / step).round() * step - obb.rot;
                }
                let a = Affine::rotate_about(r, obb.center());
                let sel = self.selection.clone();
                self.replace_items(shot, orig, |items| {
                    for id in &sel {
                        if let Some(n) = find_mut(items, *id) {
                            n.transform(a, RotChange::Add(r), false);
                        }
                    }
                });
            }
            Drag::Marquee { start, add } => {
                let r = Rect::from_points(*start, p);
                self.marquee = Some(r);
                let mut sel = add.clone();
                if let Some(s) = self.project.board(shot) {
                    for n in s.iter().filter(|n| n.visible && !n.locked) {
                        if n.bounds().is_some_and(|b| touches(&r, b)) && !sel.contains(&n.id) {
                            sel.push(n.id);
                        }
                    }
                }
                self.selection = sel;
            }
            Drag::Shape { start, node } => {
                if node.is_none() && (p - *start).hypot() < 4.0 * unit {
                    self.drag = Some(drag);
                    return;
                }
                let mut p = p;
                if let Some(t) = targets.as_ref().filter(|_| !mods.shift) {
                    p = t.point(p, reach, (true, true));
                    show_guides = true;
                }
                if !mods.shift {
                    let q = if self.tool == Tool::Line { self.persp_dir(shot, *start, p, mods) } else { self.persp_point(shot, p, mods) };
                    p = q.unwrap_or(p);
                }
                let paths = self.shape_paths(*start, p, mods);
                match node {
                    Some(id) => {
                        let id = *id;
                        if let Some(s) = self.project.board_mut(shot)
                            && let Some(Node { kind: Kind::Path { paths: dst, .. }, .. }) = find_mut(s, id)
                        {
                            *dst = paths;
                        }
                        self.touch();
                    }
                    None => {
                        let mut style = self.style.clone();
                        if self.tool == Tool::Line {
                            style.fill = None;
                        } else if style.stroke.is_none() && style.fill.is_none() {
                            style.stroke = Some(Rgba::INK);
                        }
                        if self.tool == Tool::Line && style.stroke.is_none() {
                            style.stroke = Some(Rgba::INK);
                        }
                        let name = self.tool.info().0;
                        let tool = self.tool;
                        self.insert(vec![Node::path(name, paths, style)]);
                        self.tool = tool;
                        *node = self.selection.first().copied();
                    }
                }
            }
            Drag::Pen { index } => {
                if let Some(pen) = &mut self.pen
                    && let Some(a) = pen.anchors.get_mut(*index)
                {
                    let mut h = p;
                    if mods.shift {
                        h = constrain45(a.p, h);
                    }
                    if (h - a.p).hypot() > 3.0 * unit {
                        a.hout = Some(h);
                        a.hin = Some(a.p - (h - a.p));
                    } else {
                        a.hout = None;
                        a.hin = None;
                    }
                }
            }
            Drag::Anchor { node, sub, idx, part, start, orig } => {
                let mut d = p - *start;
                if mods.shift {
                    d = constrain45(Point::ZERO, d.to_point()).to_vec2();
                }
                let (node, sub, idx, part) = (*node, *sub, *idx, *part);
                let list = self.anchors.clone();
                let alt = mods.alt;
                self.replace_items(shot, orig, |items| {
                    if part == AnchorPart::Point {
                        for (id, si, ai) in &list {
                            if let Some(a) = anchor_mut(items, *id, *si, *ai) {
                                a.p += d;
                                a.hin = a.hin.map(|p| p + d);
                                a.hout = a.hout.map(|p| p + d);
                            }
                        }
                    } else if let Some(a) = anchor_mut(items, node, sub, idx) {
                        let c = a.p;
                        let (me, other) = if part == AnchorPart::In { (&mut a.hin, &mut a.hout) } else { (&mut a.hout, &mut a.hin) };
                        let before = me.unwrap_or(c);
                        let now = before + d;
                        // Les deux poignées d'un point lisse restent alignées (Alt les sépare).
                        if let Some(o) = other
                            && !alt
                            && (before - c).cross(*o - c).abs() < 1e-3 * (before - c).hypot().max(1.0) * (*o - c).hypot().max(1.0)
                        {
                            let len = (*o - c).hypot();
                            let dir = (now - c).normalize();
                            if dir.is_finite() {
                                *o = c - dir * len;
                            }
                        }
                        *me = Some(now);
                    }
                });
            }
            Drag::CropHandle { u, v, orig } => {
                if let Some(id) = self.crop {
                    let (u, v) = (*u, *v);
                    self.replace_items(shot, orig, |items| {
                        if let Some(Node { kind: Kind::Image(i), .. }) = find_mut(items, id) {
                            let q = i.m.inverse() * p;
                            let min = 8.0_f64.min(i.w).min(i.h);
                            let c = &mut i.crop;
                            if u == 0.0 {
                                c.x0 = q.x.clamp(0.0_f64.min(c.x0), c.x1 - min);
                            }
                            if u == 1.0 {
                                c.x1 = q.x.clamp(c.x0 + min, i.w.max(c.x1));
                            }
                            if v == 0.0 {
                                c.y0 = q.y.clamp(0.0_f64.min(c.y0), c.y1 - min);
                            }
                            if v == 1.0 {
                                c.y1 = q.y.clamp(c.y0 + min, i.h.max(c.y1));
                            }
                        }
                    });
                }
            }
            Drag::CropPan { start, orig } => {
                if let Some(id) = self.crop {
                    let s = *start;
                    self.replace_items(shot, orig, |items| {
                        if let Some(Node { kind: Kind::Image(i), .. }) = find_mut(items, id) {
                            // L'image glisse sous le cadre, qui reste en place.
                            let mut d = i.m.inverse() * p - i.m.inverse() * s;
                            d.x = d.x.clamp((i.crop.x1 - i.w).min(0.0), i.crop.x0.max(0.0));
                            d.y = d.y.clamp((i.crop.y1 - i.h).min(0.0), i.crop.y0.max(0.0));
                            i.crop = i.crop - d;
                            i.m *= Affine::translate(d);
                        }
                    });
                }
            }
        }
        if let (true, Some(t), Some(b)) = (show_guides, &targets, self.selection_bounds()) {
            self.guides = t.guides(b);
        }
        self.drag = Some(drag);
    }

    fn replace_items(&mut self, shot: u64, orig: &[Node], f: impl FnOnce(&mut Vec<Node>)) {
        if let Some(s) = self.project.board_mut(shot) {
            *s = orig.to_vec();
            f(s);
        }
        self.touch();
    }

    fn release(&mut self, pos: Pos2, _mods: egui::Modifiers) {
        let Some(drag) = self.drag.take() else { return };
        self.marquee = None;
        self.guides.clear();
        match drag {
            Drag::Shape { start, node: None } => {
                // Un simple clic pose une forme de taille standard.
                let Some(shot) = self.active else { return };
                let Some(p) = self.in_frame(shot, pos) else { return };
                if (p - start).hypot() < (12.0 + snap::REACH) * self.unit(shot) {
                    let e = start + Vec2::new(300.0, if self.tool == Tool::Line { 0.0 } else { 200.0 });
                    let paths = self.shape_paths(start, e, egui::Modifiers::NONE);
                    let mut style = self.style.clone();
                    if style.stroke.is_none() && (style.fill.is_none() || self.tool == Tool::Line) {
                        style.stroke = Some(Rgba::INK);
                    }
                    if self.tool == Tool::Line {
                        style.fill = None;
                    }
                    let (name, tool) = (self.tool.info().0, self.tool);
                    self.insert(vec![Node::path(name, paths, style)]);
                    self.tool = tool;
                }
            }
            Drag::Move { moved: false, tap: Some(sel), .. } => self.selection = sel,
            Drag::Move { moved: false, .. } | Drag::Pan | Drag::Marquee { .. } | Drag::Pen { .. } => {}
            Drag::Scale { orig, .. } | Drag::Rotate { orig, .. } | Drag::CropHandle { orig, .. } | Drag::CropPan { orig, .. } | Drag::Anchor { orig, .. } => {
                // Un clic sans mouvement ne laisse pas d'étape d'annulation.
                if self.active.and_then(|a| self.project.board(a)).is_some_and(|s| *s == orig) {
                    self.history.undo.pop();
                }
            }
            _ => {}
        }
        self.history.key.clear();
    }

    fn shape_paths(&self, a: Point, b: Point, mods: egui::Modifiers) -> Vec<SubPath> {
        let mut b = b;
        if self.tool == Tool::Line {
            if mods.shift {
                b = constrain45(a, b);
            }
            return line_path(a, b);
        }
        let mut d = b - a;
        if mods.shift {
            let k = d.x.abs().max(d.y.abs());
            d = Vec2::new(k.copysign(d.x), k.copysign(d.y));
            if self.tool == Tool::Polygon {
                // Un polygone régulier n'a pas une boîte carrée.
                d.y = d.y.signum() * k * regular_aspect(self.sides);
            }
        }
        let r = if mods.alt { Rect::from_points(a - d, a + d) } else { Rect::from_points(a, a + d) };
        match self.tool {
            Tool::Ellipse => ellipse_path(r),
            Tool::Polygon => polygon_path(r, self.sides),
            _ => rect_path(r),
        }
    }

    fn press_pen(&mut self, shot: u64, p: Point, mods: egui::Modifiers) {
        if self.pen.as_ref().is_some_and(|s| s.shot != shot) {
            self.end_pen(false);
        }
        self.activate(Some(shot));
        self.selection.clear();
        let tol = 9.0 * self.unit(shot);
        if let Some(pen) = &self.pen
            && pen.anchors.len() > 1
            && (pen.anchors[0].p - p).hypot() < tol
        {
            return self.end_pen(true);
        }
        let last = self.pen.as_ref().and_then(|pen| pen.anchors.last()).map(|a| a.p);
        let snapped = match last {
            Some(l) => self.persp_dir(shot, l, p, mods),
            None => self.persp_point(shot, p, mods),
        };
        let pen = self.pen.get_or_insert(PenState { shot, anchors: Vec::new() });
        let mut p = p;
        if mods.shift
            && let Some(l) = pen.anchors.last()
        {
            p = constrain45(l.p, p);
        } else if let Some(q) = snapped {
            p = q;
        }
        // Le second clic d'un double-clic termine le tracé.
        if pen.anchors.last().is_some_and(|l| (l.p - p).hypot() < tol * 0.3) {
            return;
        }
        pen.anchors.push(Anchor { p, hin: None, hout: None });
        let index = pen.anchors.len() - 1;
        self.drag = Some(Drag::Pen { index });
    }

    // --- Sélection directe -----------------------------------------------------------------------------

    /// Tracés dont les points sont montrés.
    fn direct_paths(&self) -> Vec<(NodeId, Vec<SubPath>)> {
        let Some(s) = self.board() else { return Vec::new() };
        let mut v = Vec::new();
        for id in &self.selection {
            if let Some(n) = find(s, *id) {
                n.walk(&mut |n| {
                    if let Kind::Path { paths, .. } = &n.kind {
                        v.push((n.id, paths.clone()));
                    }
                });
            }
        }
        v
    }

    fn anchor_at(&self, pos: Pos2) -> Option<(NodeId, usize, usize, AnchorPart)> {
        let shot = self.active?;
        let mut best = None;
        let mut dist = 8.0;
        for (id, paths) in self.direct_paths() {
            for (si, sp) in paths.iter().enumerate() {
                for (ai, a) in sp.anchors.iter().enumerate() {
                    let shown = self.anchors.contains(&(id, si, ai));
                    let mut test = |p: Option<Point>, part, bias: f32| {
                        if let Some(p) = p {
                            let d = self.sp(shot, p).distance(pos) + bias;
                            if d < dist {
                                dist = d;
                                best = Some((id, si, ai, part));
                            }
                        }
                    };
                    if shown {
                        test(a.hin, AnchorPart::In, 0.0);
                        test(a.hout, AnchorPart::Out, 0.0);
                    }
                    test(Some(a.p), AnchorPart::Point, 0.5);
                }
            }
        }
        best
    }

    fn press_anchor(&mut self, pos: Pos2, mods: egui::Modifiers) -> bool {
        let Some((id, si, ai, part)) = self.anchor_at(pos) else { return false };
        let Some(shot) = self.active else { return false };
        let key = (id, si, ai);
        if part == AnchorPart::Point {
            if mods.shift {
                if let Some(i) = self.anchors.iter().position(|a| *a == key) {
                    self.anchors.remove(i);
                    return true;
                }
                self.anchors.push(key);
            } else if !self.anchors.contains(&key) {
                self.anchors = vec![key];
            }
        }
        let Some(start) = self.in_frame(shot, pos) else { return true };
        self.checkpoint("");
        self.drag = Some(Drag::Anchor { node: id, sub: si, idx: ai, part, start, orig: self.items(shot) });
        true
    }

    /// Double-clic sur un point : angle ↔ courbe.
    fn toggle_anchor(&mut self, pos: Pos2) {
        let Some((id, si, ai, AnchorPart::Point)) = self.anchor_at(pos) else { return };
        self.anchors = vec![(id, si, ai)];
        let Some(paths) = self.direct_paths().into_iter().find(|p| p.0 == id).map(|p| p.1) else { return };
        let sp = &paths[si];
        let n = sp.anchors.len();
        let prev = if ai > 0 { Some(sp.anchors[ai - 1].p) } else { sp.closed.then(|| sp.anchors[n - 1].p) };
        let next = if ai + 1 < n { Some(sp.anchors[ai + 1].p) } else { sp.closed.then(|| sp.anchors[0].p) };
        self.edit_anchors("", |i, s, k, a| {
            if (i, s, k) != (id, si, ai) {
                return;
            }
            if a.hin.is_some() || a.hout.is_some() {
                a.hin = None;
                a.hout = None;
            } else {
                let (p0, p1) = (prev.unwrap_or(a.p), next.unwrap_or(a.p));
                let t = (p1 - p0) / 6.0;
                a.hin = prev.map(|_| a.p - t);
                a.hout = next.map(|_| a.p + t);
            }
        });
    }

    // --- Dessin de la sélection --------------------------------------------------------------------------

    fn selection_overlay(&mut self, ui: &mut egui::Ui) {
        let painter = ui.painter().clone();
        let blue = Stroke::new(1.2, theme::handle());
        let square = |p: Pos2, filled: bool| {
            let r = egui::Rect::from_center_size(p, vec2(7.0, 7.0));
            painter.rect(r, 1.0, if filled { theme::handle() } else { Color32::WHITE }, blue, egui::StrokeKind::Middle);
        };
        if let (Some(pen), pos) = (self.pen.clone(), ui.input(|i| i.pointer.hover_pos())) {
            let shot = pen.shot;
            let mut anchors = pen.anchors.clone();
            if let (Some(pos), None) = (pos, &self.drag)
                && let Some(p) = self.in_frame(shot, pos)
                && self.canvas_rect.contains(pos)
            {
                anchors.push(Anchor { p, hin: None, hout: None });
            }
            let mut b = kurbo::BezPath::new();
            SubPath { anchors, closed: false }.to_bez(&mut b);
            self.outline(&painter, shot, &b, blue);
            for (i, a) in pen.anchors.iter().enumerate() {
                let p = self.sp(shot, a.p);
                if i + 1 == pen.anchors.len() {
                    for h in [a.hin, a.hout].into_iter().flatten() {
                        let q = self.sp(shot, h);
                        painter.line_segment([p, q], Stroke::new(1.0, theme::handle()));
                        painter.circle_filled(q, 3.0, theme::handle());
                    }
                }
                square(p, i + 1 == pen.anchors.len());
            }
        }
        let Some(shot) = self.active else { return };
        if let Some(m) = self.marquee {
            let r = egui::Rect::from_two_pos(self.sp(shot, m.origin()), self.sp(shot, Point::new(m.x1, m.y1)));
            painter.rect(r, 0.0, Color32::from_rgba_unmultiplied(0x4f, 0x80, 0xff, 26), Stroke::new(1.0, theme::handle()), egui::StrokeKind::Middle);
        }
        for g in self.guides.clone() {
            let (a, b) = if g.vertical { (Point::new(g.at, g.from), Point::new(g.at, g.to)) } else { (Point::new(g.from, g.at), Point::new(g.to, g.at)) };
            painter.line_segment([self.sp(shot, a), self.sp(shot, b)], Stroke::new(1.0, theme::guide()));
        }
        if self.selection.is_empty() {
            return;
        }
        if self.tool == Tool::Direct {
            for (id, paths) in self.direct_paths() {
                let mut b = kurbo::BezPath::new();
                paths.iter().for_each(|s| s.to_bez(&mut b));
                self.outline(&painter, shot, &b, blue);
                for (si, sp) in paths.iter().enumerate() {
                    for (ai, a) in sp.anchors.iter().enumerate() {
                        let sel = self.anchors.contains(&(id, si, ai));
                        let p = self.sp(shot, a.p);
                        if sel {
                            for h in [a.hin, a.hout].into_iter().flatten() {
                                let q = self.sp(shot, h);
                                painter.line_segment([p, q], Stroke::new(1.0, theme::handle()));
                                painter.circle_filled(q, 3.5, theme::handle());
                            }
                        }
                        square(p, sel);
                    }
                }
            }
            return;
        }
        if self.text_edit.is_some() {
            return;
        }
        let Some(o) = self.selection_box() else { return };
        if let Some(id) = self.crop
            && let Some(Node { kind: Kind::Image(i), .. }) = self.board().and_then(|s| find(s, id)).cloned().as_ref()
        {
            // Étendue entière de l'image, en pointillé.
            let c = [(0.0, 0.0), (i.w, 0.0), (i.w, i.h), (0.0, i.h), (0.0, 0.0)].map(|(x, y)| self.sp(shot, i.m * Point::new(x, y)));
            painter.extend(egui::Shape::dashed_line(&c, Stroke::new(1.0, theme::accent()), 5.0, 4.0));
        }
        let col = if self.crop.is_some() { theme::accent() } else { theme::handle() };
        let st = Stroke::new(1.2, col);
        let c: Vec<Pos2> = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0)].iter().map(|(u, v)| self.sp(shot, o.at(*u, *v))).collect();
        painter.line(c, st);
        if self.tool != Tool::Select {
            return;
        }
        if self.crop.is_none() {
            let (h, top) = self.rotation_handle(shot, &o);
            painter.line_segment([top, h], Stroke::new(1.0, col));
            painter.circle(h, 4.5, Color32::WHITE, st);
        }
        for (u, v) in self.handles(shot, &o) {
            let r = egui::Rect::from_center_size(self.sp(shot, o.at(u, v)), vec2(7.0, 7.0));
            painter.rect(r, 1.0, Color32::WHITE, st, egui::StrokeKind::Middle);
        }
    }

    fn outline(&self, painter: &egui::Painter, shot: u64, b: &kurbo::BezPath, stroke: Stroke) {
        let Some(a) = self.frame_screen(shot) else { return };
        let b = a * b;
        let mut line: Vec<Pos2> = Vec::new();
        let flush = |l: &mut Vec<Pos2>| {
            if l.len() > 1 {
                painter.line(std::mem::take(l), stroke);
            }
            l.clear();
        };
        let mut first = Pos2::ZERO;
        kurbo::flatten(b.elements().iter().copied(), 0.3, |el| match el {
            kurbo::PathEl::MoveTo(p) => {
                flush(&mut line);
                first = pos2(p.x as f32, p.y as f32);
                line.push(first);
            }
            kurbo::PathEl::LineTo(p) => line.push(pos2(p.x as f32, p.y as f32)),
            kurbo::PathEl::ClosePath => line.push(first),
            _ => {}
        });
        flush(&mut line);
    }

    // --- Dépôts --------------------------------------------------------------------------------------------

    fn drop_targets(&mut self, ui: &mut egui::Ui, resp: &egui::Response) {
        let Some(pos) = ui.input(|i| i.pointer.interact_pos().or(i.pointer.latest_pos())) else { return };
        // Fichiers glissés depuis le Finder.
        if ui.input(|i| !i.raw.hovered_files.is_empty()) {
            ui.painter().rect_stroke(self.canvas_rect.shrink(3.0), 4.0, Stroke::new(2.0, theme::accent()), egui::StrokeKind::Inside);
        }
        let Some(hover) = resp.dnd_hover_payload::<Payload>() else { return };
        match &*hover {
            Payload::Preset(r) => {
                if let Some((shot, p)) = self.frame_at(pos) {
                    if let Some((pg, f)) = self.shot_frame(shot) {
                        ui.painter().rect_stroke(self.rect_screen(pg, f).expand(2.0), 2.0, Stroke::new(2.5, theme::accent()), egui::StrokeKind::Outside);
                    }
                    if resp.dnd_release_payload::<Payload>().is_some() {
                        let r = r.clone();
                        self.drop_preset(&r, shot, p);
                    }
                }
            }
            Payload::Master(m) => {
                if self.editing.is_some() {
                    return;
                }
                if let Some((shot, _)) = self.frame_at(pos) {
                    if let Some((pg, f)) = self.shot_frame(shot) {
                        ui.painter().rect_stroke(self.rect_screen(pg, f).expand(2.0), 2.0, Stroke::new(2.5, theme::accent()), egui::StrokeKind::Outside);
                    }
                    if resp.dnd_release_payload::<Payload>().is_some() {
                        let m = *m;
                        self.drop_master(m, shot);
                    }
                }
            }
            Payload::Shots(ids) => {
                let Some(i) = self.cell_at(pos) else { return };
                let (id, seq) = (self.project.shots[i].id, self.project.shots[i].seq);
                let Some((pg, _)) = self.shot_frame(id) else { return };
                let per = self.project.setup.per_page.max(1) as usize;
                let r = self.rect_screen(pg, self.view.cells[i % per]);
                let vertical = self.view.cols == 1;
                let after = if vertical { pos.y > r.center().y } else { pos.x > r.center().x };
                let st = Stroke::new(3.0, theme::accent());
                if vertical {
                    ui.painter().hline(r.x_range(), if after { r.max.y + 5.0 } else { r.min.y - 5.0 }, st);
                } else {
                    ui.painter().vline(if after { r.max.x + 5.0 } else { r.min.x - 5.0 }, r.y_range(), st);
                }
                if resp.dnd_release_payload::<Payload>().is_some() {
                    self.drop_shots(ids, i + after as usize, Some(seq));
                }
            }
            _ => {}
        }
    }

    // --- Saisie directe ---------------------------------------------------------------------------------------

    pub fn slot_text(&self, slot: &Slot) -> String {
        match slot {
            Slot::Title => self.project.title.clone(),
            Slot::Num(id) => self.project.shot_index(*id).map(|i| self.project.shot_number(i)).unwrap_or_default(),
            Slot::Duration(id) => self.project.shot(*id).map(|s| s.duree.clone()).unwrap_or_default(),
            Slot::Field(id, f) => self.project.shot(*id).map(|s| s.value(f).to_string()).unwrap_or_default(),
        }
    }

    pub fn set_slot(&mut self, slot: &Slot, text: String) {
        if self.slot_text(slot) == text {
            return;
        }
        let key = format!("type:{slot:?}");
        let slot = slot.clone();
        self.mutate(&key, |p| match slot {
            Slot::Title => p.title = text,
            Slot::Num(id) => {
                let auto = p.shot_index(id).map(|i| p.auto_number(i));
                if let Some(s) = p.shot_mut(id) {
                    let t = text.trim();
                    // Vide ou égal au numéro automatique : retour à l'automatique.
                    s.num = (!t.is_empty() && Some(t) != auto.as_deref()).then(|| t.to_string());
                }
            }
            Slot::Duration(id) => {
                if let Some(s) = p.shot_mut(id) {
                    s.duree = text;
                }
            }
            Slot::Field(id, f) => {
                if let Some(s) = p.shot_mut(id) {
                    s.set_value(&f, text);
                }
            }
        });
    }

    /// Identifiant du champ ouvert sur la page.
    fn editor_id(&self) -> Option<egui::Id> {
        match (&self.field_edit, &self.text_edit) {
            (Some(e), _) => Some(field_id(&e.slot)),
            (_, Some(t)) => Some(text_id(t.node)),
            _ => None,
        }
    }

    /// Ouvre un champ ; `at` : le clic qui l'ouvre.
    pub fn start_field(&mut self, slot: Slot, at: Option<Pos2>) {
        match &slot {
            Slot::Num(id) | Slot::Duration(id) | Slot::Field(id, _) => {
                let id = *id;
                self.activate(Some(id));
            }
            Slot::Title => {}
        }
        self.selection.clear();
        self.history.key.clear();
        let text = self.slot_text(&slot);
        // Un numéro automatique se remplace d'un coup : personne ne l'a écrit.
        let at = at.filter(|_| !matches!(&slot, Slot::Num(id) if self.project.shot(*id).is_some_and(|s| s.num.is_none())));
        self.field_edit = Some(FieldEdit { slot, text, focus: true, at, popup: true });
    }

    fn field_editor(&mut self, ui: &mut egui::Ui) {
        let Some(mut e) = self.field_edit.take() else { return };
        let found = self.pages.iter().find_map(|(pg, c)| c.page.zones.iter().find(|z| z.slot == e.slot).map(|z| (*pg, z.clone())));
        let Some((pg, z)) = found else { return };
        let r = self.rect_screen(pg, z.rect);
        let font = (z.font as f32 * self.zoom).max(11.0);
        let options: Vec<String> = match &e.slot {
            Slot::Field(_, f) => self
                .project
                .setup
                .fields
                .iter()
                .find(|d| &d.id == f && d.kind == FieldKind::List)
                .map(|d| d.options.clone())
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let id = field_id(&e.slot);
        let (tab, back, esc) = ui.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::Tab),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        let shift_enter = egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::Enter);
        let enter = !ui.ctx().input(|i| i.modifiers.shift) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        let w = r.width().max(60.0) + 6.0;
        let font_id = if z.bold { theme::semibold(font) } else { FontId::proportional(font) };
        let base = if z.multiline && options.is_empty() { egui::TextEdit::multiline(&mut e.text).desired_rows(1) } else { egui::TextEdit::singleline(&mut e.text) };
        let te = base
            .id(id)
            .font(font_id)
            .text_color(Color32::from_gray(0x16))
            .background_color(theme::mix(Color32::WHITE, theme::accent(), 0.1))
            .margin(egui::Margin::symmetric(2, 1))
            .return_key(Some(shift_enter))
            .desired_width(w - 4.0);
        let min_h = r.height().max(font * 1.3);
        let at = egui::Rect::from_min_size(pos2(r.min.x - 2.0, r.center().y - min_h / 2.0), vec2(w, min_h));
        let out = ui
            .scope_builder(egui::UiBuilder::new().max_rect(at), |ui| {
                ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, theme::accent());
                ui.visuals_mut().selection.stroke = Stroke::new(1.5, theme::accent());
                te.min_size(vec2(w, min_h)).show(ui)
            })
            .inner;
        let (galley, origin) = (out.galley.clone(), out.galley_pos);
        let out = out.response.response;
        // Le clic qui ouvre le champ se termine hors de lui : on tient le focus jusqu'au relâchement.
        if e.focus {
            e.focus = ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
            out.request_focus();
            place_cursor(ui, id, &galley, origin, e.at);
        }
        if out.changed() {
            e.popup = true;
            self.set_slot(&e.slot, e.text.clone());
        }
        let mut close = esc || enter;
        // Suggestions : toutes à l'ouverture, filtrées pendant la frappe.
        if !options.is_empty() && e.popup {
            let q = storycraft_core::presets::fold(&e.text);
            let exact = options.contains(&e.text);
            let shown: Vec<&String> = options.iter().filter(|o| exact || q.is_empty() || storycraft_core::presets::fold(o).contains(&q)).collect();
            if !shown.is_empty() {
                let mut pick = None;
                egui::Area::new(id.with("popup")).order(egui::Order::Foreground).fixed_pos(out.rect.left_bottom() + vec2(0.0, 3.0)).show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_min_width(170.0);
                        ui.spacing_mut().item_spacing.y = 1.0;
                        for o in shown {
                            let r = ui.add(egui::Button::selectable(*o == e.text, o.as_str()).min_size(vec2(170.0, 22.0)));
                            // Au bouton enfoncé : le champ perd le focus au relâchement.
                            if r.is_pointer_button_down_on() || r.clicked() {
                                pick = Some(o.clone());
                            }
                        }
                    });
                });
                if let Some(o) = pick {
                    e.text = o.clone();
                    self.set_slot(&e.slot, o);
                    close = true;
                }
            }
        }
        if tab || back {
            let zones: Vec<Slot> = self.pages.get(&pg).map(|c| c.page.zones.iter().map(|z| z.slot.clone()).collect()).unwrap_or_default();
            if let Some(i) = zones.iter().position(|s| *s == e.slot) {
                let n = zones.len();
                let next = zones[if back { (i + n - 1) % n } else { (i + 1) % n }].clone();
                self.start_field(next, None);
                return;
            }
        }
        if out.lost_focus() && !out.has_focus() && !e.focus {
            close = true;
        }
        if close {
            self.history.key.clear();
            ui.memory_mut(|m| m.surrender_focus(id));
        } else {
            self.field_edit = Some(e);
        }
    }

    pub fn start_text(&mut self, shot: u64, node: NodeId, created: bool) {
        self.activate(Some(shot));
        self.selection = vec![node];
        self.text_edit = Some(TextEditing { shot, node, focus: true, at: None, created });
        if !created {
            self.history.key.clear();
        }
    }

    fn text_editor(&mut self, ui: &mut egui::Ui) {
        if let Some(t) = self.text_edit.as_mut().filter(|t| t.focus && t.at.is_none() && !t.created) {
            t.at = ui.input(|i| i.pointer.latest_pos());
        }
        let Some((shot, node, focus, created, clicked)) = self.text_edit.as_ref().map(|t| (t.shot, t.node, t.focus, t.created, t.at)) else { return };
        let Some(Node { kind: Kind::Text(body), .. }) = self.project.board(shot).and_then(|s| find(s, node)).cloned() else {
            self.text_edit = None;
            return;
        };
        let Some(m) = self.frame_screen(shot) else { return };
        let full = m * body.m;
        let origin = full * Point::ZERO;
        let k = full.determinant().abs().sqrt() as f32;
        let font = (body.size as f32 * k).max(9.0);
        let (w, _) = body.local_size();
        let id = text_id(node);
        let mut text = body.text.clone();
        let esc = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let font_id = if body.bold { theme::semibold(font) } else { FontId::proportional(font) };
        let width = (w as f32 * k + font).max(80.0);
        let at = egui::Rect::from_min_size(pos2(origin.x as f32 - 3.0, origin.y as f32 - 2.0), vec2(width + 8.0, font * 1.3));
        let halign = match body.align {
            TextAlign::Left => egui::Align::Min,
            TextAlign::Center => egui::Align::Center,
            TextAlign::Right => egui::Align::Max,
        };
        let out = ui
            .scope_builder(egui::UiBuilder::new().max_rect(at), |ui| {
                ui.visuals_mut().selection.stroke = Stroke::new(1.5, theme::handle());
                egui::TextEdit::multiline(&mut text)
                        .id(id)
                        .font(font_id)
                        .text_color(theme::to_egui(body.color))
                        .background_color(Color32::from_rgba_unmultiplied(255, 255, 255, 235))
                        .margin(egui::Margin::symmetric(3, 2))
                        .align(egui::Align2([halign, egui::Align::Min]))
                        .desired_rows(1)
                        .desired_width(width)
                        .show(ui)
            })
            .inner;
        let (galley, at) = (out.galley.clone(), out.galley_pos);
        let out = out.response.response;
        if focus {
            out.request_focus();
            if !created {
                place_cursor(ui, id, &galley, at, clicked);
            }
            let hold = ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
            if let Some(t) = &mut self.text_edit {
                t.focus = hold;
            }
        }
        if text != body.text {
            // La frappe d'un texte tout neuf se fond dans sa création.
            if !created {
                self.checkpoint(&format!("type:text{node}"));
            }
            if let Some(s) = self.project.board_mut(shot)
                && let Some(Node { kind: Kind::Text(b), .. }) = find_mut(s, node)
            {
                // Le texte centré ou aligné à droite grandit autour de son ancrage.
                let (w0, _) = b.local_size();
                b.text = text;
                let (w1, _) = b.local_size();
                let f = match b.align {
                    TextAlign::Left => 0.0,
                    TextAlign::Center => 0.5,
                    TextAlign::Right => 1.0,
                };
                b.m *= Affine::translate(((w0 - w1) * f, 0.0));
            }
            self.touch();
        }
        if esc || (out.lost_focus() && !focus) {
            self.end_text_edit();
            if self.tool == Tool::Text {
                self.tool = Tool::Select;
            }
        }
    }

    fn context_select(&mut self, pos: Pos2) {
        let Some((shot, p)) = self.frame_at(pos) else { return };
        self.activate(Some(shot));
        let Some(s) = self.project.board(shot) else { return };
        if let Some(id) = self.pick(shot, p, true).and_then(|l| top_of(s, l)) {
            if !self.selection.contains(&id) {
                self.selection = vec![id];
            }
        } else if !self.in_selection(shot, p) {
            self.selection.clear();
        }
    }
}

fn anchor_mut(items: &mut [Node], id: NodeId, si: usize, ai: usize) -> Option<&mut Anchor> {
    match &mut find_mut(items, id)?.kind {
        Kind::Path { paths, .. } => paths.get_mut(si)?.anchors.get_mut(ai),
        _ => None,
    }
}

fn touches(r: &Rect, b: Rect) -> bool {
    r.x0 <= b.x1 && r.x1 >= b.x0 && r.y0 <= b.y1 && r.y1 >= b.y0
}

fn regular_aspect(sides: usize) -> f64 {
    let pts: Vec<Point> = (0..sides.max(3))
        .map(|i| {
            let a = -std::f64::consts::FRAC_PI_2 + i as f64 * std::f64::consts::TAU / sides.max(3) as f64;
            Point::new(a.cos(), a.sin())
        })
        .collect();
    let b = kurbo::Rect::from_points(pts[0], pts[0]);
    let b = pts.iter().fold(b, |b, p| b.union_pt(*p));
    b.height() / b.width()
}

fn constrain45(a: Point, b: Point) -> Point {
    let d = b - a;
    let step = std::f64::consts::FRAC_PI_4;
    let ang = (d.atan2() / step).round() * step;
    a + Vec2::from_angle(ang) * d.hypot()
}


#[cfg(test)]
impl StoryApp {
    pub fn test_screen(&self, shot: u64, p: Point) -> Pos2 {
        self.sp(shot, p)
    }
    pub fn test_zone(&self, slot: &Slot) -> Option<egui::Rect> {
        self.pages.iter().find_map(|(pg, c)| c.page.zones.iter().find(|z| z.slot == *slot).map(|z| self.rect_screen(*pg, z.rect)))
    }
    /// Pour chaque page affichée : proportions de l'image et du cadre, cases à jour, page entière dans la vue.
    pub fn test_pages(&self) -> Vec<(f32, f32, bool, bool)> {
        let shown = self.pages.iter().filter_map(|(i, c)| Some((*i, c, c.tex.as_ref()?)));
        shown
            .map(|(i, c, t)| {
                let r = self.page_rect(i);
                let fresh = c.page.cells.iter().zip(&self.view.cells).all(|(a, b)| a.rect == *b);
                (t.aspect_ratio(), r.width() / r.height(), fresh, self.canvas_rect.contains_rect(r))
            })
            .collect()
    }
    pub fn test_handle(&self, u: f64, v: f64) -> Pos2 {
        self.sp(self.active.unwrap(), self.selection_box().unwrap().at(u, v))
    }
    pub fn test_rotation(&self) -> Pos2 {
        self.rotation_handle(self.active.unwrap(), &self.selection_box().unwrap()).0
    }
}

fn field_id(slot: &Slot) -> egui::Id {
    egui::Id::unique(("field-edit", format!("{slot:?}")))
}

fn text_id(node: NodeId) -> egui::Id {
    egui::Id::unique(("text-edit", node))
}

/// Curseur d'un champ qui vient de s'ouvrir : où le clic l'a mis, étendu si le bouton reste enfoncé, ou tout le texte.
fn place_cursor(ui: &egui::Ui, id: egui::Id, galley: &egui::Galley, origin: Pos2, at: Option<Pos2>) {
    use egui::text::{CCursor, CCursorRange};
    let range = match at {
        None => CCursorRange::two(CCursor::new(0), galley.end()),
        Some(at) => {
            let start = galley.cursor_from_pos(at - origin);
            let now = ui.input(|i| i.pointer.latest_pos()).unwrap_or(at);
            // Un clic tremblé ne sélectionne rien.
            if now.distance(at) > 4.0 { CCursorRange::two(start, galley.cursor_from_pos(now - origin)) } else { CCursorRange::one(start) }
        }
    };
    let mut st = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
    st.cursor.set_char_range(Some(range));
    st.store(ui.ctx(), id);
}
