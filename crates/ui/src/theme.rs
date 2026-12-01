//! Thème : les valeurs de « VectorCraft Modern Medium » de la suite, avec l'accent StoryCraft, et leur
//! pendant clair. Le thème courant appartient au fil de l'interface.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Vec2};
use std::cell::Cell;
use std::sync::Arc;
use storycraft_core::store;

const fn c(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

#[allow(missing_docs)]
#[derive(Clone, Copy, PartialEq)]
pub struct Palette {
    pub border: Color32,
    pub control_edge: Color32,
    pub divider: Color32,
    pub outline: Color32,
    pub hover: Color32,
    pub background: Color32,
    pub canvas: Color32,
    pub control: Color32,
    pub panel: Color32,
    pub sunken: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub disabled: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub selected: Color32,
    pub warn: Color32,
    pub bad: Color32,
    pub handle: Color32,
    pub guide: Color32,
}

#[rustfmt::skip]
const DARK: Palette = Palette { border: c(0x11, 0x14, 0x1a), control_edge: c(0x3a, 0x41, 0x4e), divider: c(0x32, 0x39, 0x46), outline: c(0x5a, 0x64, 0x76), hover: c(0x35, 0x3c, 0x49), background: c(0x1b, 0x1f, 0x27), canvas: c(0x1e, 0x22, 0x2a), control: c(0x39, 0x40, 0x4d), panel: c(0x27, 0x2c, 0x36), sunken: c(0x1a, 0x1e, 0x26), text: c(0xe4, 0xe9, 0xf1), muted: c(0xc7, 0xcc, 0xd4), faint: c(0xa1, 0xa8, 0xb4), disabled: c(0x62, 0x6b, 0x7a), accent: c(0xff, 0x8f, 0x3f), on_accent: c(0x14, 0x14, 0x14), selected: c(0x57, 0x42, 0x34), warn: c(0xf0, 0xa3, 0x30), bad: c(0xe3, 0x48, 0x50), handle: c(0x4f, 0x80, 0xff), guide: c(0xf0, 0x2f, 0xa8) };
#[rustfmt::skip]
const LIGHT: Palette = Palette { border: c(0xb4, 0xbb, 0xc6), control_edge: c(0xbc, 0xc3, 0xce), divider: c(0xd3, 0xd8, 0xdf), outline: c(0x92, 0x9c, 0xab), hover: c(0xe2, 0xe6, 0xec), background: c(0xe1, 0xe5, 0xea), canvas: c(0xd3, 0xd8, 0xde), control: c(0xe6, 0xe9, 0xee), panel: c(0xf5, 0xf6, 0xf8), sunken: c(0xff, 0xff, 0xff), text: c(0x1b, 0x20, 0x29), muted: c(0x3b, 0x43, 0x50), faint: c(0x58, 0x61, 0x6f), disabled: c(0xa3, 0xab, 0xb7), accent: c(0xc2, 0x56, 0x0a), on_accent: c(0xff, 0xff, 0xff), selected: c(0xff, 0xdf, 0xc7), warn: c(0xb3, 0x6b, 0x00), bad: c(0xc6, 0x2f, 0x39), handle: c(0x2f, 0x62, 0xe6), guide: c(0xd0, 0x16, 0x8b) };

thread_local! {
    static IS_LIGHT: Cell<bool> = const { Cell::new(false) };
    /// Palettes sombre et claire, à la couleur d'accentuation choisie.
    static PALETTES: Cell<(Palette, Palette)> = const { Cell::new((DARK, LIGHT)) };
}

/// Luminance relative (WCAG).
fn luminance(c: Color32) -> f32 {
    let l = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * l(c.r()) + 0.7152 * l(c.g()) + 0.0722 * l(c.b())
}

pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `t` de 0 (`a`) à 1 (`b`).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    c(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Palette à la couleur voulue : éclaircie ou assombrie jusqu'à se détacher des panneaux.
fn accented(base: &Palette, light: bool, accent: Color32) -> Palette {
    let end = if light { Color32::BLACK } else { Color32::WHITE };
    let ground = [base.panel, base.background];
    let dark_ink = c(0x14, 0x14, 0x14);
    let readable = |a: &Color32| ground.iter().all(|g| contrast(*a, *g) >= 3.2) && contrast(*a, dark_ink).max(contrast(*a, Color32::WHITE)) >= 4.6;
    let a = (0..=20).map(|k| mix(accent, end, k as f32 / 20.0)).find(readable).unwrap_or(end);
    let on_accent = if contrast(a, dark_ink) >= contrast(a, Color32::WHITE) { dark_ink } else { Color32::WHITE };
    Palette { accent: a, on_accent, selected: mix(base.panel, a, if light { 0.22 } else { 0.24 }), ..*base }
}

pub fn is_light() -> bool {
    IS_LIGHT.get()
}

fn palette() -> Palette {
    let (dark, light) = PALETTES.get();
    if is_light() { light } else { dark }
}

/// Couleur d'accentuation de l'interface ; `None` : l'orange de StoryCraft.
pub fn set_accent(ctx: &egui::Context, accent: Option<storycraft_core::Rgba>) {
    PALETTES.set(match accent.map(|a| c(a.0[0], a.0[1], a.0[2])) {
        None => (DARK, LIGHT),
        Some(a) => (accented(&DARK, false, a), accented(&LIGHT, true, a)),
    });
    restyle(ctx);
}

fn restyle(ctx: &egui::Context) {
    let (dark, light) = PALETTES.get();
    for (theme, p, visuals) in [(egui::Theme::Dark, dark, egui::Visuals::dark()), (egui::Theme::Light, light, egui::Visuals::light())] {
        ctx.style_mut_of(theme, |s| style(s, &p, visuals));
    }
}

macro_rules! colors {
    ($($(#[$m:meta])* $n:ident),+ $(,)?) => {
        $($(#[$m])* pub fn $n() -> Color32 { palette().$n })+
    };
}
colors!(
    border,
    control_edge,
    divider,
    outline,
    hover,
    background,
    canvas,
    control,
    panel,
    sunken,
    text,
    muted,
    faint,
    disabled,
    accent,
    /// Texte posé sur l'accent.
    on_accent,
    selected,
    warn,
    bad,
    /// Sélection sur la page : le bleu des poignées de VectorCraft.
    handle,
    /// Repères de magnétisme.
    guide,
);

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
    restyle(ctx);
}

/// Thème voulu ; « système » suit le réglage de l'ordinateur.
pub fn choose(ctx: &egui::Context, t: store::Theme) {
    let (pref, window) = match t {
        store::Theme::Dark => (egui::ThemePreference::Dark, egui::SystemTheme::Dark),
        store::Theme::Light => (egui::ThemePreference::Light, egui::SystemTheme::Light),
        store::Theme::System => (egui::ThemePreference::System, egui::SystemTheme::SystemDefault),
    };
    ctx.set_theme(pref);
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(window));
    sync(ctx);
}

/// À chaque image : le thème du système a pu changer.
pub fn sync(ctx: &egui::Context) {
    IS_LIGHT.set(ctx.theme() == egui::Theme::Light);
}

fn style(s: &mut egui::Style, p: &Palette, visuals: egui::Visuals) {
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
    *v = visuals;
    v.override_text_color = None;
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.window_stroke = Stroke::new(1.0, p.control_edge);
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(6);
    v.window_shadow = Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(if v.dark_mode { 110 } else { 50 }) };
    v.popup_shadow = v.window_shadow;
    v.extreme_bg_color = p.sunken;
    v.text_edit_bg_color = Some(p.sunken);
    v.faint_bg_color = p.hover;
    v.selection.bg_fill = p.accent.gamma_multiply(0.43);
    v.selection.stroke = Stroke::new(1.0, p.text);
    v.hyperlink_color = p.accent;
    v.weak_text_color = Some(p.faint);
    let w = &mut v.widgets;
    let r = CornerRadius::same(5);
    for (st, bg, edge, fg) in [
        (&mut w.noninteractive, p.panel, p.divider, p.text),
        (&mut w.inactive, p.control, p.control, p.text),
        (&mut w.hovered, p.hover, p.outline, p.text),
        (&mut w.active, p.selected, p.accent, p.text),
        (&mut w.open, p.hover, p.outline, p.text),
    ] {
        st.bg_fill = bg;
        st.weak_bg_fill = bg;
        st.bg_stroke = Stroke::new(1.0, edge);
        st.fg_stroke = Stroke::new(1.0, fg);
        st.corner_radius = r;
        st.expansion = 0.0;
    }
}

pub fn to_egui(c: storycraft_core::Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.0[0], c.0[1], c.0[2], c.0[3])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_toujours_lisible() {
        for hex in ["#ff8f3f", "#000000", "#ffffff", "#272c36", "#f5f6f8", "#ffff00", "#0000ff", "#00ff88", "#7f7f7f", "#1a1a6e"] {
            let a = storycraft_core::Rgba::parse(hex).unwrap();
            let a = c(a.0[0], a.0[1], a.0[2]);
            for (base, light) in [(&DARK, false), (&LIGHT, true)] {
                let p = accented(base, light, a);
                assert!(contrast(p.accent, p.panel) >= 3.0 && contrast(p.accent, p.background) >= 3.0, "{hex} {light}");
                assert!(contrast(p.on_accent, p.accent) >= 4.5, "{hex} {light} : {}", contrast(p.on_accent, p.accent));
                assert!(contrast(p.text, p.selected) >= 4.5, "{hex} {light} : {}", contrast(p.text, p.selected));
            }
        }
    }
}
