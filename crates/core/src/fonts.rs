//! Polices embarquées (Inter) et police de secours du système, mesures et retour à la ligne.

use std::path::Path;
use std::sync::OnceLock;
use ttf_parser::{Face, GlyphId};

pub const INTER_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
pub const INTER_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf");
pub const INTER_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/Inter-Medium.ttf");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontId {
    Regular,
    SemiBold,
    Fallback,
}

pub struct FontData {
    pub bytes: &'static [u8],
    pub face: Face<'static>,
    pub upem: f64,
    pub ascent: f64,
    pub descent: f64,
}

impl FontData {
    fn load(bytes: &'static [u8]) -> Option<FontData> {
        let face = Face::parse(bytes, 0).ok()?;
        let upem = face.units_per_em() as f64;
        Some(FontData { bytes, upem, ascent: face.ascender() as f64 / upem, descent: -(face.descender() as f64) / upem, face })
    }
}

struct Fonts {
    regular: FontData,
    semibold: FontData,
    fallback: Option<FontData>,
}

fn fonts() -> &'static Fonts {
    static F: OnceLock<Fonts> = OnceLock::new();
    F.get_or_init(|| Fonts {
        regular: FontData::load(INTER_REGULAR).expect("Inter Regular"),
        semibold: FontData::load(INTER_SEMIBOLD).expect("Inter SemiBold"),
        fallback: [
            "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
            "C:\\Windows\\Fonts\\segoeui.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
        ]
        .iter()
        .filter(|p| Path::new(p).exists())
        .find_map(|p| FontData::load(Box::leak(std::fs::read(p).ok()?.into_boxed_slice()))),
    })
}

pub fn font(id: FontId) -> &'static FontData {
    let f = fonts();
    match id {
        FontId::Regular => &f.regular,
        FontId::SemiBold => &f.semibold,
        FontId::Fallback => f.fallback.as_ref().unwrap_or(&f.regular),
    }
}

/// Police et glyphe d'un caractère : celle demandée, sinon celle de secours, sinon « □ ».
pub fn glyph(want: FontId, c: char) -> (FontId, GlyphId) {
    if let Some(g) = font(want).face.glyph_index(c) {
        return (want, g);
    }
    if let Some(g) = font(FontId::Fallback).face.glyph_index(c) {
        return (FontId::Fallback, g);
    }
    (want, font(want).face.glyph_index('□').unwrap_or(GlyphId(0)))
}

pub fn advance(id: FontId, g: GlyphId) -> f64 {
    let f = font(id);
    f.face.glyph_hor_advance(g).unwrap_or(0) as f64 / f.upem
}

fn invisible(c: char) -> bool {
    c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{fe0e}' | '\u{fe0f}' | '\u{feff}')
}

/// Un glyphe placé : position horizontale en unités de corps (1 = taille de police).
#[derive(Clone, Debug)]
pub struct Placed {
    pub font: FontId,
    pub gid: GlyphId,
    pub x: f64,
    pub adv: f64,
    pub range: std::ops::Range<usize>,
}

/// Caractères à dessiner : les accents combinants (NFD) sont fondus dans leur lettre.
fn chars(text: &str) -> impl Iterator<Item = (std::ops::Range<usize>, char)> + '_ {
    use unicode_normalization::char::compose;
    let mut it = text.char_indices().filter(|(_, c)| !invisible(*c)).peekable();
    std::iter::from_fn(move || {
        let (start, mut c) = it.next()?;
        let mut end = start + c.len_utf8();
        while let Some(&(i, next)) = it.peek() {
            let Some(both) = compose(c, next) else { break };
            (c, end) = (both, i + next.len_utf8());
            it.next();
        }
        Some((start..end, c))
    })
}

pub fn shape(want: FontId, text: &str) -> Vec<Placed> {
    let mut x = 0.0;
    let mut out = Vec::new();
    for (range, c) in chars(text) {
        let (font, gid) = glyph(want, c);
        let adv = advance(font, gid);
        out.push(Placed { font, gid, x, adv, range });
        x += adv;
    }
    out
}

pub fn width(id: FontId, size: f64, text: &str) -> f64 {
    chars(text)
        .map(|(_, c)| {
            let (f, g) = glyph(id, c);
            advance(f, g)
        })
        .sum::<f64>()
        * size
}

pub fn nfc(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    s.nfc().collect()
}

/// Morceaux insécables d'un paragraphe, espaces finales comprises. La ponctuation double et les
/// guillemets français restent collés au mot voisin, même après une espace ordinaire.
fn words(para: &str) -> Vec<&str> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut at = 0;
    for w in para.split_inclusive(' ') {
        let end = at + w.len();
        let before = w.trim_end();
        let glue = out.last().is_some_and(|&(a, b)| {
            let prev = para[a..b].trim_end();
            prev.ends_with('«') || before.starts_with([';', ':', '!', '?', '»']) && before.chars().count() <= 3
        });
        match out.last_mut() {
            Some(last) if glue => last.1 = end,
            _ => out.push((at, end)),
        }
        at = end;
    }
    out.into_iter().map(|(a, b)| &para[a..b]).collect()
}

/// Retour à la ligne aux espaces ; un mot trop long est coupé.
pub fn wrap(id: FontId, size: f64, text: &str, max: f64) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        let mut line_w = 0.0;
        for word in words(para) {
            let w = width(id, size, word);
            let bare = width(id, size, word.trim_end());
            if line_w + bare <= max {
                line.push_str(word);
                line_w += w;
                continue;
            }
            if !line.is_empty() {
                out.push(std::mem::take(&mut line).trim_end().to_string());
                line_w = 0.0;
            }
            if bare <= max {
                line.push_str(word);
                line_w = w;
                continue;
            }
            for (range, c) in chars(word) {
                let cw = width(id, size, &word[range.clone()]);
                if line_w + cw > max && !line.is_empty() {
                    if c == ' ' {
                        continue;
                    }
                    out.push(std::mem::take(&mut line).trim_end().to_string());
                    line_w = 0.0;
                }
                line.push_str(&word[range]);
                line_w += cw;
            }
        }
        out.push(line.trim_end().to_string());
    }
    out
}

/// Coupe le texte avec « … » pour qu'il tienne dans `max`.
pub fn ellipsize(id: FontId, size: f64, text: &str, max: f64) -> String {
    let dots = width(id, size, "…");
    // Plus long début qui laisse la place aux points, puis contrôle sur le texte entier.
    let (mut x, mut fit) = (0.0, 0);
    for (range, c) in chars(text) {
        let (f, g) = glyph(id, c);
        x += advance(f, g) * size;
        if x + dots <= max {
            fit = range.end;
        }
        if x > max {
            return if dots > max { String::new() } else { format!("{}…", text[..fit].trim_end()) };
        }
    }
    text.to_string()
}
