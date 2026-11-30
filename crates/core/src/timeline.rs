//! Timeline pour DaVinci Resolve : une image par plan, à sa durée, en FCPXML ou en EDL.

use crate::assets::Assets;
use crate::export::{self, ImageKind};
use crate::model::*;
use crate::store::write_atomic;
use crate::{raster, tr};
use kurbo::Affine;
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// Cadence, en images par seconde : `num / den`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate {
    pub num: u64,
    pub den: u64,
}

const fn rate(num: u64, den: u64) -> Rate {
    Rate { num, den }
}

pub const RATES: [Rate; 8] =
    [rate(24000, 1001), rate(24, 1), rate(25, 1), rate(30000, 1001), rate(30, 1), rate(50, 1), rate(60000, 1001), rate(60, 1)];

impl Rate {
    pub const DEFAULT: Rate = rate(25, 1);
    pub fn value(self) -> f64 {
        self.num as f64 / self.den as f64
    }
    /// « 23,976 », « 25 ».
    pub fn label(self, lang: crate::Lang) -> String {
        trim_number(self.value(), 3, lang)
    }
    /// Cadence la plus proche parmi celles connues.
    pub fn parse(v: f64) -> Option<Rate> {
        RATES.into_iter().find(|r| (r.value() - v).abs() < 0.006)
    }
    pub fn frames(self, seconds: f64) -> u64 {
        (seconds.max(0.0) * self.value()).round() as u64
    }
    /// Images par seconde du code temporel (30 pour 29,97, sans saut d'image).
    fn nominal(self) -> u64 {
        self.num.div_ceil(self.den)
    }
    fn timecode(self, frames: u64) -> String {
        let n = self.nominal();
        let s = frames / n;
        format!("{:02}:{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60, frames % n)
    }
    /// Durée exacte, en fraction de seconde.
    fn time(self, frames: u64) -> String {
        if frames == 0 { "0s".into() } else { format!("{}/{}s", frames * self.den, self.num) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fcpxml,
    Edl,
}

impl Kind {
    pub fn ext(self) -> &'static str {
        match self {
            Kind::Fcpxml => "fcpxml",
            Kind::Edl => "edl",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub kind: Kind,
    pub rate: Rate,
    /// Durée donnée aux plans qui n'en ont pas, en secondes.
    pub fallback: f64,
    /// Largeur des images et de la timeline, en pixels.
    pub width: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// Rang du plan dans le projet.
    pub shot: usize,
    pub name: String,
    pub file: String,
    /// En images.
    pub start: u64,
    pub len: u64,
    /// Séquence que ce plan ouvre.
    pub marker: Option<String>,
    pub note: String,
}

/// Plans sans durée lisible.
pub fn missing_durations(p: &Project) -> usize {
    p.shots.iter().filter(|s| parse_duration(&s.duree).is_none_or(|d| d <= 0.0)).count()
}

/// Un plan après l'autre. Les arrondis ne s'accumulent pas : chaque début se calcule depuis zéro.
pub fn clips(p: &Project, stem: &str, o: &Options) -> Vec<Clip> {
    let (mut t, mut at) = (0.0, 0);
    let mut out = Vec::new();
    for (i, s) in p.shots.iter().enumerate() {
        t += parse_duration(&s.duree).filter(|d| *d > 0.0).unwrap_or(o.fallback);
        let end = o.rate.frames(t).max(at + 1);
        let marker = if p.opens_sequence(i) { p.sequence_rank(i).map(|r| p.sequence_title(r, p.lang)) } else { None };
        let note = p.setup.fields.iter().map(|f| s.value(&f.id).trim()).find(|v| !v.is_empty()).unwrap_or_default().replace(char::is_control, " ");
        out.push(Clip {
            shot: i,
            name: p.lang.fill("Plan {n}", &[("n", &p.shot_number(i))]),
            file: export::shot_file(stem, p, i, ImageKind::Png),
            start: at,
            len: end - at,
            marker,
            note,
        });
        at = end;
    }
    out
}

/// Dimensions de la timeline, paires.
pub fn size(p: &Project, o: &Options) -> (u32, u32) {
    let v = p.setup.ratio.value();
    let even = |x: f64| ((x / 2.0).round() as u32).max(16) * 2;
    let w = (o.width as f64).min(export::MAX_PX).min(export::MAX_PX * v);
    (even(w), even(w / v))
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace(char::is_control, " ")
}

/// Adresse d'un fichier.
fn url(p: &Path) -> String {
    let mut out = String::from("file://");
    let path = p.to_string_lossy().replace('\\', "/");
    if !path.starts_with('/') {
        out.push('/');
    }
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~/:".contains(&b) {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn title(p: &Project) -> &str {
    if p.title.trim().is_empty() { "Storyboard" } else { p.title.trim() }
}

/// `dir` : dossier des images, en chemin absolu.
pub fn fcpxml(p: &Project, clips: &[Clip], o: &Options, dir: &Path) -> String {
    let (w, h) = size(p, o);
    let r = o.rate;
    let total: u64 = clips.iter().map(|c| c.len).sum();
    let name = xml(title(p));
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE fcpxml>\n<fcpxml version=\"1.8\">\n  <resources>\n");
    let _ = writeln!(s, "    <format id=\"r1\" name=\"Timeline {w}x{h}\" frameDuration=\"{}\" width=\"{w}\" height=\"{h}\"/>", r.time(1));
    let _ = writeln!(s, "    <format id=\"r2\" name=\"FFVideoFormatRateUndefined\" width=\"{w}\" height=\"{h}\"/>");
    for (i, c) in clips.iter().enumerate() {
        let _ = writeln!(
            s,
            "    <asset id=\"a{}\" name=\"{}\" src=\"{}\" start=\"0s\" duration=\"0s\" hasVideo=\"1\" format=\"r2\"/>",
            i + 1,
            xml(&c.file),
            url(&dir.join(&c.file))
        );
    }
    let _ = writeln!(s, "  </resources>\n  <library>\n    <event name=\"{name}\">\n      <project name=\"{name}\">");
    let _ = writeln!(s, "        <sequence format=\"r1\" duration=\"{}\" tcStart=\"0s\" tcFormat=\"NDF\">\n          <spine>", r.time(total));
    for (i, c) in clips.iter().enumerate() {
        let _ = writeln!(
            s,
            "            <video ref=\"a{}\" name=\"{}\" offset=\"{}\" start=\"0s\" duration=\"{}\">",
            i + 1,
            xml(&c.name),
            r.time(c.start),
            r.time(c.len)
        );
        if !c.note.is_empty() {
            let _ = writeln!(s, "              <note>{}</note>", xml(&c.note));
        }
        if let Some(m) = &c.marker {
            let _ = writeln!(s, "              <marker start=\"0s\" duration=\"{}\" value=\"{}\"/>", r.time(1), xml(m));
        }
        s.push_str("            </video>\n");
    }
    s.push_str("          </spine>\n        </sequence>\n      </project>\n    </event>\n  </library>\n</fcpxml>\n");
    s
}

pub fn edl(p: &Project, clips: &[Clip], o: &Options) -> String {
    let r = o.rate;
    let zero = r.nominal() * 3600;
    let line = |t: &str| t.replace(char::is_control, " ");
    let mut s = format!("TITLE: {}\r\nFCM: NON-DROP FRAME\r\n\r\n", line(title(p)));
    for (i, c) in clips.iter().enumerate() {
        let (a, b) = (zero + c.start, zero + c.start + c.len);
        let _ = write!(
            s,
            "{:03}  AX       V     C        {} {} {} {}\r\n* FROM CLIP NAME: {}\r\n",
            i + 1,
            r.timecode(0),
            r.timecode(c.len),
            r.timecode(a),
            r.timecode(b),
            c.file
        );
        if let Some(m) = &c.marker {
            let _ = write!(s, "* LOC: {} BLUE    {}\r\n", r.timecode(a), line(m));
        }
        s.push_str("\r\n");
    }
    s
}

/// Dossier des images d'une timeline.
pub fn image_dir(path: &Path) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!("{stem} - images"))
}

fn stem(path: &Path) -> String {
    path.file_stem().map_or("storyboard".into(), |s| s.to_string_lossy().into_owned())
}

/// Fichiers que l'export écrit.
pub fn files(p: &Project, path: &Path, o: &Options) -> Vec<PathBuf> {
    let dir = image_dir(path);
    let images = clips(p, &stem(path), o).into_iter().map(|c| dir.join(c.file));
    std::iter::once(path.to_path_buf()).chain(images).collect()
}

/// Écrit la timeline et ses images ; renvoie le nombre de plans.
pub fn export(p: &Project, assets: &Assets, path: &Path, o: &Options) -> Result<usize, String> {
    let dir = image_dir(path);
    let dir = std::path::absolute(&dir).unwrap_or(dir);
    let list = clips(p, &stem(path), o);
    let (w, h) = size(p, o);
    for c in &list {
        let scene = export::shot_scene(p, assets, c.shot);
        let mut pix = tiny_skia::Pixmap::new(w, h).ok_or_else(|| tr("Rendu impossible.").to_string())?;
        raster::render(&scene, assets, Affine::scale_non_uniform(w as f64 / scene.w, h as f64 / scene.h), &mut pix);
        write_atomic(&dir.join(&c.file), &pix.encode_png().map_err(|e| e.to_string())?)?;
    }
    let text = match o.kind {
        Kind::Fcpxml => fcpxml(p, &list, o, &dir),
        Kind::Edl => edl(p, &list, o),
    };
    write_atomic(path, text.as_bytes())?;
    Ok(list.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> Project {
        let mut p = Project::create(Setup::default(), crate::Lang::FR, 4);
        p.title = "Rue & « Nuit »".into();
        for (s, d) in p.shots.iter_mut().zip(["2", "1,5 s", "", "0,01"]) {
            s.duree = d.into();
        }
        p.shots[0].set_value("action", "Elle <entre>".into());
        let ids: Vec<u64> = p.shots.iter().map(|s| s.id).collect();
        p.make_sequence(&ids[0..2], "Cuisine");
        p.make_sequence(&ids[2..3], "");
        p
    }
    const O: Options = Options { kind: Kind::Fcpxml, rate: Rate::DEFAULT, fallback: 3.0, width: 1920 };

    #[test]
    fn durees_et_marqueurs() {
        let p = project();
        assert_eq!(missing_durations(&p), 1);
        let c = clips(&p, "Film", &O);
        // 1,5 s à 25 i/s : 37,5 images ; le début se calcule depuis zéro, pas d'un cumul d'arrondis.
        assert_eq!(c.iter().map(|c| (c.start, c.len)).collect::<Vec<_>>(), [(0, 50), (50, 38), (88, 75), (163, 1)]);
        assert_eq!(c.iter().map(|c| c.marker.as_deref()).collect::<Vec<_>>(), [Some("Séquence 1 : Cuisine"), None, Some("Séquence 2"), None]);
        assert_eq!((c[0].name.as_str(), c[0].file.as_str(), c[0].note.as_str()), ("Plan 1A", "Film-01-1A.png", "Elle <entre>"));
    }

    #[test]
    fn cadences() {
        let r = Rate::parse(29.97).unwrap();
        assert_eq!((r.num, r.nominal(), r.frames(10.0)), (30000, 30, 300));
        assert_eq!(r.time(300), "300300/30000s");
        assert_eq!(Rate::parse(23.98), Some(RATES[0]));
        assert_eq!(Rate::parse(12.0), None);
        assert_eq!(Rate::DEFAULT.timecode(25 * 3661 + 7), "01:01:01:07");
        assert_eq!(RATES.map(|r| r.label(crate::Lang::FR)).join(" "), "23,976 24 25 29,97 30 50 59,94 60");
    }

    #[test]
    fn formats() {
        let p = project();
        let c = clips(&p, "Film", &O);
        let x = fcpxml(&p, &c, &O, Path::new("/tmp/Été 1"));
        for t in [
            "src=\"file:///tmp/%C3%89t%C3%A9%201/Film-01-1A.png\"",
            "frameDuration=\"1/25s\" width=\"1920\" height=\"1080\"",
            "<video ref=\"a2\" name=\"Plan 1B\" offset=\"50/25s\" start=\"0s\" duration=\"38/25s\">",
            "<marker start=\"0s\" duration=\"1/25s\" value=\"Séquence 1 : Cuisine\"/>",
            "<note>Elle &lt;entre&gt;</note>",
            "project name=\"Rue &amp; « Nuit »\"",
            "duration=\"164/25s\" tcStart",
        ] {
            assert!(x.contains(t), "{t}\n{x}");
        }
        let e = edl(&p, &c, &O);
        assert!(e.contains("002  AX       V     C        00:00:00:00 00:00:01:13 01:00:02:00 01:00:03:13\r\n* FROM CLIP NAME: Film-02-1B.png"), "{e}");
        assert!(e.contains("* LOC: 01:00:00:00 BLUE    Séquence 1 : Cuisine"), "{e}");
        let mut v = p.clone();
        v.set_ratio(Ratio { w: 2.39, h: 1.0 });
        assert_eq!(size(&v, &O), (1920, 804));
    }

    #[test]
    fn fichiers_ecrits() {
        let dir = std::env::temp_dir().join(format!("storycraft-timeline-{}", std::process::id()));
        let path = dir.join("Film.fcpxml");
        let p = project();
        assert_eq!(export(&p, &Assets::default(), &path, &Options { width: 320, ..O }).unwrap(), 4);
        let list = files(&p, &path, &O);
        assert_eq!(list.len(), 5);
        assert!(list.iter().all(|f| f.exists()), "{list:?}");
        let img = image::open(&list[1]).unwrap();
        assert_eq!((img.width(), img.height()), (320, 180));
        let _ = std::fs::remove_dir_all(dir);
    }
}
