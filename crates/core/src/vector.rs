//! Dessins d'ailleurs : SVG, Illustrator et PDF deviennent des objets modifiables. Ce que l'app ne sait pas
//! dessiner (dégradés, flous, masques) devient une image, partie par partie.

use crate::assets::Assets;
use crate::color::Rgba;
use crate::node::*;
use crate::{presets, tr};
use kurbo::{Affine, BezPath, ParamCurve, Point, Rect, Shape};
use resvg::{tiny_skia, usvg};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, OnceLock};

/// Objets au-delà desquels un dessin devient une seule image.
const MAX_NODES: usize = 4000;
const MAX_POINTS: usize = 120_000;
/// Côté des parties rendues en image, en pixels.
const PIXELS: f32 = 1600.0;
/// Plus grand côté d'un dessin importé, dans le repère d'une case.
pub const SIZE: f64 = 560.0;

/// Dessin importé, centré sur l'origine.
#[derive(Debug)]
pub struct Drawing {
    pub nodes: Vec<Node>,
    /// Une partie au moins est devenue une image.
    pub flattened: bool,
}

struct Reader<'a> {
    assets: &'a mut Assets,
    nodes: usize,
    points: usize,
    flattened: bool,
}

fn affine(t: usvg::Transform) -> Affine {
    Affine::new([t.sx, t.ky, t.kx, t.sy, t.tx, t.ty].map(f64::from))
}

fn fonts() -> Arc<usvg::fontdb::Database> {
    static F: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    F.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        for f in [crate::fonts::INTER_REGULAR, crate::fonts::INTER_MEDIUM, crate::fonts::INTER_SEMIBOLD] {
            db.load_font_data(f.to_vec());
        }
        db.load_system_fonts();
        db.set_sans_serif_family("Inter");
        Arc::new(db)
    })
    .clone()
}

pub fn svg(data: &[u8], assets: &mut Assets) -> Result<Drawing, String> {
    let bad = |e: &dyn std::fmt::Display| crate::tf!("SVG illisible : {e}", e = e);
    let text = std::str::from_utf8(data).map_err(|e| bad(&e))?;
    // Les polices du système ne se chargent que pour un dessin qui a du texte.
    let mut opt = usvg::Options { font_family: "Inter".into(), ..Default::default() };
    if text.contains("<text") || text.contains(":text") {
        opt.fontdb = fonts();
    }
    // Un SVG venu d'ailleurs ne lit jamais d'autres fichiers.
    opt.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let tree = catch_unwind(AssertUnwindSafe(|| usvg::Tree::from_str(text, &opt))).map_err(|_| bad(&"…"))?.map_err(|e| bad(&e))?;
    catch_unwind(AssertUnwindSafe(|| convert(&tree, assets))).unwrap_or_else(|_| Err(bad(&"…")))
}

fn convert(tree: &usvg::Tree, assets: &mut Assets) -> Result<Drawing, String> {
    let mut r = Reader { assets, nodes: 0, points: 0, flattened: false };
    let mut nodes: Vec<Node> = tree.root().children().iter().filter_map(|n| r.node(n, affine(tree.root().abs_transform()))).collect();
    if r.nodes > MAX_NODES || r.points > MAX_POINTS {
        nodes = r.raster(tree.root()).into_iter().collect();
    }
    let flattened = r.flattened;
    let bounds = |v: &[Node]| v.iter().filter_map(Node::bounds).reduce(|a, b| a.union(b));
    let b = bounds(&nodes).filter(|b| b.is_finite() && b.width().max(b.height()) > 1e-6).ok_or(tr("Ce dessin est vide."))?;
    let k = SIZE / b.width().max(b.height());
    let m = Affine::scale(k) * Affine::translate(-b.center().to_vec2());
    for n in &mut nodes {
        n.transform(m, RotChange::Keep, true);
    }
    Ok(Drawing { nodes, flattened })
}

impl Reader<'_> {
    fn node(&mut self, n: &usvg::Node, parent: Affine) -> Option<Node> {
        self.nodes += 1;
        if self.nodes > MAX_NODES || self.points > MAX_POINTS {
            return None;
        }
        match n {
            usvg::Node::Group(g) => self.group(n, g, parent),
            usvg::Node::Path(p) => self.path(n, p, parent),
            usvg::Node::Image(i) => self.image(n, i, parent),
            usvg::Node::Text(t) => {
                let g = t.flattened();
                let kids: Vec<Node> = g.children().iter().filter_map(|c| self.node(c, affine(g.abs_transform()))).collect();
                wrap(tr("Texte"), kids, 1.0)
            }
        }
    }

    fn group(&mut self, n: &usvg::Node, g: &usvg::Group, parent: Affine) -> Option<Node> {
        let clipped = g.clip_path().is_some_and(|c| !covers(c, g));
        if clipped || g.mask().is_some() || !g.filters().is_empty() || g.blend_mode() != usvg::BlendMode::Normal {
            return self.raster_node(n, parent);
        }
        let name = if g.id().is_empty() { tr("Groupe") } else { g.id() };
        let kids: Vec<Node> = g.children().iter().filter_map(|c| self.node(c, affine(g.abs_transform()))).collect();
        wrap(name, kids, g.opacity().get() as f64)
    }

    fn path(&mut self, n: &usvg::Node, p: &usvg::Path, parent: Affine) -> Option<Node> {
        if !p.is_visible() {
            return None;
        }
        let solid = |paint: &usvg::Paint, o: f32| match paint {
            usvg::Paint::Color(c) => Some(Rgba([c.red, c.green, c.blue, (o * 255.0).round() as u8])),
            _ => None,
        };
        let fill = p.fill().map(|f| solid(f.paint(), f.opacity().get()));
        let stroke = p.stroke().map(|s| solid(s.paint(), s.opacity().get()));
        if fill == Some(None) || stroke == Some(None) {
            return self.raster_node(n, parent);
        }
        let m = affine(p.abs_transform());
        let mut bez = BezPath::new();
        let at = |q: usvg::tiny_skia_path::Point| Point::new(q.x as f64, q.y as f64);
        for s in p.data().segments() {
            use usvg::tiny_skia_path::PathSegment::*;
            match s {
                MoveTo(a) => bez.move_to(at(a)),
                LineTo(a) => bez.line_to(at(a)),
                QuadTo(a, b) => bez.quad_to(at(a), at(b)),
                CubicTo(a, b, c) => bez.curve_to(at(a), at(b), at(c)),
                Close => bez.close_path(),
            }
        }
        let bez = m * bez;
        let mut subs: Vec<SubPath> = presets::sub_paths(&bez).into_iter().filter(|s| s.anchors.len() > 1).collect();
        self.points += subs.iter().map(|s| s.anchors.len()).sum::<usize>();
        if subs.is_empty() {
            return None;
        }
        if p.fill().is_some_and(|f| f.rule() == usvg::FillRule::EvenOdd) && subs.len() > 1 {
            orient(&mut subs);
        }
        let k = m.determinant().abs().sqrt();
        let (mut width, mut dash) = (0.0, None);
        if let Some(s) = p.stroke() {
            width = s.width().get() as f64 * k;
            dash = s.dasharray().filter(|d| d.len() >= 2 && d[0] > 0.0).map(|d| [d[0] as f64 * k, d[1] as f64 * k]);
        }
        let style = Style { fill: fill.flatten(), stroke: stroke.flatten(), width, dash, ..Style::default() };
        if style.fill.is_none() && style.stroke.is_none() {
            return None;
        }
        let name = if p.id().is_empty() { tr("Tracé") } else { p.id() };
        Some(Node::path(name, subs, style))
    }

    fn image(&mut self, n: &usvg::Node, i: &usvg::Image, parent: Affine) -> Option<Node> {
        if !i.is_visible() {
            return None;
        }
        let data = match i.kind() {
            usvg::ImageKind::JPEG(d) | usvg::ImageKind::PNG(d) | usvg::ImageKind::GIF(d) | usvg::ImageKind::WEBP(d) => d,
            usvg::ImageKind::SVG(_) => return self.raster_node(n, parent),
        };
        let key = self.assets.import(data).ok()?;
        let a = self.assets.get(&key)?;
        let (w, h) = (a.w as f64, a.h as f64);
        let s = i.size();
        let m = affine(i.abs_transform()) * Affine::scale_non_uniform(s.width() as f64 / w, s.height() as f64 / h);
        Some(Node::new(tr("Image"), Kind::Image(ImageBody { asset: key, w, h, m, crop: Rect::new(0.0, 0.0, w, h) })))
    }

    /// Rend un objet en image, à sa place.
    fn raster_node(&mut self, n: &usvg::Node, parent: Affine) -> Option<Node> {
        let b = n.abs_layer_bounding_box()?;
        // `render_node` ne connaît pas les transformations des groupes qui entourent l'objet.
        let c = parent.as_coeffs().map(|v| v as f32);
        let p = usvg::Transform::from_row(c[0], c[1], c[2], c[3], c[4], c[5]);
        self.place(b, |pix, k| {
            let t = usvg::Transform::from_scale(k, k).pre_translate(-b.x(), -b.y()).pre_concat(p).pre_translate(b.x(), b.y());
            resvg::render_node(n, t, pix);
        })
    }

    fn raster(&mut self, root: &usvg::Group) -> Option<Node> {
        let b = root.abs_layer_bounding_box()?;
        let nodes: Vec<&usvg::Node> = root.children().iter().collect();
        let c = affine(root.abs_transform()).as_coeffs().map(|v| v as f32);
        let p = usvg::Transform::from_row(c[0], c[1], c[2], c[3], c[4], c[5]);
        self.place(b, |pix, k| {
            for n in nodes {
                if let Some(nb) = n.abs_layer_bounding_box() {
                    let t = usvg::Transform::from_scale(k, k).pre_translate(-b.x(), -b.y()).pre_concat(p).pre_translate(nb.x(), nb.y());
                    resvg::render_node(n, t, pix);
                }
            }
        })
    }

    fn place(&mut self, b: usvg::NonZeroRect, draw: impl FnOnce(&mut tiny_skia::PixmapMut, f32)) -> Option<Node> {
        let k = (PIXELS / b.width().max(b.height())).min(64.0);
        let (w, h) = ((b.width() * k).ceil().max(1.0) as u32, (b.height() * k).ceil().max(1.0) as u32);
        let mut pix = tiny_skia::Pixmap::new(w, h)?;
        draw(&mut pix.as_mut(), k);
        if pix.pixels().iter().all(|p| p.alpha() == 0) {
            return None;
        }
        let key = self.assets.import(&pix.encode_png().ok()?).ok()?;
        self.flattened = true;
        let m = Affine::translate((b.x() as f64, b.y() as f64)) * Affine::scale(1.0 / k as f64);
        Some(Node::new(tr("Image"), Kind::Image(ImageBody { asset: key, w: w as f64, h: h as f64, m, crop: Rect::new(0.0, 0.0, w as f64, h as f64) })))
    }
}

/// Plusieurs objets deviennent un groupe ; un seul reste tel quel s'il n'est pas estompé.
fn wrap(name: &str, mut kids: Vec<Node>, opacity: f64) -> Option<Node> {
    match kids.len() {
        0 => None,
        1 if opacity >= 1.0 => kids.pop(),
        _ => {
            let mut g = Node::group(name, kids);
            g.opacity = opacity.clamp(0.0, 1.0);
            Some(g)
        }
    }
}

/// La découpe est un rectangle qui contient tout le groupe : elle ne coupe rien.
fn covers(c: &usvg::ClipPath, g: &usvg::Group) -> bool {
    if c.clip_path().is_some() {
        return false;
    }
    let [usvg::Node::Path(p)] = c.root().children() else { return false };
    let r = p.data().bounds();
    // Un rectangle occupe toute son étendue.
    let mut bez = BezPath::new();
    for s in p.data().segments() {
        use usvg::tiny_skia_path::PathSegment::*;
        match s {
            MoveTo(a) => bez.move_to((a.x as f64, a.y as f64)),
            LineTo(a) => bez.line_to((a.x as f64, a.y as f64)),
            Close => bez.close_path(),
            _ => return false,
        }
    }
    let area = r.width() as f64 * r.height() as f64;
    if area <= 0.0 || (bez.area().abs() / area - 1.0).abs() > 1e-3 {
        return false;
    }
    // La découpe vit dans le repère du groupe.
    let m = affine(g.abs_transform()) * affine(c.transform()) * affine(p.abs_transform());
    let k = m.as_coeffs();
    if k[1].abs() > 1e-6 || k[2].abs() > 1e-6 {
        return false;
    }
    let clip = m.transform_rect_bbox(Rect::new(r.left() as f64, r.top() as f64, r.right() as f64, r.bottom() as f64));
    let inner = match g.abs_stroke_bounding_box() {
        Some(b) => Rect::new(b.left() as f64, b.top() as f64, b.right() as f64, b.bottom() as f64),
        None => return true,
    };
    let tol = clip.width().max(clip.height()) * 0.002;
    clip.inflate(tol, tol).union(inner) == clip.inflate(tol, tol)
}

/// Donne aux sous-tracés le sens qui rend le remplissage « pair-impair » avec la règle de l'app.
fn orient(subs: &mut [SubPath]) {
    let bez: Vec<BezPath> = subs
        .iter()
        .map(|s| {
            let mut b = BezPath::new();
            s.to_bez(&mut b);
            b.close_path();
            b
        })
        .collect();
    for i in 0..subs.len() {
        // Un point du contour, un peu à l'écart des sommets communs.
        let Some(seg) = bez[i].segments().next() else { continue };
        let p = seg.eval(0.37);
        let depth = (0..subs.len()).filter(|k| *k != i && bez[*k].contains(p)).count();
        let want = depth.is_multiple_of(2);
        if (bez[i].area() > 0.0) != want {
            let a = &mut subs[i].anchors;
            a.reverse();
            a.iter_mut().for_each(|x| std::mem::swap(&mut x.hin, &mut x.hout));
        }
    }
}

/// Première page d'un PDF, ou d'un fichier Illustrator enregistré avec la compatibilité PDF.
pub fn pdf(data: &[u8], assets: &mut Assets) -> Result<Drawing, String> {
    use hayro_svg::hayro_interpret::InterpreterSettings;
    use hayro_svg::hayro_syntax::Pdf;
    let alone = || tr("Ce fichier Illustrator ne contient pas de PDF : enregistre-le avec « Créer un fichier PDF compatible », ou exporte-le en SVG.").to_string();
    let head = &data[..data.len().min(1024)];
    if !head.windows(5).any(|w| w == b"%PDF-") {
        return Err(if head.starts_with(b"%!PS") { alone() } else { tr("PDF illisible.").into() });
    }
    let owned = Arc::new(data.to_vec());
    let text = catch_unwind(AssertUnwindSafe(|| {
        let pdf = Pdf::new(owned).map_err(|_| tr("PDF illisible ou protégé.").to_string())?;
        let page = pdf.pages().first().ok_or(tr("Ce PDF n'a pas de page."))?;
        if page.page_stream().is_some_and(placeholder) {
            return Err(alone());
        }
        Ok(hayro_svg::convert(page, &hayro_svg::RenderCache::new(), &InterpreterSettings::default(), &hayro_svg::SvgRenderSettings { bg_color: [0; 4] }))
    }))
    .unwrap_or_else(|_| Err(tr("PDF illisible.").into()))?;
    svg(text.as_bytes(), assets)
}

/// Page qu'Illustrator écrit quand la compatibilité PDF est désactivée.
fn placeholder(stream: &[u8]) -> bool {
    let mut text = Vec::new();
    let mut depth = 0;
    for b in stream {
        match b {
            b'(' => depth += 1,
            b')' if depth > 0 => depth -= 1,
            b if depth > 0 && b.is_ascii_alphabetic() => text.push(b.to_ascii_lowercase()),
            _ => {}
        }
    }
    let has = |s: &[u8]| text.windows(s.len()).any(|w| w == s);
    has(b"savedwithoutpdfcontent")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster;
    use crate::scene::Scene;

    fn paths(nodes: &[Node]) -> Vec<(Style, usize)> {
        let mut out = Vec::new();
        for n in nodes {
            n.walk(&mut |n| {
                if let Kind::Path { paths, style } = &n.kind {
                    out.push((style.clone(), paths.len()));
                }
            });
        }
        out
    }
    fn images(nodes: &[Node]) -> usize {
        let mut k = 0;
        nodes.iter().for_each(|n| n.walk(&mut |n| k += matches!(n.kind, Kind::Image(_)) as usize));
        k
    }
    fn doc(body: &str) -> Vec<u8> {
        format!("<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink' viewBox='0 0 100 100'>{body}</svg>").into_bytes()
    }
    fn read(body: &str) -> (Drawing, Assets) {
        let mut a = Assets::default();
        let d = svg(&doc(body), &mut a).unwrap_or_else(|e| panic!("{e} : {body}"));
        (d, a)
    }
    /// Couleur au point (x, y) du dessin d'origine (0 à 100), remis à l'échelle de son étendue.
    fn color(d: &Drawing, a: &Assets, extent: Rect, x: f64, y: f64) -> [u8; 4] {
        let k = SIZE / extent.width().max(extent.height());
        let p = (Point::new(x, y) - extent.center()) * k;
        let mut s = Scene { w: 1.0, h: 1.0, ops: Vec::new() };
        d.nodes.iter().for_each(|n| n.draw(Affine::translate((0.5 - p.x, 0.5 - p.y)), &mut s, a));
        let mut pix = tiny_skia::Pixmap::new(1, 1).unwrap();
        raster::render(&s, a, Affine::IDENTITY, &mut pix);
        let c = pix.pixels()[0].demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    }

    #[test]
    fn formes_modifiables() {
        let (d, a) = read("<g transform='translate(10 10) scale(2)' opacity='0.5'><rect width='20' height='10' fill='#ff0000'/><circle cx='10' cy='30' r='5' fill='none' stroke='#00f' stroke-width='2' stroke-dasharray='3 1'/></g>");
        assert!(!d.flattened && images(&d.nodes) == 0 && a.0.is_empty());
        assert_eq!((d.nodes.len(), d.nodes[0].opacity), (1, 0.5));
        let p = paths(&d.nodes);
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].0.fill, p[0].0.stroke), (Some(Rgba::rgb(255, 0, 0)), None));
        assert_eq!((p[1].0.fill, p[1].0.stroke), (None, Some(Rgba::rgb(0, 0, 255))));
        // L'épaisseur suit les échelles : 2 × 2, puis celle de l'import.
        let b = d.nodes.iter().filter_map(Node::bounds).reduce(|a, b| a.union(b)).unwrap();
        assert!((b.width().max(b.height()) - SIZE).abs() < 1e-6 && b.center().distance(Point::ZERO) < 1e-6);
        let k = SIZE / 70.0;
        assert!((p[1].0.width - 4.0 * k).abs() < 0.01, "{}", p[1].0.width);
        assert!((p[1].0.dash.unwrap()[0] - 6.0 * k).abs() < 0.01);
    }

    #[test]
    fn trous_des_traces() {
        // Anneau en « pair-impair », dessiné dans le même sens.
        let (d, a) = read("<path fill-rule='evenodd' fill='#0a0' d='M0 0H100V100H0Z M25 25H75V75H25Z M40 40H60V60H40Z'/>");
        let e = Rect::new(0.0, 0.0, 100.0, 100.0);
        assert_eq!(paths(&d.nodes)[0].1, 3);
        assert_eq!(color(&d, &a, e, 10.0, 10.0), [0, 170, 0, 255]);
        assert_eq!(color(&d, &a, e, 30.0, 30.0)[3], 0, "le trou");
        assert_eq!(color(&d, &a, e, 50.0, 50.0), [0, 170, 0, 255], "l'îlot");
    }

    #[test]
    fn parties_rendues_en_image() {
        let grad = "<defs><linearGradient id='g'><stop offset='0' stop-color='#f00'/><stop offset='1' stop-color='#00f'/></linearGradient><filter id='b'><feGaussianBlur stdDeviation='2'/></filter><clipPath id='c'><circle cx='50' cy='50' r='20'/></clipPath><clipPath id='page'><rect width='100' height='100'/></clipPath></defs>";
        let (d, a) = read(&format!("{grad}<g transform='translate(20 0)'><rect y='40' width='60' height='20' fill='url(#g)'/></g><rect width='10' height='10' fill='#0f0'/><rect x='90' y='90' width='10' height='10' fill='#0f0'/>"));
        assert!(d.flattened);
        assert_eq!((images(&d.nodes), paths(&d.nodes).len()), (1, 2), "seul le dégradé devient une image");
        let e = Rect::new(0.0, 0.0, 100.0, 100.0);
        let (l, r) = (color(&d, &a, e, 24.0, 50.0), color(&d, &a, e, 76.0, 50.0));
        assert!(l[0] > 200 && l[2] < 60 && r[2] > 200 && r[0] < 60, "à sa place malgré la transformation : {l:?} {r:?}");
        assert_eq!(color(&d, &a, e, 10.0, 50.0)[3], 0);
        assert!(read(&format!("{grad}<rect width='50' height='50' filter='url(#b)'/>")).0.flattened);
        assert!(read(&format!("{grad}<g clip-path='url(#c)'><rect width='100' height='100'/></g>")).0.flattened);
        // Une découpe à la page ne coupe rien.
        let (d, _) = read(&format!("{grad}<g clip-path='url(#page)'><rect x='5' y='5' width='50' height='50'/></g>"));
        assert!(!d.flattened && images(&d.nodes) == 0);
    }

    #[test]
    fn textes_et_fichiers_abimes() {
        let (d, _) = read("<text x='10' y='50' font-size='20' font-family='Inter'>Été</text>");
        assert!(paths(&d.nodes).iter().map(|p| p.1).sum::<usize>() > 3, "le texte devient des tracés");
        let mut a = Assets::default();
        for bad in [&b""[..], b"<svg", b"\xff\xfe", b"<html/>", b"<svg xmlns='http://www.w3.org/2000/svg'/>"] {
            assert!(svg(bad, &mut a).is_err());
        }
        // Un SVG ne lit pas les fichiers de l'ordinateur.
        assert!(svg(&doc("<image width='10' height='10' xlink:href='/System/Library/CoreServices/DefaultDesktop.heic'/>"), &mut a).is_err());
        let many = "<rect width='1' height='1'/>".repeat(MAX_NODES + 10) + "<rect x='50' y='50' width='9' height='9'/>";
        let (d, _) = read(&many);
        assert!(d.flattened && d.nodes.len() == 1, "un dessin énorme devient une image");
    }

    #[test]
    fn pdf_et_illustrator() {
        // Un PDF écrit par StoryCraft : ses tracés restent des tracés.
        let mut s = Scene { w: 200.0, h: 100.0, ops: Vec::new() };
        s.fill(Rect::new(20.0, 20.0, 80.0, 80.0).to_path(0.1), Rgba::rgb(255, 0, 0));
        s.line(100.0, 20.0, 180.0, 80.0, 4.0, Rgba::rgb(0, 0, 255));
        s.text(20.0, 95.0, 12.0, crate::fonts::FontId::Regular, Rgba::INK, "Été");
        let data = crate::pdf::write("T", crate::Lang::FR, &[s], &Assets::default()).unwrap();
        let mut a = Assets::default();
        let d = pdf(&data, &mut a).unwrap();
        let p = paths(&d.nodes);
        assert!(p.iter().any(|x| x.0.fill == Some(Rgba::rgb(255, 0, 0))), "{p:?}");
        assert!(p.iter().any(|x| x.0.stroke == Some(Rgba::rgb(0, 0, 255))), "{p:?}");
        assert!(p.len() > 3 && !d.flattened, "{} {}", p.len(), d.flattened);
        for bad in [&b"%PDF-1.4 rien"[..], b"bonjour", b""] {
            assert!(pdf(bad, &mut a).is_err());
        }
        assert!(pdf(b"%!PS-Adobe-3.0\n%%Creator: Adobe Illustrator", &mut a).unwrap_err().contains("Illustrator"));
        assert!(placeholder(b"BT [(This is an Adobe) -20 (\xc2\xae Illustrator File that was )] TJ (saved without PDF Content.) Tj ET"));
        assert!(!placeholder(b"BT (Bonjour) Tj ET"));
    }
}
