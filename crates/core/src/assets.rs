//! Images importées. Elles vivent hors du projet : l'historique ne les duplique pas.

use std::collections::{BTreeMap, hash_map::DefaultHasher};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};

use crate::past::Past;
use image::metadata::Cicp;
use image::{ConvertColorOptions, DynamicImage, ImageDecoder, ImageFormat, ImageReader};

const MAX_SIDE: u32 = 4096;

pub struct Asset {
    /// Octets PNG ou JPEG, toujours en RVB ou RVBA 8 bits et sans rotation EXIF.
    pub bytes: Vec<u8>,
    pub jpeg: bool,
    pub w: u32,
    pub h: u32,
    mips: OnceLock<Vec<tiny_skia::Pixmap>>,
}

impl Asset {
    pub fn ext(&self) -> &'static str {
        if self.jpeg { "jpg" } else { "png" }
    }

    /// Image décodée et ses réductions successives (moitié, quart…), pour un aperçu net.
    pub fn mips(&self) -> &[tiny_skia::Pixmap] {
        self.mips.get_or_init(|| {
            let Ok(img) = image::load_from_memory(&self.bytes) else { return Vec::new() };
            let mut out = Vec::new();
            let mut cur = img.to_rgba8();
            loop {
                if let Some(p) = to_pixmap(&cur) {
                    out.push(p);
                }
                let (w, h) = cur.dimensions();
                if w.min(h) < 64 {
                    break;
                }
                cur = image::imageops::resize(&cur, w / 2, h / 2, image::imageops::FilterType::Triangle);
            }
            out
        })
    }
}

fn to_pixmap(img: &image::RgbaImage) -> Option<tiny_skia::Pixmap> {
    let mut p = tiny_skia::Pixmap::new(img.width(), img.height())?;
    for (dst, src) in p.pixels_mut().iter_mut().zip(img.pixels()) {
        *dst = tiny_skia::ColorU8::from_rgba(src[0], src[1], src[2], src[3]).premultiply();
    }
    Some(p)
}

/// Ce qui accompagne un projet dans son fichier, hors de l'annulation : ses images et son passé.
#[derive(Clone, Default)]
pub struct Assets(pub BTreeMap<String, Arc<Asset>>, pub Past);

impl Assets {
    pub fn get(&self, key: &str) -> Option<&Arc<Asset>> {
        self.0.get(key)
    }

    /// Les images citées, partagées avec l'original.
    pub fn subset(&self, keys: &[String]) -> Assets {
        Assets(keys.iter().filter_map(|k| Some((k.clone(), self.0.get(k)?.clone()))).collect(), Past::default())
    }

    /// Importe une image (PNG, JPEG, WebP, GIF, BMP, TIFF) et renvoie sa clé.
    pub fn import(&mut self, data: &[u8]) -> Result<String, String> {
        let err = |e: &dyn std::fmt::Display| crate::tf!("Image illisible : {e}", e = e);
        let reader = ImageReader::new(std::io::Cursor::new(data)).with_guessed_format().map_err(|e| err(&e))?;
        let format = reader.format();
        let mut dec = reader.into_decoder().map_err(|e| err(&e))?;
        let orient = dec.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
        let icc = dec.icc_profile().unwrap_or_default().unwrap_or_default();
        let named = |n: &str| {
            let wide: Vec<u8> = n.bytes().flat_map(|b| [0, b]).collect();
            icc.windows(n.len()).any(|w| w == n.as_bytes()) || icc.windows(wide.len()).any(|w| w == wide)
        };
        // L'aperçu ne gère pas les profils : l'image est ramenée en sRVB pour que l'export soit identique.
        let srgb = icc.is_empty() || named("sRGB");
        let p3 = !srgb && named("Display P3");
        let rgb8 = dec.original_color_type() == image::ExtendedColorType::Rgb8;
        let mut img = DynamicImage::from_decoder(dec).map_err(|e| err(&e))?;
        let keep = orient == image::metadata::Orientation::NoTransforms
            && img.width().max(img.height()) <= MAX_SIDE
            && rgb8
            && srgb
            && img.color() == image::ColorType::Rgb8
            && matches!(format, Some(ImageFormat::Jpeg | ImageFormat::Png));
        if p3 && img.set_color_space(Cicp::DISPLAY_P3).is_ok() {
            let _ = img.apply_color_space(Cicp::SRGB, ConvertColorOptions::default());
        }
        img.apply_orientation(orient);
        if img.width().max(img.height()) > MAX_SIDE {
            img = img.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Lanczos3);
        }
        let (bytes, jpeg) = if keep {
            (data.to_vec(), format == Some(ImageFormat::Jpeg))
        } else {
            let mut out = std::io::Cursor::new(Vec::new());
            let alpha = img.color().has_alpha();
            if alpha || format == Some(ImageFormat::Png) {
                DynamicImage::ImageRgba8(img.to_rgba8()).write_to(&mut out, ImageFormat::Png).map_err(|e| err(&e))?;
                (out.into_inner(), false)
            } else {
                let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92);
                img.to_rgb8().write_with_encoder(enc).map_err(|e| err(&e))?;
                (out.into_inner(), true)
            }
        };
        Ok(self.insert(bytes, jpeg, img.width(), img.height()))
    }

    fn insert(&mut self, bytes: Vec<u8>, jpeg: bool, w: u32, h: u32) -> String {
        let mut hash = DefaultHasher::new();
        bytes.hash(&mut hash);
        let key = format!("{:016x}-{}", hash.finish(), bytes.len());
        self.0.entry(key.clone()).or_insert_with(|| Arc::new(Asset { bytes, jpeg, w, h, mips: OnceLock::new() }));
        key
    }

    /// Recharge une image déjà normalisée, sous sa clé d'origine.
    pub fn restore(&mut self, key: &str, bytes: Vec<u8>) -> Result<(), String> {
        let reader = ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().map_err(|e| e.to_string())?;
        let jpeg = reader.format() == Some(ImageFormat::Jpeg);
        let (w, h) = reader.into_dimensions().map_err(|e| e.to_string())?;
        self.0.insert(key.into(), Arc::new(Asset { bytes, jpeg, w, h, mips: OnceLock::new() }));
        Ok(())
    }
}
