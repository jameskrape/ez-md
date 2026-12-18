//! Window capture for design review and README images: with `EZ_MD_CAPTURE` set
//! to a `.png` path, the app screenshots its own window once the document has
//! settled, writes the PNG and closes. Theme, mode and size come from the
//! settings in the config dir, so point `APPDATA` at a prepared folder.
//! A release `--render` (R-T1d) takes the same path through `Capture::to`.

use eframe::egui::{self, ViewportCommand};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// How a capture ended: the image size in pixels, or why there is none.
pub type Done = Arc<Mutex<Option<Result<[u32; 2], String>>>>;

/// Frames to wait before the shot, so fonts, layout and images have settled.
const SETTLE_FRAMES: u32 = 12;
/// Frames to wait for the screenshot before closing without one.
const GIVE_UP_FRAMES: u32 = 600;

pub struct Capture {
    path: PathBuf,
    frames: u32,
    requested: bool,
    done: Done,
}

/// The capture path if it names a PNG: anything else is refused so a stray
/// variable cannot overwrite another kind of file.
pub fn target(path: std::ffi::OsString) -> Option<PathBuf> {
    let path = PathBuf::from(path);
    let png = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"));
    png.then_some(path)
}

impl Capture {
    /// Shoots to `path` and reports in `done`.
    pub fn to(path: PathBuf, done: Done) -> Capture {
        Capture {
            path,
            frames: 0,
            requested: false,
            done,
        }
    }

    #[cfg(debug_assertions)]
    pub fn from_env() -> Option<Capture> {
        let path = std::env::var_os("EZ_MD_CAPTURE")?;
        let Some(path) = target(path) else {
            eprintln!("ez-md: EZ_MD_CAPTURE must name a .png file");
            return None;
        };
        Some(Capture::to(path, Done::default()))
    }

    /// Call once per frame.
    pub fn frame(&mut self, ctx: &egui::Context) {
        self.frames += 1;
        ctx.request_repaint();
        if self.requested {
            // The screenshot never arrived: give up rather than run forever.
            if self.frames > SETTLE_FRAMES + GIVE_UP_FRAMES {
                let why = format!("no screenshot after {GIVE_UP_FRAMES} frames");
                eprintln!("ez-md: {why}");
                set(&self.done, Err(why));
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            return;
        }
        if self.frames < SETTLE_FRAMES {
            return;
        }
        self.requested = true;
        let (path, ctx2, done) = (self.path.clone(), ctx.clone(), self.done.clone());
        ctx.request_screenshot(move |img| {
            let [w, h] = img.resolution();
            let saved = image::RgbaImage::from_raw(w as u32, h as u32, img.as_raw().to_vec())
                .map(|png| png.save(&path));
            match saved {
                Some(Ok(())) => set(&done, Ok([w as u32, h as u32])),
                _ => {
                    let why = format!("could not write {}", path.display());
                    eprintln!("ez-md: {why}");
                    set(&done, Err(why));
                }
            }
            ctx2.send_viewport_cmd(ViewportCommand::Close);
            ctx2.request_repaint();
        });
    }
}

/// Records the first outcome only.
fn set(done: &Done, r: Result<[u32; 2], String>) {
    if let Ok(mut d) = done.lock() {
        d.get_or_insert(r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn giving_up_reports_a_reason() {
        let ctx = egui::Context::default();
        let done = Done::default();
        let mut c = Capture::to(PathBuf::from("never.png"), done.clone());
        // A headless context never answers a screenshot request.
        for _ in 0..613 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| c.frame(ui.ctx()));
            out.textures_delta.clear();
        }
        let got = done.lock().unwrap().clone();
        assert_eq!(got, Some(Err("no screenshot after 600 frames".into())));
    }

    #[test]
    fn only_png_targets_are_accepted() {
        assert_eq!(target("out/a.png".into()), Some(PathBuf::from("out/a.png")));
        assert_eq!(target("A.PNG".into()), Some(PathBuf::from("A.PNG")));
        assert_eq!(target("photo.jpg".into()), None);
        assert_eq!(target("notes.md".into()), None);
        assert_eq!(target("".into()), None);
    }
}
