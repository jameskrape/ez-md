//! A picture of a page for agents that read images (R-T1d): `ez-md --render
//! <out.png> <candidate> [file.md]` draws the Read view's first screen in a
//! theme or profile candidate (the `--compare` shape) in an off-screen
//! window, writes the PNG and `<out.png>.json` beside it, and exits. It never
//! hands off to a running window and writes nothing in the config or state
//! dir.

use crate::capture::{Capture, Done};
use crate::compare::{self, Candidate};
use crate::config::themes::{self, Library};
use crate::config::{profiles, runtime};
use crate::doc::{Document, Mode};
use crate::fonts::{self, Available};
use crate::settings::Settings;
use crate::theme::Palette;
use crate::toast::Toast;
use crate::views::Env;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The page drawn when no document is given.
const WELCOME: &str = include_str!("../samples/welcome.md");
/// How long to wait for a first picture before giving up.
const WATCHDOG_SECONDS: u64 = 60;
/// How long a run that has its picture waits for its window to close.
const GRACE_SECONDS: u64 = 5;

/// A parsed `--render` command line.
#[derive(Debug, PartialEq)]
pub struct Args {
    pub out: PathBuf,
    /// A theme file, a theme name or a profile file, as given.
    pub candidate: String,
    pub document: Option<PathBuf>,
}

/// A command line that is a render but cannot run: the `.png` it names, when
/// it names one (so the reasons can go beside it), and why.
pub type Refused = (Option<PathBuf>, Vec<String>);

/// Reads `--render <out.png> <candidate> [file.md]`. `None` when the command
/// line is not a render.
pub fn parse(args: &[String]) -> Option<Result<Args, Refused>> {
    let (first, rest) = args.split_first()?;
    if first != "--render" {
        return None;
    }
    let out = rest.first().and_then(|o| crate::capture::target(o.into()));
    let (candidate, document) = match rest {
        [_, c] => (c, None),
        [_, c, d] => (c, Some(PathBuf::from(d))),
        _ => {
            let usage = "usage: ez-md --render <out.png> <candidate> [file.md]";
            return Some(Err((out, vec![usage.into()])));
        }
    };
    Some(match out {
        Some(out) => Ok(Args {
            out,
            candidate: candidate.clone(),
            document,
        }),
        None => Err((
            None,
            vec!["--render writes a .png file: the first argument must end in .png".into()],
        )),
    })
}

/// Everything a render needs, read without writing anything.
pub struct Job {
    pub candidate: Candidate,
    pub doc: Document,
    /// The window size, the person's `startup` size.
    pub size: [f32; 2],
    /// The palette when the OS is dark, for a candidate whose theme is the
    /// person's "System" (`candidate.palette` is the light one); the window
    /// picks once it can ask the OS.
    pub dark: Option<Palette>,
}

/// Reads the person's settings and themes from `config`, lays the candidate
/// over them and loads the document. Any notice is a reason: nothing is
/// corrected, renamed or written (`Runtime` is not used, since it writes the
/// notices file and moves a corrupt `settings.json` aside).
pub fn prepare(config: Option<&Path>, args: &Args) -> Result<Job, Vec<String>> {
    let mut n = Vec::new();
    let base = match config.map(|d| d.join("settings.json")) {
        None => Settings::default(),
        Some(p) => match std::fs::read(&p) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Settings::default(),
            Err(e) => return Err(vec![format!("settings.json: {e}")]),
            Ok(b) => {
                let json = b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b);
                if !matches!(
                    serde_json::from_slice(json),
                    Ok(serde_json::Value::Object(_))
                ) {
                    return Err(vec!["settings.json: not a JSON object".into()]);
                }
                Settings::load_noting(&p, &mut n)
            }
        },
    };
    let current = profiles::effective(&base, &mut n);
    let lib = config.map_or_else(Library::default, |d| Library::load(&themes::dir(d), &mut n));
    // "System" resolved as the app does before the OS answers; `dark` below
    // holds the other answer.
    let palette_in = |s: &Settings, n: &mut Vec<String>, os: &str| {
        let mut s = s.clone();
        if runtime::is_system(&s.theme) {
            s.theme = os.into();
        }
        lib.palette(&s, n)
    };
    let palette_of = |s: &Settings, n: &mut Vec<String>| palette_in(s, n, "Light");
    palette_of(&current, &mut n);
    if !n.is_empty() {
        return Err(n);
    }
    let sources = compare::absolute(std::slice::from_ref(&args.candidate));
    let mut avail = Available::scan();
    let candidate = compare::resolve(&lib, &current, &palette_of, &mut avail, &sources)?.remove(0);
    let dark = (candidate.is_profile() && runtime::is_system(&candidate.settings.theme))
        .then(|| palette_in(&candidate.settings, &mut Vec::new(), "Dark"));
    let doc = match &args.document {
        None => {
            let mut d = Document::new_untitled(Mode::Read);
            d.text = WELCOME.to_owned();
            d
        }
        Some(p) => {
            // The person's own limit, so the page refused here is the one the app refuses.
            crate::doc::set_max_file(u64::from(current.files.max_file_mb) * 1024 * 1024);
            Document::load(p, Mode::Read).map_err(|e| vec![format!("{}: {e}", p.display())])?
        }
    };
    let st = current.startup;
    Ok(Job {
        candidate,
        doc,
        size: [st.width, st.height],
        dark,
    })
}

/// The palette drawn: the dark one when the OS reports dark and the theme
/// follows it.
pub fn shown(light: Palette, dark: Option<Palette>, os: Option<egui::Theme>) -> Palette {
    match (dark, os) {
        (Some(d), Some(egui::Theme::Dark)) => d,
        _ => light,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Pending,
    Rendered,
    Error,
    GaveUp,
}

/// The contents of `<out.png>.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub state: State,
    pub image: String,
    pub candidate: String,
    pub name: Option<String>,
    pub document: Option<String>,
    /// The image size, once rendered.
    pub pixels: Option<[u32; 2]>,
    pub zoom: f32,
    /// Normal-vision contrast of each text colour on its surface, to 0.1.
    pub contrast: BTreeMap<String, f32>,
    pub colour_checks: Vec<String>,
    pub reasons: Vec<String>,
}

impl Outcome {
    pub fn new(png: &Path, args: &Args) -> Outcome {
        Outcome {
            state: State::Pending,
            image: png.display().to_string(),
            candidate: args.candidate.clone(),
            name: None,
            document: (args.document.as_deref()).map(|d| {
                std::path::absolute(d)
                    .unwrap_or(d.to_path_buf())
                    .display()
                    .to_string()
            }),
            pixels: None,
            zoom: 1.0,
            contrast: BTreeMap::new(),
            colour_checks: Vec::new(),
            reasons: Vec::new(),
        }
    }

    /// With the candidate's name, contrast figures and colour vision findings.
    pub fn of(mut self, c: &Candidate) -> Outcome {
        self.name = Some(c.name.clone());
        self.drawn(&c.palette)
    }

    /// With the contrast figures and colour vision findings of `p`.
    pub fn drawn(mut self, p: &Palette) -> Outcome {
        self.contrast = (crate::vision::ratios(p).into_iter())
            .map(|(what, r)| (what.to_owned(), (r * 10.0).round() / 10.0))
            .collect();
        self.colour_checks = crate::vision::check(p);
        self
    }

    /// Writes `<png>.json` atomically.
    pub fn write(&self, png: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::doc::write_atomic(&result_path(png), json.as_bytes())
    }
}

/// Writes `pending` before anything slow, so an agent polling never takes an
/// earlier render's result for this one. A folder that does not exist, or a
/// result that cannot be written, refuses the render before any window.
pub fn begin(png: &Path, args: &Args) -> Result<Outcome, String> {
    if !png.parent().is_some_and(Path::is_dir) {
        return Err(format!("the folder for {} does not exist", png.display()));
    }
    let o = Outcome::new(png, args);
    o.write(png)
        .map_err(|e| format!("could not write {}: {e}", result_path(png).display()))?;
    Ok(o)
}

/// Blocks until the run should end: `grace` after a capture reports (its
/// window may never close), or at `limit` with whatever there is.
pub fn wait_for_end(
    done: &Done,
    limit: std::time::Duration,
    grace: std::time::Duration,
) -> Option<Result<[u32; 2], String>> {
    let start = std::time::Instant::now();
    let mut since = None;
    loop {
        let got = done.lock().ok().and_then(|d| d.clone());
        let now = std::time::Instant::now();
        if got.is_some() && now - *since.get_or_insert(now) >= grace || now - start >= limit {
            return got;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// The final outcome and exit code for what the capture reported; `none` is
/// the reason when it reported nothing.
pub fn settle(mut o: Outcome, got: Option<Result<[u32; 2], String>>, none: &str) -> (Outcome, i32) {
    let code = match got {
        Some(Ok(px)) => {
            o.state = State::Rendered;
            o.pixels = Some(px);
            0
        }
        Some(Err(why)) => {
            o.state = State::GaveUp;
            o.reasons = vec![why];
            3
        }
        None => {
            o.state = State::GaveUp;
            o.reasons = vec![none.to_owned()];
            3
        }
    };
    (o, code)
}

/// `<out.png>.json`: one result per image, so renders in one folder never
/// collide.
pub fn result_path(png: &Path) -> PathBuf {
    let mut s = png.as_os_str().to_owned();
    s.push(".json");
    PathBuf::from(s)
}

/// The off-screen window: the page, nothing else.
struct App {
    doc: Document,
    settings: Settings,
    pal: Palette,
    /// The other palette for a theme of "System" (`Job::dark`).
    dark: Option<Palette>,
    light: Palette,
    /// What was drawn, for the contrast figures.
    drawn: Drawn,
    capture: Capture,
    toast: Toast,
}

type Drawn = Arc<Mutex<Palette>>;

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // winit rewrites the window style as it applies state (review 04 N16).
        crate::os::hide_from_switcher();
        let ctx = ui.ctx().clone();
        let os = ctx.input(|i| i.raw.system_theme);
        let pal = shown(self.light, self.dark, os);
        if pal != self.pal {
            self.pal = pal;
            crate::theme::apply(&ctx, &pal, &self.settings.layout);
            if let Ok(mut d) = self.drawn.lock() {
                *d = pal;
            }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.page.0))
            .show(ui, |ui| {
                let mut env = Env {
                    pal: &pal,
                    settings: &self.settings,
                    toast: &mut self.toast,
                    find_highlight: None,
                    find_scroll: false,
                };
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| compare::column(ui, &mut self.doc, &mut env));
            });
        self.capture.frame(&ctx);
    }
}

/// Ends the process with the outcome written beside the image.
fn finish(o: &Outcome, png: &Path, code: i32) -> ! {
    if let Err(e) = o.write(png) {
        eprintln!("ez-md: could not write {}: {e}", result_path(png).display());
    }
    for r in &o.reasons {
        eprintln!("ez-md: {r}");
    }
    std::process::exit(code)
}

/// Ends the process refused (exit 2) with `reasons`.
fn refuse(mut o: Outcome, png: &Path, reasons: Vec<String>) -> ! {
    o.state = State::Error;
    o.reasons = reasons;
    finish(&o, png, 2)
}

/// For `main`: renders and exits. 0 rendered, 2 refused, 3 gave up.
pub fn run(config: Option<&Path>, parsed: Result<Args, Refused>) -> ! {
    let absolute = |p: &Path| std::path::absolute(p).unwrap_or(p.to_path_buf());
    let args = match parsed {
        Ok(a) => a,
        Err((Some(out), r)) => {
            let png = absolute(&out);
            let blank = Args {
                out,
                candidate: String::new(),
                document: None,
            };
            refuse(Outcome::new(&png, &blank), &png, r)
        }
        Err((None, r)) => {
            eprintln!("ez-md: {}", r.join("\nez-md: "));
            std::process::exit(2);
        }
    };
    let png = absolute(&args.out);
    // Pending first: a release GUI process may not block the shell, and an
    // earlier result at this path must not pass for this one.
    let o = match begin(&png, &args) {
        Ok(o) => o,
        Err(why) => {
            eprintln!("ez-md: {why}");
            std::process::exit(2);
        }
    };
    let job = match prepare(config, &args) {
        Ok(j) => j,
        Err(r) => refuse(o, &png, r),
    };
    let o = o.of(&job.candidate);
    let done = Done::default();
    let drawn: Drawn = Arc::new(Mutex::new(job.candidate.palette));
    // The figures describe the palette drawn, which "System" settles in the window.
    let ending = |o: &Outcome, drawn: &Drawn| match drawn.lock() {
        Ok(p) => o.clone().drawn(&p),
        Err(_) => o.clone(),
    };
    {
        let (done, o, png, drawn) = (done.clone(), o.clone(), png.clone(), drawn.clone());
        std::thread::spawn(move || {
            // Ends the run even when the window never closes (R-T1d: never hang).
            let limit = std::time::Duration::from_secs(WATCHDOG_SECONDS);
            let got = wait_for_end(&done, limit, std::time::Duration::from_secs(GRACE_SECONDS));
            let o = ending(&o, &drawn);
            let none = format!("no picture after {WATCHDOG_SECONDS} seconds");
            let (o, code) = settle(o, got, &none);
            finish(&o, &png, code);
        });
    }
    let viewport = egui::ViewportBuilder::default()
        .with_title("ez-md")
        .with_app_id("ez-md")
        .with_decorations(false)
        .with_inner_size(job.size)
        .with_active(false)
        .with_taskbar(false)
        .with_position([-6000.0, -6000.0]);
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let c = job.candidate;
    let (dark, app_drawn) = (job.dark, drawn.clone());
    let capture = Capture::to(png.clone(), done.clone());
    let result = eframe::run_native(
        "ez-md",
        options,
        Box::new(move |cc| {
            let ui = fonts::locate(fonts::UI_CANDIDATES, &fonts::font_dirs());
            let ui = fonts::ui_order(&ui, &[], c.settings.ui_font.as_deref());
            fonts::install_ui(
                &cc.egui_ctx,
                c.body.as_ref(),
                c.mono.as_ref(),
                &ui,
                &[],
                &[],
            );
            crate::theme::apply(&cc.egui_ctx, &c.palette, &c.settings.layout);
            Ok(Box::new(App {
                doc: job.doc,
                settings: c.settings,
                pal: c.palette,
                dark,
                light: c.palette,
                drawn: app_drawn,
                capture,
                toast: Toast::default(),
            }))
        }),
    );
    let o = ending(&o, &drawn);
    if let Err(e) = result {
        let why = format!(
            "ez-md could not open a window: {e}. A render needs a desktop session with OpenGL."
        );
        refuse(o, &png, vec![why]);
    }
    let got = done.lock().ok().and_then(|d| d.clone());
    let (o, code) = settle(o, got, "the window closed before a picture was taken");
    finish(&o, &png, code)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Held by tests whose `prepare` loads a document, since that sets the
    /// process-wide file limit.
    static LIMIT: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn parse_takes_a_png_a_candidate_and_one_document() {
        assert_eq!(parse(&s(&["--compare", "a.json", "b.json"])), None);
        assert_eq!(parse(&s(&["notes.md"])), None);
        assert_eq!(parse(&[]), None);
        assert_eq!(
            parse(&s(&["--render", "out/Page.PNG", "roomy.json", "notes.md"])),
            Some(Ok(Args {
                out: PathBuf::from("out/Page.PNG"),
                candidate: "roomy.json".into(),
                document: Some(PathBuf::from("notes.md")),
            }))
        );
        assert_eq!(
            parse(&s(&["--render", "a.png", "Dark"]))
                .unwrap()
                .unwrap()
                .document,
            None
        );
        for bad in [
            &["--render"][..],
            &["--render", "a.png"],
            &["--render", "a.jpg", "Dark"],
            &["--render", "a.png", "Dark", "x.md", "y.md"],
        ] {
            let (_, e) = parse(&s(bad)).unwrap().unwrap_err();
            assert!(!e.is_empty(), "{bad:?}");
        }
        // A .png out path comes back with the errors, so the result is written.
        let (out, _) = parse(&s(&["--render", "a.png", "Dark", "x.md", "y.md"]))
            .unwrap()
            .unwrap_err();
        assert_eq!(out, Some(PathBuf::from("a.png")));
        let (out, _) = parse(&s(&["--render", "a.jpg", "Dark"]))
            .unwrap()
            .unwrap_err();
        assert_eq!(out, None);
    }

    #[test]
    fn a_render_into_a_missing_folder_is_refused_and_a_stale_result_goes_first() {
        let tmp = tempfile::tempdir().unwrap();
        let png = tmp.path().join("nope").join("page.png");
        let e = begin(&png, &args("Dark", None)).unwrap_err();
        assert!(e.contains("does not exist"), "{e}");
        let png = tmp.path().join("page.png");
        std::fs::write(result_path(&png), r#"{"state":"rendered"}"#).unwrap();
        begin(&png, &args("Dark", None)).unwrap();
        let v: serde_json::Value =
            serde_json::from_slice(&std::fs::read(result_path(&png)).unwrap()).unwrap();
        assert_eq!(v["state"], "pending");
    }

    #[test]
    fn a_finished_capture_ends_the_run_even_if_the_window_never_closes() {
        use std::time::{Duration, Instant};
        let done = Done::default();
        *done.lock().unwrap() = Some(Ok([980, 720]));
        let t = Instant::now();
        let got = wait_for_end(&done, Duration::from_secs(60), Duration::from_millis(50));
        assert_eq!(got, Some(Ok([980, 720])));
        assert!(t.elapsed() < Duration::from_secs(5));
        let got = wait_for_end(
            &Done::default(),
            Duration::from_millis(50),
            Duration::from_secs(5),
        );
        assert_eq!(got, None);
        let o = Outcome::new(Path::new("p.png"), &args("Dark", None));
        let (r, code) = settle(o.clone(), Some(Ok([1, 2])), "late");
        assert_eq!(
            (r.state, r.pixels, code),
            (State::Rendered, Some([1, 2]), 0)
        );
        let (r, code) = settle(o.clone(), Some(Err("why".into())), "late");
        assert_eq!(
            (r.state, r.reasons, code),
            (State::GaveUp, vec!["why".into()], 3)
        );
        let (r, code) = settle(o, None, "late");
        assert_eq!(
            (r.state, r.reasons, code),
            (State::GaveUp, vec!["late".into()], 3)
        );
    }

    #[test]
    fn the_persons_file_limit_applies_to_the_document() {
        let _limit = LIMIT.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().join("config");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("settings.json"), r#"{"files":{"max_file_mb":1}}"#).unwrap();
        let doc = tmp.path().join("big.md");
        std::fs::write(&doc, "a".repeat(2 * 1024 * 1024)).unwrap();
        let e = prepare(Some(&d), &args("Dark", Some(&doc))).err();
        crate::doc::set_max_file(crate::doc::MAX_FILE);
        let e = e.expect("a 2 MB file over a 1 MB limit is refused");
        assert!(e[0].contains("too large"), "{e:?}");
    }

    #[test]
    fn a_system_theme_follows_the_os_the_window_reports() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().join("config");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("settings.json"), r#"{"theme":"System"}"#).unwrap();
        let roomy = tmp.path().join("roomy.json");
        std::fs::write(&roomy, r#"{"name":"Roomy","base_size":22}"#).unwrap();
        let job = prepare(Some(&d), &args(&roomy.display().to_string(), None)).unwrap();
        let (light, dark) = (crate::theme::LIGHT, crate::theme::DARK);
        assert_eq!(job.candidate.palette, light);
        assert_eq!(job.dark, Some(dark));
        assert_eq!(shown(light, job.dark, Some(egui::Theme::Dark)), dark);
        assert_eq!(shown(light, job.dark, Some(egui::Theme::Light)), light);
        assert_eq!(shown(light, job.dark, None), light);
        // A named theme is what it says, whatever the OS.
        let job = prepare(Some(&d), &args("Dracula", None)).unwrap();
        assert_eq!(job.dark, None);
    }

    /// Every file under `dir` with its bytes, in path order.
    fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                match p.is_dir() {
                    true => stack.push(p),
                    false => out.push((p.clone(), std::fs::read(&p).unwrap())),
                }
            }
        }
        out.sort();
        out
    }

    fn args(candidate: &str, doc: Option<&Path>) -> Args {
        Args {
            out: PathBuf::from("page.png"),
            candidate: candidate.into(),
            document: doc.map(Path::to_path_buf),
        }
    }

    #[test]
    fn preparing_a_render_leaves_the_config_dir_byte_for_byte() {
        let _limit = LIMIT.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().join("config");
        std::fs::create_dir_all(d.join("themes")).unwrap();
        std::fs::create_dir_all(d.join("recovery")).unwrap();
        let settings = r#"{"theme":"Harbor","profile":"Night","profiles":{"Night":{"base_size":20}},
            "session":[{"path":"C:/notes/a.md","mode":"Read","active":true}],
            "window":{"x":10,"y":10,"w":900,"h":700,"maximized":false}}"#;
        std::fs::write(d.join("settings.json"), settings).unwrap();
        std::fs::write(
            d.join("themes").join("harbor.json"),
            r##"{"name":"Harbor","base":"Dark","accent":"#5FB3B3"}"##,
        )
        .unwrap();
        std::fs::create_dir_all(d.join("instance")).unwrap();
        std::fs::write(d.join("instance").join("instance.port"), "51234 token").unwrap();
        std::fs::write(d.join("recovery").join("1.md"), "unsaved work").unwrap();
        let doc = tmp.path().join("notes.md");
        std::fs::write(&doc, "# Notes\n").unwrap();
        let profile = tmp.path().join("roomy.json");
        std::fs::write(&profile, r#"{"name":"Roomy","base_size":22}"#).unwrap();
        let before = snapshot(&d);
        let job = prepare(Some(&d), &args(&profile.display().to_string(), Some(&doc))).unwrap();
        assert_eq!(job.candidate.settings.base_size, 22.0);
        assert_eq!(job.candidate.name, "Roomy");
        assert_eq!(
            job.candidate.palette.page,
            crate::theme::DARK.page,
            "Harbor is over Dark"
        );
        assert!(prepare(Some(&d), &args("Nope", Some(&doc))).is_err());
        assert_eq!(snapshot(&d), before);
        // A corrupt settings.json is refused and left exactly where it is.
        std::fs::write(d.join("settings.json"), "{ not json").unwrap();
        let before = snapshot(&d);
        let e = prepare(Some(&d), &args("Dark", Some(&doc))).err().unwrap();
        assert_eq!(e, ["settings.json: not a JSON object"]);
        assert_eq!(
            snapshot(&d),
            before,
            "no settings.bad.json, no notices file"
        );
    }

    #[test]
    fn any_notice_or_a_missing_document_is_refused_with_reasons() {
        let _limit = LIMIT.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().join("config");
        std::fs::create_dir_all(&d).unwrap();
        let gone = tmp.path().join("gone.md");
        let e = prepare(Some(&d), &args("Dark", Some(&gone))).err().unwrap();
        assert!(e[0].contains("gone.md"), "{e:?}");
        let ok = prepare(Some(&d), &args("Dark", None)).unwrap();
        assert!(ok.doc.text.starts_with(WELCOME.lines().next().unwrap()));
        assert_eq!(ok.candidate.palette, crate::theme::DARK);
        // The person's own settings must load cleanly too.
        std::fs::write(d.join("settings.json"), r#"{"base_size":99}"#).unwrap();
        let e = prepare(Some(&d), &args("Dark", None)).err().unwrap();
        assert!(e[0].contains("clamped"), "{e:?}");
        std::fs::write(d.join("settings.json"), r#"{"theme":"System"}"#).unwrap();
        assert!(prepare(Some(&d), &args("Dark", None)).is_ok());
        let bad = tmp.path().join("bad.json");
        std::fs::write(&bad, r#"{"zoom":2}"#).unwrap();
        let e = prepare(Some(&d), &args(&bad.display().to_string(), None))
            .err()
            .unwrap();
        assert!(e[0].contains("\"zoom\" cannot be compared"), "{e:?}");
    }

    #[test]
    fn the_result_carries_contrast_and_colour_checks() {
        let tmp = tempfile::tempdir().unwrap();
        let png = tmp.path().join("page.png");
        let lib = Library::default();
        let current = Settings::default();
        let palette_of = |s: &Settings, n: &mut Vec<String>| lib.palette(s, n);
        let c = compare::resolve(
            &lib,
            &current,
            &palette_of,
            &mut Available::scan(),
            &s(&["Dark"]),
        )
        .unwrap()
        .remove(0);
        let mut o = Outcome::new(&png, &args("Dark", None)).of(&c);
        let ink = crate::theme::contrast(crate::theme::DARK.ink.0, crate::theme::DARK.page.0);
        assert_eq!(o.contrast["text"], (ink * 10.0).round() / 10.0);
        assert_eq!(o.colour_checks, crate::vision::check(&crate::theme::DARK));
        assert_eq!(o.name.as_deref(), Some("Dark"));
        o.state = State::Rendered;
        o.pixels = Some([980, 720]);
        o.write(&png).unwrap();
        let path = tmp.path().join("page.png.json");
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(v["state"], "rendered");
        assert_eq!(v["pixels"][0], 980);
        assert_eq!(serde_json::from_value::<Outcome>(v).unwrap(), o);
        // vision::ratios is the same measure as the theme's contrast.
        let r = crate::vision::ratios(&crate::theme::LIGHT);
        let text = r.iter().find(|(w, _)| *w == "text").unwrap().1;
        let light = crate::theme::LIGHT;
        assert_eq!(text, crate::theme::contrast(light.ink.0, light.page.0));
    }
}
