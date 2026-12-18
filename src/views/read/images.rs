//! Local images for Read mode (R-B2 as amended by review 03 B2): layout uses
//! the size in the file's header; pixels are decoded only when the image is on
//! screen, downscaled to the size it is shown at, and the textures a document
//! holds are capped in total, dropping the least recently drawn.

use eframe::egui::{self, TextureHandle};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Largest image file decoded.
pub const MAX_BYTES: u64 = 32 * 1024 * 1024;
/// Largest source image: side in pixels and decoder memory in bytes.
pub const MAX_SIDE: u32 = 8192;
const MAX_ALLOC: u64 = 256 * 1024 * 1024;
/// Texture memory one document may hold.
pub const BUDGET: usize = 64 * 1024 * 1024;

/// A regular file within the size cap, opened with the decoder limits set.
fn reader(
    path: &Path,
    max_bytes: u64,
) -> Option<image::ImageReader<std::io::BufReader<std::fs::File>>> {
    // Devices, FIFOs and folders are refused before anything reads them (S3).
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > max_bytes {
        return None;
    }
    let mut reader = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_ALLOC);
    reader.limits(limits);
    Some(reader)
}

/// Width and height from the header only; `None` for anything that will not
/// decode as a PNG or JPEG within the limits.
pub fn probe(path: &Path) -> Option<[u32; 2]> {
    let [w, h] = reader(path, MAX_BYTES)?
        .into_dimensions()
        .ok()
        .map(|(w, h)| [w, h])?;
    (w > 0 && h > 0 && w <= MAX_SIDE && h <= MAX_SIDE).then_some([w, h])
}

/// Decodes and, when larger, downscales to fit within `max` pixels, keeping
/// the aspect ratio.
pub fn decode(path: &Path, max: [u32; 2]) -> Option<image::RgbaImage> {
    let img = reader(path, MAX_BYTES)?.decode().ok()?;
    let img = if img.width() > max[0] || img.height() > max[1] {
        img.thumbnail(max[0].max(1), max[1].max(1))
    } else {
        img
    };
    Some(img.into_rgba8())
}

/// Display size in points: the natural size (one pixel per point), shrunk to
/// `max_w`.
pub fn fit(dims: [u32; 2], max_w: f32) -> egui::Vec2 {
    let natural = egui::vec2(dims[0] as f32, dims[1] as f32);
    natural * (max_w.max(1.0) / natural.x).min(1.0)
}

struct Entry {
    /// From the header; `None` shows the alt text.
    dims: Option<[u32; 2]>,
    tex: Option<TextureHandle>,
    /// Frame this entry was last drawn in.
    used: u64,
}

impl Entry {
    fn bytes(&self) -> usize {
        self.tex.as_ref().map_or(0, |t| {
            let [w, h] = t.resolution();
            w * h * 4
        })
    }
}

/// One document's images.
#[derive(Default)]
pub struct Images {
    entries: HashMap<PathBuf, Entry>,
    frame: u64,
}

impl Images {
    pub fn begin_frame(&mut self) {
        self.frame += 1;
    }

    /// Header size, probed once per path.
    pub fn dims(&mut self, path: &Path) -> Option<[u32; 2]> {
        let frame = self.frame;
        self.entries
            .entry(path.to_path_buf())
            .or_insert_with(|| Entry {
                dims: probe(path),
                tex: None,
                used: frame,
            })
            .dims
    }

    /// The texture for an image on screen at `px` pixels, decoding it now if
    /// needed. A decode failure turns the entry into alt text.
    pub fn texture(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        px: [u32; 2],
    ) -> Option<TextureHandle> {
        let frame = self.frame;
        let e = self.entries.get_mut(path)?;
        e.used = frame;
        if e.tex.is_none() && e.dims.is_some() {
            let side = ctx.input(|i| i.max_texture_side) as u32;
            let max = [px[0].min(side), px[1].min(side)];
            match decode(path, max) {
                Some(img) => {
                    let size = [img.width() as usize, img.height() as usize];
                    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
                    let name = path.to_string_lossy();
                    e.tex = Some(ctx.load_texture(name, color, egui::TextureOptions::LINEAR));
                }
                None => e.dims = None,
            }
            let tex = e.tex.clone();
            self.evict(BUDGET);
            return tex;
        }
        e.tex.clone()
    }

    /// Bytes of texture held.
    pub fn bytes(&self) -> usize {
        self.entries.values().map(Entry::bytes).sum()
    }

    /// Drops the least recently drawn textures until within `budget`, never one
    /// drawn this frame (they are on screen).
    fn evict(&mut self, budget: usize) {
        let mut total = self.bytes();
        while total > budget {
            let frame = self.frame;
            let Some(e) = self
                .entries
                .values_mut()
                .filter(|e| e.tex.is_some() && e.used < frame)
                .min_by_key(|e| e.used)
            else {
                return;
            };
            total -= e.bytes();
            e.tex = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_reads_png_and_refuses_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("a.png");
        image::RgbaImage::new(30, 20).save(&png).unwrap();
        assert_eq!(probe(&png), Some([30, 20]));
        // Over the file size cap.
        assert!(reader(&png, 10).is_none());
        let txt = dir.path().join("b.png");
        std::fs::write(&txt, "not an image").unwrap();
        assert_eq!(probe(&txt), None);
        assert_eq!(probe(&dir.path().join("gone.png")), None);
        // A folder is not a file (S3).
        assert_eq!(probe(dir.path()), None);
        let wide = dir.path().join("wide.png");
        image::RgbaImage::new(MAX_SIDE + 1, 1).save(&wide).unwrap();
        assert_eq!(probe(&wide), None);
    }

    #[test]
    fn decode_downscales_keeping_the_aspect() {
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("a.png");
        image::RgbaImage::new(400, 200).save(&png).unwrap();
        let img = decode(&png, [100, 100]).unwrap();
        assert_eq!((img.width(), img.height()), (100, 50));
        let img = decode(&png, [1000, 1000]).unwrap();
        assert_eq!((img.width(), img.height()), (400, 200));
    }

    #[test]
    fn fit_shrinks_to_the_column_only() {
        assert_eq!(fit([400, 200], 100.0), egui::vec2(100.0, 50.0));
        assert_eq!(fit([40, 20], 100.0), egui::vec2(40.0, 20.0));
    }

    #[test]
    fn eviction_drops_least_recently_drawn_and_keeps_this_frame() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut imgs = Images::default();
        let mut paths = Vec::new();
        for i in 0..3 {
            let p = dir.path().join(format!("{i}.png"));
            image::RgbaImage::new(10, 10).save(&p).unwrap();
            imgs.begin_frame();
            imgs.dims(&p);
            assert!(imgs.texture(&ctx, &p, [10, 10]).is_some());
            paths.push(p);
        }
        assert_eq!(imgs.bytes(), 3 * 400);
        // Budget for two: the oldest (drawn in frame 1) goes.
        imgs.evict(800);
        assert!(imgs.entries[&paths[0]].tex.is_none());
        assert!(imgs.entries[&paths[2]].tex.is_some());
        // Everything left was drawn before this frame except the newest.
        imgs.evict(0);
        assert!(imgs.entries[&paths[2]].tex.is_some(), "drawn this frame");
        assert_eq!(imgs.bytes(), 400);
    }
}
