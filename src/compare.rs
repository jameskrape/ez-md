//! Theme and profile comparison, driven by an agent (R-T1, R-T1c): `ez-md
//! --compare a.json b.json [c.json] [file.md]` shows the active document's
//! Read view once per candidate, side by side, each at its real font, size
//! and measure; when they do not fit, one at a time. A candidate is a theme
//! (a file or a name) or a profile file (settings a Read column shows). The
//! person picks one with a click or 1, 2, 3 (Enter keeps the focused one, Esc
//! cancels); the app saves the pick into the active profile and reports in
//! `compare-result.json`.

use crate::config::runtime::Runtime;
use crate::config::themes::Library;
use crate::config::{meta, profiles};
use crate::doc::Document;
use crate::fonts::{self, Available, Found};
use crate::settings::Settings;
use crate::theme::Palette;
use crate::toast::Toast;
use crate::views::{self, Env};
use eframe::egui::{
    self, Color32, FontId, Key, Modifiers, Rect, ScrollArea, Stroke, UiBuilder, pos2, vec2,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::io;
use std::path::{Path, PathBuf};

/// What the app reports in the config dir, for the agent to poll.
pub const RESULT_FILE: &str = "compare-result.json";
/// Candidates a comparison takes.
pub const MIN: usize = 2;
pub const MAX: usize = 3;

/// A parsed `--compare` command line.
#[derive(Debug, PartialEq)]
pub struct Args {
    /// Theme files (paths ending in `.json`) or theme names, as given.
    pub candidates: Vec<String>,
    /// The document to compare on; the active tab when none.
    pub file: Option<PathBuf>,
}

/// Reads `--compare a b [c] [file.md]`. `None` when the command line is not a
/// comparison. An argument ending in `.json` is a theme file; one with another
/// extension or a folder in it is the document; anything else is a theme name.
pub fn parse(args: &[String]) -> Option<Result<Args, Vec<String>>> {
    let (first, rest) = args.split_first()?;
    if first != "--compare" {
        return None;
    }
    let (mut candidates, mut files) = (Vec::new(), Vec::new());
    for a in rest {
        let doc = !is_file(a) && (Path::new(a).extension().is_some() || a.contains(['/', '\\']));
        match doc {
            true => files.push(PathBuf::from(a)),
            false => candidates.push(a.clone()),
        }
    }
    let mut errors = Vec::new();
    if !(MIN..=MAX).contains(&candidates.len()) {
        errors.push(format!(
            "--compare takes 2 or 3 candidates (theme or profile files ending in .json, or theme names), got {}",
            candidates.len()
        ));
    }
    if files.len() > 1 {
        errors.push(format!("--compare takes one document, got {}", files.len()));
    }
    Some(match errors.is_empty() {
        true => Ok(Args {
            candidates,
            file: files.pop(),
        }),
        false => Err(errors),
    })
}

/// For `main`: a comparison that cannot start writes state `error` with its
/// reasons and ends the process with exit code 2; a good one writes `pending`
/// (so an agent never reads a stale result) and returns the document and the
/// candidates, theme files made absolute.
pub fn check_or_exit(
    config: Option<&Path>,
    parsed: Result<Args, Vec<String>>,
) -> (Option<PathBuf>, Vec<String>) {
    let checked = parsed.map_err(|r| (r, Vec::new())).and_then(|a| {
        let candidates = absolute(&a.candidates);
        let mut n = Vec::new();
        let lib = config.map_or_else(Library::default, |d| {
            Library::load(&crate::config::themes::dir(d), &mut n)
        });
        let current = Settings::default();
        let palette_of = |s: &Settings, n: &mut Vec<String>| lib.palette(s, n);
        let mut avail = Available::scan();
        match resolve(&lib, &current, &palette_of, &mut avail, &candidates) {
            Ok(_) => Ok((a.file, candidates)),
            Err(r) => Err((r, candidates)),
        }
    });
    let given = |o: &Outcome| {
        if let Some(d) = config {
            let _ = o.write(d);
        }
    };
    match checked {
        Ok((file, candidates)) => {
            given(&Outcome::new(State::Pending, &candidates));
            (file, candidates)
        }
        Err((reasons, candidates)) => {
            let mut o = Outcome::new(State::Error, &candidates);
            o.reasons = reasons;
            given(&o);
            eprintln!("ez-md: {}", o.reasons.join("\nez-md: "));
            std::process::exit(2);
        }
    }
}

/// Theme files as absolute paths, since the window that reads them may run
/// from another folder; names pass through.
pub fn absolute(candidates: &[String]) -> Vec<String> {
    candidates
        .iter()
        .map(|c| match is_file(c) {
            true => std::path::absolute(c).map_or_else(|_| c.clone(), |p| p.display().to_string()),
            false => c.clone(),
        })
        .collect()
}

fn is_file(c: &str) -> bool {
    Path::new(c)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
}

/// One theme or profile on offer.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    /// As the agent gave it: a path or a name.
    pub source: String,
    pub name: String,
    pub palette: Palette,
    /// The theme file; `None` for a theme the library already has by name,
    /// and for a profile file.
    pub path: Option<PathBuf>,
    /// The settings keys a pick writes; empty for a theme (R-T1c).
    pub patch: Map<String, Value>,
    /// The settings the column draws with: the current ones, `patch` laid over.
    pub settings: Settings,
    /// The reading and code families those settings resolve to.
    pub body: Option<Found>,
    pub mono: Option<Found>,
    /// Its font slot: 0 when its families are the app's own, else its 1-based
    /// place (R-T1c).
    pub slot: u8,
}

impl Candidate {
    /// How many colour vision check findings its palette has.
    pub fn findings(&self) -> usize {
        crate::vision::check(&self.palette).len()
    }

    /// A profile candidate: settings keys rather than a palette.
    pub fn is_profile(&self) -> bool {
        !self.patch.is_empty()
    }

    /// The theme it shows, by name.
    fn theme(&self) -> &str {
        match self.is_profile() {
            true => &self.settings.theme,
            false => &self.name,
        }
    }
}

/// What a candidate `.json` is (R-T1c).
#[derive(Debug, PartialEq)]
enum Kind {
    Theme,
    Profile,
}

fn first(path: &str) -> &str {
    path.split('.').next().unwrap_or(path)
}

/// A file with palette roles or `base` is a theme file; one with settings keys
/// a profile candidate; anything else a theme file, so its errors are the
/// theme loader's. The reason says when a theme file also holds settings.
fn kind(o: &Map<String, Value>) -> (Kind, Option<String>) {
    let keys: Vec<&str> = o
        .keys()
        .map(String::as_str)
        .filter(|k| *k != "name")
        .collect();
    let role = |k: &str| k == "base" || meta::PALETTE.iter().any(|(p, ..)| first(p) == k);
    let setting = |k: &str| meta::SETTINGS.iter().any(|m| first(m.path) == k);
    if keys.iter().any(|k| role(k)) {
        let columns = meta::column_keys();
        let mixed = keys.iter().any(|k| columns.contains(k));
        let why = mixed.then(|| {
            "mixes palette roles with settings; put the roles under \"colors\"".to_owned()
        });
        return (Kind::Theme, why);
    }
    match keys.iter().any(|k| setting(k)) {
        true => (Kind::Profile, None),
        false => (Kind::Theme, None),
    }
}

/// The JSON object in a candidate file, when it reads as one.
fn read_object(path: &Path) -> Option<Map<String, Value>> {
    let bytes = std::fs::read(path).ok()?;
    let json = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    match serde_json::from_slice(json) {
        Ok(Value::Object(o)) => Some(o),
        _ => None,
    }
}

/// Resolves every candidate, or says what is wrong with each bad one. A
/// profile candidate is refused for any key a Read column does not show, any
/// value the loader would have to correct, a theme that is not installed and a
/// font that is not (R-T1c); there is never a fallback.
/// `current` is the settings in effect, `palette_of` the palette some
/// settings give (with any notice it raises).
pub fn resolve(
    lib: &Library,
    current: &Settings,
    palette_of: &dyn Fn(&Settings, &mut Vec<String>) -> Palette,
    avail: &mut Available,
    sources: &[String],
) -> Result<Vec<Candidate>, Vec<String>> {
    let (mut out, mut errors) = (Vec::new(), Vec::new());
    let own = |avail: &Available, s: &Settings| {
        (
            fonts::reading(
                &avail.body,
                &avail.sans,
                s.reading_face,
                s.body_font.as_deref(),
            )
            .cloned(),
            fonts::pick(&avail.mono, s.mono_font.as_deref()).cloned(),
        )
    };
    for src in sources {
        let theme = |name: String, palette: Palette, path: Option<PathBuf>| Candidate {
            source: src.clone(),
            name,
            palette,
            path,
            patch: Map::new(),
            settings: current.clone(),
            body: None,
            mono: None,
            slot: 0,
        };
        if !is_file(src) {
            match lib
                .themes
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(src.trim()))
            {
                Some((name, palette)) => out.push(theme(name.clone(), *palette, None)),
                None => errors.push(format!(
                    "{src}: no theme by that name (give a .json file, or Light, Dark, Sepia, Dracula, High contrast)"
                )),
            }
            continue;
        }
        let path = Path::new(src);
        let obj = read_object(path);
        let (k, mixed) = obj.as_ref().map_or((Kind::Theme, None), kind);
        if k == Kind::Theme {
            match lib.candidate(path) {
                Ok((name, palette)) => out.push(theme(name, palette, Some(path.to_path_buf()))),
                Err(e) => errors.extend(e),
            }
            errors.extend(mixed.map(|m| format!("{src}: {m}")));
            continue;
        }
        let mut o = obj.unwrap_or_default();
        o.remove("$schema");
        let name = match o.remove("name") {
            Some(Value::String(n)) if !n.trim().is_empty() => n.trim().to_owned(),
            _ => path
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        };
        let mut reasons = Vec::new();
        let mut paths = Vec::new();
        meta::leaves(&Value::Object(o.clone()), "", &mut paths);
        let allowed = meta::column_keys().join(", ");
        for p in paths {
            if !meta::find(&p).is_some_and(|m| m.column) {
                reasons.push(format!(
                    "{src}: \"{p}\" cannot be compared. A candidate may set only: {allowed}"
                ));
            }
        }
        if reasons.is_empty() {
            let named = o.get("theme").and_then(Value::as_str);
            if named.is_some_and(crate::config::runtime::is_system) {
                reasons.push(format!(
                    "{src}: theme \"System\" cannot be compared; name Light or Dark"
                ));
            } else if let Some(t) = named.filter(|t| lib.get(t).is_none()) {
                reasons.push(format!(
                    "{src}: theme \"{t}\" is not installed; name a built-in theme or one in themes"
                ));
            }
        }
        if !reasons.is_empty() {
            errors.extend(reasons);
            continue;
        }
        let patch = Value::Object(o.clone());
        let settings = crate::config::overlay(current, &patch, src, &mut reasons);
        let palette = match o.contains_key("theme") || o.contains_key("colors") {
            true => palette_of(&settings, &mut reasons),
            false => palette_of(current, &mut Vec::new()),
        };
        let unknown = |n: &Option<String>| n.as_deref().is_some_and(|n| !avail.has(n));
        if unknown(&settings.body_font) || unknown(&settings.mono_font) {
            avail.finish_scan();
        }
        for m in fonts::missing(avail, &settings) {
            reasons.push(format!("{src}: {m}"));
        }
        if !reasons.is_empty() {
            errors.extend(reasons);
            continue;
        }
        let (body, mono) = own(avail, &settings);
        out.push(Candidate {
            source: src.clone(),
            name,
            palette,
            path: None,
            patch: o,
            settings,
            body,
            mono,
            slot: 0,
        });
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    // Theme candidates draw in the app's fonts; a candidate whose families
    // differ from them gets its own slot.
    let mine = own(avail, current);
    for (i, c) in out.iter_mut().enumerate() {
        if !c.is_profile() {
            (c.body, c.mono) = mine.clone();
        }
        if (c.body.as_ref(), c.mono.as_ref()) != (mine.0.as_ref(), mine.1.as_ref()) {
            c.slot = i as u8 + 1;
        }
    }
    Ok(out)
}

/// Whether every column fits side by side at its real size: each candidate's
/// measure within Read's room in a column `area / n` wide (R-T1c).
pub fn fits(area: f32, measures: &[f32]) -> bool {
    let w = (area / measures.len().max(1) as f32).floor();
    measures.iter().all(|m| *m <= views::reading_room(w))
}

/// The settings that set type: everything but the colours and what the app
/// keeps for itself.
fn type_key(c: &Candidate) -> (Value, Option<&str>, Option<&str>) {
    let mut v = crate::config::json_of(&c.settings);
    if let Value::Object(o) = &mut v {
        for k in ["theme", "colors"].iter().chain(profiles::KEEP.iter()) {
            o.remove(*k);
        }
    }
    (
        v,
        c.body.as_ref().map(|f| f.name.as_str()),
        c.mono.as_ref().map(|f| f.name.as_str()),
    )
}

/// Whether the candidates differ in more than colour.
fn type_differs(c: &[Candidate]) -> bool {
    c.windows(2).any(|w| type_key(&w[0]) != type_key(&w[1]))
}

/// How the candidates share the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layout {
    /// Side by side (R-T1a).
    Columns,
    /// One at a time, full window, chosen by the header cells (R-T1c).
    Flip,
}

/// What each candidate's header names besides its own name: only what
/// differs between the candidates, in a fixed order (R-T1c).
pub fn facts(c: &[Candidate]) -> Vec<Vec<String>> {
    let differs = |f: &dyn Fn(&Candidate) -> String| c.windows(2).any(|w| f(&w[0]) != f(&w[1]));
    let font = |c: &Candidate| c.body.as_ref().map_or(String::new(), |f| f.name.clone());
    let mono = |c: &Candidate| c.mono.as_ref().map_or(String::new(), |f| f.name.clone());
    let size = |c: &Candidate| c.settings.base_size.to_string();
    let width = |c: &Candidate| c.settings.line_width.to_string();
    let colors = |c: &Candidate| Value::Object(c.settings.colors.clone()).to_string();
    let theme = |c: &Candidate| c.theme().to_owned();
    let handled = [
        "theme",
        "colors",
        "body_font",
        "reading_face",
        "mono_font",
        "base_size",
        "line_width",
    ];
    let rows: Vec<&meta::Meta> = meta::SETTINGS
        .iter()
        .filter(|m| m.column && !handled.contains(&m.path))
        .collect();
    let at = |c: &Candidate, path: &str| {
        let v = crate::config::json_of(&c.settings);
        path.split('.').fold(&v, |v, k| &v[k]).to_string()
    };
    let (d_theme, d_font, d_size, d_width, d_mono, d_colors) = (
        differs(&theme),
        differs(&font),
        differs(&size),
        differs(&width),
        differs(&mono),
        differs(&colors),
    );
    c.iter()
        .map(|x| {
            let mut out = Vec::new();
            if d_theme && x.is_profile() {
                out.push(x.theme().to_owned());
            }
            match (d_font, d_size) {
                (true, true) => out.push(format!("{} {} pt", font(x), size(x))),
                (true, false) => out.push(font(x)),
                (false, true) => out.push(format!("{} pt", size(x))),
                _ => {}
            }
            if d_width {
                out.push(format!("{} characters", width(x)));
            }
            if d_mono {
                out.push(format!("code in {}", mono(x)));
            }
            if d_colors && !x.settings.colors.is_empty() {
                out.push("custom colors".to_owned());
            }
            for m in &rows {
                if differs(&|c: &Candidate| at(c, m.path)) {
                    out.push(format!("{} {}", m.label.to_lowercase(), at(x, m.path)));
                }
            }
            out
        })
        .collect()
}

/// The header's texts beside the name: the facts (after the name) and the
/// text on the right (the hint when focused, else the colour vision note).
/// `room` is the width after the name and the side paddings. Focused: the
/// shortest hint is reserved, then the most facts that fit, then the hint
/// grows into what is left; unfocused: facts first, then the note.
pub fn header_text(
    room: f32,
    facts: &[String],
    hints: &[String],
    note: Option<String>,
    focused: bool,
    width: &dyn Fn(&str) -> f32,
) -> (Option<String>, Option<String>) {
    const GAP: f32 = 12.0;
    const RIGHT_GAP: f32 = 24.0;
    let right_w = |s: &str| width(s) + RIGHT_GAP;
    let reserve = match focused {
        true => hints.last().map(|h| right_w(h)).filter(|w| *w <= room),
        false => None,
    };
    let mut shown = None;
    for n in (1..=facts.len()).rev() {
        let t = facts[..n].join(", ");
        if width(&t) + GAP <= room - reserve.unwrap_or(0.0) {
            shown = Some(t);
            break;
        }
    }
    let left = room - shown.as_deref().map_or(0.0, |t| width(t) + GAP);
    let right = match focused {
        true => hints.iter().find(|h| right_w(h) <= left).cloned(),
        false => note.filter(|n| right_w(n) <= left),
    };
    (shown, right)
}

/// The focused header's instructions, longest first. `current` is what Esc
/// keeps.
pub fn hints(current: &str, n: usize, flip: bool) -> [String; 3] {
    match flip {
        false => [
            format!("Click again or press Enter to keep, Esc keeps {current}"),
            "Click again or Enter to keep".into(),
            "Enter to keep".into(),
        ],
        true => {
            let digits = (1..=n)
                .map(|d| d.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            [
                format!("{digits} to switch, Enter to keep, Esc keeps {current}"),
                format!("{digits} switch, Enter keeps"),
                "Enter to keep".into(),
            ]
        }
    }
}

/// The focused header's instruction: the longest that fits in `room`
/// (`header_text` applies the same rule beside the facts).
#[cfg(test)]
pub fn hint(current: &str, room: f32, flip: bool, width: impl Fn(&str) -> f32) -> Option<String> {
    hints(current, 3, flip)
        .into_iter()
        .find(|h| width(h) <= room)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Pending,
    Picked,
    Cancelled,
    Error,
}

/// The contents of `compare-result.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub state: State,
    /// The theme name now set, or the profile candidate's name, once picked.
    pub picked: Option<String>,
    /// The candidates as given.
    pub candidates: Vec<String>,
    /// Why the comparison could not start (state `error`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<String>,
    /// Colour vision check findings by candidate name; clean ones are left out.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub colour_checks: std::collections::BTreeMap<String, Vec<String>>,
    /// What the pick saved, as a partial settings object (R-G1 shape).
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub written: Map<String, Value>,
    /// What those keys were before: merging it back undoes the pick.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub before: Map<String, Value>,
    /// The profile written to; absent for the base settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// Paths in `written` the profile did not hold before: delete them, not
    /// merge `before`, for an exact restore.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub absent: Vec<String>,
}

impl Outcome {
    pub fn new(state: State, candidates: &[String]) -> Outcome {
        Outcome {
            state,
            picked: None,
            candidates: candidates.to_vec(),
            reasons: Vec::new(),
            colour_checks: Default::default(),
            written: Map::new(),
            before: Map::new(),
            profile: None,
            absent: Vec::new(),
        }
    }

    /// With the colour vision check of each candidate.
    pub fn checked(mut self, cands: &[Candidate]) -> Outcome {
        for c in cands {
            let found = crate::vision::check(&c.palette);
            if !found.is_empty() {
                self.colour_checks.insert(c.name.clone(), found);
            }
        }
        self
    }

    /// Writes `compare-result.json` in `dir` atomically.
    pub fn write(&self, dir: &Path) -> io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        crate::doc::write_atomic(&dir.join(RESULT_FILE), json.as_bytes())
    }
}

/// Puts a picked theme where the library finds it and returns the name to set
/// in `theme`. A built-in or named theme, a file already in `themes/`, or one
/// whose name and colors are installed already, are not copied. A copy never
/// overwrites a different file (it gets `-2`, `-3` ...), and a name another
/// theme has gets ` 2`, ` 3` ... Candidates are never deleted.
pub fn install(config: &Path, lib: &Library, c: &Candidate) -> io::Result<String> {
    let Some(src) = &c.path else {
        return Ok(c.name.clone());
    };
    let themes = crate::config::themes::dir(config);
    let canon = |p: &Path| p.canonicalize().ok();
    let inside = canon(&themes).is_some() && src.parent().and_then(canon) == canon(&themes);
    if inside {
        return Ok(c.name.clone());
    }
    // The first of "Paper", "Paper 2", ... that is free, unless one of them is
    // this very theme already (picked before).
    let mut name = c.name.clone();
    for n in 2.. {
        match lib.get(&name) {
            Some(p) if *p == c.palette => return Ok(name),
            Some(_) => name = format!("{} {n}", c.name),
            None => break,
        }
    }
    let mut bytes = std::fs::read(src)?;
    if name != c.name {
        let json = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
        let mut v: serde_json::Value = serde_json::from_slice(json).map_err(io::Error::other)?;
        v["name"] = name.clone().into();
        bytes = serde_json::to_string_pretty(&v)
            .map_err(io::Error::other)?
            .into_bytes();
    }
    let stem = src
        .file_stem()
        .map_or("theme".into(), |s| s.to_string_lossy().into_owned());
    std::fs::create_dir_all(&themes)?;
    let mut target = themes.join(format!("{stem}.json"));
    for n in 2.. {
        match std::fs::read(&target) {
            Ok(old) if old == bytes => return Ok(name),
            Ok(_) => target = themes.join(format!("{stem}-{n}.json")),
            Err(_) => break,
        }
    }
    crate::doc::write_atomic(&target, &bytes)?;
    Ok(name)
}

/// What a pick did (R-T1c): the settings now in effect, and for the result
/// file what was written, what it replaced, and where.
#[derive(Debug)]
pub struct Picked {
    pub settings: Settings,
    pub written: Map<String, Value>,
    pub before: Map<String, Value>,
    /// The active profile the keys went into; `None` for the base.
    pub profile: Option<String>,
    pub absent: Vec<String>,
}

/// Keeps `c`: a theme is copied in and set; a profile candidate's keys are
/// merged. Either way the change goes into the active profile (or the base,
/// R-G1) and is saved at once. The app never creates, names, switches or
/// deletes a profile (R-H2).
pub fn pick(rt: &mut Runtime, current: &Settings, c: &Candidate) -> io::Result<Picked> {
    let dir = rt
        .dir
        .clone()
        .ok_or_else(|| io::Error::other("there is no config folder"))?;
    // Save the app's own changes first; an outside change wins (R-H5).
    let mut now = current.clone();
    rt.commit(&mut now);
    if let Some(s) = rt.save(&now)? {
        now = s;
    }
    let mut patch = c.patch.clone();
    if !c.is_profile() {
        let name = install(&dir, &rt.library, c)?;
        // The copy is a change on disk: saving now rereads the library with
        // it (R-H5) instead of writing. With nothing copied, reread by hand.
        now = match rt.save(&now)? {
            Some(s) => s,
            None => {
                let mut s = rt.read();
                s.session = now.session.clone();
                s.window = now.window;
                s
            }
        };
        patch = Map::from_iter([("theme".to_owned(), Value::String(name))]);
    }
    let profile = now.profile.clone();
    let stored = |rt: &Runtime| {
        let p = profile.as_ref().and_then(|p| rt.base.profiles.get(p));
        Value::Object(p.cloned().unwrap_or_default())
    };
    let held = stored(rt);
    let mut next = crate::config::overlay(&now, &Value::Object(patch), &c.name, &mut Vec::new());
    rt.commit(&mut next);
    // Changed on disk again in between: the disk wins, as everywhere.
    let after = rt.save(&next)?.unwrap_or(next);
    let (a, b) = (crate::config::json_of(&after), crate::config::json_of(&now));
    let written = crate::config::diff(&a, &b, &profiles::KEEP);
    let before = crate::config::diff(&b, &a, &profiles::KEEP);
    let mut absent = Vec::new();
    if profile.is_some() {
        let mut paths = Vec::new();
        meta::leaves(&Value::Object(written.clone()), "", &mut paths);
        absent = (paths.into_iter())
            .filter(|p| p.split('.').try_fold(&held, |v, k| v.get(k)).is_none())
            .collect();
    }
    Ok(Picked {
        settings: after,
        written,
        before,
        profile,
        absent,
    })
}

/// What the person chose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    Pick(usize),
    Cancel,
}

/// The open comparison: one column per candidate, or one at a time.
pub struct View {
    pub candidates: Vec<Candidate>,
    /// The candidate Enter keeps (and, in a flip, the one shown); Left,
    /// Right and Tab move it.
    pub focus: usize,
    /// One Read copy of the active document per candidate.
    docs: Vec<Document>,
    /// The shared scroll offset.
    offset: f32,
    /// The layout last drawn, for the keys.
    flip: bool,
    /// What Esc keeps, as the hint names it.
    current: String,
}

/// What a key does in a comparison of `n` candidates with `focus` focused.
/// In a flip a digit shows that candidate; in columns it keeps it.
pub fn react(key: Key, shift: bool, n: usize, flip: bool, focus: &mut usize) -> Option<Choice> {
    let digit = [Key::Num1, Key::Num2, Key::Num3]
        .iter()
        .position(|k| *k == key);
    match key {
        _ if flip && digit.is_some_and(|d| d < n) => {
            *focus = digit.unwrap_or(*focus);
            None
        }
        _ if digit.is_some_and(|d| d < n) => digit.map(Choice::Pick),
        Key::Enter => Some(Choice::Pick(*focus)),
        Key::Escape => Some(Choice::Cancel),
        Key::ArrowRight => {
            *focus = (*focus + 1).min(n - 1);
            None
        }
        Key::ArrowLeft => {
            *focus = focus.saturating_sub(1);
            None
        }
        Key::Tab => {
            *focus = (*focus + if shift { n - 1 } else { 1 }) % n;
            None
        }
        _ => None,
    }
}

/// A click on column `i` (or, in a flip, header cell `i`).
/// The first click on a column focuses it; a click on the focused one keeps
/// it. The window is never raised for a comparison, so the first click may
/// only be bringing it forward.
pub fn click(i: usize, focus: &mut usize) -> Option<Choice> {
    if *focus == i {
        return Some(Choice::Pick(i));
    }
    *focus = i;
    None
}

const KEYS: [Key; 8] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Enter,
    Key::Escape,
    Key::ArrowLeft,
    Key::ArrowRight,
    Key::Tab,
];

/// A candidate's families as names, to tell when its fonts are installed.
pub type SlotNames = (Option<String>, Option<String>);

impl View {
    /// `current` is the theme in effect, for the hint.
    pub fn new(candidates: Vec<Candidate>, current: &str) -> View {
        // A colour-only comparison names the theme Esc keeps; otherwise the
        // person keeps everything they have.
        let current = match type_differs(&candidates) {
            true => "what you have".to_owned(),
            false => current.to_owned(),
        };
        View {
            candidates,
            focus: 0,
            docs: Vec::new(),
            offset: 0.0,
            flip: false,
            current,
        }
    }

    /// The candidates as the agent gave them, for `compare-result.json`.
    pub fn sources(&self) -> Vec<String> {
        self.candidates.iter().map(|c| c.source.clone()).collect()
    }

    /// The font slots the columns draw with, slot `i + 1` at `i`; a candidate
    /// in the app's own fonts asks for none.
    pub fn slots(&self) -> Vec<fonts::Slot<'_>> {
        let any = self.candidates.iter().any(|c| c.slot > 0);
        (self.candidates.iter())
            .filter(|_| any)
            .map(|c| match c.slot {
                0 => (None, None),
                _ => (c.body.as_ref(), c.mono.as_ref()),
            })
            .collect()
    }

    /// The slots by name, as the app records what it installed.
    pub fn slot_names(&self) -> Vec<SlotNames> {
        let name = |f: Option<&Found>| f.map(|f| f.name.clone());
        (self.slots().into_iter())
            .map(|(b, m)| (name(b), name(m)))
            .collect()
    }

    /// Whether the fonts this comparison draws with are in place: `installed`
    /// is what the app installed, and only a later frame can draw with them.
    pub fn ready(&self, installed: &[SlotNames]) -> bool {
        self.slot_names() == installed
    }

    /// Takes the comparison's keys before any shortcut sees them. Plain keys
    /// only, so Ctrl+Tab and the like keep their meaning.
    pub fn keys(&mut self, ctx: &egui::Context) -> Option<Choice> {
        let (n, flip) = (self.candidates.len(), self.flip);
        ctx.input_mut(|i| {
            let shift = i.modifiers.shift;
            let mods = if shift {
                Modifiers::SHIFT
            } else {
                Modifiers::NONE
            };
            KEYS.iter().find_map(|&k| {
                (i.consume_key(mods, k))
                    .then(|| react(k, shift, n, flip, &mut self.focus))
                    .flatten()
            })
        })
    }

    /// Columns when every candidate fits at its real size, else a flip; a
    /// colour-only comparison always keeps its columns (R-T1a).
    pub fn layout(&self, ui: &egui::Ui, area: f32) -> Layout {
        if !type_differs(&self.candidates) {
            return Layout::Columns;
        }
        let measures: Vec<f32> = (self.candidates.iter())
            .map(|c| {
                fonts::with_slot(c.slot, || {
                    views::column_width(ui, &c.settings, f32::INFINITY)
                })
            })
            .collect();
        match fits(area, &measures) {
            true => Layout::Columns,
            false => Layout::Flip,
        }
    }

    /// Draws the comparison over the document area. A click on a column (in
    /// a flip, on a header cell) focuses it, a second click keeps it.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        active: Option<&Document>,
        settings: &Settings,
        toast: &mut Toast,
    ) -> Option<Choice> {
        let area = ui.max_rect();
        let n = self.candidates.len();
        // Keep one fresh Read copy per candidate of the active tab.
        let stale = |d: &Document| active.is_none_or(|a| a.text != d.text || a.path != d.path);
        if self.docs.len() != n || self.docs.iter().any(stale) {
            self.docs = active.map_or_else(Vec::new, |a| (0..n).map(|_| a.preview()).collect());
        }
        self.flip = self.layout(ui, area.width()) == Layout::Flip;
        let all = facts(&self.candidates);
        let width = (area.width() / n as f32).floor();
        let cell = |i: usize| {
            let left = area.left() + width * i as f32;
            let right = if i + 1 == n {
                area.right()
            } else {
                left + width
            };
            Rect::from_x_y_ranges(left..=right, area.y_range())
        };
        let bodies: Vec<(usize, Rect)> = match self.flip {
            true => vec![(self.focus, area)],
            false => (0..n).map(|i| (i, cell(i))).collect(),
        };
        let mut choice = None;
        let mut scrolled = None;
        for (i, rect) in bodies {
            let c = &self.candidates[i];
            let pal = &c.palette;
            let mut col = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(("compare", i)));
            col.style_mut().visuals = crate::theme::visuals(pal, &settings.layout);
            col.painter().rect_filled(rect, 0.0, pal.page.0);
            let top = rect.top() + settings.bar.height;
            let body = Rect::from_min_max(pos2(rect.left(), top), rect.max);
            let mut body_ui = col.new_child(UiBuilder::new().max_rect(body));
            let mut env = Env {
                pal,
                settings: &c.settings,
                toast: &mut *toast,
                find_highlight: None,
                find_scroll: false,
            };
            // The frame fill is what the scroll fade blends toward.
            let docs = &mut self.docs;
            let out = fonts::with_slot(c.slot, || {
                egui::Frame::new()
                    .fill(pal.page.0)
                    .show(&mut body_ui, |ui| {
                        ScrollArea::vertical()
                            .id_salt(("compare-scroll", i))
                            .auto_shrink(false)
                            .vertical_scroll_offset(self.offset)
                            .show(ui, |ui| match docs.get_mut(i) {
                                Some(doc) => column(ui, doc, &mut env),
                                None => views::empty(ui, pal, &settings.shortcuts),
                            })
                    })
                    .inner
            });
            if out.state.clamped_offset().y != self.offset {
                scrolled = Some(out.state.clamped_offset().y);
            }
            // The page is a preview: a cover laid over it after its content
            // takes every click and drag, so no link opens and no Copy or
            // task box answers. The scroll bar strip stays uncovered and is
            // not a column click; the wheel scrolls under the cover. In a
            // flip the cover picks nothing: the header cells do.
            let sc = col.spacing().scroll;
            let bar =
                sc.bar_width.max(sc.floating_width) + sc.bar_inner_margin + sc.bar_outer_margin;
            let from = if self.flip { top } else { rect.top() };
            let cover =
                Rect::from_x_y_ranges(rect.left()..=rect.right() - bar, from..=rect.bottom());
            let resp = ui.interact(
                cover,
                egui::Id::unique(("compare-cover", i)),
                egui::Sense::click_and_drag(),
            );
            if resp.clicked() && !self.flip {
                choice = click(i, &mut self.focus);
            }
        }
        for (i, facts) in all.iter().enumerate() {
            let head = Rect::from_min_size(cell(i).min, vec2(cell(i).width(), settings.bar.height));
            let hovered = ui.rect_contains_pointer(match self.flip {
                true => head,
                false => cell(i),
            });
            let c = &self.candidates[i];
            let hints = hints(&self.current, n, self.flip);
            let look = Head {
                i,
                hovered,
                focused: i == self.focus,
                facts,
                hints: &hints,
            };
            header(ui, head, c, look, settings);
            if self.flip {
                let resp = ui.interact(
                    head,
                    egui::Id::unique(("compare-head", i)),
                    egui::Sense::click(),
                );
                if resp.clicked() {
                    choice = click(i, &mut self.focus);
                }
            }
        }
        if !self.flip {
            let pages: Vec<_> = self.candidates.iter().map(|c| c.palette.page.0).collect();
            for i in dividers(&pages) {
                let pal = &self.candidates[i].palette;
                let rule = pal.bar.0.lerp_to_gamma(pal.ink.0, 0.12);
                let x = cell(i).left();
                ui.painter()
                    .vline(x, area.y_range(), Stroke::new(1.0, rule));
            }
        }
        if let Some(y) = scrolled {
            self.offset = y;
            ui.ctx().request_repaint();
        }
        choice
    }
}

/// The columns with a hairline on their left edge: where two neighbours share
/// a page colour, so nothing else shows where one column ends (the R-T1c
/// gate's note). Different pages already split the window.
pub fn dividers(pages: &[Color32]) -> Vec<usize> {
    (1..pages.len())
        .filter(|&i| pages[i] == pages[i - 1])
        .collect()
}

/// How one header cell looks this frame.
struct Head<'a> {
    i: usize,
    hovered: bool,
    focused: bool,
    facts: &'a [String],
    hints: &'a [String],
}

/// A header cell: the candidate's bar surface with its number and name in
/// tab-style text, then what differs; the focused one carries the tab's 2 px
/// accent stroke on the edge facing the document, and the keys to keep or
/// cancel.
fn header(ui: &egui::Ui, head: Rect, c: &Candidate, look: Head, settings: &Settings) {
    let pal = &c.palette;
    let p = ui.painter();
    let fill = match look.hovered {
        true => pal.bar.0.lerp_to_gamma(pal.ink.0, 0.05),
        false => pal.bar.0,
    };
    p.rect_filled(head, 0.0, fill);
    let font = FontId::proportional(settings.bar.text_size);
    let color = match look.focused || look.hovered {
        true => pal.ink.0,
        false => pal.tab_inactive.0,
    };
    let name = p.layout_no_wrap(format!("{}   {}", look.i + 1, c.name), font.clone(), color);
    let name_w = name.size().x;
    let mid = |h: f32| head.center().y - h / 2.0;
    // Clipped to its cell, so a long name in a narrow window never paints
    // over the next one.
    p.with_clip_rect(head.intersect(p.clip_rect())).galley(
        pos2(head.left() + 12.0, mid(name.size().y)),
        name,
        color,
    );
    if look.focused {
        // The accent marks focus, as on the active tab; ink when an agent's
        // accent does not stand out from its bar.
        let mark = match crate::theme::contrast(pal.accent.0, pal.bar.0) >= 3.0 {
            true => pal.accent.0,
            false => pal.ink.0,
        };
        let y = head.bottom() - 1.0;
        p.line_segment(
            [pos2(head.left(), y), pos2(head.right(), y)],
            Stroke::new(2.0, mark),
        );
    }
    let room = head.width() - 12.0 - name_w - 12.0;
    let measure =
        |s: &str| ui.fonts_mut(|f| s.chars().map(|ch| f.glyph_width(&font, ch)).sum::<f32>());
    // The colour vision check, as one quiet line (R-Q4h).
    let n = c.findings();
    let note = (n > 0).then(|| match n {
        1 => "1 colour vision finding".to_owned(),
        _ => format!("{n} colour vision findings"),
    });
    let (facts, right) = header_text(room, look.facts, look.hints, note, look.focused, &measure);
    if let Some(text) = facts {
        let galley = p.layout_no_wrap(text, font.clone(), pal.muted.0);
        let x = head.left() + 12.0 + name_w + 12.0;
        p.galley(pos2(x, mid(galley.size().y)), galley, pal.muted.0);
    }
    if let Some(text) = right {
        let galley = p.layout_no_wrap(text, font, pal.muted.0);
        let x = head.right() - 12.0 - galley.size().x;
        p.galley(pos2(x, mid(galley.size().y)), galley, pal.muted.0);
    }
}

/// One column's document: Read's centered column, as `views::show` lays it out.
pub(crate) fn column(ui: &mut egui::Ui, doc: &mut Document, env: &mut Env) {
    let avail = ui.available_width();
    let width = views::column_width(ui, env.settings, views::reading_room(avail));
    ui.horizontal(|ui| {
        ui.add_space((avail - width) / 2.0);
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.add_space(env.settings.layout.top_padding);
            views::read::show(ui, doc, env);
            ui.add_space(env.settings.layout.bottom_padding);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DARK, DRACULA};

    /// Columns that share a page colour get a hairline between them; ones
    /// with different pages do not.
    #[test]
    fn a_hairline_only_between_matching_pages() {
        let (a, b) = (Color32::WHITE, Color32::BLACK);
        assert_eq!(dividers(&[a, a, b]), [1]);
        assert!(dividers(&[a, b, a]).is_empty());
        assert_eq!(dividers(&[b, b]), [1]);
    }

    #[test]
    fn sample_candidates_load_cleanly_and_meet_contrast() {
        use crate::theme::contrast;
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/themes");
        let files = crate::config::themes::files(&dir);
        let sources: Vec<String> = files.iter().map(|p| p.display().to_string()).collect();
        assert_eq!(sources.len(), 3, "{sources:?}");
        let c = res(&Library::default(), &sources).unwrap();
        for c in c {
            let p = c.palette;
            let pairs = [
                ("ink on page", p.ink, p.page, 7.0),
                ("muted on page", p.muted, p.page, 4.5),
                ("muted on bar", p.muted, p.bar, 4.5),
                ("tabs on bar", p.tab_inactive, p.bar, 4.5),
                ("link on page", p.syntax.link, p.page, 4.5),
                ("code on surface", p.syntax.code, p.code_bg, 4.5),
                ("heading on page", p.syntax.heading, p.page, 4.5),
                ("ink on selection", p.ink, p.selection, 4.5),
            ];
            for (what, fg, bg, min) in pairs {
                let r = contrast(fg.0, bg.0);
                assert!(r >= min, "{}: {what} is {r:.2}", c.name);
            }
            let r = contrast(p.muted_on_code(), p.code_bg.0);
            assert!(r >= 4.5, "{}: muted on code is {r:.2}", c.name);
        }
    }

    /// Resolves against the default settings and this machine's fonts.
    fn res(lib: &Library, sources: &[String]) -> Result<Vec<Candidate>, Vec<String>> {
        let current = Settings::default();
        let palette_of = |s: &Settings, n: &mut Vec<String>| lib.palette(s, n);
        resolve(lib, &current, &palette_of, &mut Available::scan(), sources)
    }

    /// Writes candidate files in `dir`, returning their paths.
    fn files(dir: &Path, json: &[&str]) -> Vec<String> {
        (json.iter().enumerate())
            .map(|(i, j)| {
                let p = dir.join(format!("c{i}.json"));
                std::fs::write(&p, j).unwrap();
                p.display().to_string()
            })
            .collect()
    }

    /// A headless window: a comparison of Light and Dark on one long link.
    struct Rig {
        size: egui::Vec2,
        ctx: egui::Context,
        view: View,
        doc: Document,
        settings: Settings,
        toast: Toast,
        opened: Vec<String>,
        choice: Option<Choice>,
    }

    impl Rig {
        fn new() -> Rig {
            Rig::with(&s(&["Light", "Dark"]), vec2(1000.0, 700.0))
        }

        /// Any candidates, in a window `size` big, fonts and slots installed
        /// as the app installs them.
        fn with(sources: &[String], size: egui::Vec2) -> Rig {
            let ctx = egui::Context::default();
            let fonts = Available::scan();
            let lib = Library::default();
            let view = View::new(res(&lib, sources).unwrap(), "Light");
            fonts::install_ui(
                &ctx,
                fonts::pick(&fonts.body, None),
                fonts::pick(&fonts.mono, None),
                &fonts::locate(fonts::UI_CANDIDATES, &fonts::font_dirs()),
                &[],
                &view.slots(),
            );
            let mut doc = Document::new_untitled(crate::doc::Mode::Read);
            let words = "a link that runs on and on ".repeat(300);
            doc.text = format!("[{words}](https://example.com)\n");
            let mut rig = Rig {
                size,
                ctx,
                view,
                doc,
                settings: Settings::default(),
                toast: Toast::default(),
                opened: Vec::new(),
                choice: None,
            };
            for _ in 0..3 {
                rig.frame(Vec::new());
            }
            rig
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), self.size)),
                events,
                ..Default::default()
            };
            let (view, doc, settings, toast) =
                (&mut self.view, &self.doc, &self.settings, &mut self.toast);
            let mut choice = None;
            let mut out = self.ctx.run_ui(input, |ui| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| choice = view.show(ui, Some(doc), settings, toast));
            });
            out.textures_delta.clear();
            self.choice = self.choice.or(choice);
            for c in out.platform_output.commands {
                if let egui::OutputCommand::OpenUrl(u) = c {
                    self.opened.push(u.url);
                }
            }
        }

        /// Each candidate's column measure at its real size.
        fn measures(&mut self) -> Vec<f32> {
            let mut m = Vec::new();
            let mut out = self.ctx.run_ui(egui::RawInput::default(), |ui| {
                m = (self.view.candidates.iter())
                    .map(|c| {
                        fonts::with_slot(c.slot, || {
                            views::column_width(ui, &c.settings, f32::INFINITY)
                        })
                    })
                    .collect();
            });
            out.textures_delta.clear();
            m
        }

        fn click(&mut self, at: egui::Pos2) {
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![egui::Event::PointerMoved(at)]);
            self.frame(vec![button(true)]);
            self.frame(vec![button(false)]);
            self.frame(Vec::new());
        }
    }

    #[test]
    fn a_click_over_a_link_in_a_column_focuses_it_and_opens_nothing() {
        let mut rig = Rig::new();
        // The second column's body, deep in the one long link.
        rig.click(pos2(750.0, 250.0));
        assert!(rig.opened.is_empty(), "opened {:?}", rig.opened);
        assert_eq!(rig.view.focus, 1);
        assert_eq!(rig.choice, None, "the first click only focuses");
        rig.click(pos2(750.0, 250.0));
        assert!(rig.opened.is_empty(), "opened {:?}", rig.opened);
        assert_eq!(rig.choice, Some(Choice::Pick(1)));
    }

    #[test]
    fn a_click_on_the_scroll_bar_is_not_a_column_click_and_the_wheel_still_scrolls() {
        let mut rig = Rig::new();
        rig.click(pos2(997.0, 300.0));
        assert_eq!(rig.view.focus, 0, "a scroll bar click must not focus");
        assert_eq!(rig.choice, None);
        rig.frame(vec![egui::Event::PointerMoved(pos2(250.0, 300.0))]);
        rig.frame(vec![egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -300.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        }]);
        for _ in 0..40 {
            rig.frame(Vec::new());
        }
        assert!(rig.view.offset > 50.0, "offset {}", rig.view.offset);
        assert_eq!(rig.choice, None);
    }

    /// Three type profiles at 70 characters and 18 px.
    fn seventy(dir: &Path) -> Vec<String> {
        files(
            dir,
            &[
                r#"{"name":"Tight","base_size":18,"line_width":70,"typography":{"body_line_height":1.4}}"#,
                r#"{"name":"Even","base_size":18,"line_width":70,"typography":{"body_line_height":1.55}}"#,
                r#"{"name":"Airy","base_size":18,"line_width":70,"typography":{"body_line_height":1.8}}"#,
            ],
        )
    }

    /// R-T1c: columns are never shrunk; candidates that differ in type and
    /// do not fit at their real size take the full-window flip.
    #[test]
    fn three_at_70_characters_and_18_px_take_the_flip_in_980() {
        let tmp = tempfile::tempdir().unwrap();
        let mut rig = Rig::with(&seventy(tmp.path()), vec2(980.0, 700.0));
        let m = rig.measures();
        assert_eq!(m.len(), 3);
        assert!(m.iter().all(|w| *w > 300.0), "{m:?}");
        assert!(!fits(980.0, &m), "{m:?} cannot share 980 px");
        assert!(fits(3000.0, &m), "{m:?} fit in 3000 px");
        assert!(rig.view.flip, "the window shows one at a time");
        // Colours alone keep their columns at any width (R-T1a).
        let mut themes = Rig::with(&s(&["Light", "Dark", "Sepia"]), vec2(600.0, 700.0));
        themes.frame(Vec::new());
        assert!(!themes.view.flip);
    }

    #[test]
    fn in_a_flip_digits_switch_and_enter_keeps() {
        let mut f = 0;
        assert_eq!(react(Key::Num3, false, 3, true, &mut f), None);
        assert_eq!(f, 2, "3 shows the third");
        assert_eq!(react(Key::Num3, false, 2, true, &mut f), None, "no third");
        assert_eq!(f, 2);
        assert_eq!(react(Key::Num1, false, 3, true, &mut f), None);
        assert_eq!(f, 0);
        assert_eq!(react(Key::ArrowRight, false, 3, true, &mut f), None);
        assert_eq!(f, 1);
        assert_eq!(
            react(Key::Enter, false, 3, true, &mut f),
            Some(Choice::Pick(1))
        );
        assert_eq!(
            react(Key::Escape, false, 3, true, &mut f),
            Some(Choice::Cancel)
        );
    }

    #[test]
    fn a_flip_header_click_focuses_then_keeps_and_the_page_keeps_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let mut rig = Rig::with(&seventy(tmp.path()), vec2(1000.0, 700.0));
        assert!(rig.view.flip);
        let head = |i: f32| pos2(333.0 * i + 160.0, rig.settings.bar.height / 2.0);
        let (second, page) = (head(1.0), pos2(500.0, 400.0));
        rig.click(second);
        assert_eq!(rig.view.focus, 1);
        assert_eq!(rig.choice, None, "the first click only shows it");
        rig.click(page);
        rig.click(page);
        assert_eq!(rig.choice, None, "the page picks nothing");
        assert!(rig.opened.is_empty(), "opened {:?}", rig.opened);
        assert_eq!(rig.view.focus, 1);
        rig.click(second);
        assert_eq!(rig.choice, Some(Choice::Pick(1)));
    }

    #[test]
    fn settings_keys_make_a_profile_and_roles_make_a_theme() {
        let obj = |j: &str| match serde_json::from_str(j).unwrap() {
            Value::Object(o) => o,
            _ => unreachable!(),
        };
        assert_eq!(
            kind(&obj(r#"{"name":"R","base_size":20}"#)),
            (Kind::Profile, None)
        );
        assert_eq!(kind(&obj(r#"{"theme":"Dark"}"#)).0, Kind::Profile);
        assert_eq!(
            kind(&obj(r##"{"base":"Dark","accent":"#5FB3B3"}"##)),
            (Kind::Theme, None)
        );
        assert_eq!(kind(&obj(r##"{"bar":"#FFFFFF"}"##)).0, Kind::Theme);
        assert_eq!(kind(&obj(r#"{"name":"Only"}"#)), (Kind::Theme, None));
        let (k, why) = kind(&obj(r##"{"page":"#FFFFFF","base_size":20}"##));
        assert_eq!(k, Kind::Theme);
        assert!(why.unwrap().contains("put the roles under \"colors\""));
        // Candidates may mix: a theme name, a theme file, a profile file.
        let tmp = tempfile::tempdir().unwrap();
        let f = files(
            tmp.path(),
            &[
                r##"{"name":"Harbor","base":"Dark","accent":"#5FB3B3"}"##,
                r#"{"name":"Big","base_size":22}"#,
                r##"{"page":"#FFFFFF","line_width":50}"##,
            ],
        );
        let lib = Library::default();
        let c = res(&lib, &[f[0].clone(), f[1].clone(), "Dracula".into()]).unwrap();
        let kinds: Vec<bool> = c.iter().map(Candidate::is_profile).collect();
        assert_eq!(kinds, [false, true, false]);
        assert_eq!(c[1].settings.base_size, 22.0);
        assert_eq!(
            c[1].palette,
            crate::theme::LIGHT,
            "no theme: the app's palette"
        );
        let e = res(&lib, &[f[2].clone(), "Dark".into()]).unwrap_err();
        assert!(e.iter().any(|r| r.contains("mixes palette roles")), "{e:?}");
    }

    #[test]
    fn a_key_a_column_does_not_show_is_refused_by_name() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::default();
        for (json, key) in [
            (
                r#"{"base_size":20,"ui_font":"Arial"}"#,
                "\"ui_font\" cannot be compared",
            ),
            (r#"{"zoom":2}"#, "\"zoom\" cannot be compared"),
            (r#"{"base_size":20,"bar":{"height":30}}"#, "bar"),
            (r#"{"profile":"Night"}"#, "\"profile\" cannot be compared"),
            (
                r#"{"profiles":{"Night":{}}}"#,
                "\"profiles\" cannot be compared",
            ),
            (r#"{"session":[]}"#, "\"session\" cannot be compared"),
            (r#"{"window":null}"#, "\"window\" cannot be compared"),
        ] {
            let f = files(tmp.path(), &[json]);
            let e = res(&lib, &[f[0].clone(), "Dark".into()]).unwrap_err();
            assert!(e.iter().any(|r| r.contains(key)), "{json}: {e:?}");
        }
        let f = files(tmp.path(), &[r#"{"zoom":2}"#]);
        let e = res(&lib, &[f[0].clone(), "Dark".into()]).unwrap_err();
        assert!(e[0].ends_with("A candidate may set only: theme, colors, body_font, reading_face, mono_font, base_size, typography, line_width"), "{e:?}");
    }

    #[test]
    fn any_profile_notice_or_missing_font_is_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::default();
        for (json, why) in [
            (r#"{"base_size":99}"#, "clamped"),
            (r#"{"line_width":"wide"}"#, "ignored"),
            (r#"{"theme":"Nope"}"#, "theme \"Nope\" is not installed"),
            (
                r#"{"theme":"system"}"#,
                "theme \"System\" cannot be compared",
            ),
            (
                r#"{"body_font":"No Such Family Xyz"}"#,
                "font \"No Such Family Xyz\" is not installed",
            ),
            (
                r#"{"mono_font":"No Such Mono Xyz"}"#,
                "font \"No Such Mono Xyz\" is not installed",
            ),
            (
                r#"{"typography":{"nope":1}}"#,
                "\"typography.nope\" cannot be compared",
            ),
        ] {
            let f = files(tmp.path(), &[json]);
            let e = res(&lib, &[f[0].clone(), "Dark".into()]).unwrap_err();
            assert!(e.iter().any(|r| r.contains(why)), "{json}: {e:?}");
        }
    }

    #[test]
    fn headers_name_only_what_differs() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::default();
        let f = files(
            tmp.path(),
            &[
                r#"{"name":"Big","base_size":20,"line_width":60}"#,
                r#"{"name":"Airy","base_size":16,"line_width":60,"typography":{"body_line_height":1.7}}"#,
                r#"{"name":"Dark big","theme":"Dark","base_size":20,"line_width":60}"#,
            ],
        );
        let c = res(&lib, &f).unwrap();
        let all = facts(&c);
        assert_eq!(all[0], ["System", "20 pt", "line height 1.55"]);
        assert_eq!(all[1], ["System", "16 pt", "line height 1.7"]);
        assert_eq!(all[2], ["Dark", "20 pt", "line height 1.55"]);
        let themes = res(&lib, &s(&["Light", "Dark", "Sepia"])).unwrap();
        assert!(
            facts(&themes).iter().all(Vec::is_empty),
            "colours only: no facts"
        );

        let w = |s: &str| s.len() as f32;
        let hs = [
            "Click again or Enter to keep, Esc keeps it".to_owned(),
            "Enter keeps 1 2 3".to_owned(),
            "Enter to keep".to_owned(),
        ];
        let f2 = ["20 pt".to_owned(), "60 characters".to_owned()];
        let note = Some("1 colour vision finding".to_owned());
        assert_eq!(
            header_text(60.0, &f2, &hs, None, true, &w),
            (Some("20 pt".into()), Some("Enter keeps 1 2 3".into())),
            "the shortest hint is held back, facts fill, the hint grows"
        );
        assert_eq!(
            header_text(60.0, &f2, &hs, note.clone(), false, &w),
            (Some("20 pt, 60 characters".into()), None),
            "unfocused: facts first"
        );
        assert_eq!(
            header_text(60.0, &[], &hs, note, false, &w),
            (None, Some("1 colour vision finding".into()))
        );
        assert_eq!(header_text(10.0, &f2, &hs, None, true, &w), (None, None));
        assert_eq!(
            hints("what you have", 2, true)[0],
            "1, 2 to switch, Enter to keep, Esc keeps what you have"
        );
    }

    #[test]
    fn a_pick_merges_into_the_active_profile_and_before_restores_the_start() {
        for named in [true, false] {
            let tmp = tempfile::tempdir().unwrap();
            let d = tmp.path().join("config");
            std::fs::create_dir_all(&d).unwrap();
            let start = match named {
                true => r#"{"profile":"Night","profiles":{"Night":{"base_size":20}}}"#,
                false => r#"{"base_size":20}"#,
            };
            std::fs::write(d.join("settings.json"), start).unwrap();
            let f = files(
                tmp.path(),
                &[
                    r#"{"name":"Roomy","base_size":22,"line_width":60,"typography":{"body_line_height":1.7}}"#,
                ],
            );
            let (mut rt, eff) = Runtime::load_from(Some(d.clone()));
            let c = {
                let palette_of = |s: &Settings, n: &mut Vec<String>| rt.palette_for(s, n);
                let mut avail = Available::scan();
                resolve(&rt.library, &eff, &palette_of, &mut avail, &f)
                    .unwrap()
                    .remove(0)
            };
            let p = pick(&mut rt, &eff, &c).unwrap();
            assert_eq!(p.settings.base_size, 22.0);
            assert_eq!(p.settings.line_width, 60);
            assert_eq!(p.settings.typography.body_line_height, 1.7);
            assert_eq!(p.written["base_size"], 22.0);
            assert_eq!(p.before["base_size"], 20.0);
            assert_eq!(p.before["line_width"], eff.line_width);
            let disk: Value =
                serde_json::from_slice(&std::fs::read(d.join("settings.json")).unwrap()).unwrap();
            match named {
                true => {
                    assert_eq!(p.profile.as_deref(), Some("Night"));
                    assert_eq!(p.absent, ["line_width", "typography.body_line_height"]);
                    assert_eq!(disk["profiles"]["Night"]["base_size"], 22.0);
                    assert_eq!(disk["profiles"]["Night"]["line_width"], 60);
                    assert!(disk.get("line_width").is_none(), "the base is untouched");
                }
                false => {
                    assert_eq!(p.profile, None);
                    assert!(p.absent.is_empty());
                    assert_eq!(disk["base_size"], 22.0);
                    assert!(
                        disk.get("profiles")
                            .is_none_or(|p| p == &serde_json::json!({}))
                    );
                }
            }
            assert!(rt.poll(&p.settings).is_none(), "the app's own write");
            // Going back is one merge of `before` in the same place.
            let mut back = crate::config::overlay(
                &p.settings,
                &Value::Object(p.before.clone()),
                "undo",
                &mut Vec::new(),
            );
            rt.commit(&mut back);
            rt.save(&back).unwrap();
            let gap = crate::config::diff(
                &crate::config::json_of(&back),
                &crate::config::json_of(&eff),
                &profiles::KEEP,
            );
            assert!(gap.is_empty(), "{gap:?}");
            assert_eq!(rt.base.profile, eff.profile);
            assert_eq!(
                rt.base.profiles.keys().collect::<Vec<_>>(),
                eff.profiles.keys().collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn sample_profiles_load_cleanly() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/profiles");
        let sources: Vec<String> = (crate::config::themes::files(&dir).iter())
            .map(|p| p.display().to_string())
            .collect();
        assert_eq!(sources.len(), 5, "{sources:?}");
        let c = match res(&Library::default(), &sources) {
            Ok(c) => c,
            // Manuscript names Georgia, which ships with Windows (ez-md's only
            // platform) but not with the Linux CI runner.
            Err(e) if !cfg!(windows) && e.iter().all(|m| m.contains("is not installed")) => {
                return;
            }
            Err(e) => panic!("{e:?}"),
        };
        assert!(c.iter().all(Candidate::is_profile));
        assert!(type_differs(&c));
    }

    #[test]
    fn a_click_focuses_a_column_and_a_second_click_keeps_it() {
        // The window is never raised, so the first click may only bring it
        // forward: it must not commit a theme (design review, R-T1a).
        let mut f = 0;
        assert_eq!(click(2, &mut f), None);
        assert_eq!(f, 2);
        assert_eq!(click(2, &mut f), Some(Choice::Pick(2)));
        assert_eq!(click(0, &mut f), None);
        assert_eq!(f, 0);
    }

    #[test]
    fn the_hint_shortens_to_fit_and_names_what_esc_keeps() {
        assert_eq!(
            hint("Dracula", 1000.0, false, |s| s.len() as f32),
            Some("Click again or press Enter to keep, Esc keeps Dracula".into())
        );
        assert_eq!(
            hint("Dracula", 30.0, false, |s| s.len() as f32),
            Some("Click again or Enter to keep".into())
        );
        assert_eq!(
            hint("Dracula", 14.0, false, |s| s.len() as f32),
            Some("Enter to keep".into())
        );
        assert_eq!(hint("Dracula", 5.0, false, |s| s.len() as f32), None);
    }

    #[test]
    fn keys_pick_by_number_keep_the_focused_one_and_cancel() {
        let mut f = 0;
        assert_eq!(
            react(Key::Num2, false, 3, false, &mut f),
            Some(Choice::Pick(1))
        );
        assert_eq!(
            react(Key::Num3, false, 2, false, &mut f),
            None,
            "no third column"
        );
        assert_eq!(react(Key::ArrowRight, false, 3, false, &mut f), None);
        assert_eq!(react(Key::ArrowRight, false, 3, false, &mut f), None);
        assert_eq!(react(Key::ArrowRight, false, 3, false, &mut f), None);
        assert_eq!(f, 2, "focus stops at the last column");
        assert_eq!(
            react(Key::Enter, false, 3, false, &mut f),
            Some(Choice::Pick(2))
        );
        react(Key::Tab, false, 3, false, &mut f);
        assert_eq!(f, 0, "Tab wraps");
        react(Key::Tab, true, 3, false, &mut f);
        assert_eq!(f, 2, "Shift+Tab goes back");
        react(Key::ArrowLeft, false, 3, false, &mut f);
        assert_eq!(f, 1);
        assert_eq!(
            react(Key::Escape, false, 3, false, &mut f),
            Some(Choice::Cancel)
        );
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn parse_reads_two_or_three_candidates_and_one_document() {
        assert_eq!(parse(&s(&["notes.md"])), None);
        assert_eq!(parse(&[]), None);
        assert_eq!(
            parse(&s(&[
                "--compare",
                "a.json",
                "Dracula",
                "C:\\x\\c.JSON",
                "notes.md"
            ])),
            Some(Ok(Args {
                candidates: s(&["a.json", "Dracula", "C:\\x\\c.JSON"]),
                file: Some(PathBuf::from("notes.md")),
            }))
        );
        assert_eq!(
            parse(&s(&["--compare", "Light", "Dark"])),
            Some(Ok(Args {
                candidates: s(&["Light", "Dark"]),
                file: None,
            }))
        );
        // A document in a folder with no extension still counts as the document.
        assert_eq!(
            parse(&s(&["--compare", "a.json", "b.json", "docs/README"]))
                .unwrap()
                .unwrap()
                .file,
            Some(PathBuf::from("docs/README"))
        );
        for bad in [
            &["--compare"][..],
            &["--compare", "a.json"],
            &["--compare", "a.json", "b.json", "c.json", "d.json"],
            &["--compare", "a.json", "b.json", "x.md", "y.md"],
        ] {
            let e = parse(&s(bad)).unwrap().unwrap_err();
            assert!(!e.is_empty(), "{bad:?}");
        }
    }

    #[test]
    fn resolve_takes_files_and_names_and_reports_every_bad_one() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("a.json");
        std::fs::write(
            &a,
            r##"{"name":"Harbor","base":"Dark","accent":"#5FB3B3"}"##,
        )
        .unwrap();
        let lib = Library::default();
        let a_s = a.display().to_string();
        let c = res(&lib, &[a_s.clone(), "dracula".into()]).unwrap();
        assert_eq!(c[0].name, "Harbor");
        assert_eq!(c[0].path.as_deref(), Some(a.as_path()));
        assert_eq!(c[0].palette.page, DARK.page);
        assert_eq!(c[1].name, "Dracula");
        assert_eq!(c[1].palette, DRACULA);
        assert_eq!(c[1].path, None);
        let missing = tmp.path().join("gone.json").display().to_string();
        let e = res(&lib, &[a_s, missing, "Nope".into()]).unwrap_err();
        assert_eq!(e.len(), 2, "{e:?}");
        assert!(e[0].contains("gone.json") && e[1].contains("Nope"), "{e:?}");
    }

    #[test]
    fn result_file_states_round_trip_and_replace_atomically() {
        let tmp = tempfile::tempdir().unwrap();
        let cands = s(&["a.json", "Dark"]);
        let path = tmp.path().join(RESULT_FILE);
        for state in [
            State::Pending,
            State::Picked,
            State::Cancelled,
            State::Error,
        ] {
            let mut o = Outcome::new(state, &cands);
            if state == State::Picked {
                o.picked = Some("Dark".into());
            }
            if state == State::Error {
                o.reasons = vec!["a.json: not found".into()];
            }
            o.write(tmp.path()).unwrap();
            let v: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            assert_eq!(serde_json::from_value::<Outcome>(v.clone()).unwrap(), o);
            assert!(v["picked"].is_null() || state == State::Picked);
            assert_eq!(v["candidates"][1], "Dark");
        }
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(v["state"], "error");
        let leftovers = std::fs::read_dir(tmp.path()).unwrap().count();
        assert_eq!(leftovers, 1, "no temp files left behind");
    }

    /// The comparison carries the colour vision check (feature-evidence
    /// brief, recommendation 2): findings per candidate, none for a clean one.
    #[test]
    fn the_outcome_lists_colour_check_findings_per_candidate() {
        let tmp = tempfile::tempdir().unwrap();
        let pale = tmp.path().join("pale.json");
        let json = r##"{"name":"Pale","page":"#F0EEE8","selection":"#EACDD0"}"##;
        std::fs::write(&pale, json).unwrap();
        let lib = Library::default();
        let cands = res(&lib, &[pale.display().to_string(), "Dark".into()]).unwrap();
        let o = Outcome::new(State::Pending, &[]).checked(&cands);
        let pale = &o.colour_checks["Pale"];
        assert!(pale.iter().any(|f| f.starts_with("the selection")), "{o:?}");
        assert!(!o.colour_checks.contains_key("Dark"));
        assert_eq!(cands[0].findings(), o.colour_checks["Pale"].len());
    }

    fn cand(lib: &Library, path: &Path) -> Candidate {
        res(lib, &[path.display().to_string()]).unwrap().remove(0)
    }

    #[test]
    fn install_copies_once_and_never_overwrites_a_different_theme() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join("config");
        let themes = config.join("themes");
        std::fs::create_dir_all(&themes).unwrap();
        // The person already has a different "Paper" in paper.json.
        std::fs::write(
            themes.join("paper.json"),
            r##"{"name":"Paper","accent":"#000000"}"##,
        )
        .unwrap();
        let src = tmp.path().join("paper.json");
        std::fs::write(&src, r##"{"name":"Paper","accent":"#8A4B2A"}"##).unwrap();
        let mut n = Vec::new();
        let lib = Library::load(&themes, &mut n);
        let c = cand(&lib, &src);
        let name = install(&config, &lib, &c).unwrap();
        assert_eq!(name, "Paper 2");
        assert!(src.exists(), "the candidate is never deleted");
        let old: serde_json::Value =
            serde_json::from_slice(&std::fs::read(themes.join("paper.json")).unwrap()).unwrap();
        assert_eq!(old["accent"], "#000000", "the person's file is untouched");
        let copy: serde_json::Value =
            serde_json::from_slice(&std::fs::read(themes.join("paper-2.json")).unwrap()).unwrap();
        assert_eq!(copy["name"], "Paper 2");
        assert_eq!(copy["accent"], "#8A4B2A");
        // Picking it again finds it installed: no third copy.
        let lib = Library::load(&themes, &mut n);
        assert!(n.is_empty(), "{n:?}");
        assert_eq!(lib.get("Paper 2").unwrap().accent, c.palette.accent);
        let again = install(&config, &lib, &c).unwrap();
        assert_eq!(again, "Paper 2");
        assert_eq!(std::fs::read_dir(&themes).unwrap().count(), 2);
        // A file already in themes/ and a built-in are not copied.
        let inside = cand(&lib, &themes.join("paper.json"));
        assert_eq!(install(&config, &lib, &inside).unwrap(), "Paper");
        let dark = res(&lib, &s(&["dark"])).unwrap().remove(0);
        assert_eq!(install(&config, &lib, &dark).unwrap(), "Dark");
        assert_eq!(std::fs::read_dir(&themes).unwrap().count(), 2);
    }

    #[test]
    fn install_makes_the_themes_folder_and_keeps_the_file_as_written() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join("config");
        let src = tmp.path().join("Night owl.json");
        let text = "{\n  \"base\": \"Dark\",\n  \"accent\": \"#82AAFF\"\n}\n";
        std::fs::write(&src, text).unwrap();
        let lib = Library::default();
        let c = cand(&lib, &src);
        assert_eq!(install(&config, &lib, &c).unwrap(), "Night owl");
        let copied = std::fs::read_to_string(config.join("themes").join("Night owl.json"));
        assert_eq!(copied.unwrap(), text);
    }

    #[test]
    fn pick_sets_the_theme_in_the_active_profile_and_saves() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().join("config");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("settings.json"),
            r#"{"theme":"Light","profile":"Night","profiles":{"Night":{"base_size":20}}}"#,
        )
        .unwrap();
        let src = tmp.path().join("forest.json");
        std::fs::write(
            &src,
            r##"{"name":"Forest","base":"Dark","page":"#1B2420"}"##,
        )
        .unwrap();
        let (mut rt, mut eff) = Runtime::load_from(Some(d.clone()));
        eff.zoom = 1.25; // An unsaved change in the app survives the pick.
        rt.commit(&mut eff);
        let c = cand(&rt.library, &src);
        let p = pick(&mut rt, &eff, &c).unwrap();
        assert_eq!(p.profile.as_deref(), Some("Night"));
        assert_eq!(p.written["theme"], "Forest");
        assert_eq!(p.before["theme"], "Light");
        assert_eq!(p.absent, ["theme"], "the profile held no theme");
        let s = p.settings;
        assert_eq!(s.theme, "Forest");
        assert_eq!(s.zoom, 1.25);
        assert_eq!(rt.palette, c.palette);
        let disk: serde_json::Value =
            serde_json::from_slice(&std::fs::read(d.join("settings.json")).unwrap()).unwrap();
        // The base keeps its theme: Light, the default, which R-H1 leaves out.
        assert!(disk.get("theme").is_none_or(|t| t == "Light"), "{disk}");
        assert_eq!(disk["profiles"]["Night"]["theme"], "Forest");
        assert_eq!(disk["profiles"]["Night"]["base_size"], 20.0);
        assert!(d.join("themes").join("forest.json").exists());
        assert!(rt.notices.is_empty(), "{:?}", rt.notices);
        // The app's own writes are not an outside change.
        assert!(rt.poll(&s).is_none());
    }
}
