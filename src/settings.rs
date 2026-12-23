//! User settings, saved as JSON in the platform config folder.

pub use crate::config::groups::{
    Bar, Corner, Files, Layout, Startup, TabBehavior, TableFigures, TableNumberAlign, Timing,
    Typography, WindowFrame,
};
use crate::config::shortcuts::Shortcuts;
use crate::doc::{Mode, write_atomic};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

/// The allowed ranges, shared by loading and the popup's controls (review 02, N2).
pub const BASE_SIZE: RangeInclusive<f32> = 8.0..=48.0;
pub const ZOOM: RangeInclusive<f32> = 0.5..=4.0;

/// The interface and document scale for `zoom` in a window `width` unzoomed
/// points wide (R-Q4h): the interface stops where the 330-point settings panel
/// would leave the window, and the rest of the zoom goes into document text.
pub fn split_zoom(zoom: f32, width: f32) -> (f32, f32) {
    let ui = zoom.min((width / 330.0).max(1.0));
    (ui, zoom / ui)
}
pub const LINE_WIDTH: RangeInclusive<u32> = 30..=400;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BarPosition {
    #[default]
    Bottom,
    Top,
}

/// Where the whole-document Copy control sits (R-K4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CopyButton {
    #[default]
    Bar,
    Page,
    Hidden,
}

/// When Read shows Markdown markers (R-K1h): never, as a word processor
/// (R-K1f), or in the caret's block (R-K1a).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadMarkers {
    #[default]
    Never,
    CaretBlock,
}

/// Whether Undo and Redo show in the bar (R-M3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UndoButtons {
    #[default]
    Bar,
    Hidden,
}

/// Whether the Format word shows in the bar (R-K1g (1)(a)).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FormatButton {
    #[default]
    Bar,
    Hidden,
}

/// Whether Read shows the format bubble after a pointer selection (R-K1g (1)(b)).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FormatBubble {
    #[default]
    Selection,
    Off,
}

/// Which list an automatic reading font comes from (R-Q4b). Serif stays the
/// default: typical readers show no difference (Arditi and Cho 2005).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReadingFace {
    #[default]
    Serif,
    Sans,
}
/// Motion that answers an action (R-O1 rule 8): follow the system, always,
/// or never. A saved `true` reads as "system", `false` as "off".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Animations {
    #[default]
    System,
    On,
    Off,
}

impl<'de> Deserialize<'de> for Animations {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Saved {
            Old(bool),
            Word(String),
        }
        match Saved::deserialize(d)? {
            Saved::Old(true) => Ok(Animations::System),
            Saved::Old(false) => Ok(Animations::Off),
            Saved::Word(w) => match w.to_ascii_lowercase().as_str() {
                "system" => Ok(Animations::System),
                "on" => Ok(Animations::On),
                "off" => Ok(Animations::Off),
                _ => Err(serde::de::Error::custom(format!(
                    "animations is \"system\", \"on\" or \"off\", not \"{w}\""
                ))),
            },
        }
    }
}

/// Whether Windows allows client-area animation, read at start and on focus.
static OS_MOTION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn set_os_motion(on: bool) {
    OS_MOTION.store(on, std::sync::atomic::Ordering::Relaxed);
}

impl Animations {
    /// Whether motion plays, given the system's own setting.
    pub fn on(self, os: bool) -> bool {
        match self {
            Animations::System => os,
            Animations::On => true,
            Animations::Off => false,
        }
    }

    /// Whether motion plays now.
    pub fn motion(self) -> bool {
        self.on(OS_MOTION.load(std::sync::atomic::Ordering::Relaxed))
    }
}

/// One open tab as the session keeps it (review 02 N4, 04 N14). Reads a
/// plain path too, as older settings files hold.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "SessionRaw")]
pub struct SessionTab {
    pub path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub active: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SessionRaw {
    Path(PathBuf),
    Tab {
        path: PathBuf,
        #[serde(default)]
        mode: Option<Mode>,
        #[serde(default)]
        active: bool,
    },
}

impl From<SessionRaw> for SessionTab {
    fn from(r: SessionRaw) -> Self {
        match r {
            SessionRaw::Path(path) => SessionTab {
                path,
                mode: None,
                active: false,
            },
            SessionRaw::Tab { path, mode, active } => SessionTab { path, mode, active },
        }
    }
}

impl From<&str> for SessionTab {
    fn from(p: &str) -> Self {
        SessionRaw::Path(p.into()).into()
    }
}

/// The window's outer position and inner size in logical points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub maximized: bool,
}

/// Every field has a default, so a file from an older version still loads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// A built-in theme (Light, Dark, Sepia, Dracula, High contrast), "System" (R-Q2) or a theme file.
    pub theme: String,
    /// Palette roles laid over the theme, in the shape of a theme file.
    pub colors: Map<String, Value>,
    /// The active profile, a key of `profiles`; `None` uses these settings as they are.
    pub profile: Option<String>,
    /// Named partial overrides of these settings (R-G1).
    pub profiles: BTreeMap<String, Map<String, Value>>,
    /// A font family name from `fonts`; `None` picks the first candidate found.
    pub body_font: Option<String>,
    /// Serif or sans for an automatic reading font; a named `body_font` wins.
    pub reading_face: ReadingFace,
    pub mono_font: Option<String>,
    /// The interface font; `None` picks the system sans (R-O1 rule 2).
    pub ui_font: Option<String>,
    /// Body text size in points.
    pub base_size: f32,
    pub zoom: f32,
    /// Whether the Windows text size multiplies `zoom` (R-O1 rule 9).
    pub follow_os_text_scale: bool,
    pub default_mode: Mode,
    pub bar_position: BarPosition,
    /// Where the whole-document Copy control sits (R-K4).
    pub copy_button: CopyButton,
    /// Whether Undo and Redo show in the bar (R-M3).
    pub undo_buttons: UndoButtons,
    /// Whether the Format word shows in the bar (R-K1g).
    pub format_button: FormatButton,
    /// Whether Read shows the format bubble on a pointer selection (R-K1g).
    pub format_bubble: FormatBubble,
    /// When Read shows Markdown markers (R-K1h).
    pub read_markers: ReadMarkers,
    /// Text column cap for Live and Read, in characters.
    pub line_width: u32,
    /// Spaces Tab inserts outside a list (R-K1d).
    pub tab_width: u32,
    pub word_wrap: bool,
    /// Numbers each source line in Source and Live; off by default.
    pub line_numbers: bool,
    /// Middle-click autoscroll (R-M5).
    pub autoscroll: bool,
    /// Marks words the Windows dictionary does not know; off by default (R-Q30).
    pub spell_check: bool,
    /// The dictionary language tag; None follows the Windows language (R-Q30).
    pub spell_language: Option<String>,
    pub reopen_session: bool,
    /// Offer setup when ez-md starts with no settings file (R-N1a).
    pub onboarding: bool,
    pub session: Vec<SessionTab>,
    /// Motion that answers an action (the popup unfolding). One switch, no OS query.
    pub animations: Animations,
    /// Caret width in points (R-M6).
    pub caret_width: f32,
    /// Whether the caret blinks; never while animations are off (R-M6).
    pub caret_blink: bool,
    /// Where the window was when it last closed.
    pub window: Option<WindowState>,
    /// Ctrl+= and Ctrl+- change zoom by this much.
    pub zoom_step: f32,
    pub typography: Typography,
    pub bar: Bar,
    pub corner: Corner,
    pub tabs: TabBehavior,
    pub layout: Layout,
    pub frame: WindowFrame,
    pub startup: Startup,
    pub timing: Timing,
    pub files: Files,
    pub shortcuts: Shortcuts,
    /// Keys this build does not know, kept so a save does not drop them.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
    /// The file was there but could not be read: never write over it this run.
    #[serde(skip)]
    pub no_save: bool,
    /// Values in the file the app could not use, by dotted path, as written:
    /// a save leaves them in the file until the app sets that field (NEW-9).
    #[serde(skip)]
    pub kept: Vec<(String, Value)>,
}

/// Sets `v` at the dotted path `keys` in `map`, making groups on the way.
fn put(map: &mut Map<String, Value>, keys: &[&str], v: Value) {
    match keys {
        [k] => drop(map.insert((*k).into(), v)),
        [k, rest @ ..] => {
            let group = map.entry(*k).or_insert_with(|| Value::Object(Map::new()));
            if let Value::Object(m) = group {
                put(m, rest, v);
            }
        }
        [] => {}
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "System".into(),
            colors: Map::new(),
            profile: None,
            profiles: BTreeMap::new(),
            body_font: None,
            reading_face: ReadingFace::Serif,
            ui_font: None,
            mono_font: None,
            base_size: 18.0,
            zoom: 1.0,
            follow_os_text_scale: true,
            default_mode: Mode::Read,
            bar_position: BarPosition::Bottom,
            copy_button: CopyButton::Bar,
            undo_buttons: UndoButtons::Bar,
            format_button: FormatButton::Bar,
            format_bubble: FormatBubble::Selection,
            read_markers: ReadMarkers::Never,
            line_width: 70,
            tab_width: 4,
            word_wrap: true,
            line_numbers: false,
            autoscroll: true,
            spell_check: false,
            spell_language: None,
            reopen_session: true,
            onboarding: true,
            session: Vec::new(),
            animations: Animations::System,
            caret_width: 1.5,
            caret_blink: true,
            window: None,
            zoom_step: 0.1,
            typography: Typography::default(),
            bar: Bar::default(),
            corner: Corner::default(),
            tabs: TabBehavior::default(),
            layout: Layout::default(),
            frame: WindowFrame::default(),
            startup: Startup::default(),
            timing: Timing::default(),
            files: Files::default(),
            shortcuts: Shortcuts::default(),
            extra: Map::new(),
            no_save: false,
            kept: Vec::new(),
        }
    }
}

/// The app's config folder, fixed for the life of the process: see
/// `resolve_config_dir`.
pub fn config_dir() -> Option<PathBuf> {
    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let explicit = std::env::var_os("EZ_MD_CONFIG_DIR")
            .filter(|d| !d.is_empty())
            .map(PathBuf::from);
        resolve_config_dir(explicit, crate::instance::background())
    })
    .clone()
}

/// Where this machine's own state goes: crash recovery copies and the single
/// instance port and lock. `%LOCALAPPDATA%\ez-md` on Windows, so a roaming
/// profile never carries unsaved work to a server (review 04 N10); the config
/// folder elsewhere, and whenever `EZ_MD_CONFIG_DIR` or a background run picks it.
pub fn state_dir() -> Option<PathBuf> {
    let explicit = crate::instance::background()
        || std::env::var_os("EZ_MD_CONFIG_DIR").is_some_and(|d| !d.is_empty());
    resolve_state_dir(
        config_dir(),
        explicit,
        std::env::var_os("LOCALAPPDATA"),
        cfg!(windows),
    )
}

pub fn resolve_state_dir(
    config: Option<PathBuf>,
    explicit: bool,
    local: Option<std::ffi::OsString>,
    windows: bool,
) -> Option<PathBuf> {
    match local.filter(|l| windows && !explicit && !l.is_empty()) {
        Some(l) => Some(PathBuf::from(l).join("ez-md")),
        None => config,
    }
}

/// `explicit` (`EZ_MD_CONFIG_DIR`) when set, so tests and scripts never touch the
/// real one; else `%APPDATA%\ez-md` on Windows, `$XDG_CONFIG_HOME/ez-md` or
/// `~/.config/ez-md` elsewhere. A background run (R-E9) without `explicit` gets a
/// fresh folder under the temp dir, never the user's (review 04 S1).
pub fn resolve_config_dir(explicit: Option<PathBuf>, background: bool) -> Option<PathBuf> {
    if let Some(d) = explicit {
        return Some(d);
    }
    if background {
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let name = format!("ez-md-background-{}-{millis}", std::process::id());
        return Some(std::env::temp_dir().join(name));
    }
    let base = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA")?)
    } else if let Some(x) = std::env::var_os("XDG_CONFIG_HOME").filter(|x| !x.is_empty()) {
        PathBuf::from(x)
    } else {
        PathBuf::from(std::env::var_os("HOME")?).join(".config")
    };
    Some(base.join("ez-md"))
}

impl Settings {
    /// A missing file gives the defaults. A corrupt file gives the defaults and is
    /// moved aside to `settings.bad.json` so the next save cannot destroy it. A
    /// value that does not fit its field (an unknown theme name, say) resets only
    /// that field. A file that is there but cannot be read is never written over.
    #[cfg(test)]
    pub fn load_from(path: &Path) -> Settings {
        Settings::load_noting(path, &mut Vec::new())
    }

    /// `load_from`, adding a notice for each value it could not use.
    pub fn load_noting(path: &Path, notices: &mut Vec<String>) -> Settings {
        // Moved aside so a save cannot destroy it; when that fails, nothing
        // writes settings.json this run (review 05).
        let bad = || Settings {
            no_save: std::fs::rename(path, path.with_extension("bad.json")).is_err(),
            ..Settings::default()
        };
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Settings::default(),
            Err(_) => {
                return Settings {
                    no_save: true,
                    ..Settings::default()
                };
            }
        };
        let json = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
        let Ok(mut file @ serde_json::Value::Object(_)) = serde_json::from_slice(json) else {
            notices.push("settings.json: not a JSON object; kept as settings.bad.json".into());
            return bad();
        };
        // One profile that is not an object drops only itself (review 09 S6).
        if let Some(Value::Object(ps)) = file.get_mut("profiles") {
            ps.retain(|name, p| {
                if !p.is_object() {
                    notices.push(format!(
                        "settings.json: profile \"{name}\" is not an object of settings, ignored"
                    ));
                }
                p.is_object()
            });
        }
        // Lay the file's values over the defaults one at a time, nested groups
        // included, keeping each only if the whole still parses (R-G3).
        let mut kept = Vec::new();
        let mut s: Settings = crate::config::overlay_keeping(
            &Settings::default(),
            &file,
            "settings.json",
            notices,
            Some(&mut kept),
        );
        s.kept = kept;
        // Keys this build does not know (a newer build's, say) are kept as they
        // are and written back on save (review 05).
        let known = serde_json::to_value(Settings::default()).unwrap_or_default();
        if let serde_json::Value::Object(o) = file {
            s.extra = o
                .into_iter()
                .filter(|(k, _)| known.get(k).is_none())
                .collect();
        }
        s.sanitized()
    }

    #[cfg(test)]
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        self.save_theme_to(path, None)
    }

    /// `save_to`, with the theme always written (`Some(true)`: chosen, even
    /// when it is the default) or never (`Some(false)`: it follows the OS).
    pub fn save_theme_to(&self, path: &Path, theme: Option<bool>) -> std::io::Result<()> {
        if self.no_save {
            return Ok(());
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Only what differs from the defaults, plus the app's own keys (R-H1).
        let me = crate::config::json_of(self);
        let mut out = crate::config::diff(&me, &crate::config::json_of(&Settings::default()), &[]);
        for k in ["session", "window"] {
            out.insert(k.into(), me[k].clone());
        }
        match theme {
            Some(true) => drop(out.insert("theme".into(), me["theme"].clone())),
            Some(false) => drop(out.remove("theme")),
            None => {}
        }
        // A value the app could not use stays as written while the app still
        // holds the default in its place (NEW-9).
        let default = crate::config::json_of(&Settings::default());
        for (path, v) in &self.kept {
            let at = |j: &Value| path.split('.').try_fold(j, |j, k| j.get(k)).cloned();
            if at(&me) == at(&default) {
                put(&mut out, &path.split('.').collect::<Vec<_>>(), v.clone());
            }
        }
        let json = serde_json::to_string_pretty(&out).map_err(std::io::Error::other)?;
        write_atomic(path, json.as_bytes())
    }

    /// Clamps hand-edited values into usable ranges.
    pub fn sanitized(mut self) -> Settings {
        let d = Settings::default();
        if !self.base_size.is_finite() {
            self.base_size = d.base_size;
        }
        if !self.zoom.is_finite() {
            self.zoom = d.zoom;
        }
        self.base_size = self.base_size.clamp(*BASE_SIZE.start(), *BASE_SIZE.end());
        self.zoom = self.zoom.clamp(*ZOOM.start(), *ZOOM.end());
        self.line_width = self
            .line_width
            .clamp(*LINE_WIDTH.start(), *LINE_WIDTH.end());
        self.tab_width = self.tab_width.clamp(1, 8);
        if !self.caret_width.is_finite() {
            self.caret_width = d.caret_width;
        }
        self.caret_width = self.caret_width.clamp(1.0, 6.0);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A value the app cannot use stays in settings.json as
    /// typed when the app saves, and the notice says so; a value set in the
    /// app replaces it.
    #[test]
    fn a_mistyped_value_is_kept_in_the_file() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("settings.json");
        let typed = r#"{"bar_position":"side","bar":{"height":"x"},"zoom":1.5}"#;
        std::fs::write(&file, typed).unwrap();
        let mut n = Vec::new();
        let mut s = Settings::load_noting(&file, &mut n);
        assert_eq!(s.bar_position, BarPosition::Bottom);
        assert!(
            n.iter()
                .any(|x| x.contains("\"bar_position\"") && x.contains("kept in the file")),
            "{n:?}"
        );
        s.zoom = 2.0;
        s.save_to(&file).unwrap();
        let saved =
            || -> Value { serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap() };
        let v = saved();
        assert_eq!(
            v["bar_position"], "side",
            "the typed value was deleted: {v}"
        );
        assert_eq!(v["bar"]["height"], "x", "{v}");
        assert_eq!(v["zoom"], 2.0);
        s.bar_position = BarPosition::Top;
        s.save_to(&file).unwrap();
        assert_eq!(saved()["bar_position"], "Top");
    }

    /// Final review F5: a choice matches whatever its case ("top" is Top),
    /// with no notice, and the next save writes it as the app spells it.
    #[test]
    fn a_choice_matches_in_any_case() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("settings.json");
        let typed = r#"{"bar_position":"top","animations":"OFF","zoom":1.5}"#;
        std::fs::write(&file, typed).unwrap();
        let mut n = Vec::new();
        let mut s = Settings::load_noting(&file, &mut n);
        assert_eq!(s.bar_position, BarPosition::Top, "{n:?}");
        assert_eq!(s.animations, Animations::Off, "{n:?}");
        assert!(n.is_empty(), "{n:?}");
        s.zoom = 2.0;
        s.save_to(&file).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(v["bar_position"], "Top", "{v}");
        assert_eq!(v["animations"], "off", "{v}");
    }

    /// R-Q3: Read is the default mode once its formatting surface has landed
    /// and passed design review; a saved choice is never changed.
    #[test]
    fn read_is_the_default_mode() {
        assert_eq!(Settings::default().default_mode, Mode::Read);
        let saved: Settings = serde_json::from_str(r#"{"default_mode":"Live"}"#).unwrap();
        assert_eq!(saved.default_mode, Mode::Live);
    }

    /// R-Q4h: zoom reaches 4.0 (WCAG 1.4.10, inclusive-reading.md). The interface
    /// stops where the settings panel (330 points) would leave the window, and
    /// the rest goes into the document text.
    #[test]
    fn zoom_past_the_window_goes_into_the_text() {
        assert_eq!(*ZOOM.end(), 4.0);
        assert_eq!(split_zoom(2.0, 980.0), (2.0, 1.0));
        assert_eq!(split_zoom(1.0, 300.0), (1.0, 1.0));
        let (ui, text) = split_zoom(4.0, 980.0);
        assert!(330.0 * ui <= 980.0 + 0.01, "panel fits: {ui}");
        assert!((ui * text - 4.0).abs() < 1e-4, "all the zoom is used");
        assert_eq!(split_zoom(4.0, 2560.0), (4.0, 1.0));
    }
    #[test]
    fn the_default_text_size_is_18_points() {
        // R-Q1: the x-height floor at desktop distances (reading-typography brief).
        assert_eq!(Settings::default().base_size, 18.0);
    }

    /// Review 04 N10: recovery copies and the port file live in the local,
    /// not roaming, app data on Windows; an explicit folder holds everything.
    #[test]
    fn machine_state_stays_on_the_machine() {
        let cfg = Some(PathBuf::from("roaming").join("ez-md"));
        let local = Some(std::ffi::OsString::from("local"));
        let got = resolve_state_dir(cfg.clone(), false, local.clone(), true);
        assert_eq!(got, Some(PathBuf::from("local").join("ez-md")));
        assert_eq!(
            resolve_state_dir(cfg.clone(), true, local.clone(), true),
            cfg,
            "explicit"
        );
        assert_eq!(
            resolve_state_dir(cfg.clone(), false, local, false),
            cfg,
            "not Windows"
        );
        assert_eq!(
            resolve_state_dir(cfg.clone(), false, None, true),
            cfg,
            "no LOCALAPPDATA"
        );
    }

    #[test]
    fn background_runs_never_use_the_real_config_dir() {
        let real = resolve_config_dir(None, false);
        let bg = resolve_config_dir(None, true).expect("a temp dir");
        assert!(bg.starts_with(std::env::temp_dir()), "{}", bg.display());
        assert_ne!(Some(&bg), real.as_ref());
        // An explicit override still wins, background or not.
        let mine = PathBuf::from("explicit");
        assert_eq!(resolve_config_dir(Some(mine.clone()), true), Some(mine));
    }
    /// Drive R3-5: no saved theme follows the system (R-K3, NEW-4), so the
    /// default All settings compares against and Reset writes is "System".
    #[test]
    fn the_default_theme_is_system() {
        assert!(crate::config::runtime::is_system(
            &Settings::default().theme
        ));
    }

    #[test]
    fn round_trip_keeps_every_field() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("cfg").join("settings.json");
        let s = Settings {
            theme: "Dracula".into(),
            profile: Some("Writing".into()),
            zoom_step: 0.25,
            bar: Bar {
                height: 40.0,
                ..Bar::default()
            },
            body_font: Some("georgia".into()),
            mono_font: Some("consola".into()),
            base_size: 18.0,
            zoom: 1.25,
            default_mode: Mode::Read,
            bar_position: BarPosition::Top,
            line_width: 72,
            tab_width: 4,
            word_wrap: false,
            reopen_session: false,
            onboarding: false,
            session: vec![SessionTab::from("a.md")],
            animations: Animations::Off,
            caret_width: 1.5,
            caret_blink: true,
            window: Some(WindowState {
                x: 10.0,
                y: 20.0,
                w: 900.0,
                h: 700.0,
                maximized: true,
            }),
            no_save: false,
            ..Settings::default()
        };
        s.save_to(&p).unwrap();
        assert_eq!(Settings::load_from(&p), s);
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            Settings::load_from(&dir.path().join("none.json")),
            Settings::default()
        );
    }

    #[test]
    fn old_file_with_missing_fields_still_loads() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        std::fs::write(&p, r#"{"theme":"Dark","zoom":1.5}"#).unwrap();
        let s = Settings::load_from(&p);
        assert_eq!(s.theme, "Dark");
        assert_eq!(s.zoom, 1.5);
        // Never set: the current default (R-Q1 moved it to 18).
        assert_eq!(s.base_size, 18.0);
        assert_eq!(s.bar_position, BarPosition::Bottom);
    }

    #[test]
    fn corrupt_file_gives_defaults_and_is_kept_as_bad() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        std::fs::write(&p, "{ not json").unwrap();
        assert_eq!(Settings::load_from(&p), Settings::default());
        let bad = dir.path().join("settings.bad.json");
        assert_eq!(std::fs::read_to_string(bad).unwrap(), "{ not json");
        assert!(!p.exists());
    }

    #[test]
    fn one_bad_value_resets_only_that_field() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        std::fs::write(
            &p,
            r#"{"theme":"Solarized","zoom":1.5,"bar_position":"Top","word_wrap":"yes"}"#,
        )
        .unwrap();
        let s = Settings::load_from(&p);
        // Any name is kept: it may be a theme file. An unknown one shows as
        // Light with a notice (config::themes, R-G3).
        assert_eq!(s.theme, "Solarized");
        assert_eq!(s.zoom, 1.5);
        assert_eq!(s.bar_position, BarPosition::Top);
        assert!(s.word_wrap);
        assert!(p.exists());
    }

    #[test]
    fn a_hand_edited_file_with_a_bom_still_loads() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        std::fs::write(&p, b"\xef\xbb\xbf{\"zoom\":1.5}").unwrap();
        assert_eq!(Settings::load_from(&p).zoom, 1.5);
    }

    #[test]
    fn a_file_that_is_not_utf8_is_kept_as_bad() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        std::fs::write(&p, b"{\"zoom\":\xff}").unwrap();
        assert_eq!(Settings::load_from(&p), Settings::default());
        assert!(dir.path().join("settings.bad.json").exists());
    }

    #[test]
    fn an_unreadable_file_is_never_overwritten() {
        // A folder in the file's place stands in for a sharing violation.
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        std::fs::create_dir(&p).unwrap();
        let s = Settings::load_from(&p);
        assert!(s.no_save);
        s.save_to(&p).unwrap();
        assert!(p.is_dir());
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        std::fs::write(&p, r#"{"zoom":40,"base_size":1,"line_width":0}"#).unwrap();
        let s = Settings::load_from(&p);
        assert_eq!((s.zoom, s.base_size, s.line_width), (4.0, 8.0, 30));
    }
}

#[cfg(test)]
mod nested_tests {
    use super::*;

    #[test]
    fn a_bad_value_in_a_group_resets_only_that_value() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        std::fs::write(
            &p,
            r#"{"bar":{"height":40,"text_size":"big"},"shortcuts":{"save":["Ctrl+Nope"],"quit":["Ctrl+Shift+Q"]}}"#,
        )
        .unwrap();
        let mut notices = Vec::new();
        let s = Settings::load_noting(&p, &mut notices);
        assert_eq!(s.bar.height, 40.0);
        assert_eq!(s.bar.text_size, 13.0);
        assert_eq!(s.shortcuts.save, Shortcuts::default().save);
        assert_eq!(s.shortcuts.quit, vec!["Ctrl+Shift+Q".parse().unwrap()]);
        assert_eq!(notices.len(), 2, "{notices:?}");
    }
}

#[cfg(test)]
mod review_05_tests {
    use super::*;

    #[test]
    fn a_corrupt_file_that_cannot_be_moved_aside_is_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        std::fs::write(&p, "{ not json").unwrap();
        // The move aside fails: something is in the way.
        let bad = dir.path().join("settings.bad.json");
        std::fs::create_dir(&bad).unwrap();
        std::fs::write(bad.join("keep"), "x").unwrap();
        let s = Settings::load_from(&p);
        s.save_to(&p).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{ not json");
    }

    #[test]
    fn unknown_keys_survive_a_save_with_a_notice() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        std::fs::write(&p, r#"{"zoom":1.5,"from_a_newer_build":{"x":[1,2]}}"#).unwrap();
        let mut n = Vec::new();
        let s = Settings::load_noting(&p, &mut n);
        assert_eq!(s.zoom, 1.5);
        assert!(n.iter().any(|m| m.contains("from_a_newer_build")), "{n:?}");
        s.save_to(&p).unwrap();
        let back: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(back["from_a_newer_build"], serde_json::json!({"x": [1, 2]}));
        assert_eq!(Settings::load_from(&p), s);
    }
}

#[cfg(test)]
mod review_09 {
    use super::*;

    #[test]
    fn one_bad_profile_keeps_the_others() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("settings.json");
        std::fs::write(&p, r#"{"profiles":{"Good":{"zoom":1.5},"Bad":5}}"#).unwrap();
        let mut n = Vec::new();
        let s = Settings::load_noting(&p, &mut n);
        assert!(s.profiles.contains_key("Good"));
        assert!(!s.profiles.contains_key("Bad"));
        assert_eq!(n.len(), 1, "{n:?}");
        assert!(n[0].contains("Bad"));
    }

    /// A session entry reads as a plain path (older files) or as an object
    /// with its mode and whether it was the active tab.
    #[test]
    fn session_entries_read_old_and_new_forms() {
        let v: Vec<SessionTab> =
            serde_json::from_str(r#"["a.md", {"path": "b.md", "mode": "Read", "active": true}]"#)
                .unwrap();
        assert_eq!(v[0], SessionTab::from("a.md"));
        assert_eq!(v[1].mode, Some(Mode::Read));
        assert!(v[1].active);
        let back: Vec<SessionTab> =
            serde_json::from_str(&serde_json::to_string(&v).unwrap()).unwrap();
        assert_eq!(back, v);
    }

    /// R-H1: the file holds what differs from the defaults, plus session and window.
    #[test]
    fn save_writes_only_what_differs() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("settings.json");
        let mut s = Settings {
            zoom: 1.2,
            ..Settings::default()
        };
        s.extra.insert("future".into(), 1.into());
        s.save_to(&p).unwrap();
        let text = std::fs::read_to_string(&p).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let keys: Vec<&str> = v.as_object().unwrap().keys().map(|k| k.as_str()).collect();
        let mut keys = keys;
        keys.sort();
        assert_eq!(keys, ["future", "session", "window", "zoom"], "{text}");
        assert!(text.contains("1.2") && !text.contains("1.20000"), "{text}");
        let mut n = Vec::new();
        assert_eq!(Settings::load_noting(&p, &mut n).zoom, 1.2);
    }

    /// R-K4: the Copy button's place round-trips as "bar", "page", "hidden".
    #[test]
    fn copy_button_round_trips() {
        assert_eq!(Settings::default().copy_button, CopyButton::Bar);
        for (word, place) in [
            ("bar", CopyButton::Bar),
            ("page", CopyButton::Page),
            ("hidden", CopyButton::Hidden),
        ] {
            let s: Settings =
                serde_json::from_str(&format!(r#"{{"copy_button":"{word}"}}"#)).unwrap();
            assert_eq!(s.copy_button, place);
            let back = serde_json::to_value(&s).unwrap();
            assert_eq!(back["copy_button"], word);
        }
    }

    /// R-Q12, R-M7: `corner.click` round-trips as "menu", "cycle" and
    /// "icons", and the settings page lists all three.
    #[test]
    fn corner_click_round_trips() {
        use crate::config::groups::CornerClick;
        assert_eq!(Settings::default().corner.click, CornerClick::Menu);
        for (word, click) in [
            ("menu", CornerClick::Menu),
            ("cycle", CornerClick::Cycle),
            ("icons", CornerClick::Icons),
        ] {
            let s: Settings =
                serde_json::from_str(&format!(r#"{{"corner":{{"click":"{word}"}}}}"#)).unwrap();
            assert_eq!(s.corner.click, click);
            let back = serde_json::to_value(s).unwrap();
            assert_eq!(back["corner"]["click"], word);
        }
        let m = crate::config::meta::find("corner.click").expect("no corner.click");
        assert_eq!(
            m.kind,
            crate::config::meta::Kind::Choice(&["menu", "cycle", "icons"])
        );
    }

    /// R-O1 rule 8: `animations` is "system", "on" or "off"; a saved true
    /// reads as "system", false as "off"; "system" follows the OS.
    #[test]
    fn animations_follow_the_system_and_migrate() {
        let read = |j: &str| serde_json::from_str::<Settings>(j).unwrap().animations;
        assert_eq!(Settings::default().animations, Animations::System);
        assert_eq!(read(r#"{"animations":true}"#), Animations::System);
        assert_eq!(read(r#"{"animations":false}"#), Animations::Off);
        assert_eq!(read(r#"{"animations":"on"}"#), Animations::On);
        assert_eq!(read(r#"{"animations":"off"}"#), Animations::Off);
        let back = serde_json::to_value(Settings::default()).unwrap();
        assert_eq!(back["animations"], "system");
        assert!(Animations::System.on(true) && !Animations::System.on(false));
        assert!(Animations::On.on(false) && !Animations::Off.on(true));
    }
}
