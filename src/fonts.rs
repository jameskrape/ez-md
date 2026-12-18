//! OS fonts (R1, R-F6, R-F7): nothing is bundled. Startup only stats the
//! candidate files; bytes are read only for the families in use.

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// egui family names the views can ask for. They always exist: when the OS has no
/// bold or italic file the regular face (or egui's built-in font) stands in.
pub const BODY: &str = "body";
pub const BODY_BOLD: &str = "body-bold";
pub const BODY_ITALIC: &str = "body-italic";
pub const BODY_BOLD_ITALIC: &str = "body-bold-italic";
pub const MONO: &str = "mono";
pub const MONO_BOLD: &str = "mono-bold";

thread_local! {
    /// The comparison column being drawn (R-T1c): 0 is the app's own fonts.
    static SLOT: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// Runs `f` with every reading and code family drawn from slot `slot`'s
/// fonts, so one comparison column can use its candidate's own fonts.
pub fn with_slot<R>(slot: u8, f: impl FnOnce() -> R) -> R {
    let old = SLOT.with(|s| s.replace(slot));
    let r = f();
    SLOT.with(|s| s.set(old));
    r
}

/// The egui family for `name` in the current slot: `body`, or `body#2` in
/// the second comparison column's own fonts.
pub fn family(name: &str) -> FontFamily {
    match SLOT.with(std::cell::Cell::get) {
        0 => FontFamily::Name(name.into()),
        n => FontFamily::Name(format!("{name}#{n}").into()),
    }
}

/// The family of setup's `i`th font example (R-N1a).
pub fn specimen(i: usize) -> FontFamily {
    FontFamily::Name(format!("setup-{i}").into())
}

pub fn body(size: f32) -> FontId {
    FontId::new(size, family(BODY))
}
pub fn body_bold(size: f32) -> FontId {
    FontId::new(size, family(BODY_BOLD))
}
#[allow(dead_code)] // Seam for the Live and Read tracks.
pub fn body_italic(size: f32) -> FontId {
    FontId::new(size, family(BODY_ITALIC))
}
pub fn mono(size: f32) -> FontId {
    FontId::new(size, family(MONO))
}
#[allow(dead_code)] // Seam for the Live and Read tracks.
pub fn mono_bold(size: f32) -> FontId {
    FontId::new(size, family(MONO_BOLD))
}

/// A candidate family: file names for regular, bold, italic and bold italic.
pub struct Candidate {
    pub name: &'static str,
    pub files: [&'static [&'static str]; 4],
}

macro_rules! cand {
    ($name:expr, $r:expr, $b:expr, $i:expr, $z:expr) => {
        Candidate {
            name: $name,
            files: [$r, $b, $i, $z],
        }
    };
}

/// Reading faces, first complete family wins (R-F6).
pub const BODY_CANDIDATES: &[Candidate] = &[
    cand!(
        "Constantia",
        &["constan.ttf"],
        &["constanb.ttf"],
        &["constani.ttf"],
        &["constanz.ttf"]
    ),
    cand!(
        "Georgia",
        &["georgia.ttf", "Georgia.ttf"],
        &["georgiab.ttf", "Georgia Bold.ttf"],
        &["georgiai.ttf", "Georgia Italic.ttf"],
        &["georgiaz.ttf", "Georgia Bold Italic.ttf"]
    ),
    cand!("Charter", &["Charter.ttc"], &[], &[], &[]),
    cand!("Iowan Old Style", &["Iowan Old Style.ttc"], &[], &[], &[]),
    cand!(
        "Noto Serif",
        &["NotoSerif-Regular.ttf"],
        &["NotoSerif-Bold.ttf"],
        &["NotoSerif-Italic.ttf"],
        &["NotoSerif-BoldItalic.ttf"]
    ),
    cand!(
        "DejaVu Serif",
        &["DejaVuSerif.ttf"],
        &["DejaVuSerif-Bold.ttf"],
        &["DejaVuSerif-Italic.ttf"],
        &["DejaVuSerif-BoldItalic.ttf"]
    ),
    cand!(
        "Liberation Serif",
        &["LiberationSerif-Regular.ttf"],
        &["LiberationSerif-Bold.ttf"],
        &["LiberationSerif-Italic.ttf"],
        &["LiberationSerif-BoldItalic.ttf"]
    ),
];

/// Sans reading faces for `reading_face: "sans"`, first complete family wins
/// (R-Q4b): the system sans with the best support, then Linux's.
pub const SANS_CANDIDATES: &[Candidate] = &[
    cand!(
        "Verdana",
        &["verdana.ttf", "Verdana.ttf"],
        &["verdanab.ttf", "Verdana Bold.ttf"],
        &["verdanai.ttf", "Verdana Italic.ttf"],
        &["verdanaz.ttf", "Verdana Bold Italic.ttf"]
    ),
    cand!(
        "Arial",
        &["arial.ttf", "Arial.ttf"],
        &["arialbd.ttf", "Arial Bold.ttf"],
        &["ariali.ttf", "Arial Italic.ttf"],
        &["arialbi.ttf", "Arial Bold Italic.ttf"]
    ),
    cand!("Helvetica", &["Helvetica.ttc"], &[], &[], &[]),
    cand!(
        "DejaVu Sans",
        &["DejaVuSans.ttf"],
        &["DejaVuSans-Bold.ttf"],
        &["DejaVuSans-Oblique.ttf"],
        &["DejaVuSans-BoldOblique.ttf"]
    ),
    cand!(
        "Liberation Sans",
        &["LiberationSans-Regular.ttf"],
        &["LiberationSans-Bold.ttf"],
        &["LiberationSans-Italic.ttf"],
        &["LiberationSans-BoldItalic.ttf"]
    ),
    cand!(
        "Noto Sans",
        &["NotoSans-Regular.ttf"],
        &["NotoSans-Bold.ttf"],
        &["NotoSans-Italic.ttf"],
        &["NotoSans-BoldItalic.ttf"]
    ),
];
/// Interface faces, first found wins (R-O1 rule 2): the system sans, never a
/// serif and never the reading font. Segoe UI Variable is drawn at its default
/// instance, which is the regular weight at text size (spike, R-O1 rule 2).
/// None found: egui's own sans.
pub const UI_CANDIDATES: &[Candidate] = &[
    cand!("Segoe UI Variable", &["SegUIVar.ttf"], &[], &[], &[]),
    cand!(
        "Segoe UI",
        &["segoeui.ttf"],
        &["segoeuib.ttf"],
        &["segoeuii.ttf"],
        &["segoeuiz.ttf"]
    ),
    cand!(
        "Inter",
        &[
            "Inter-Regular.ttf",
            "Inter-Regular.otf",
            "InterVariable.ttf"
        ],
        &["Inter-Bold.ttf", "Inter-Bold.otf"],
        &[],
        &[]
    ),
    cand!("Selawik", &["selawk.ttf"], &["selawkb.ttf"], &[], &[]),
];

/// Monospace faces, first complete family wins (R-F6).
pub const MONO_CANDIDATES: &[Candidate] = &[
    cand!(
        "Consolas",
        &["consola.ttf"],
        &["consolab.ttf"],
        &["consolai.ttf"],
        &["consolaz.ttf"]
    ),
    cand!(
        "Cascadia Mono",
        &["CascadiaMono.ttf"],
        &[],
        &["CascadiaMonoItalic.ttf"],
        &[]
    ),
    cand!(
        "JetBrains Mono",
        &["JetBrainsMono-Regular.ttf"],
        &["JetBrainsMono-Bold.ttf"],
        &["JetBrainsMono-Italic.ttf"],
        &["JetBrainsMono-BoldItalic.ttf"]
    ),
    cand!("Menlo", &["Menlo.ttc"], &[], &[], &[]),
    cand!(
        "DejaVu Sans Mono",
        &["DejaVuSansMono.ttf"],
        &["DejaVuSansMono-Bold.ttf"],
        &["DejaVuSansMono-Oblique.ttf"],
        &["DejaVuSansMono-BoldOblique.ttf"]
    ),
    cand!(
        "Liberation Mono",
        &["LiberationMono-Regular.ttf"],
        &["LiberationMono-Bold.ttf"],
        &["LiberationMono-Italic.ttf"],
        &["LiberationMono-BoldItalic.ttf"]
    ),
];

/// One face in a file: its path and its index inside a collection (`.ttc`).
pub type Face = (PathBuf, u32);

/// A family found on disk: regular, bold, italic, bold italic.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: String,
    pub files: [Option<Face>; 4],
}

impl Found {
    fn complete(&self) -> bool {
        self.files[0].is_some() && self.files[1].is_some()
    }
}

/// The OS font folders.
pub fn font_dirs() -> Vec<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut dirs = Vec::new();
    if cfg!(windows) {
        dirs.extend(env("WINDIR").map(|w| w.join("Fonts")));
        dirs.extend(env("LOCALAPPDATA").map(|l| l.join("Microsoft").join("Windows").join("Fonts")));
    } else if cfg!(target_os = "macos") {
        dirs.push("/System/Library/Fonts".into());
        dirs.push("/System/Library/Fonts/Supplemental".into());
        dirs.push("/Library/Fonts".into());
        dirs.extend(env("HOME").map(|h| h.join("Library").join("Fonts")));
    } else {
        dirs.push("/usr/share/fonts".into());
        dirs.push("/usr/local/share/fonts".into());
        dirs.extend(env("HOME").map(|h| h.join(".local").join("share").join("fonts")));
        dirs.extend(env("HOME").map(|h| h.join(".fonts")));
    }
    dirs
}

/// Every file under `dirs`, folders walked `depth` levels deep, in folder order.
fn files_under(dirs: &[PathBuf], depth: u8) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() && depth > 0 => walk(&e.path(), depth - 1, out),
                Ok(t) if !t.is_dir() => out.push(e.path()),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for d in dirs {
        walk(d, depth, &mut out);
    }
    out
}

/// Linux nests fonts by package, so its folders are walked deeper.
fn nested() -> bool {
    !cfg!(windows) && !cfg!(target_os = "macos")
}

/// Every candidate family that has at least its regular file, in candidate order.
/// Windows and macOS keep fonts flat, so a stat per folder is enough; nested
/// folders are walked once into a name map.
pub fn locate(cands: &[Candidate], dirs: &[PathBuf]) -> Vec<Found> {
    let by_name: Option<std::collections::HashMap<String, PathBuf>> = nested().then(|| {
        let mut map = std::collections::HashMap::new();
        for p in files_under(dirs, 3) {
            if let Some(n) = p.file_name().and_then(|n| n.to_str()) {
                map.entry(n.to_owned()).or_insert(p);
            }
        }
        map
    });
    let find = |name: &str| match &by_name {
        Some(map) => map.get(name).cloned(),
        None => dirs.iter().map(|d| d.join(name)).find(|p| p.is_file()),
    };
    cands
        .iter()
        .filter_map(|c| {
            let files = c
                .files
                .map(|names| names.iter().find_map(|n| find(n)).map(|p| (p, 0)));
            files[0].is_some().then(|| Found {
                name: c.name.to_owned(),
                files,
            })
        })
        .collect()
}

/// The family named `wanted` if present, else the first with regular and bold,
/// else the first found.
pub fn pick<'a>(found: &'a [Found], wanted: Option<&str>) -> Option<&'a Found> {
    wanted
        .and_then(|w| found.iter().find(|f| f.name == w))
        .or_else(|| found.iter().find(|f| f.complete()))
        .or_else(|| found.first())
}

/// The reading font (R-Q4b): a named family wins, from any list; otherwise
/// the face's automatic pick, with serif standing in when no sans is found.
pub fn reading<'a>(
    body: &'a [Found],
    sans: &'a [Found],
    face: crate::settings::ReadingFace,
    named: Option<&str>,
) -> Option<&'a Found> {
    let named = named.and_then(|w| body.iter().chain(sans).find(|f| f.name == w));
    let auto = match face {
        crate::settings::ReadingFace::Sans => pick(sans, None),
        crate::settings::ReadingFace::Serif => None,
    };
    named.or(auto).or_else(|| pick(body, None))
}
/// The interface font in the order to try: `wanted` (`ui_font`, any family in
/// `ui` or `all`) first, then the automatic list. Installing takes the first
/// that parses (R-D1).
pub fn ui_order(ui: &[Found], all: &[Found], wanted: Option<&str>) -> Vec<Found> {
    let picked = wanted.and_then(|w| ui.iter().chain(all).find(|f| f.name == w));
    picked.into_iter().chain(ui).cloned().collect()
}

/// What the full scan learns about one face.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceInfo {
    pub family: String,
    pub weight: f32,
    pub italic: bool,
    pub mono: bool,
    /// Stretch as a ratio of normal width (1.0), to prefer the normal face.
    pub width: f32,
    /// A symbol-encoded face (Wingdings, Symbol): it cannot spell (R-D11).
    pub symbol: bool,
    pub face: Face,
}

/// Reads the family, weight, style and pitch of every face in a font file.
fn read_faces(path: &Path) -> Vec<FaceInfo> {
    use skrifa::MetadataProvider;
    use skrifa::raw::FileRef;
    use skrifa::string::StringId;
    let Ok(bytes) = std::fs::read(path) else {
        return Vec::new();
    };
    let Ok(file) = FileRef::new(&bytes) else {
        return Vec::new();
    };
    file.fonts()
        .enumerate()
        .filter_map(|(i, font)| {
            let font = font.ok()?;
            let name = |id| {
                font.localized_strings(id)
                    .english_or_first()
                    .map(|s| s.to_string())
                    .filter(|s| !s.trim().is_empty())
            };
            let family =
                name(StringId::TYPOGRAPHIC_FAMILY_NAME).or_else(|| name(StringId::FAMILY_NAME))?;
            let attrs = font.attributes();
            let metrics = font.metrics(
                skrifa::instance::Size::unscaled(),
                skrifa::instance::LocationRef::default(),
            );
            Some(FaceInfo {
                family,
                weight: attrs.weight.value(),
                italic: attrs.style != skrifa::attribute::Style::Normal,
                mono: metrics.is_monospace,
                width: attrs.stretch.ratio(),
                symbol: font.charmap().is_symbol(),
                face: (path.to_path_buf(), i as u32),
            })
        })
        // Hidden system faces (macOS) start with a dot.
        .filter(|f| !f.family.starts_with('.'))
        .collect()
}

/// Groups faces into families, sorted by name: every family for reading text,
/// the fixed-pitch ones for code. In each family the regular slot is the upright
/// face nearest weight 400 and bold the upright face nearest 700 that is clearly
/// heavier (600 and up); italics the same among slanted faces. A family with no
/// upright face is left out.
pub fn group(faces: Vec<FaceInfo>) -> (Vec<Found>, Vec<Found>) {
    let mut by_family: std::collections::BTreeMap<String, Vec<FaceInfo>> = Default::default();
    for f in faces.into_iter().filter(|f| !f.symbol) {
        by_family.entry(f.family.clone()).or_default().push(f);
    }
    let nearest = |faces: &[&FaceInfo], target: f32, min: f32| -> Option<Face> {
        faces
            .iter()
            .filter(|f| f.weight >= min)
            // Ties go to the normal width, then the shorter file name, not to
            // folder order (review 05 S9: Bodoni MT Condensed sorts first).
            .min_by(|a, b| {
                let key = |f: &FaceInfo| {
                    let name = f.face.0.as_os_str().len();
                    ((f.weight - target).abs(), (f.width - 1.0).abs(), name)
                };
                let (ka, kb) = (key(a), key(b));
                ka.0.total_cmp(&kb.0)
                    .then(ka.1.total_cmp(&kb.1))
                    .then(ka.2.cmp(&kb.2))
            })
            .map(|f| f.face.clone())
    };
    let (mut body, mut mono) = (Vec::new(), Vec::new());
    for (name, faces) in by_family {
        let upright: Vec<&FaceInfo> = faces.iter().filter(|f| !f.italic).collect();
        let slanted: Vec<&FaceInfo> = faces.iter().filter(|f| f.italic).collect();
        let Some(regular) = nearest(&upright, 400.0, 0.0) else {
            continue;
        };
        let reg_w = upright
            .iter()
            .find(|f| f.face == regular)
            .map_or(400.0, |f| f.weight);
        let bold_min = (reg_w + 150.0).max(600.0);
        let italic = nearest(&slanted, 400.0, 0.0)
            .filter(|i| slanted.iter().any(|f| &f.face == i && f.weight < bold_min));
        let found = Found {
            name,
            files: [
                Some(regular),
                nearest(&upright, 700.0, bold_min),
                italic,
                nearest(&slanted, 700.0, bold_min),
            ],
        };
        if faces.iter().any(|f| f.mono) {
            mono.push(found.clone());
        }
        body.push(found);
    }
    (body, mono)
}

/// The reading and monospace families present on this machine. Starts with the
/// R-F6 candidates (stat only); the full OS list arrives from a background scan
/// the first time it is asked for (R-F29).
#[derive(Debug, Default)]
pub struct Available {
    pub body: Vec<Found>,
    /// The sans reading faces present (R-Q4b), in their order.
    pub sans: Vec<Found>,
    pub mono: Vec<Found>,
    /// The interface faces present (R-O1 rule 2), in their order.
    pub ui: Vec<Found>,
    rx: Option<std::sync::mpsc::Receiver<(Vec<Found>, Vec<Found>)>>,
    started: bool,
}

impl Available {
    pub fn scan() -> Available {
        let dirs = font_dirs();
        Available {
            body: locate(BODY_CANDIDATES, &dirs),
            sans: locate(SANS_CANDIDATES, &dirs),
            mono: locate(MONO_CANDIDATES, &dirs),
            ui: locate(UI_CANDIDATES, &dirs),
            ..Available::default()
        }
    }

    /// Whether a family of this name is known (candidate or scanned).
    pub fn has(&self, name: &str) -> bool {
        (self.body.iter().chain(&self.sans).chain(&self.mono)).any(|f| f.name == name)
    }

    /// True while the full list is still being read.
    pub fn scanning(&self) -> bool {
        self.rx.is_some()
    }

    /// Starts the full scan on a background thread, once.
    pub fn start_scan(&mut self, ctx: &egui::Context) {
        if std::mem::replace(&mut self.started, true) {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("font-scan".into())
            .spawn(move || {
                let _ = tx.send(scan_all());
                ctx.request_repaint();
            });
        if spawned.is_ok() {
            self.rx = Some(rx);
        }
    }

    /// Has the full list now: waits for the running scan, or reads it here.
    // shortcut: blocks the frame once per comparison that names a non-candidate font; move to the background scan if it measures over 1 s (R-O1 rule 13)
    pub fn finish_scan(&mut self) {
        let found = match self.rx.take() {
            Some(rx) => rx.recv().unwrap_or_else(|_| scan_all()),
            None if self.started => return,
            None => scan_all(),
        };
        self.started = true;
        self.merge(found);
    }

    /// Takes the scan's result when it is ready. True on the frame it arrives.
    pub fn poll(&mut self) -> bool {
        let Some(Ok(found)) = self.rx.as_ref().map(|rx| rx.try_recv()) else {
            return false;
        };
        self.rx = None;
        self.merge(found);
        true
    }

    fn merge(&mut self, (body, mono): (Vec<Found>, Vec<Found>)) {
        // Candidates stay first, so "Automatic" keeps choosing the same family.
        for (list, new) in [(&mut self.body, body), (&mut self.mono, mono)] {
            for f in new {
                if !list.iter().any(|x| x.name == f.name) {
                    list.push(f);
                }
            }
        }
    }
}

/// Every reading and monospace family in the OS font folders (R-F29).
pub fn scan_all() -> (Vec<Found>, Vec<Found>) {
    let fonts = files_under(&font_dirs(), if nested() { 3 } else { 1 })
        .into_iter()
        .filter(|p| {
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
            ["ttf", "otf", "ttc", "otc"].contains(&ext.to_ascii_lowercase().as_str())
        })
        .flat_map(|p| read_faces(&p))
        .collect();
    group(fonts)
}

/// What is wrong with the fonts `s` names (R-T1c): a family that is not
/// installed, or one whose regular face egui could not read.
pub fn missing(avail: &Available, s: &crate::settings::Settings) -> Vec<String> {
    let mut out = Vec::new();
    let named = [
        (s.body_font.as_deref(), [&avail.body, &avail.sans]),
        (s.mono_font.as_deref(), [&avail.mono, &avail.mono]),
    ];
    for (name, lists) in named {
        let Some(name) = name else { continue };
        let found = lists.iter().flat_map(|l| l.iter()).find(|f| f.name == name);
        match found.map(|f| f.files[0].as_ref().and_then(load_face).is_some()) {
            None => out.push(format!("font \"{name}\" is not installed on this computer")),
            Some(false) => out.push(format!("font \"{name}\" could not be read")),
            Some(true) => {}
        }
    }
    out
}

/// Reads a face's file and checks that egui's font parser will accept it, since
/// epaint panics on a font it cannot parse (review 02, S13).
fn load_face(face: &Face) -> Option<FontData> {
    let bytes = std::fs::read(&face.0).ok()?;
    let font = skrifa::FontRef::from_index(&bytes, face.1).ok()?;
    use skrifa::raw::TableProvider;
    font.head().ok()?;
    font.cmap().ok()?;
    let mut data = FontData::from_owned(bytes);
    data.index = face.1;
    Some(data)
}

/// Whether face `index` of `bytes` draws old-style figures, measured: its
/// "3" drops below the baseline by more than a twentieth of the em (lining
/// figures overshoot by about 1%). `None` when it cannot be measured (R-Q11).
pub fn old_style_figures(bytes: &[u8], index: u32) -> Option<bool> {
    use skrifa::MetadataProvider;
    use skrifa::raw::TableProvider;
    let font = skrifa::FontRef::from_index(bytes, index).ok()?;
    let three = font.charmap().map('3')?;
    let em = f32::from(font.head().ok()?.units_per_em());
    let size = skrifa::instance::Size::unscaled();
    let at = skrifa::instance::LocationRef::default();
    let bounds = font.glyph_metrics(size, at).bounds(three)?;
    Some(bounds.y_min < -0.05 * em)
}

/// Builds the egui font set for the chosen families and installs it. A face
/// that does not parse is skipped, so the next face in the chain stands in.
#[cfg_attr(not(test), allow(dead_code))] // The tests' shorthand: the automatic interface font.
pub fn install(ctx: &egui::Context, body: Option<&Found>, mono: Option<&Found>) {
    let ui = locate(UI_CANDIDATES, &font_dirs());
    install_ui(ctx, body, mono, &ui, &[], &[]);
}

/// A comparison column's reading and code families (R-T1c).
pub type Slot<'a> = (Option<&'a Found>, Option<&'a Found>);

/// As `install`, with the interface (bar, popup, find, toasts, menus, cards)
/// drawn in the first of `ui` that parses (R-O1 rule 2), so a picked reading
/// font restyles the document and not the controls that pick it (review 05
/// S10).
/// Each of `extra` is drawn as `specimen(i)`: setup's font examples (R-N1a).
/// Each of `slots` is installed as slot `i + 1` (`body#1` ... `mono-bold#1`),
/// for a comparison's columns (R-T1c).
pub fn install_ui(
    ctx: &egui::Context,
    body: Option<&Found>,
    mono: Option<&Found>,
    ui: &[Found],
    extra: &[Found],
    slots: &[Slot],
) {
    let mut defs = FontDefinitions::default();
    let prop_fallback = defs.families[&FontFamily::Proportional].clone();
    let mono_fallback = defs.families[&FontFamily::Monospace].clone();

    let mut load = |key: String, face: Option<&Face>| -> Option<String> {
        let data = load_face(face?)?;
        defs.font_data.insert(key.clone(), Arc::new(data));
        Some(key)
    };
    fn face(f: Option<&Found>, i: usize) -> Option<&Face> {
        f.and_then(|f| f.files[i].as_ref())
    }
    let mut reading = |tag: &str, body: Option<&Found>, mono: Option<&Found>| {
        let b: Vec<Option<String>> = (0..4)
            .map(|i| load(format!("{BODY}{tag}-{i}"), face(body, i)))
            .collect();
        let m: Vec<Option<String>> = (0..2)
            .map(|i| load(format!("{MONO}{tag}-{i}"), face(mono, i)))
            .collect();
        (b, m)
    };
    let (body_keys, mono_keys) = reading("", body, mono);
    let slot_keys: Vec<_> = (slots.iter().enumerate())
        .map(|(i, (b, m))| reading(&format!("#{}", i + 1), *b, *m))
        .collect();
    let ui_key = ui.iter().find_map(|f| match body {
        Some(b) if b.name == f.name => body_keys[0].clone(),
        _ => load("ui-0".to_owned(), face(Some(f), 0)),
    });
    let extra_keys: Vec<Option<String>> = extra
        .iter()
        .enumerate()
        .map(|(i, f)| load(format!("setup-{i}"), face(Some(f), 0)))
        .collect();

    // A family is its own face, then the regular face, then egui's built-ins.
    let chain = |own: &Option<String>, regular: &Option<String>, fallback: &[String]| {
        own.iter()
            .chain(regular.iter())
            .cloned()
            .chain(fallback.iter().cloned())
            .collect::<Vec<_>>()
    };
    let fams = |b: &[Option<String>], m: &[Option<String>]| {
        [
            (BODY, chain(&b[0], &None, &prop_fallback)),
            (BODY_BOLD, chain(&b[1], &b[0], &prop_fallback)),
            (BODY_ITALIC, chain(&b[2], &b[0], &prop_fallback)),
            (
                BODY_BOLD_ITALIC,
                chain(&b[3], &b[1].clone().or(b[0].clone()), &prop_fallback),
            ),
            (MONO, chain(&m[0], &None, &mono_fallback)),
            (MONO_BOLD, chain(&m[1], &m[0], &mono_fallback)),
        ]
    };
    let own = fams(&body_keys, &mono_keys);
    defs.families.insert(
        FontFamily::Proportional,
        chain(&ui_key, &None, &prop_fallback),
    );
    defs.families
        .insert(FontFamily::Monospace, own[4].1.clone());
    for (name, list) in own {
        defs.families.insert(FontFamily::Name(name.into()), list);
    }
    // Built by name, not through `family()`, which follows the current slot.
    for (i, (b, m)) in slot_keys.iter().enumerate() {
        for (name, list) in fams(b, m) {
            let name = format!("{name}#{}", i + 1);
            defs.families.insert(FontFamily::Name(name.into()), list);
        }
    }
    for (i, key) in extra_keys.iter().enumerate() {
        defs.families
            .insert(specimen(i), chain(key, &None, &prop_fallback));
    }
    // Each slot's reading face: old-style figures or not (R-Q11). egui's
    // built-in stand-in has lining figures; a face that cannot be measured
    // counts as old-style, so numeric columns always switch.
    let old: Vec<bool> = std::iter::once(&body_keys)
        .chain(slot_keys.iter().map(|(b, _)| b))
        .map(|b| {
            let data = b[0].as_ref().and_then(|k| defs.font_data.get(k));
            data.is_some_and(|d| old_style_figures((*d.font).as_ref(), d.index).unwrap_or(true))
        })
        .collect();
    ctx.data_mut(|d| d.insert_temp(old_style_id(), old));
    ctx.set_fonts(defs);
    // Other scripts from system faces, read when text needs them (NEW-1).
    let added = egui::Id::unique("fonts-fallbacks");
    if !ctx.data(|d| d.get_temp::<bool>(added).unwrap_or(false)) {
        ctx.data_mut(|d| d.insert_temp(added, true));
        ctx.add_font_provider(Arc::new(Fallbacks {
            dirs: font_dirs(),
            read: Default::default(),
            by_name: Default::default(),
        }));
    }
}

/// System faces that fill in a script the chosen fonts lack (NEW-1), first
/// with the glyph wins: Windows, then macOS, then Linux names. Segoe UI
/// Emoji is drawn in one colour, as egui draws every glyph.
// shortcut: right-to-left scripts get no face (and no face with Arabic or Hebrew is added), as egui 0.38 shapes such a run in visual order and loses count of its chars (23 became 33 glyphs), which misplaces the caret, clicks and edits; add Segoe UI, Arial and Noto Sans Arabic/Hebrew once egui lays them out
fn fallback_files(c: char) -> &'static [&'static str] {
    match c as u32 {
        0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF => &[],
        0x10800..=0x10FFF | 0x1E800..=0x1EFFF => &[],
        0x0900..=0x0DFF => &[
            "Nirmala.ttc",
            "Nirmala.ttf",
            "Kohinoor.ttc",
            "KohinoorDevanagari.ttc",
            "NotoSansDevanagari-Regular.ttf",
        ],
        0x0E00..=0x0EFF | 0x1780..=0x17FF => &[
            "LeelawUI.ttf",
            "Thonburi.ttc",
            "NotoSansThai-Regular.ttf",
            "NotoSansKhmer-Regular.ttf",
        ],
        0x1200..=0x139F | 0x2D30..=0x2D7F | 0xA500..=0xA63F => {
            &["ebrima.ttf", "NotoSansEthiopic-Regular.ttf"]
        }
        0x13A0..=0x167F => &["gadugi.ttf", "NotoSansCherokee-Regular.ttf"],
        0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7AF => &[
            "malgun.ttf",
            "AppleSDGothicNeo.ttc",
            "NotoSansCJK-Regular.ttc",
        ],
        0x3040..=0x30FF | 0x31F0..=0x31FF => &[
            "YuGothM.ttc",
            "msgothic.ttc",
            "Hiragino Sans GB.ttc",
            "NotoSansCJK-Regular.ttc",
        ],
        0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF => &[
            "msyh.ttc",
            "simsun.ttc",
            "YuGothM.ttc",
            "Hiragino Sans GB.ttc",
            "STHeiti Light.ttc",
            "NotoSansCJK-Regular.ttc",
            "wqy-microhei.ttc",
            "DroidSansFallbackFull.ttf",
        ],
        0x1F000..=0x1FAFF => &[
            "seguiemj.ttf",
            "seguisym.ttf",
            "Apple Symbols.ttf",
            "NotoEmoji-Regular.ttf",
            "Symbola.ttf",
        ],
        0x10000..=0x1EFFF => &["seguihis.ttf", "seguisym.ttf"],
        _ => &[
            "seguisym.ttf",
            "seguiemj.ttf",
            "Apple Symbols.ttf",
            "Symbola.ttf",
        ],
    }
}

/// Finds a system face for a character no installed font has, reading a
/// file only when text first needs it (NEW-1), so a start in Latin text
/// reads none. egui asks once per family and character.
struct Fallbacks {
    dirs: Vec<PathBuf>,
    /// Each file read so far: its face, or `None` when it is not there.
    read: std::sync::Mutex<std::collections::HashMap<&'static str, Option<FontData>>>,
    /// Linux's nested font folders, walked once when first needed.
    by_name: std::sync::OnceLock<std::collections::HashMap<String, PathBuf>>,
}

impl Fallbacks {
    fn path(&self, file: &str) -> Option<PathBuf> {
        if !nested() {
            return self.dirs.iter().map(|d| d.join(file)).find(|p| p.is_file());
        }
        let map = self.by_name.get_or_init(|| {
            let mut map = std::collections::HashMap::new();
            for p in files_under(&self.dirs, 3) {
                if let Some(n) = p.file_name().and_then(|n| n.to_str()) {
                    map.entry(n.to_owned()).or_insert_with(|| p.clone());
                }
            }
            map
        });
        map.get(file).cloned()
    }
}

impl egui::epaint::text::FontProvider for Fallbacks {
    fn font_for(
        &self,
        req: &egui::epaint::text::FallbackRequest<'_>,
    ) -> Option<egui::epaint::text::FontInsert> {
        use skrifa::MetadataProvider;
        let c = req.cluster.chars().next()?;
        let mut read = self.read.lock().ok()?;
        fallback_files(c).iter().find_map(|&file| {
            let data = read
                .entry(file)
                .or_insert_with(|| load_face(&(self.path(file)?, 0)));
            let data = data.as_ref()?;
            let font = skrifa::FontRef::from_index((*data.font).as_ref(), data.index).ok()?;
            let map = font.charmap();
            map.map(c)?;
            // Once in a family's chain a face draws every letter it has: one
            // with Arabic or Hebrew would bring the right-to-left fault in.
            if map.map('\u{0628}').is_some() || map.map('\u{05D0}').is_some() {
                return None;
            }
            Some(egui::epaint::text::FontInsert::new(
                &format!("fallback:{file}"),
                data.clone(),
                Vec::new(),
            ))
        })
    }
}

/// Which font data draws this pass, for a cache that keeps what fonts
/// measured: fonts installed from a settings reload land a pass after the
/// settings, so a key of settings alone keeps the old measures (final
/// review H3).
pub fn installed(ctx: &egui::Context) -> u64 {
    ctx.fonts(|f| {
        let data = f.definitions().font_data.values();
        egui::util::hash(
            data.map(|d| (Arc::as_ptr(d) as usize, (*d.font).as_ref().len()))
                .collect::<Vec<_>>(),
        )
    })
}

fn old_style_id() -> egui::Id {
    egui::Id::unique("fonts-old-style-figures")
}

/// Whether the current slot's reading face has old-style figures (R-Q11).
pub fn old_style(ctx: &egui::Context) -> bool {
    let slot = SLOT.with(std::cell::Cell::get) as usize;
    ctx.data(|d| d.get_temp::<Vec<bool>>(old_style_id()))
        .and_then(|v| v.get(slot).copied())
        .unwrap_or(false)
}

/// Draws the body in egui's built-in monospace, a wider face, for tests of
/// what a font change remeasures.
#[cfg(test)]
pub fn install_wide_body(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    let mono = defs.families[&FontFamily::Monospace].clone();
    defs.families.insert(family(BODY), mono);
    ctx.set_fonts(defs);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_complete_family_wins_and_named_choice_overrides() {
        let dir = tempfile::tempdir().unwrap();
        for f in [
            "CascadiaMono.ttf",
            "DejaVuSansMono.ttf",
            "DejaVuSansMono-Bold.ttf",
        ] {
            std::fs::write(dir.path().join(f), b"x").unwrap();
        }
        let found = locate(MONO_CANDIDATES, &[dir.path().to_path_buf()]);
        let names: Vec<_> = found.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Cascadia Mono", "DejaVu Sans Mono"]);
        assert_eq!(pick(&found, None).unwrap().name, "DejaVu Sans Mono");
        assert_eq!(
            pick(&found, Some("Cascadia Mono")).unwrap().name,
            "Cascadia Mono"
        );
        assert_eq!(pick(&found, Some("Gone")).unwrap().name, "DejaVu Sans Mono");
        assert!(pick(&[], None).is_none());
    }

    fn face(family: &str, weight: f32, italic: bool, mono: bool, file: &str) -> FaceInfo {
        FaceInfo {
            family: family.into(),
            weight,
            italic,
            mono,
            width: 1.0,
            symbol: false,
            face: (PathBuf::from(file), 0),
        }
    }

    #[test]
    fn faces_group_into_sorted_families_with_the_right_slots() {
        let (body, mono) = group(vec![
            face("Segoe UI", 600.0, false, false, "seguisb"),
            face("Segoe UI", 300.0, false, false, "segoeuil"),
            face("Segoe UI", 400.0, false, false, "segoeui"),
            face("Segoe UI", 700.0, false, false, "segoeuib"),
            face("Segoe UI", 400.0, true, false, "segoeuii"),
            face("Consolas", 400.0, false, true, "consola"),
            face("Consolas", 700.0, false, true, "consolab"),
            face("Arial Black", 900.0, false, false, "ariblk"),
            face("Only Italic", 400.0, true, false, "oi"),
        ]);
        let names: Vec<_> = body.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Arial Black", "Consolas", "Segoe UI"]);
        let slot = |f: &Found, i: usize| {
            f.files[i]
                .as_ref()
                .map(|(p, _)| p.to_string_lossy().into_owned())
        };
        let segoe = &body[2];
        assert_eq!(slot(segoe, 0).as_deref(), Some("segoeui"));
        assert_eq!(slot(segoe, 1).as_deref(), Some("segoeuib"));
        assert_eq!(slot(segoe, 2).as_deref(), Some("segoeuii"));
        assert_eq!(slot(segoe, 3), None);
        // A single heavy face is the regular, not also the bold.
        assert_eq!(slot(&body[0], 0).as_deref(), Some("ariblk"));
        assert_eq!(slot(&body[0], 1), None);
        let mono_names: Vec<_> = mono.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(mono_names, ["Consolas"]);
    }

    #[test]
    fn the_normal_width_face_wins_a_tie_and_symbol_fonts_are_left_out() {
        // Review 05 S9: Bodoni MT Condensed sorts first in the folder.
        let condensed = FaceInfo {
            width: 0.75,
            ..face("Bodoni MT", 400.0, false, false, "BOD_CR")
        };
        // Review 05 S10: a symbol font cannot spell (R-D11).
        let dingbats = FaceInfo {
            symbol: true,
            ..face("Wingdings", 400.0, false, false, "wingding")
        };
        let (body, _) = group(vec![
            condensed,
            face("Bodoni MT", 400.0, false, false, "BOD_R"),
            dingbats,
        ]);
        let names: Vec<_> = body.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Bodoni MT"]);
        let regular = body[0].files[0].as_ref().unwrap();
        assert_eq!(regular.0, PathBuf::from("BOD_R"));
    }
    #[test]
    fn a_file_that_is_not_a_font_is_never_installed() {
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("bad.ttf");
        std::fs::write(&bad, b"definitely not a font").unwrap();
        assert!(load_face(&(bad.clone(), 0)).is_none());
        assert!(read_faces(&bad).is_empty());
        assert!(load_face(&(dir.path().join("missing.ttf"), 0)).is_none());
    }

    /// Review 05 S10: the interface keeps the automatic font when another
    /// reading font is picked.
    #[test]
    fn a_picked_reading_font_leaves_the_interface_alone() {
        let fonts = Available::scan();
        let [a, b, ..] = fonts.body.as_slice() else {
            eprintln!("fewer than two body fonts here; nothing to compare");
            return;
        };
        let width = |body: &Found, ui: &Found, id: FontId| {
            let ctx = egui::Context::default();
            install_ui(&ctx, Some(body), None, std::slice::from_ref(ui), &[], &[]);
            let mut w = 0.0;
            for _ in 0..2 {
                let mut full = ctx.run_ui(egui::RawInput::default(), |ui| {
                    w = ui.fonts_mut(|f| {
                        f.layout_no_wrap("Hamburgefonstiv".into(), id.clone(), egui::Color32::WHITE)
                            .size()
                            .x
                    });
                });
                full.textures_delta.clear();
            }
            w
        };
        let interface = width(b, a, FontId::proportional(13.0));
        assert_eq!(interface, width(a, a, body(13.0)));
        assert_ne!(interface, width(b, a, body(13.0)));
    }

    /// R-O1 rule 2: the interface font is automatic Segoe UI Variable, else
    /// Segoe UI, Inter, Selawik; never the reading font, never a serif.
    #[test]
    fn the_interface_font_is_the_system_sans() {
        let dir = tempfile::tempdir().unwrap();
        let d = [dir.path().to_path_buf()];
        let auto = |d: &[PathBuf]| {
            let f = locate(UI_CANDIDATES, d);
            ui_order(&f, &[], None).first().map(|f| f.name.clone())
        };
        assert_eq!(auto(&d), None, "nothing found: egui's sans");
        std::fs::write(dir.path().join("selawk.ttf"), b"x").unwrap();
        assert_eq!(auto(&d).as_deref(), Some("Selawik"));
        std::fs::write(dir.path().join("segoeui.ttf"), b"x").unwrap();
        assert_eq!(auto(&d).as_deref(), Some("Segoe UI"));
        std::fs::write(dir.path().join("SegUIVar.ttf"), b"x").unwrap();
        assert_eq!(auto(&d).as_deref(), Some("Segoe UI Variable"));
        // Next in line when the first fails to parse.
        let ui = locate(UI_CANDIDATES, &d);
        let names: Vec<_> = ui_order(&ui, &[], None)
            .iter()
            .map(|f| f.name.clone())
            .collect();
        assert_eq!(names, ["Segoe UI Variable", "Segoe UI", "Selawik"]);
        // A picked family, any family, goes first.
        let body = locate(BODY_CANDIDATES, &d);
        let georgia = Found {
            name: "Georgia".into(),
            files: [None, None, None, None],
        };
        let picked = ui_order(&ui, std::slice::from_ref(&georgia), Some("Georgia"));
        assert_eq!(picked[0].name, "Georgia");
        assert!(body.is_empty());
        // UI_CANDIDATES holds no serif.
        assert!(UI_CANDIDATES.iter().all(|c| !c.name.contains("Serif")));
    }

    /// R-Q4b: the reading face picks which list "Automatic" draws from; a
    /// named family wins over both; with no sans installed, serif stands in.
    #[test]
    fn the_reading_face_chooses_the_automatic_list() {
        let dir = tempfile::tempdir().unwrap();
        let d = [dir.path().to_path_buf()];
        for f in ["georgia.ttf", "georgiab.ttf", "verdana.ttf", "verdanab.ttf"] {
            std::fs::write(dir.path().join(f), b"x").unwrap();
        }
        let body = locate(BODY_CANDIDATES, &d);
        let none: Vec<Found> = Vec::new();
        let name = |f: Option<&Found>| f.map(|f| f.name.clone());
        let sans = locate(SANS_CANDIDATES, &d);
        use crate::settings::ReadingFace::{Sans, Serif};
        assert_eq!(
            name(reading(&body, &sans, Serif, None)).as_deref(),
            Some("Georgia")
        );
        assert_eq!(
            name(reading(&body, &sans, Sans, None)).as_deref(),
            Some("Verdana")
        );
        assert_eq!(
            name(reading(&body, &sans, Sans, Some("Georgia"))).as_deref(),
            Some("Georgia"),
            "a named family wins"
        );
        assert_eq!(
            name(reading(&body, &none, Sans, None)).as_deref(),
            Some("Georgia")
        );
        // The sans list in R-Q4b's order.
        let names: Vec<_> = SANS_CANDIDATES.iter().map(|c| c.name).collect();
        assert_eq!(
            names,
            [
                "Verdana",
                "Arial",
                "Helvetica",
                "DejaVu Sans",
                "Liberation Sans",
                "Noto Sans"
            ]
        );
    }
    #[test]
    fn a_slot_names_its_own_families_and_restores() {
        assert_eq!(family(BODY), FontFamily::Name("body".into()));
        let (two, inner, after) = with_slot(2, || {
            let inner = with_slot(1, || family(MONO_BOLD));
            (family(BODY), inner, family(BODY_ITALIC))
        });
        assert_eq!(two, FontFamily::Name("body#2".into()));
        assert_eq!(inner, FontFamily::Name("mono-bold#1".into()));
        assert_eq!(
            after,
            FontFamily::Name("body-italic#2".into()),
            "nesting restores"
        );
        assert_eq!(body(12.0).family, family(BODY), "slot 0 again");
        // Views tell prose from code by the name's start.
        with_slot(3, || {
            let FontFamily::Name(b) = body(10.0).family else {
                panic!()
            };
            let FontFamily::Name(m) = mono(10.0).family else {
                panic!()
            };
            assert!(b.starts_with(BODY) && m.starts_with(MONO), "{b} {m}");
        });
        // Every slot family is installed, so drawing in one never panics.
        let ctx = egui::Context::default();
        install_ui(&ctx, None, None, &[], &[], &[(None, None), (None, None)]);
        let mut full = ctx.run_ui(egui::RawInput::default(), |ui| {
            with_slot(2, || {
                ui.fonts_mut(|f| {
                    f.layout_no_wrap("x".into(), body_bold(12.0), egui::Color32::WHITE)
                });
            });
        });
        full.textures_delta.clear();
    }

    #[test]
    fn a_named_font_that_is_not_installed_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("georgia.ttf"), b"not a font").unwrap();
        let avail = Available {
            body: locate(BODY_CANDIDATES, &[dir.path().to_path_buf()]),
            ..Available::default()
        };
        let mut s = crate::settings::Settings::default();
        assert!(
            missing(&avail, &s).is_empty(),
            "automatic fonts are never missing"
        );
        s.body_font = Some("Xyz".into());
        s.mono_font = Some("Georgia".into());
        assert_eq!(
            missing(&avail, &s),
            [
                "font \"Xyz\" is not installed on this computer",
                "font \"Georgia\" is not installed on this computer"
            ]
        );
        s.body_font = Some("Georgia".into());
        s.mono_font = None;
        assert_eq!(missing(&avail, &s), ["font \"Georgia\" could not be read"]);
    }

    /// R-Q11: the serif reading faces have old-style figures, the sans and
    /// the interface face lining ones, measured from the "3".
    #[cfg(windows)]
    #[test]
    fn old_style_figures_are_measured() {
        let dir = std::path::Path::new(r"C:\Windows\Fonts");
        let old = |f: &str| old_style_figures(&std::fs::read(dir.join(f)).unwrap(), 0);
        assert_eq!(old("constan.ttf"), Some(true));
        assert_eq!(old("georgia.ttf"), Some(true));
        assert_eq!(old("segoeui.ttf"), Some(false));
        assert_eq!(old("verdana.ttf"), Some(false));
        assert_eq!(old_style_figures(b"not a font", 0), None);
    }

    /// Drive test NEW-1: a script the chosen fonts lack draws from a system
    /// face that has it, in the reading, code and interface families, not as
    /// a box. A script whose face this machine lacks is skipped.
    #[test]
    fn other_scripts_draw_from_system_faces() {
        let avail = Available::scan();
        let ctx = egui::Context::default();
        let (body_f, mono_f) = (pick(&avail.body, None), pick(&avail.mono, None));
        install_ui(&ctx, body_f, mono_f, &avail.ui, &[], &[]);
        let dirs = font_dirs();
        let have = |f: &str| dirs.iter().any(|d| d.join(f).is_file());
        let cases = [
            ('\u{4F60}', "msyh.ttc"),      // Chinese
            ('\u{3042}', "YuGothM.ttc"),   // Japanese kana
            ('\u{D55C}', "malgun.ttf"),    // Korean
            ('\u{1F44D}', "seguiemj.ttf"), // emoji
            ('\u{0915}', "Nirmala.ttc"),   // Devanagari
            ('\u{0E01}', "LeelawUI.ttf"),  // Thai
        ];
        let mut checked = 0;
        for (c, file) in cases {
            if !have(file) {
                eprintln!("no {file} here; {c:?} not checked");
                continue;
            }
            checked += 1;
            for id in [body(14.0), mono(14.0), FontId::proportional(14.0)] {
                let mut got = false;
                // A face found for a glyph joins the family on the next pass.
                for _ in 0..2 {
                    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                        got = ui.fonts_mut(|f| f.has_glyph(&id, c));
                    });
                    out.textures_delta.clear();
                }
                assert!(got, "{c:?} in {:?} is a box", id.family);
            }
        }
        eprintln!("{checked} scripts checked");
        // The caret, clicks and edits count one glyph per char: with Arabic
        // or Hebrew drawn, egui 0.38 lost count (23 chars made 33 glyphs).
        let text = "Emoji \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} \u{1F1EF}\u{1F1F5} \
                    \u{4F60}\u{597D} \u{0928}\u{092E}\u{0938}\u{094D}\u{0924}\u{0947} \
                    \u{0E2A}\u{0E27}\u{0E31}\u{0E2A}\u{0E14}\u{0E35}\n\
                    Arabic: \u{0645}\u{0631}\u{062D}\u{0628}\u{0627} \
                    \u{0628}\u{0627}\u{0644}\u{0639}\u{0627}\u{0644}\u{0645} \
                    \u{05E9}\u{05DC}\u{05D5}\u{05DD} x";
        for id in [body(14.0), mono(14.0), FontId::proportional(14.0)] {
            let mut n = 0;
            for _ in 0..2 {
                let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    let g = ui.fonts_mut(|f| {
                        f.layout_no_wrap(text.into(), id.clone(), egui::Color32::WHITE)
                    });
                    n = g
                        .rows
                        .iter()
                        .map(|r| r.char_count_including_newline().0)
                        .sum();
                });
                out.textures_delta.clear();
            }
            assert_eq!(n, text.chars().count(), "{:?} lost count", id.family);
        }
    }

    /// Startup cost of the fonts (NEW-1): installing them and the first
    /// frame of Latin text, then the first frame that needs other scripts.
    #[test]
    #[ignore = "benchmark; cargo test --release bench_font_fallback -- --ignored --nocapture"]
    fn bench_font_fallback() {
        let frame = |ctx: &egui::Context, s: &str| {
            let t = std::time::Instant::now();
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.label(egui::RichText::new(s).font(body(16.0)));
                ui.label(egui::RichText::new(s).font(mono(14.0)));
            });
            out.textures_delta.clear();
            t.elapsed().as_secs_f64() * 1e3
        };
        for _ in 0..3 {
            let t = std::time::Instant::now();
            let avail = Available::scan();
            let ctx = egui::Context::default();
            let (b, m) = (pick(&avail.body, None), pick(&avail.mono, None));
            install_ui(&ctx, b, m, &avail.ui, &[], &[]);
            let install = t.elapsed().as_secs_f64() * 1e3;
            let latin = frame(&ctx, "The quick brown fox jumps over the lazy dog.");
            let other = frame(
                &ctx,
                "\u{4F60}\u{597D} \u{1F44D} \u{0628} \u{0915} \u{0E01}",
            );
            let again = frame(
                &ctx,
                "\u{4F60}\u{597D} \u{1F44D} \u{0628} \u{0915} \u{0E01}",
            );
            eprintln!(
                "  install {install:.1} ms, first Latin frame {latin:.1} ms, \
                 first other-script frame {other:.1} ms, next {again:.1} ms"
            );
        }
    }

    /// On this machine (Windows), the automatic interface font is a Segoe face
    /// that egui's parser accepts.
    #[cfg(windows)]
    #[test]
    fn the_windows_interface_font_is_segoe() {
        let ui = locate(UI_CANDIDATES, &font_dirs());
        let first = ui_order(&ui, &[], None)
            .into_iter()
            .find(|f| f.files[0].as_ref().and_then(load_face).is_some())
            .unwrap();
        assert!(first.name.starts_with("Segoe UI"), "{}", first.name);
    }
}
