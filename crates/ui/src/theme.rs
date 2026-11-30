//! Thème : les valeurs de « VectorCraft Modern Medium » de la suite, avec l'accent StoryCraft.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Vec2};
use std::sync::Arc;

const fn c(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const BORDER: Color32 = c(0x11, 0x14, 0x1a);
pub const CONTROL_EDGE: Color32 = c(0x3a, 0x41, 0x4e);
pub const DIVIDER: Color32 = c(0x32, 0x39, 0x46);
pub const OUTLINE: Color32 = c(0x5a, 0x64, 0x76);
pub const HOVER: Color32 = c(0x35, 0x3c, 0x49);
pub const BACKGROUND: Color32 = c(0x1b, 0x1f, 0x27);
pub const CANVAS: Color32 = c(0x1e, 0x22, 0x2a);
pub const CONTROL: Color32 = c(0x39, 0x40, 0x4d);
pub const PANEL: Color32 = c(0x27, 0x2c, 0x36);
pub const SUNKEN: Color32 = c(0x1a, 0x1e, 0x26);
pub const TEXT: Color32 = c(0xe4, 0xe9, 0xf1);
pub const MUTED: Color32 = c(0xc7, 0xcc, 0xd4);
pub const FAINT: Color32 = c(0xa1, 0xa8, 0xb4);
pub const DISABLED: Color32 = c(0x62, 0x6b, 0x7a);
pub const ACCENT: Color32 = c(0xff, 0x8f, 0x3f);
pub const SELECTED: Color32 = c(0x57, 0x42, 0x34);
pub const WARN: Color32 = c(0xf0, 0xa3, 0x30);
pub const BAD: Color32 = c(0xe3, 0x48, 0x50);
/// Sélection sur la page : le bleu des poignées de VectorCraft.
pub const HANDLE: Color32 = c(0x4f, 0x80, 0xff);
/// Repères de magnétisme.
pub const GUIDE: Color32 = c(0xf0, 0x2f, 0xa8);

pub const SEMIBOLD: &str = "semibold";

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

pub fn install(ctx: &egui::Context) {
    use storycraft_core::fonts as f;
    let mut fonts = FontDefinitions::default();
    for (name, data) in [("inter", f::INTER_REGULAR), ("inter-sb", f::INTER_SEMIBOLD), ("inter-md", f::INTER_MEDIUM)] {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(data)));
    }
    let base: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let with = |first: &str| std::iter::once(first.to_string()).chain(base.iter().cloned()).collect::<Vec<_>>();
    fonts.families.insert(FontFamily::Proportional, with("inter"));
    fonts.families.insert(FontFamily::Name(SEMIBOLD.into()), with("inter-sb"));
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);

    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Small, FontId::proportional(11.0)),
            (TextStyle::Body, FontId::proportional(13.0)),
            (TextStyle::Button, FontId::proportional(13.0)),
            (TextStyle::Heading, semibold(16.0)),
            (TextStyle::Monospace, FontId::monospace(12.0)),
        ]
        .into();
        s.spacing.item_spacing = Vec2::new(6.0, 6.0);
        s.spacing.button_padding = Vec2::new(8.0, 3.0);
        s.spacing.interact_size = Vec2::new(28.0, 24.0);
        s.spacing.menu_margin = Margin::same(5);
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        s.spacing.scroll.bar_width = 7.0;
        s.interaction.selectable_labels = false;
        s.interaction.tooltip_delay = 0.45;
        let v = &mut s.visuals;
        *v = egui::Visuals::dark();
        v.override_text_color = None;
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0, CONTROL_EDGE);
        v.window_corner_radius = CornerRadius::same(8);
        v.menu_corner_radius = CornerRadius::same(6);
        v.window_shadow = Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(110) };
        v.popup_shadow = v.window_shadow;
        v.extreme_bg_color = SUNKEN;
        v.text_edit_bg_color = Some(SUNKEN);
        v.faint_bg_color = HOVER;
        v.selection.bg_fill = Color32::from_rgba_unmultiplied(0xff, 0x8f, 0x3f, 110);
        v.selection.stroke = Stroke::new(1.0, TEXT);
        v.hyperlink_color = ACCENT;
        v.weak_text_color = Some(FAINT);
        let w = &mut v.widgets;
        let r = CornerRadius::same(5);
        for (st, bg, edge, fg) in [
            (&mut w.noninteractive, PANEL, DIVIDER, TEXT),
            (&mut w.inactive, CONTROL, CONTROL, TEXT),
            (&mut w.hovered, HOVER, OUTLINE, TEXT),
            (&mut w.active, SELECTED, ACCENT, TEXT),
            (&mut w.open, HOVER, OUTLINE, TEXT),
        ] {
            st.bg_fill = bg;
            st.weak_bg_fill = bg;
            st.bg_stroke = Stroke::new(1.0, edge);
            st.fg_stroke = Stroke::new(1.0, fg);
            st.corner_radius = r;
            st.expansion = 0.0;
        }
    });
}

pub fn to_egui(c: storycraft_core::Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.0[0], c.0[1], c.0[2], c.0[3])
}
