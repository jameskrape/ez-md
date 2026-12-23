//! The application: owns settings, tabs, popups and toasts, and runs one frame.

use crate::config::runtime::Runtime;
use crate::doc::{Document, Mode, SaveRoute};
use crate::fonts::{self, Available};
use crate::prompts::{self, DiskChoice};
use crate::recovery::{self, Autosave};
use crate::settings::{BarPosition, Settings, WindowState, ZOOM};
use crate::tabs::{Answer, Pending, Tabs};
use crate::theme::{self, Palette};
use crate::toast::Toast;
use crate::views::{self, Env};
use crate::{compare, find, instance, onboarding, settings_ui, ui_bar, window};
use eframe::egui::{self, Id, ViewportCommand};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// Everything a control can ask the app to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    New,
    Open,
    Save,
    SaveAs,
    /// A tab by its document id, never its place (review 07 N7).
    Close(u64),
    CloseActive,
    Switch(u64),
    NextTab,
    PrevTab,
    CycleMode,
    SetMode(Mode),
    ToggleSettings,
    Escape,
    Minimize,
    ToggleMaximize,
    Quit,
    CopyAll,
    Undo,
    Redo,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Find,
    /// Open setup again from the settings popup (R-N1a).
    RunSetup,
    /// A formatting command on the active editor (R-K1g).
    Format(crate::markdown::format::Command),
}

pub struct EzApp {
    /// The settings in effect: the stored ones with the active profile laid over.
    settings: Settings,
    /// A test run's command reader (debug builds only, `src/drive.rs`).
    driver: Option<crate::drive::Driver>,
    /// Stored settings, theme files, palette and live reload (requirement 15).
    config: Runtime,
    /// The palette last handed to egui.
    shown_palette: Option<Palette>,
    /// Zoom past what the interface can take, put into document text (R-Q4h).
    text_scale: f32,
    /// The settings were just reread from disk: apply them, do not write them back.
    reloaded: bool,
    /// The settings as last applied to egui, to notice changes.
    applied: Option<Settings>,
    save_at: Option<f64>,
    fonts: Available,
    tabs: Tabs,
    settings_open: bool,
    /// Where the popup opened and when; set while it is open (R-F14, R-F34).
    popup: Option<settings_ui::Popup>,
    /// The find bar, while open (R-F28).
    find: Option<find::Find>,
    pending: Option<Pending>,
    allow_close: bool,
    toast: Toast,
    /// The settings cell and mode tab together; the mode tab alone (R-T3).
    corner: egui::Rect,
    mode_tab: egui::Rect,
    /// Process start, for the first-frame timing printed when `EZ_MD_TIMING` is set.
    started: Option<std::time::Instant>,
    /// Set by `EZ_MD_CAPTURE`: screenshot the window, then close.
    #[cfg(debug_assertions)]
    capture: Option<crate::capture::Capture>,
    /// Paths handed over by a second launch (R-F8).
    incoming: Option<mpsc::Receiver<instance::Message>>,
    /// Crash recovery copies of dirty buffers (R-F22); none without a config dir.
    autosave: Option<Autosave>,
    /// Work recovered from a run that did not end cleanly, waiting for a decision.
    recovered: Vec<(PathBuf, recovery::Entry)>,
    /// The theme comparison, while open (R-T1).
    compare: Option<compare::View>,
    /// First-run setup, while open (R-N1a).
    setup: Option<onboarding::Setup>,
    /// Setup's font examples: wanted, and installed as `fonts::specimen(i)`.
    specimens: Vec<String>,
    specimens_installed: Vec<String>,
    /// The comparison's font slots as installed, and the pass that installed
    /// them: they draw from the next pass on (R-T1c).
    slots_installed: Vec<compare::SlotNames>,
    slots_pass: u64,
    /// The tab and mode the keyboard was last given to (drive C1, E5).
    keyboard_for: Option<(u64, Mode)>,
    /// A modal (setup, the close question) ended last frame: the document
    /// takes the keyboard once the modal no longer blocks it (R3-2, F4).
    refocus: bool,
    /// When the open files are next compared with the disk (R-F4).
    next_disk_check: f64,
    /// Save as you type (R-Q7, `files.autosave`).
    file_saves: crate::doc::AutoSave,
    /// Session files on a drive that was missing at start (review 02 N4).
    kept_session: Vec<crate::settings::SessionTab>,
    /// Session files opened after the first frame, around the tab opened
    /// before it, with the names that already failed (review 02 S8).
    later_session: Option<(Option<u64>, crate::tabs::Later, Vec<String>)>,
}

/// Takes a chord's key press out of the input. The physical key counts too, so
/// Ctrl+Shift+1 and Ctrl+Shift+. fire though Shift turns their keys into other
/// characters (R-K1g).
fn consume_chord(i: &mut egui::InputState, c: crate::config::shortcuts::Chord) -> bool {
    let mut hit = false;
    i.events.retain(|e| match e {
        egui::Event::Key {
            key,
            physical_key,
            pressed: true,
            modifiers,
            ..
        } if !hit
            && (*key == c.key || *physical_key == Some(c.key))
            && modifiers.matches_logically(c.mods) =>
        {
            hit = true;
            false
        }
        _ => true,
    });
    hit
}

/// The end of the settings failure, to know it again when the file is fixed.
const UNUSABLE: &str = "could not be used. See \"All settings\".";

/// The app's input options: keyboard zoom is the app's own chord, and a
/// press held for any time still clicks (egui's 0.8 s cap lost slow clicks).
fn input_options(ctx: &egui::Context) {
    ctx.options_mut(|o| {
        o.zoom_with_keyboard = false;
        o.input_options.max_click_duration = f64::INFINITY;
    });
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.display().to_string())
}

/// What a failed save says: what to do, not the system's code (drive AE-11).
/// A refused Save as names the picked file and asks for another name; a
/// refused save in place points at Save as (`chord`, empty when unbound).
fn save_failed_message(
    title: &str,
    picked: Option<&Path>,
    e: &std::io::Error,
    chord: &str,
) -> String {
    let name = picked.map_or_else(|| title.to_owned(), file_name);
    if e.kind() != std::io::ErrorKind::PermissionDenied {
        return format!("Couldn't save {name}: {e}");
    }
    match (picked, e.get_ref()) {
        (Some(_), Some(why)) => format!("Couldn't save {name}: {why}"),
        (Some(_), None) => format!("Couldn't save {name}: it can't be changed. Pick another name."),
        (None, _) => {
            let how = if chord.is_empty() {
                String::new()
            } else {
                format!(" ({chord})")
            };
            format!(
                "Couldn't save {name}: it can't be changed. Use Save as{how} to keep your changes."
            )
        }
    }
}

impl EzApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        (mut config, settings): (Runtime, Settings),
        paths: Vec<PathBuf>,
        started: std::time::Instant,
        server: Option<instance::Server>,
        compare: Vec<String>,
        setup: Option<onboarding::Screen>,
    ) -> Self {
        let ctx = &cc.egui_ctx;
        crate::os::refresh();
        // R-K3: with no saved theme, Light or Dark as the system prefers. winit's
        // Theme is not re-exported, so it is read by name.
        let dark = cc
            .winit_window()
            .and_then(|w| w.theme())
            .map(|t| format!("{t:?}") == "Dark");
        let mut settings = if dark.is_some() {
            config.follow_system(dark)
        } else {
            settings
        };
        window::clamp_on_start(cc, &mut settings);
        input_options(ctx);
        let incoming = server.map(|s| {
            let (tx, rx) = mpsc::channel();
            let waker = ctx.clone();
            s.spawn(move |p| {
                let took = tx.send(p).is_ok();
                if took {
                    waker.request_repaint();
                }
                took
            });
            rx
        });
        let autosave = recovery::dir().map(Autosave::new);
        let mut recovered = autosave
            .as_ref()
            .map(Autosave::leftovers)
            .unwrap_or_default();
        if let Some(old) = recovery::old_dir().filter(|d| d.is_dir()) {
            recovered.extend(Autosave::new(old).leftovers());
        }
        let mut app = EzApp {
            driver: crate::drive::enabled().then(Default::default),
            fonts: Available::scan(),
            settings,
            config,
            shown_palette: None,
            text_scale: 1.0,
            reloaded: false,
            applied: None,
            save_at: None,
            tabs: Tabs::default(),
            settings_open: false,
            popup: None,
            find: None,
            pending: None,
            allow_close: false,
            toast: Toast::default(),
            corner: egui::Rect::NOTHING,
            mode_tab: egui::Rect::NOTHING,
            started: Some(started),
            #[cfg(debug_assertions)]
            capture: crate::capture::Capture::from_env(),
            incoming,
            autosave,
            recovered,
            next_disk_check: 0.0,
            file_saves: Default::default(),
            kept_session: Vec::new(),
            later_session: None,
            compare: None,
            setup: setup.map(|s| onboarding::Setup::open(s, false)),
            specimens: Vec::new(),
            specimens_installed: Vec::new(),
            slots_installed: Vec::new(),
            slots_pass: 0,
            keyboard_for: None,
            refocus: false,
        };
        if app.settings.reopen_session {
            // Only the active file is read before the first frame (review 02 S8).
            let (first, later) = crate::tabs::split_session(&app.settings.session);
            let r = app.tabs.reopen(&first, app.settings.default_mode);
            let anchor = (!app.tabs.docs.is_empty()).then(|| app.tabs.docs[app.tabs.active].id);
            // Until they open, the rest stay in the saved session.
            app.kept_session = r.kept.into_iter().chain(later.all().cloned()).collect();
            app.later_session = Some((anchor, later, r.failed));
        }
        for p in paths {
            app.open(ctx, &p);
        }
        if !compare.is_empty() {
            app.start_compare(ctx, &compare, false);
        }
        // Capture runs set popup state without real input, so captures need no desktop:
        // EZ_MD_CAPTURE_UI is "settings", "find:<query>", "format",
        // "bubble:<from>,<to>" (chars), "link:<from>,<to>" (bytes; the Ctrl+K
        // field), "image:<byte>" (the image card of the line starting there)
        // or "compare:<a>,<b>[,<c>]"; a "focus:" prefix paints the find field
        // or the All settings filter as focused (the window holds no focus).
        #[cfg(debug_assertions)]
        if app.capture.is_some()
            && let Ok(state) = std::env::var("EZ_MD_CAPTURE_UI")
        {
            let state = match state.strip_prefix("focus:") {
                Some(rest) => {
                    let id = match rest.starts_with("find:") {
                        true => find::field_id(),
                        false => crate::settings_more::filter_field(),
                    };
                    ctx.data_mut(|d| d.insert_temp(crate::style::capture_focus_id(), id));
                    rest.to_owned()
                }
                None => state,
            };
            if state == "settings" || state == "settings:all" {
                app.settings_open = true;
            } else if let Some(q) = state.strip_prefix("find:") {
                let mut f = find::Find::new();
                f.query = q.to_owned();
                app.find = Some(f);
            } else if state == "format" {
                egui::Popup::open_id(ctx, egui::Id::unique("bar-format").with("popup"));
            } else if let Some((a, b)) = state
                .strip_prefix("bubble:")
                .and_then(|s| s.split_once(','))
            {
                // A selection from char a to b, as if made with the pointer.
                if let (Ok(a), Ok(b), Some(d)) =
                    (a.parse::<usize>(), b.parse::<usize>(), app.tabs.active())
                {
                    let mut st = egui::text_edit::TextEditState::default();
                    st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(a),
                        egui::text::CCursor::new(b),
                    )));
                    st.store(ctx, views::editor_id(d));
                    ctx.memory_mut(|m| m.request_focus(views::editor_id(d)));
                    ctx.data_mut(|m| m.insert_temp(views::format::capture_bubble_id(), true));
                }
            } else if let Some((a, b)) = state.strip_prefix("link:").and_then(|s| s.split_once(','))
            {
                if let (Ok(a), Ok(b), Some(d)) =
                    (a.parse::<usize>(), b.parse::<usize>(), app.tabs.active())
                {
                    ctx.memory_mut(|m| m.request_focus(views::editor_id(d)));
                    views::format::open_field(ctx, d, a, b);
                }
            } else if let Some(cell) = state.strip_prefix("cell:") {
                // "cell:<table byte>,<row>,<col>": a table cell edited in place.
                let n: Vec<usize> = cell.split(',').filter_map(|v| v.parse().ok()).collect();
                if let (&[t, r, c], Some(d)) = (n.as_slice(), app.tabs.active()) {
                    let id = views::editor_id(d);
                    ctx.memory_mut(|m| m.request_focus(id));
                    views::read::edit::open_cell(ctx, id, t, r, c);
                }
            } else if let Some(at) = state.strip_prefix("image:") {
                if let (Ok(at), Some(d)) = (at.parse::<usize>(), app.tabs.active()) {
                    views::read::edit::open_image_card(ctx, views::editor_id(d), at);
                }
            } else if let Some(list) = state.strip_prefix("compare:") {
                let given: Vec<String> = list.split(',').map(str::to_owned).collect();
                app.start_compare(ctx, &compare::absolute(&given), false);
            }
        }
        // A chosen family outside the R-F6 candidates needs the full scan; it runs in
        // the background and the fonts are reinstalled when it lands.
        let s = &app.settings;
        if [&s.body_font, &s.mono_font, &s.ui_font]
            .iter()
            .any(|n| n.as_deref().is_some_and(|n| !app.fonts.has(n)))
        {
            app.fonts.start_scan(ctx);
        }
        app.apply_settings(ctx);
        app.fit_zoom(ctx);
        app
    }

    /// Opens the session files left for after the first frame.
    fn reopen_later(&mut self, ctx: &egui::Context) {
        let Some((anchor, later, mut failed)) = self.later_session.take() else {
            return;
        };
        let r = self
            .tabs
            .reopen_around(anchor, &later, self.settings.default_mode);
        self.kept_session
            .retain(|k| !later.all().any(|l| l.path == k.path));
        self.kept_session.extend(r.kept);
        failed.extend(r.failed);
        let msg = match failed.as_slice() {
            [] => return,
            [one] => format!("Couldn't reopen {one} from last time"),
            many => format!("Couldn't reopen {} files from last time", many.len()),
        };
        self.toast.show(ctx, msg);
    }

    pub fn palette(&self) -> Palette {
        self.config.palette
    }

    fn open(&mut self, ctx: &egui::Context, path: &Path) {
        if let Err(e) = self.tabs.open_path(path, self.settings.default_mode) {
            self.toast
                .show(ctx, format!("Can't open {}: {e}", file_name(path)));
        }
    }

    /// Pushes changed settings into egui and schedules a debounced save.
    fn apply_settings(&mut self, ctx: &egui::Context) {
        let mut session = self.tabs.session();
        // Files on a drive that was not there stay for the next start.
        session.extend(
            (self.kept_session.iter())
                .filter(|k| !session.iter().any(|s| s.path == k.path))
                .cloned()
                .collect::<Vec<_>>(),
        );
        self.settings.session = session;
        // The full font list arrived: a named family may resolve now, so reinstall.
        if self.fonts.poll()
            && (self.settings.body_font.is_some() || self.settings.mono_font.is_some())
        {
            self.applied = None;
        }
        let slots = self
            .compare
            .as_ref()
            .map_or_else(Vec::new, compare::View::slot_names);
        if slots != self.slots_installed || self.specimens != self.specimens_installed {
            self.install_fonts(ctx);
        }
        // A reread still applies when only a theme file changed (drive R3-1):
        // the palette, the theme cards and the notices moved.
        if !self.reloaded && self.applied.as_ref() == Some(&self.settings) {
            return;
        }
        // A change made in the app goes into the stored settings (or the active
        // profile); one just read from disk is already there.
        let reloaded = std::mem::take(&mut self.reloaded);
        if self.applied.is_some() && !reloaded {
            self.config.commit(&mut self.settings);
        }
        self.apply_limits();
        self.config.publish(ctx);
        if self.config.fresh_notices {
            self.config.fresh_notices = false;
            let n = self.config.notices.len();
            let what = if n == 1 { "setting" } else { "settings" };
            // A failure stays until dismissed (drive a11y R3-3).
            self.toast.error(ctx, format!("{n} {what} {UNUSABLE}"));
        } else if reloaded && self.config.notices.is_empty() {
            // The file is fixed: its failure goes, any other stays (drive V4).
            self.toast.clear_error_saying(UNUSABLE);
        }
        let old = self.applied.as_ref();
        let s = &self.settings;
        // The radius settings live in the visuals too (R-T2).
        let radii = |l: &crate::config::groups::Layout| (l.panel_radius, l.control_radius);
        if self.shown_palette != Some(self.config.palette)
            || old.is_none_or(|o| radii(&o.layout) != radii(&s.layout))
        {
            theme::apply(ctx, &self.config.palette, &self.settings.layout);
            self.shown_palette = Some(self.config.palette);
        }
        let s = &self.settings;
        if self.applied.as_ref().is_none_or(|o| {
            o.body_font != s.body_font
                || o.reading_face != s.reading_face
                || o.mono_font != s.mono_font
                || o.ui_font != s.ui_font
        }) || self.specimens != self.specimens_installed
        {
            self.install_fonts(ctx);
        }
        let s = &self.settings;
        if self.applied.is_some() && !reloaded {
            self.save_at = Some(ctx.input(|i| i.time) + s.timing.settings_save_delay);
        }
        self.applied = Some(self.settings.clone());
    }

    /// Installs the reading, code and interface fonts, setup's examples and
    /// the open comparison's slots (R-T1c).
    fn install_fonts(&mut self, ctx: &egui::Context) {
        let s = &self.settings;
        let extra: Vec<fonts::Found> = (self.specimens.iter())
            .filter_map(|n| {
                let mut all = self.fonts.body.iter().chain(&self.fonts.sans);
                all.find(|f| f.name == *n).cloned()
            })
            .collect();
        let slots = self
            .compare
            .as_ref()
            .map_or_else(Vec::new, compare::View::slots);
        fonts::install_ui(
            ctx,
            fonts::reading(
                &self.fonts.body,
                &self.fonts.sans,
                s.reading_face,
                s.body_font.as_deref(),
            ),
            fonts::pick(&self.fonts.mono, s.mono_font.as_deref()),
            &fonts::ui_order(&self.fonts.ui, &self.fonts.body, s.ui_font.as_deref()),
            &extra,
            &slots,
        );
        self.specimens_installed = self.specimens.clone();
        self.slots_installed = self
            .compare
            .as_ref()
            .map_or_else(Vec::new, compare::View::slot_names);
        self.slots_pass = ctx.cumulative_pass_nr();
    }

    /// Pushes the limits other modules read without settings in hand.
    fn apply_limits(&mut self) {
        let s = &self.settings;
        crate::doc::set_max_file(u64::from(s.files.max_file_mb) * 1024 * 1024);
        views::set_live_max(s.files.live_max_kb as usize * 1024);
        window::set_grab(s.frame.resize_edge, s.frame.resize_corner);
        self.toast.show_for = s.timing.message_seconds;
        self.toast.error_for = s.timing.error_seconds;
        if let Some(a) = &mut self.autosave {
            a.delay = s.timing.recovery_delay;
        }
    }

    /// Rereads settings.json and the theme files when they changed on disk
    /// (R-G2). The disk wins over a save the app had not written yet.
    fn reload_config(&mut self, ctx: &egui::Context) {
        let was_broken = self.config.broken();
        let polled = self.config.poll(&self.settings);
        self.say_broken(ctx, was_broken);
        if let Some(s) = polled {
            let changed = s != self.settings;
            self.settings = s;
            self.save_at = None;
            self.reloaded = true;
            if changed {
                self.refresh_compare(ctx);
            }
        }
    }

    /// A settings.json that stops or starts parsing (on a reload or on the
    /// read before a save) is said at once and stays said until fixed:
    /// nothing changed in the app meanwhile is saved (drive S3).
    fn say_broken(&mut self, ctx: &egui::Context, was_broken: bool) {
        if self.config.broken() == was_broken {
            return;
        }
        self.config.publish(ctx);
        self.config.fresh_notices = false;
        if was_broken {
            self.toast.clear_error();
        } else {
            self.toast.error(ctx, crate::config::runtime::BROKEN);
        }
    }

    fn save_settings(&mut self, ctx: &egui::Context) {
        self.save_at = None;
        let was_broken = self.config.broken();
        let saved = self.config.save(&self.settings);
        self.say_broken(ctx, was_broken);
        match saved {
            // The file changed on disk first: it wins (R-H5).
            Ok(Some(s)) => {
                self.settings = s;
                self.reloaded = true;
            }
            Ok(None) => {}
            Err(e) => self
                .toast
                .error(ctx, format!("Couldn't save settings: {e}")),
        }
    }

    fn remember_window(&mut self, ctx: &egui::Context) {
        let (outer, inner, maximized) = ctx.input(|i| {
            let v = i.viewport();
            (v.outer_rect, v.inner_rect, v.maximized.unwrap_or(false))
        });
        // Stored in unzoomed points, the unit the viewport builder takes.
        let z = ctx.zoom_factor();
        let prev = self.settings.window;
        let Some(state) = window_state(outer, inner, maximized, prev, z) else {
            return;
        };
        if prev != Some(state) {
            self.settings.window = Some(state);
        }
    }

    /// Saves tab `i`, asking for a path when it has none. False when not saved.
    /// A file changed on disk since it was loaded is not overwritten: the
    /// "Overwrite?" question replaces the open one and carries it on (R-F4).
    fn save(&mut self, ctx: &egui::Context, i: usize, force_dialog: bool) -> bool {
        let Some(doc) = self.tabs.docs.get_mut(i) else {
            return false;
        };
        let route = doc.save_route(force_dialog);
        let dialog = route == SaveRoute::Dialog;
        if route == SaveRoute::AskOverwrite {
            let id = doc.id;
            self.pending = Some(
                self.pending
                    .map_or(Pending::Overwrite(id, crate::tabs::After::Nothing), |p| {
                        p.overwrite(id)
                    }),
            );
            return false;
        }
        let picked: Option<PathBuf> = if dialog && let Some(answer) = crate::drive::dialog() {
            match answer.into_iter().next() {
                Some(p) => Some(p),
                None => return false,
            }
        } else if dialog {
            let mut dialog = rfd::FileDialog::new()
                .add_filter("Markdown", &self.settings.files.save_extensions)
                .add_filter("All files", &["*"])
                .set_file_name(doc.save_name());
            if let Some(dir) = doc.path.as_deref().and_then(Path::parent) {
                dialog = dialog.set_directory(dir);
            }
            match dialog.save_file() {
                Some(p) => Some(p),
                None => return false,
            }
        } else {
            None
        };
        let result = match &picked {
            Some(p) => doc.save_as(p),
            None => doc.save(),
        };
        match result {
            Ok(()) => {
                // The save that failed has now worked (R-O1 rule 11).
                self.toast.clear_error();
                if dialog {
                    self.tabs.drop_twins(i);
                }
                true
            }
            Err(e) => {
                let chord = self.settings.shortcuts.label(Action::SaveAs);
                let msg = save_failed_message(&doc.title(), picked.as_deref(), &e, &chord);
                self.toast.error(ctx, msg);
                false
            }
        }
    }

    fn close_tab(&mut self, i: usize) {
        if let Some(id) = self.tabs.docs.get(i).map(|d| d.id)
            && self.tabs.close(i)
        {
            self.pending = Some(Pending::Close(id));
        }
    }

    /// Puts the keyboard back in the active document, wherever it edits.
    fn focus_editor(&self, ctx: &egui::Context) {
        if let Some(d) = self.tabs.active()
            && (views::shown_mode(d) != Mode::Read || views::read::editable(d))
        {
            let id = views::editor_id(d);
            // An editor with no caret yet starts at the top (review A2).
            let mut st = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
            if st.cursor.char_range().is_none() {
                st.cursor
                    .set_char_range(Some(egui::text::CCursorRange::default()));
                st.store(ctx, id);
            }
            ctx.memory_mut(|m| m.request_focus(id));
        }
    }

    /// Makes find's current match the editor's selection (R-D5, review 10
    /// J1). egui collapses an unfocused editor's selection every frame, so
    /// the range find marked has shrunk to its end by the time find closes.
    fn select_hit(&self, ctx: &egui::Context, f: &find::Find) {
        let (Some(d), Some(r)) = (self.tabs.active(), f.hit()) else {
            return;
        };
        let (Some(before), Some(hit)) = (d.text.get(..r.start), d.text.get(r)) else {
            return;
        };
        let a = before.chars().count();
        let id = views::editor_id(d);
        let mut st = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(a),
            egui::text::CCursor::new(a + hit.chars().count()),
        )));
        st.store(ctx, id);
    }

    /// A tab newly shown, or shown in a new mode, takes the keyboard, unless
    /// the keyboard is on a control other than an editor (drive C1, E5).
    fn follow_active(&mut self, ctx: &egui::Context) {
        let now = self.tabs.active().map(|d| (d.id, d.mode));
        if now == self.keyboard_for || self.pending.is_some() {
            return;
        }
        self.keyboard_for = now;
        let focused = ctx.memory(|m| m.focused());
        let on_editor = |f| self.tabs.docs.iter().any(|d| views::editor_id(d) == f);
        if focused.is_none_or(on_editor) {
            self.focus_editor(ctx);
        }
    }

    fn run(&mut self, ctx: &egui::Context, action: Action) {
        let mode = self.settings.default_mode;
        match action {
            Action::New => {
                self.tabs.new_untitled(mode);
            }
            Action::Open => {
                if let Some(paths) = crate::drive::dialog()
                    .map(|p| Some(p).filter(|p| !p.is_empty()))
                    .unwrap_or_else(|| {
                        rfd::FileDialog::new()
                            .add_filter("Markdown", &self.settings.files.open_extensions)
                            .add_filter("All files", &["*"])
                            .pick_files()
                    })
                {
                    for p in paths {
                        self.open(ctx, &p);
                    }
                }
            }
            Action::Save => {
                self.save(ctx, self.tabs.active, false);
            }
            Action::SaveAs => {
                self.save(ctx, self.tabs.active, true);
            }
            Action::Close(id) => {
                if let Some(i) = self.tabs.docs.iter().position(|d| d.id == id) {
                    self.close_tab(i);
                }
            }
            Action::CloseActive => self.close_tab(self.tabs.active),
            Action::Switch(id) => {
                if let Some(i) = self.tabs.docs.iter().position(|d| d.id == id) {
                    self.tabs.active = i;
                }
            }
            Action::NextTab => self.tabs.next(),
            Action::PrevTab => self.tabs.prev(),
            Action::CycleMode => {
                if let Some(d) = self.tabs.active_mut() {
                    d.mode = d.mode.next();
                }
                self.focus_editor(ctx);
            }
            Action::SetMode(m) => {
                if let Some(d) = self.tabs.active_mut() {
                    d.mode = m;
                }
                // The menu row that had the keyboard goes with the menu (drive R3-3).
                self.focus_editor(ctx);
            }
            Action::ToggleSettings => {
                self.settings_open = !self.settings_open;
                if self.settings_open {
                    self.find = None;
                    // One floating layer at a time: the Format popover goes (R-J5).
                    egui::Popup::close_id(ctx, egui::Id::unique("bar-format").with("popup"));
                }
            }
            Action::Find
                if self.settings_open
                    && self
                        .popup
                        .as_ref()
                        .is_some_and(|p| p.page == crate::settings_more::Page::All) =>
            {
                ctx.memory_mut(|m| m.request_focus(crate::settings_more::filter_field()));
            }
            Action::Find => {
                self.settings_open = false;
                self.find.get_or_insert_with(find::Find::new).refocus();
                // Now, not when the bar first draws: the next key is the
                // field's (drive E4).
                ctx.memory_mut(|m| m.request_focus(find::field_id()));
            }
            Action::Format(cmd) => {
                let markers = self.settings.read_markers;
                if let Some(d) = self.tabs.active_mut() {
                    let said = views::format::run(ctx, d, cmd, markers);
                    views::format::say(ctx, &mut self.toast, said);
                }
            }
            Action::RunSetup => {
                self.settings_open = false;
                self.find = None;
                self.setup = Some(onboarding::Setup::open(onboarding::Screen::First, true));
            }
            Action::Escape => {
                if self.pending.take().is_some() {
                    // Cancelled as by Cancel: the document takes the keyboard
                    // once the modal no longer blocks it (review 9 H1).
                    self.refocus = true;
                    ctx.request_repaint();
                    return;
                }
                // R-O1 rule 11: Escape first takes down a failure message.
                if self.toast.dismiss_error() {
                    return;
                }
                if self.settings_open {
                    self.settings_open = false;
                } else if let Some(f) = self.find.take() {
                    self.select_hit(ctx, &f);
                } else {
                    return;
                }
                // Back to the editor; after a find the match is its selection.
                self.focus_editor(ctx);
            }
            Action::Minimize => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
            Action::ToggleMaximize => {
                let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
            }
            Action::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
            Action::CopyAll => {
                if let Some(d) = self.tabs.active() {
                    views::copy::copy_all(ctx, &d.text, &mut self.toast, self.settings.copy_button);
                }
            }
            Action::Undo | Action::Redo => undo_active(ctx, &mut self.tabs, action == Action::Redo),
            Action::ZoomIn => {
                self.settings.zoom = (self.settings.zoom + self.settings.zoom_step).min(*ZOOM.end())
            }
            Action::ZoomOut => {
                self.settings.zoom =
                    (self.settings.zoom - self.settings.zoom_step).max(*ZOOM.start())
            }
            Action::ZoomReset => self.settings.zoom = 1.0,
        }
    }

    /// Reads the keyboard shortcuts (brief requirements 5 and 12), most specific first,
    /// before any widget can see them.
    fn shortcuts(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let table = self.settings.shortcuts.table();
        // Setup's card is modal too; its examples page is not (R-Q24).
        let card = (self.setup.as_ref()).is_some_and(|s| s.screen != onboarding::Screen::Page);
        let modal = self.pending.is_some() || !self.recovered.is_empty() || card;
        // Escape in a search with words clears them and keeps the field; in
        // an empty one it closes, below ("No settings match. Esc clears the
        // search.").
        let search = crate::settings_more::filter_field();
        let query = Id::unique("more-filter");
        let words = ctx.data(|d| d.get_temp::<String>(query).is_some_and(|q| !q.is_empty()));
        // egui lets go of the field on Escape before this runs: last frame's.
        let held = Id::unique("search-focused");
        let had = ctx.data_mut(|d| d.get_temp::<bool>(held).unwrap_or(false));
        let has = ctx.memory(|m| m.focused() == Some(search));
        ctx.data_mut(|d| d.insert_temp(held, has));
        if self.settings_open
            && self.pending.is_none()
            && words
            && (has || had)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            ctx.data_mut(|d| d.insert_temp(query, String::new()));
            ctx.memory_mut(|m| m.request_focus(search));
        }
        // Escape in a settings field (a number, a shortcut) is the field's:
        // it cancels the edit and lets go; the next one closes (drive S12).
        // The search field is where All settings opens, so it closes at once.
        let field = self.settings_open
            && self.pending.is_none()
            && ctx.text_edit_focused()
            && ctx.memory(|m| m.focused()) != Some(crate::settings_more::filter_field());
        // egui drops a text field's focus on Escape before the frame runs, so
        // the field is the one focused at the end of the frame before.
        let was = Id::unique("settings-field-focused");
        let before = ctx.data_mut(|d| d.get_temp::<bool>(was).unwrap_or(false));
        ctx.data_mut(|d| d.insert_temp(was, field));
        // A dropdown list open in the popup takes its own Escape (drive N2).
        let field = field || before || (self.settings_open && egui::Popup::is_any_open(ctx));
        ctx.input_mut(|i| {
            for (c, a) in table {
                if !shortcut_allowed(i.modifiers.alt, modal, a)
                    || (a == Action::Escape
                        && (field
                            || self.pending.is_none()
                                && !self.settings_open
                                && self.find.is_none()
                                && !self.toast.has_error()))
                {
                    continue;
                }
                if consume_chord(i, c) {
                    actions.push(a);
                }
            }
        });
        // Ctrl+wheel zooms.
        let delta = ctx.input(|i| i.zoom_delta());
        if delta != 1.0 {
            self.settings.zoom = (self.settings.zoom * delta).clamp(*ZOOM.start(), *ZOOM.end());
        }
    }

    fn handle_drops(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        for p in dropped {
            self.open(ctx, &p);
        }
    }

    fn drop_overlay(&self, ctx: &egui::Context, pal: &Palette) {
        if ctx.input(|i| i.raw.hovered_files.is_empty()) {
            return;
        }
        let screen = ctx.content_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            Id::unique("drop"),
        ));
        painter.rect_filled(screen, 0.0, pal.page.0.gamma_multiply(0.92));
        painter.text(
            screen.center(),
            egui::Align2::CENTER_CENTER,
            "Drop to open",
            egui::FontId::proportional(18.0),
            pal.muted.0,
        );
    }

    /// The open question about unsaved changes or an outside change (Save or
    /// Overwrite, Don't save, Cancel). The decisions live in `Tabs::answer`.
    fn unsaved_dialog(&mut self, ctx: &egui::Context, pal: &Palette) {
        let Some(pending) = self.pending else {
            return;
        };
        let Some(i) = self.tabs.asking(pending) else {
            self.pending = None;
            if pending == Pending::Quit {
                self.tabs.finish_quit();
                self.allow_close = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            return;
        };
        self.tabs.active = i;
        let title = self.tabs.docs[i].title();
        let answer = match pending {
            Pending::Overwrite(..) => prompts::ask(
                ctx,
                pal,
                "overwrite",
                &format!("{title} changed on disk since you opened it."),
                Some("Overwrite it with your version?"),
                prompts::OVERWRITE.0,
                prompts::OVERWRITE.1,
            )
            .map(|n| [Answer::Save, Answer::Cancel][n]),
            _ => prompts::ask(
                ctx,
                pal,
                "unsaved",
                &format!("Save changes to {title}?"),
                Some("Your changes will be lost if you don't save them."),
                prompts::UNSAVED.0,
                prompts::UNSAVED.1,
            )
            .map(|n| [Answer::DontSave, Answer::Cancel, Answer::Save][n]),
        };
        let Some(answer) = answer else {
            return;
        };
        let mut saved = false;
        if answer == Answer::Save {
            if matches!(pending, Pending::Overwrite(..)) {
                self.tabs.docs[i].keep_mine();
            }
            saved = self.save(ctx, i, false);
            if self.pending != Some(pending) {
                // Saving asked a new question (the file changed on disk).
                return;
            }
        }
        self.pending = self.tabs.answer(pending, answer, saved);
        // The keyboard leaves the dialog's buttons for the document, once the
        // modal no longer blocks it (drive edit-read F4).
        self.refocus = true;
        ctx.request_repaint();
    }

    /// Offers work recovered from a run that did not end cleanly (R-F22). The
    /// files stay until the user picks.
    fn recovery_dialog(&mut self, ctx: &egui::Context, pal: &Palette) {
        if self.recovered.is_empty() || self.pending.is_some() {
            return;
        }
        let n = self.recovered.len();
        let names: Vec<String> = self
            .recovered
            .iter()
            .map(|(_, e)| e.path.as_deref().map_or("Untitled".to_owned(), file_name))
            .collect();
        let question = if n == 1 {
            "Unsaved work from last time was recovered.".to_owned()
        } else {
            format!("Unsaved work in {n} documents from last time was recovered.")
        };
        let Some(pick) = prompts::ask(
            ctx,
            pal,
            "recovered",
            &question,
            Some(&names.join(", ")),
            prompts::RECOVERED.0,
            prompts::RECOVERED.1,
        ) else {
            return;
        };
        let found = std::mem::take(&mut self.recovered);
        if pick == 0 {
            let now = ctx.input(|i| i.time);
            let mode = self.settings.default_mode;
            if !recovery::restore_into(&mut self.tabs, self.autosave.as_mut(), &found, mode, now) {
                // The old copies stay until this run's copies exist (R-E5).
                self.toast.error(
                    ctx,
                    "Restored. The recovery copies are kept: new ones could not be written",
                );
            }
        } else {
            recovery::discard(&found);
        }
    }

    /// Opens a theme comparison (R-T1) on the active tab. Handed to a running
    /// window (`announce`), it says so with a quiet message, since
    /// the window is never raised for it. Writes `pending`, or `error` with
    /// the reasons when a candidate cannot be used.
    fn start_compare(&mut self, ctx: &egui::Context, sources: &[String], announce: bool) {
        let mut outcome = compare::Outcome::new(compare::State::Pending, sources);
        match self.resolve_compare(sources) {
            Ok(c) => {
                outcome = outcome.checked(&c);
                if announce {
                    let profiles = c.iter().filter(|c| c.is_profile()).count();
                    let what = match profiles {
                        0 => "themes",
                        p if p == c.len() => "profiles",
                        _ => "options",
                    };
                    self.toast
                        .show(ctx, format!("{} {what} to compare", c.len()));
                }
                self.settings_open = false;
                self.find = None;
                self.compare = Some(compare::View::new(c, &self.settings.theme));
                if self.compare.as_ref().map(compare::View::slot_names)
                    != Some(self.slots_installed.clone())
                {
                    self.install_fonts(ctx);
                }
            }
            Err(reasons) => {
                self.toast
                    .error(ctx, format!("Can't compare: {}", reasons[0]));
                outcome.state = compare::State::Error;
                outcome.reasons = reasons;
            }
        }
        self.write_outcome(ctx, &outcome);
    }

    /// The candidates over the settings in effect (R-T1c).
    fn resolve_compare(
        &mut self,
        sources: &[String],
    ) -> Result<Vec<compare::Candidate>, Vec<String>> {
        let config = &self.config;
        let palette_of = |s: &Settings, n: &mut Vec<String>| config.palette_for(s, n);
        let lib = &config.library;
        compare::resolve(lib, &self.settings, &palette_of, &mut self.fonts, sources)
    }

    /// The settings changed on disk during a comparison: the candidates are
    /// laid over them again, keeping the focus; one that no longer resolves
    /// ends the comparison with its reasons.
    fn refresh_compare(&mut self, ctx: &egui::Context) {
        let Some(sources) = self.compare.as_ref().map(compare::View::sources) else {
            return;
        };
        match self.resolve_compare(&sources) {
            Ok(c) => {
                let focus = self.compare.as_ref().map_or(0, |v| v.focus);
                let mut view = compare::View::new(c, &self.settings.theme);
                view.focus = focus;
                self.compare = Some(view);
            }
            Err(reasons) => {
                self.compare = None;
                self.toast
                    .error(ctx, format!("Can't compare: {}", reasons[0]));
                let mut o = compare::Outcome::new(compare::State::Error, &sources);
                o.reasons = reasons;
                self.write_outcome(ctx, &o);
            }
        }
    }

    fn write_outcome(&mut self, ctx: &egui::Context, o: &compare::Outcome) {
        if let Some(d) = &self.config.dir
            && let Err(e) = o.write(d)
        {
            let msg = format!("Couldn't write {}: {e}", compare::RESULT_FILE);
            self.toast.error(ctx, msg);
        }
    }

    /// Ends the comparison: a pick becomes the theme (copied into `themes/`,
    /// set in the active profile), a cancel changes nothing.
    fn finish_compare(&mut self, ctx: &egui::Context, choice: compare::Choice) {
        let Some(view) = self.compare.take() else {
            return;
        };
        let mut outcome = compare::Outcome::new(compare::State::Cancelled, &view.sources())
            .checked(&view.candidates);
        if let compare::Choice::Pick(i) = choice {
            let c = &view.candidates[i];
            match compare::pick(&mut self.config, &self.settings, c) {
                Ok(p) => {
                    let s = p.settings;
                    let name = match c.is_profile() {
                        true => {
                            self.toast.show(ctx, format!("Kept {}", c.name));
                            c.name.clone()
                        }
                        false => {
                            self.toast.show(ctx, format!("Theme set to {}", s.theme));
                            s.theme.clone()
                        }
                    };
                    outcome.state = compare::State::Picked;
                    outcome.picked = Some(name);
                    outcome.written = p.written;
                    outcome.before = p.before;
                    outcome.profile = p.profile;
                    outcome.absent = p.absent;
                    self.settings = s;
                    // Already saved: apply it without writing it back.
                    self.reloaded = true;
                    self.save_at = None;
                }
                Err(e) => {
                    let msg = format!("Couldn't keep {}: {e}", c.name);
                    self.toast.error(ctx, msg);
                    self.compare = Some(view);
                    return;
                }
            }
        }
        self.write_outcome(ctx, &outcome);
    }

    /// Takes paths from a second launch, then brings the window forward (R-F8).
    /// A theme comparison never raises the window (R-T1).
    fn take_incoming(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.incoming else {
            return;
        };
        let batches: Vec<instance::Message> = rx.try_iter().collect();
        let raise = batches.iter().any(|m| m.compare.is_empty());
        for m in batches {
            for p in &m.paths {
                self.open(ctx, p);
            }
            if !m.compare.is_empty() {
                self.start_compare(ctx, &m.compare, true);
            }
        }
        if raise {
            for c in forward_commands(instance::background()) {
                ctx.send_viewport_cmd(c);
            }
        }
    }

    /// Compares open files with the disk on focus and about once a second while
    /// the window is on screen (R-F4, review 04 S15); clean tabs reload, dirty
    /// ones get the strip.
    /// Applies the zoom, split between interface and text by the window width
    /// (R-Q4h). Arithmetic only; egui is told only when the split changes.
    fn fit_zoom(&mut self, ctx: &egui::Context) {
        let width = ctx.content_rect().width() * ctx.zoom_factor();
        // R-O1 rule 9: the Windows text size, reread on focus, multiplies the zoom.
        let s = &self.settings;
        let zoom = crate::os::zoom_for(s.zoom, s.follow_os_text_scale, crate::os::scale());
        let (ui, text) = crate::settings::split_zoom(zoom, width);
        if (ctx.zoom_factor() - ui).abs() > 1e-4 {
            ctx.set_zoom_factor(ui);
        }
        self.text_scale = text;
    }

    /// Theme "system" follows the OS live (R-Q2). winit reports the change as an
    /// event, so this only compares a value; nothing polls the OS.
    fn follow_os(&mut self, ctx: &egui::Context) {
        let os = ctx
            .input(|i| i.raw.system_theme)
            .map(|t| t == egui::Theme::Dark);
        if os.is_some() && os != self.config.system_dark() {
            self.config.set_system(os);
            if self.shown_palette != Some(self.config.palette) {
                theme::apply(ctx, &self.config.palette, &self.settings.layout);
                self.shown_palette = Some(self.config.palette);
            }
        }
    }

    fn check_disk(&mut self, ctx: &egui::Context) {
        let (now, minimized, gained) = ctx.input(|i| {
            let gained = i
                .events
                .iter()
                .any(|e| matches!(e, egui::Event::WindowFocused(true)));
            (i.time, i.viewport().minimized.unwrap_or(false), gained)
        });
        // R-O1 rule 8: the system settings are read again on focus, never polled.
        if gained {
            crate::os::refresh();
        }
        let pending = self.pending.is_some();
        if disk_check_due(now, self.next_disk_check, minimized, gained, pending) {
            // shortcut: stats every open tab on the UI thread; a tab on a dead
            // network share stalls the frame. Check only the active tab per second
            // if that ever bites (review 04 S15).
            for d in &mut self.tabs.docs {
                d.check_disk();
            }
            self.reload_config(ctx);
            self.next_disk_check = now + self.settings.timing.disk_check_seconds;
        }
        if !minimized {
            let every = self.settings.timing.disk_check_seconds;
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(every));
        }
    }
}

impl eframe::App for EzApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if let Some(d) = &mut self.driver {
            d.feed(ctx, raw);
        }
    }

    /// Closing the window with a comparison open answers it: cancelled (R-T1).
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let (Some(view), Some(d)) = (&self.compare, &self.config.dir) {
            let _ = compare::Outcome::new(compare::State::Cancelled, &view.sources()).write(d);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let pal = self.palette();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            if self.tabs.docs.iter().any(Document::is_dirty) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.pending = Some(Pending::Quit);
            } else {
                self.allow_close = true;
            }
        }

        if self.started.is_none() {
            self.reopen_later(&ctx);
        } else if self.later_session.is_some() {
            // The first frame is up; the next one opens the rest.
            ctx.request_repaint();
        }
        // winit rewrites the window style as it applies state, so a test run
        // keeps its window out of Alt+Tab every frame (review 04 N16). Not on
        // the first frame: the one change costs about 430 ms in the window's
        // message handling, which would hold the first frame.
        if crate::instance::background() && self.started.is_none() {
            crate::os::hide_from_switcher();
        }
        self.handle_drops(&ctx);
        // A local link's Open, last frame: the file opens in a tab.
        if let Some(p) = crate::views::format::take_open_request(&ctx) {
            self.open(&ctx, &p);
        }
        self.take_incoming(&ctx);
        self.check_disk(&ctx);
        self.follow_os(&ctx);
        let mut actions = Vec::new();
        let modal = self.pending.is_some() || !self.recovered.is_empty();
        let mut chose = None;
        if !modal && let Some(view) = &mut self.compare {
            chose = view.keys(&ctx);
        }
        let mut setup_out = onboarding::Out::Stay;
        if !modal && let Some(s) = &mut self.setup {
            setup_out = s.keys(&ctx);
        }
        let on_page = self
            .setup
            .as_ref()
            .is_some_and(|s| s.screen == onboarding::Screen::Page);
        if on_page {
            // The font row needs the full list, and its faces installed.
            self.fonts.start_scan(&ctx);
            self.specimens = onboarding::font_options(&self.fonts.body, &self.fonts.sans);
        }
        self.shortcuts(&ctx, &mut actions);

        let bar = ui_bar::show(
            ui,
            &self.tabs,
            &self.settings,
            &pal,
            maximized,
            &mut actions,
        );
        self.corner = bar.corner;
        self.mode_tab = bar.mode_tab;

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.page.0))
            .show(ui, |ui| {
                let area = ui.max_rect();
                if let (Some(f), Some(d)) = (&mut self.find, self.tabs.active()) {
                    f.refresh(d.id, &d.text);
                }
                // Zoom the interface could not take enlarges the text (R-Q4h).
                let scaled;
                let settings = if self.text_scale > 1.0 {
                    scaled = Settings {
                        base_size: self.settings.base_size * self.text_scale,
                        ..self.settings.clone()
                    };
                    &scaled
                } else {
                    &self.settings
                };
                let mut env = Env {
                    pal: &pal,
                    settings,
                    toast: &mut self.toast,
                    find_highlight: self.find.as_ref().and_then(find::Find::hit),
                    find_scroll: self
                        .find
                        .as_mut()
                        .is_some_and(|f| std::mem::take(&mut f.jump)),
                };
                // A comparison draws once its fonts are in (R-T1c); until
                // then the page stays as it was, for one frame.
                let ready = self.compare.as_ref().is_some_and(|v| {
                    v.ready(&self.slots_installed) && ctx.cumulative_pass_nr() > self.slots_pass
                });
                if self.compare.is_some() && !ready {
                    ctx.request_repaint();
                }
                // With the bar on top the find bar floats over the page's
                // top: the page starts below it (drive N7).
                let under_find = (self.settings.bar_position == BarPosition::Top)
                    .then(|| self.find.as_ref().and(find::rect(&ctx)))
                    .flatten()
                    .map_or(0.0, |r| (r.bottom() - area.top()).max(0.0));
                // At the bottom it floats over the last lines: scroll room.
                let over_find = (self.settings.bar_position == BarPosition::Bottom)
                    .then(|| self.find.as_ref().and(find::rect(&ctx)))
                    .flatten()
                    .map_or(0.0, |r| (area.bottom() - r.top()).max(0.0));
                find::set_bottom_inset(&ctx, over_find);
                match (&mut self.compare, self.tabs.active_mut()) {
                    _ if on_page => {}
                    (Some(view), doc) if ready => {
                        let doc = doc.map(|d| &*d);
                        if let Some(c) = view.show(ui, doc, &self.settings, &mut *env.toast) {
                            chose = Some(c);
                        }
                    }
                    (_, Some(doc)) => {
                        match prompts::disk_strip(ui, doc, &pal) {
                            Some(DiskChoice::Reload) => match doc.reload() {
                                Ok(()) => env.toast.clear_error(),
                                Err(e) => {
                                    let msg = format!("Couldn't reload {}: {e}", doc.title());
                                    env.toast.error(&ctx, msg);
                                }
                            },
                            Some(DiskChoice::KeepMine) => doc.keep_mine(),
                            Some(DiskChoice::UndoReload) => doc.undo_reload(),
                            None => {}
                        }
                        // The page holds still as the find bar on top comes
                        // and goes, except at the page's top, where it makes
                        // room so the bar covers nothing (final review N2,
                        // drive N7).
                        let room = egui::Id::unique("find-top-room");
                        let d = under_find - ctx.data(|m| m.get_temp(room)).unwrap_or(0.0);
                        ctx.data_mut(|m| m.insert_temp(room, under_find));
                        if d < 0.0 || (d > 0.0 && doc.scroll > 0.0) {
                            let jump = egui::Id::unique(("scroll-jump", doc.id));
                            ctx.data_mut(|m| m.insert_temp(jump, (doc.scroll + d).max(0.0)));
                        }
                        ui.add_space(under_find);
                        views::show(ui, doc, &mut env)
                    }
                    (_, None) => views::empty(ui, &pal, &self.settings.shortcuts),
                }
                if let Some(setup) = &mut self.setup {
                    let inp = onboarding::Inputs {
                        pal: &pal,
                        doc: self.tabs.active(),
                        dir: self.config.dir.as_deref(),
                        fonts: &self.specimens_installed,
                        themes: &self.config.library.themes,
                        toast: &mut self.toast,
                    };
                    let out = setup.show(ui, &mut self.settings, inp);
                    if out != onboarding::Out::Stay {
                        setup_out = out;
                    }
                }
                let anchor = match self.compare {
                    // Below the column headers, clear of the candidate names.
                    Some(_) => egui::pos2(
                        area.right() - 24.0,
                        area.top() + self.settings.bar.height + 8.0,
                    ),
                    None => views::copy_rect(area).right_bottom() + egui::vec2(0.0, 6.0),
                };
                let anchor = crate::toast::clear_of(anchor, self.popup.as_ref().map(|p| p.rect()));
                // A dismissed failure hands the keyboard back (drive V3).
                let quiet = !self.settings_open && self.find.is_none() && self.setup.is_none();
                match self.toast.draw(&ctx, anchor, &pal) {
                    crate::toast::Hit::Dismissed if quiet => self.focus_editor(&ctx),
                    // The same way setup's All settings link goes there.
                    crate::toast::Hit::AllSettings => setup_out = onboarding::Out::AllSettings,
                    _ => {}
                }
            });

        let at_bottom = self.settings.bar_position == BarPosition::Bottom;
        // Asked after the editor drew, so the one blocked frame cannot drop it.
        if std::mem::take(&mut self.refocus) {
            self.focus_editor(&ctx);
        }
        match setup_out {
            onboarding::Out::Stay => {}
            onboarding::Out::Close => {
                self.setup = None;
                self.refocus = true;
                ctx.request_repaint();
            }
            onboarding::Out::AllSettings => {
                self.setup = None;
                self.settings_open = true;
                let mut p = settings_ui::Popup::open(&ctx, self.corner, at_bottom);
                p.page = crate::settings_more::Page::All;
                self.popup = Some(p);
            }
        }
        if let Some(f) = &mut self.find
            && find::bar(&ctx, f, self.corner, at_bottom, &pal)
        {
            actions.push(Action::Escape);
        }
        if !self.settings_open {
            // However the popup closed, typing goes back to the document (review 05 S3).
            // Setup opened from the popup keeps the keyboard (drive R3-2).
            if self.popup.take().is_some() && self.find.is_none() && self.setup.is_none() {
                self.focus_editor(&ctx);
            }
        } else {
            self.fonts.start_scan(&ctx);
            let popup = self
                .popup
                .get_or_insert_with(|| settings_ui::Popup::open(&ctx, self.corner, at_bottom));
            popup.mode = self.tabs.active().map(views::shown_mode);
            popup.follow(self.corner, at_bottom);
            let before = actions.len();
            let outside = settings_ui::show(
                &ctx,
                &mut self.settings,
                &self.fonts,
                popup,
                &pal,
                &mut actions,
            );
            let on_corner = ctx
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|p| self.corner.contains(p));
            if outside && !on_corner && !popup.is_new(&ctx)
                || actions[before..]
                    .iter()
                    .any(|a| settings_ui::closes_popup(*a))
            {
                self.settings_open = false;
            }
        }
        self.unsaved_dialog(&ctx, &pal);
        self.recovery_dialog(&ctx, &pal);
        self.drop_overlay(&ctx, &pal);
        window::edges(
            &ctx,
            &pal,
            &self.settings.frame,
            maximized,
            self.mode_tab,
            at_bottom,
        );

        if let Some(c) = chose {
            self.finish_compare(&ctx, c);
        }
        for a in actions {
            self.run(&ctx, a);
        }
        self.follow_active(&ctx);
        if let Some(t) = self.started.take()
            && std::env::var_os("EZ_MD_TIMING").is_some()
        {
            eprintln!(
                "ez-md: first frame built {} ms after start",
                t.elapsed().as_millis()
            );
        }
        #[cfg(debug_assertions)]
        if let Some(c) = &mut self.capture {
            c.frame(&ctx);
        }
        crate::style::inset_tooltips(&ctx);
        self.remember_window(&ctx);
        self.apply_settings(&ctx);
        self.fit_zoom(&ctx);
        let now = ctx.input(|i| i.time);
        match self.save_at {
            Some(t) if now >= t || self.allow_close => self.save_settings(&ctx),
            Some(t) => ctx.request_repaint_after(std::time::Duration::from_secs_f64(t - now)),
            None => {}
        }
        if let Some(a) = &mut self.autosave {
            if let Some(wait) = a.tick(&self.tabs.docs, now) {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
            }
            if a.take_failure() {
                let msg = "Couldn't keep a recovery copy of unsaved work; save to be safe";
                self.toast.error(&ctx, msg.to_owned());
            }
        }
        if self.settings.files.autosave && self.pending.is_none() {
            let pause = self.settings.timing.autosave_delay;
            let (due, wait) = self.file_saves.due(&self.tabs.docs, now, pause);
            for i in due {
                self.save(&ctx, i, false);
            }
            if let Some(w) = wait {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(w));
            }
        }
    }
}

/// The window to remember: its normal rect, or the last normal rect marked
/// maximized. A window maximized before any normal rect was seen stores
/// nothing, so the next start keeps the default size (review 02 N7).
fn window_state(
    outer: Option<egui::Rect>,
    inner: Option<egui::Rect>,
    maximized: bool,
    prev: Option<WindowState>,
    z: f32,
) -> Option<WindowState> {
    match (outer, inner, maximized, prev) {
        (_, _, true, Some(p)) => Some(WindowState {
            maximized: true,
            ..p
        }),
        (_, _, true, None) => None,
        (Some(o), Some(i), _, _) => Some(WindowState {
            x: o.min.x * z,
            y: o.min.y * z,
            w: i.width() * z,
            h: i.height() * z,
            maximized,
        }),
        _ => None,
    }
}

/// What a handoff sends to bring the window forward (R-F8): nothing in
/// background mode, so test runs never take the user's focus (R-E9).
fn forward_commands(background: bool) -> Vec<ViewportCommand> {
    if background {
        return Vec::new();
    }
    vec![ViewportCommand::Minimized(false), ViewportCommand::Focus]
}

/// Whether a matched shortcut may run. AltGr arrives as Ctrl+Alt on Windows, so
/// no shortcut fires with Alt held (AltGr+Q types `@` on a German layout and must
/// not quit; review 02 S1). While a question is open only Escape runs (S10).
fn shortcut_allowed(alt: bool, modal: bool, a: Action) -> bool {
    !alt && (!modal || a == Action::Escape)
}

/// The bar's Undo and Redo (R-M3): one step in the active tab's own history,
/// leaving focus and the other tabs alone.
fn undo_active(ctx: &egui::Context, tabs: &mut Tabs, redo: bool) {
    if let Some(d) = tabs.active_mut()
        && !d.read_only
    {
        views::history_step(ctx, d, redo);
    }
}

/// Whether the open files are compared with the disk this frame.
fn disk_check_due(now: f64, next: f64, minimized: bool, gained: bool, pending: bool) -> bool {
    // Whenever on screen, not just focused (review 04 S15); never under a question,
    // where a deleted file would come back and loop the quit (S10).
    !pending && !minimized && (gained || now >= next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handoff_never_raises_a_background_window() {
        assert!(forward_commands(true).is_empty());
        assert_eq!(
            forward_commands(false),
            vec![ViewportCommand::Minimized(false), ViewportCommand::Focus]
        );
    }

    #[test]
    fn disk_checks_run_whenever_visible_but_never_under_a_question() {
        // Unfocused but on screen: still checked once a second (review 04 S15).
        assert!(disk_check_due(5.0, 4.0, false, false, false));
        assert!(
            !disk_check_due(3.5, 4.0, false, false, false),
            "not due yet"
        );
        assert!(disk_check_due(3.5, 4.0, false, true, false), "focus gained");
        assert!(!disk_check_due(5.0, 4.0, true, false, false), "minimized");
        // A question is open: a deleted file must not loop the quit (S10).
        assert!(!disk_check_due(5.0, 4.0, false, true, true));
    }

    #[test]
    fn altgr_never_fires_shortcuts() {
        assert!(!shortcut_allowed(true, false, Action::Quit));
        assert!(!shortcut_allowed(true, false, Action::CycleMode));
        assert!(shortcut_allowed(false, false, Action::Quit));
    }

    #[test]
    fn only_escape_runs_under_a_question() {
        assert!(!shortcut_allowed(false, true, Action::CloseActive));
        assert!(!shortcut_allowed(false, true, Action::New));
        assert!(!shortcut_allowed(false, true, Action::CycleMode));
        assert!(shortcut_allowed(false, true, Action::Escape));
    }

    /// R-M3: the bar's Undo steps back in the active tab only.
    #[test]
    fn undo_acts_on_the_active_tab() {
        use egui::text::{CCursor, CCursorRange};
        let ctx = egui::Context::default();
        let mut tabs = Tabs::default();
        tabs.new_untitled(Mode::Source);
        tabs.new_untitled(Mode::Source);
        for d in &mut tabs.docs {
            let id = views::editor_id(d);
            let mut st = egui::text_edit::TextEditState::default();
            let mut u = st.undoer();
            u.add_undo(&(CCursorRange::one(CCursor::new(0)), String::new()));
            d.text = "typed".into();
            u.add_undo(&(CCursorRange::one(CCursor::new(5)), d.text.clone()));
            st.set_undoer(u);
            st.store(&ctx, id);
        }
        tabs.active = 1;
        undo_active(&ctx, &mut tabs, false);
        assert_eq!(tabs.docs[1].text, "");
        assert_eq!(tabs.docs[0].text, "typed", "the other tab changed");
        undo_active(&ctx, &mut tabs, true);
        assert_eq!(tabs.docs[1].text, "typed");
        assert_eq!(ctx.memory(|m| m.focused()), None);
    }

    /// An app with no config folder, for driving whole frames headless.
    /// Drive N1: a press held longer than egui's 0.8 s still clicks, so a
    /// slow or unsteady hand does not lose the click (HIG accessibility,
    /// mobility).
    #[test]
    fn a_slow_press_still_clicks() {
        let ctx = egui::Context::default();
        input_options(&ctx);
        let p = egui::pos2(20.0, 20.0);
        let mut clicked = false;
        let mut t = 0.0;
        for events in [
            vec![egui::Event::PointerMoved(p)],
            vec![egui::Event::PointerButton {
                pos: p,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            }],
            vec![],
            vec![egui::Event::PointerButton {
                pos: p,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
        ] {
            let raw = egui::RawInput {
                time: Some(t),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                clicked |= ui
                    .put(
                        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(80.0, 40.0)),
                        egui::Button::new("Go"),
                    )
                    .clicked();
            });
            out.textures_delta.clear();
            t += 1.0;
        }
        assert!(clicked, "a 2 s press did not click");
    }

    fn test_app() -> EzApp {
        let (config, settings) = Runtime::load_from(None);
        EzApp {
            driver: None,
            fonts: Available::default(),
            settings,
            config,
            shown_palette: None,
            text_scale: 1.0,
            reloaded: false,
            applied: None,
            save_at: None,
            tabs: Tabs::default(),
            settings_open: false,
            popup: None,
            find: None,
            pending: None,
            allow_close: false,
            toast: Toast::default(),
            corner: egui::Rect::NOTHING,
            mode_tab: egui::Rect::NOTHING,
            started: None,
            #[cfg(debug_assertions)]
            capture: None,
            incoming: None,
            autosave: None,
            recovered: Vec::new(),
            next_disk_check: f64::INFINITY,
            file_saves: Default::default(),
            kept_session: Vec::new(),
            later_session: None,
            compare: None,
            setup: None,
            specimens: Vec::new(),
            specimens_installed: Vec::new(),
            slots_installed: Vec::new(),
            slots_pass: 0,
            keyboard_for: None,
            refocus: false,
        }
    }

    /// Ctrl+F on the All settings page finds a setting: it focuses that
    /// page's filter instead of closing settings for Find.
    #[test]
    fn find_on_all_settings_focuses_its_filter() {
        let ctx = egui::Context::default();
        let mut app = test_app();
        app.tabs.new_untitled(Mode::Read);
        let mut p = settings_ui::Popup::open(&ctx, egui::Rect::NOTHING, true);
        p.page = crate::settings_more::Page::All;
        app.popup = Some(p);
        app.settings_open = true;
        app.run(&ctx, Action::Find);
        assert!(app.settings_open && app.find.is_none(), "Find took over");
        let field = crate::settings_more::filter_field();
        assert!(ctx.memory(|m| m.has_focus(field)));
    }

    /// Review 02 N7: starting maximized never stores the maximized rect as
    /// the normal size.
    #[test]
    fn a_maximized_first_run_keeps_the_default_size() {
        let r = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1920.0, 1040.0),
        ));
        assert_eq!(window_state(r, r, true, None, 1.0), None);
        let normal = window_state(r, r, false, None, 1.0).unwrap();
        assert!(!normal.maximized);
        assert!(
            window_state(r, r, true, Some(normal), 1.0)
                .unwrap()
                .maximized
        );
    }

    /// Review 07 N7: tab actions name the tab, not its place, so two closes
    /// in one frame close the two tabs clicked.
    #[test]
    fn two_closes_in_one_frame_close_the_tabs_named() {
        let ctx = egui::Context::default();
        let mut app = test_app();
        for _ in 0..3 {
            app.tabs.new_untitled(Mode::Read);
        }
        let ids: Vec<u64> = app.tabs.docs.iter().map(|d| d.id).collect();
        app.run(&ctx, Action::Close(ids[0]));
        app.run(&ctx, Action::Close(ids[1]));
        let left: Vec<u64> = app.tabs.docs.iter().map(|d| d.id).collect();
        assert_eq!(left, [ids[2]]);
        app.tabs.new_untitled(Mode::Read);
        app.run(&ctx, Action::Switch(ids[2]));
        assert_eq!(app.tabs.active, 0);
    }

    /// R-K1d keeps Tab in the editor, so WCAG 2.1.2 needs a way out: Escape
    /// lets go of the editor and the next Tab moves to the bar's first stop.
    #[test]
    fn escape_then_tab_leaves_the_editor() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let mut app = test_app();
        app.tabs.new_untitled(Mode::Live);
        app.tabs.docs[0].text = "- a\n- b\n".into();
        let id = views::editor_id(&app.tabs.docs[0]);
        let mut frame = eframe::Frame::_new_kittest();
        let mut run = |app: &mut EzApp, key: Option<(egui::Key, egui::Modifiers)>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900.0, 700.0),
                )),
                events: key
                    .map(|(key, modifiers)| egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers,
                    })
                    .into_iter()
                    .collect(),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
            out.textures_delta.clear();
        };
        run(&mut app, None);
        ctx.memory_mut(|m| m.request_focus(id));
        run(&mut app, None);
        run(&mut app, Some((egui::Key::Tab, egui::Modifiers::NONE)));
        run(&mut app, None);
        assert_eq!(ctx.memory(|m| m.focused()), Some(id), "Tab kept the focus");
        run(&mut app, Some((egui::Key::Escape, egui::Modifiers::NONE)));
        run(&mut app, None);
        assert_ne!(ctx.memory(|m| m.focused()), Some(id), "Escape let go");
        run(&mut app, Some((egui::Key::Tab, egui::Modifiers::NONE)));
        run(&mut app, None);
        let f = ctx.memory(|m| m.focused());
        assert!(f.is_some() && f != Some(id), "Tab went to {f:?}");
    }

    /// Review 07 S6: from the document, Escape then Tab walks the whole
    /// window: the tab, the bar's controls, the dots and the mode tab, and round again.
    #[test]
    fn tab_walks_the_whole_window_and_wraps() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let mut app = test_app();
        app.tabs.new_untitled(Mode::Live);
        app.tabs.docs[0].text = "words\n".into();
        let id = views::editor_id(&app.tabs.docs[0]);
        let mut frame = eframe::Frame::_new_kittest();
        let mut run = |app: &mut EzApp, key: Option<egui::Key>| -> Vec<String> {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900.0, 700.0),
                )),
                events: key
                    .map(|key| egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    })
                    .into_iter()
                    .collect(),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
            out.textures_delta.clear();
            (out.platform_output.events.iter())
                .filter_map(|e| match e {
                    egui::output::OutputEvent::FocusGained(w) => w.label.clone(),
                    _ => None,
                })
                .collect()
        };
        run(&mut app, None);
        ctx.memory_mut(|m| m.request_focus(id));
        run(&mut app, None);
        run(&mut app, Some(egui::Key::Escape));
        run(&mut app, None);
        let mut seen: Vec<String> = Vec::new();
        for _ in 0..40 {
            let mut got = run(&mut app, Some(egui::Key::Tab));
            got.extend(run(&mut app, None));
            if let Some(l) = got.last() {
                if seen.first() == Some(l) && seen.len() > 1 {
                    break;
                }
                seen.push(l.clone());
            }
        }
        let has = |w: &str| seen.iter().any(|l| l.contains(w));
        assert!(has("View mode"), "no mode tab in {seen:?}");
        assert!(has("Settings"), "no settings dots in {seen:?}");
        assert!(has("Untitled"), "no tab in {seen:?}");
        assert!(has("Copy"), "no Copy document in {seen:?}");
        assert!(seen.len() < 40, "Tab never came round: {seen:?}");
    }

    /// Drives whole frames of `app` with `events`.
    fn frames(
        ctx: &egui::Context,
        app: &mut EzApp,
        events: Vec<egui::Event>,
    ) -> Vec<egui::epaint::ClippedShape> {
        frames_at(ctx, app, events, egui::vec2(900.0, 700.0))
    }

    /// As `frames`, in a window `size` big.
    fn frames_at(
        ctx: &egui::Context,
        app: &mut EzApp,
        events: Vec<egui::Event>,
        size: egui::Vec2,
    ) -> Vec<egui::epaint::ClippedShape> {
        let mut frame = eframe::Frame::_new_kittest();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
        out.textures_delta.clear();
        out.shapes
    }

    /// A chord as winit sends it: the logical key may be the shifted
    /// character (none for `*`), the physical key is the key's place.
    fn chord(logical: Option<egui::Key>, physical: egui::Key, shift: bool) -> egui::Event {
        let mut modifiers = egui::Modifiers::COMMAND;
        modifiers.shift = shift;
        egui::Event::Key {
            key: logical.unwrap_or(physical),
            physical_key: Some(physical),
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    /// Drive V5: a Format chord on a Read view past its edit cap says why
    /// nothing happened, as typing there does.
    #[test]
    fn a_format_chord_on_a_read_only_read_view_says_read_only() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let mut app = test_app();
        app.tabs.new_untitled(Mode::Read);
        app.tabs.docs[0].text = "word ".repeat(views::READ_EDIT_MAX / 5 + 10);
        for _ in 0..3 {
            frames(&ctx, &mut app, vec![]);
        }
        for c in [
            chord(None, egui::Key::B, false),
            chord(None, egui::Key::Num1, true),
        ] {
            frames(&ctx, &mut app, vec![c.clone()]);
            let shapes = frames(&ctx, &mut app, vec![]);
            let said = shapes.iter().any(|s| {
                matches!(&s.shape, egui::Shape::Text(t)
                    if t.galley.text().starts_with("Read only"))
            });
            assert!(said, "{c:?} said nothing");
        }
    }

    /// Drive N7: with the bar on top, the open find bar never covers the
    /// document's first heading; the page starts below it.
    #[test]
    fn find_with_the_bar_on_top_leaves_the_first_heading_clear() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let mut app = test_app();
        app.settings.bar_position = BarPosition::Top;
        app.tabs.new_untitled(Mode::Live);
        app.tabs.docs[0].text = format!("# {}\n\nbody\n", "Heading ".repeat(12));
        app.find = Some(find::Find::new());
        let mut shapes = Vec::new();
        for _ in 0..4 {
            shapes = frames(&ctx, &mut app, vec![]);
        }
        let bar = find::rect(&ctx).expect("no find bar");
        let heading = shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.text().starts_with("# Heading") => {
                    Some(t.galley.rows[0].rect().translate(t.pos.to_vec2()))
                }
                _ => None,
            })
            .expect("no heading");
        assert!(
            !bar.intersects(heading),
            "the find bar {bar:?} covers the heading {heading:?}"
        );
    }

    /// Finish review 5: with the bar at the bottom, the open find bar floats
    /// over the page's last lines; scrolled to the end, the last line clears
    /// it (a bottom inset of scroll room, nothing moves when find opens).
    #[test]
    fn find_with_the_bar_at_the_bottom_lets_the_last_line_clear() {
        for mode in [Mode::Source, Mode::Live, Mode::Read] {
            let ctx = egui::Context::default();
            crate::fonts::install(&ctx, None, None);
            let mut app = test_app();
            app.settings.bar_position = BarPosition::Bottom;
            // The default 48 pt of padding hides it at this size; none shows it.
            app.settings.layout.bottom_padding = 0.0;
            app.tabs.new_untitled(mode);
            let body = "A line of the page.\n\n".repeat(80);
            app.tabs.docs[0].text = format!("{body}Zebra closing words\n");
            app.find = Some(find::Find::new());
            // To the end by the wheel, as a reader would.
            let wheel = egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -2000.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            };
            frames(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(egui::pos2(300.0, 300.0))],
            );
            for _ in 0..6 {
                frames(&ctx, &mut app, vec![wheel.clone()]);
            }
            let mut shapes = Vec::new();
            for _ in 0..30 {
                shapes = frames(&ctx, &mut app, vec![]);
            }
            let bar = find::rect(&ctx).expect("no find bar");
            let last = shapes
                .iter()
                .find_map(|c| match &c.shape {
                    egui::Shape::Text(t) => (t.galley.rows.iter()).find_map(|r| {
                        let text: String = r.glyphs.iter().map(|g| g.chr).collect();
                        text.contains("Zebra")
                            .then(|| r.rect().translate(t.pos.to_vec2()))
                    }),
                    _ => None,
                })
                .expect("no last line");
            assert!(
                last.bottom() <= bar.top(),
                "{mode:?}: the find bar {bar:?} covers the last line {last:?}"
            );
        }
    }

    /// Final review N2: at the end of the page, closing find keeps the page
    /// where it was; the find bar's scroll room goes as the reader scrolls
    /// up, not at once (a 51 px jump of the match), with the bar at the
    /// bottom or the top.
    #[test]
    fn closing_find_at_the_end_keeps_the_page_still() {
        for bar_position in [BarPosition::Bottom, BarPosition::Top] {
            for mode in [Mode::Source, Mode::Live, Mode::Read] {
                let ctx = egui::Context::default();
                crate::fonts::install(&ctx, None, None);
                let mut app = test_app();
                app.settings.bar_position = bar_position;
                app.settings.layout.bottom_padding = 0.0;
                app.tabs.new_untitled(mode);
                let body = "A line of the page.\n\n".repeat(80);
                app.tabs.docs[0].text = format!("{body}Zebra closing words\n");
                app.find = Some(find::Find::new());
                let wheel = egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -2000.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                };
                frames(
                    &ctx,
                    &mut app,
                    vec![egui::Event::PointerMoved(egui::pos2(300.0, 300.0))],
                );
                for _ in 0..6 {
                    frames(&ctx, &mut app, vec![wheel.clone()]);
                }
                let zebra = |shapes: &[egui::epaint::ClippedShape]| {
                    shapes
                        .iter()
                        .find_map(|c| match &c.shape {
                            egui::Shape::Text(t) => (t.galley.rows.iter()).find_map(|r| {
                                let text: String = r.glyphs.iter().map(|g| g.chr).collect();
                                text.contains("Zebra")
                                    .then(|| r.rect().translate(t.pos.to_vec2()).top())
                            }),
                            _ => None,
                        })
                        .expect("no last line")
                };
                let mut shapes = Vec::new();
                for _ in 0..30 {
                    shapes = frames(&ctx, &mut app, vec![]);
                }
                let open = zebra(&shapes);
                app.find = None;
                for _ in 0..30 {
                    shapes = frames(&ctx, &mut app, vec![]);
                }
                let closed = zebra(&shapes);
                assert!(
                    (open - closed).abs() <= 0.5,
                    "{bar_position:?} {mode:?}: the last line moved from {open} to {closed}"
                );
            }
        }
    }

    /// Round-11 review M3: Live at 200% scrolled to the end, a settings
    /// reload that drops the zoom, a large text size and spacing (so the page
    /// is far shorter than the offset) shows the end of the document, not an
    /// empty window.
    #[test]
    fn a_reload_that_shortens_the_page_keeps_its_end_in_view() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().to_path_buf();
        let big = r#"{"zoom":2.0,"base_size":40,"typography":{"letter_spacing":0.12}}"#;
        std::fs::write(d.join("settings.json"), big).unwrap();
        let ctx = egui::Context::default();
        let mut app = test_app();
        app.fonts = Available::scan();
        (app.config, app.settings) = Runtime::load_from(Some(d.clone()));
        app.tabs.new_untitled(Mode::Live);
        let body = "A line of the page that wraps at the larger zoom.\n\n".repeat(60);
        app.tabs.docs[0].text = format!("{body}Zebra closing words\n");
        app.apply_settings(&ctx);
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -4000.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        };
        frames(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(egui::pos2(300.0, 300.0))],
        );
        for _ in 0..10 {
            frames(&ctx, &mut app, vec![wheel.clone()]);
        }
        std::fs::write(d.join("settings.json"), "{}").unwrap();
        app.next_disk_check = 0.0;
        let mut shapes = Vec::new();
        for _ in 0..6 {
            shapes = frames(&ctx, &mut app, vec![]);
        }
        assert_eq!(app.settings.zoom, 1.0);
        // Rows of the document drawn inside the 900 by 700 window.
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 700.0));
        let shown: Vec<String> = (shapes.iter())
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.text().contains("Zebra") => Some(
                    (t.galley.rows.iter())
                        .filter(|r| screen.intersects(r.rect().translate(t.pos.to_vec2())))
                        .map(|r| r.glyphs.iter().map(|g| g.chr).collect::<String>())
                        .filter(|s| !s.trim().is_empty())
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            })
            .flatten()
            .collect();
        assert!(
            shown.iter().any(|s| s.contains("Zebra")),
            "the window shows {shown:?}, not the document's end"
        );
    }

    /// R-K1g (2): the formatting chords work in Read, Live and Source, the
    /// shifted digit and period chords by their physical key, and each
    /// command is one undo step that restores the selection.
    #[test]
    fn formatting_chords_work_in_every_mode() {
        use egui::Key;
        for mode in [Mode::Read, Mode::Live, Mode::Source] {
            let cases: [(egui::Event, &str); 6] = [
                (chord(None, Key::B, false), "**word** two\n"),
                (chord(None, Key::I, false), "*word* two\n"),
                (chord(None, Key::E, false), "`word` two\n"),
                (
                    chord(Some(Key::Exclamationmark), Key::Num1, true),
                    "# word two\n",
                ),
                (chord(None, Key::Num8, true), "- word two\n"),
                (chord(Some(Key::Colon), Key::Period, true), "> word two\n"),
            ];
            for (ev, want) in cases {
                let ctx = egui::Context::default();
                crate::fonts::install(&ctx, None, None);
                let mut app = test_app();
                app.tabs.new_untitled(mode);
                app.tabs.docs[0].text = "word two\n".into();
                let id = views::editor_id(&app.tabs.docs[0]);
                frames(&ctx, &mut app, vec![]);
                let mut st = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
                let sel = egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(4),
                );
                st.cursor.set_char_range(Some(sel));
                st.store(&ctx, id);
                ctx.memory_mut(|m| m.request_focus(id));
                frames(&ctx, &mut app, vec![]);
                frames(&ctx, &mut app, vec![ev]);
                assert_eq!(app.tabs.docs[0].text, want, "{mode:?}");
                undo_active(&ctx, &mut app.tabs, false);
                assert_eq!(app.tabs.docs[0].text, "word two\n", "{mode:?} undo");
                let back = egui::text_edit::TextEditState::load(&ctx, id)
                    .and_then(|s| s.cursor.char_range());
                assert_eq!(back, Some(sel), "{mode:?} undo keeps the selection");
            }
        }
    }

    /// Round-6 review A2: a file just opened shows its caret at the start
    /// (TextEdit, Pages, Notepad), so the first key types there, not at the
    /// end of the file.
    #[test]
    fn an_opened_file_starts_with_the_caret_at_the_top() {
        for mode in [Mode::Read, Mode::Live, Mode::Source] {
            let ctx = egui::Context::default();
            crate::fonts::install(&ctx, None, None);
            let mut app = test_app();
            app.settings.default_mode = mode;
            app.tabs.new_untitled(mode);
            app.tabs.docs[0].text = "one\n".into();
            frames(&ctx, &mut app, vec![]);
            frames(&ctx, &mut app, vec![egui::Event::Text("A".into())]);
            assert_eq!(app.tabs.docs[0].text, "Aone\n", "{mode:?}");
        }
    }

    /// Drive C1, E5: a new tab, an opened file, a tab switch and a mode
    /// change all leave the keyboard in the document, in every mode, so the
    /// next keystroke types (Read edits since R-K1a).
    #[test]
    fn the_document_takes_the_keyboard_after_new_open_switch_and_mode() {
        use egui::Key;
        let text = |s: &str| egui::Event::Text(s.into());
        for mode in [Mode::Read, Mode::Live, Mode::Source] {
            let ctx = egui::Context::default();
            crate::fonts::install(&ctx, None, None);
            let mut app = test_app();
            app.settings.default_mode = mode;
            // Opened at start: the file is ready to type in.
            app.tabs.new_untitled(mode);
            app.tabs.docs[0].text = "one\n".into();
            frames(&ctx, &mut app, vec![]);
            frames(&ctx, &mut app, vec![text("A")]);
            assert_eq!(app.tabs.docs[0].text, "Aone\n", "{mode:?}: opened");
            // Ctrl+N, then type at once.
            frames(&ctx, &mut app, vec![chord(None, Key::N, false)]);
            frames(&ctx, &mut app, vec![text("B")]);
            assert_eq!(app.tabs.docs[1].text, "B", "{mode:?}: new tab");
            // Ctrl+Tab back to the first tab.
            let ctrl_tab = egui::Event::Key {
                key: Key::Tab,
                physical_key: Some(Key::Tab),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::CTRL | egui::Modifiers::COMMAND,
            };
            frames(&ctx, &mut app, vec![ctrl_tab]);
            frames(&ctx, &mut app, vec![text("C")]);
            assert_eq!(app.tabs.docs[0].text, "ACone\n", "{mode:?}: switch");
            // Ctrl+Shift+E, then type.
            frames(&ctx, &mut app, vec![chord(None, Key::E, true)]);
            frames(&ctx, &mut app, vec![text("D")]);
            assert_eq!(app.tabs.docs[0].text, "ACDone\n", "{mode:?}: mode change");
        }
    }

    /// Drive C17, E13, AE-13: closing unsaved work says what Don't save
    /// loses, and the buttons sit as Apple's alerts place them: Don't save
    /// leading and apart, Cancel, then Save, the default, trailing.
    #[test]
    fn the_close_question_says_what_is_lost_and_saves_last() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let mut app = test_app();
        app.tabs.new_untitled(Mode::Source);
        app.tabs.docs[0].text = "edited\n".into();
        assert!(app.tabs.docs[0].is_dirty());
        frames(&ctx, &mut app, vec![]);
        app.run(&ctx, Action::CloseActive);
        let mut shapes = Vec::new();
        for _ in 0..3 {
            shapes = frames(&ctx, &mut app, vec![]);
        }
        let at = |want: &str| {
            shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == want => Some(t.pos.x),
                _ => None,
            })
        };
        assert!(
            at("Your changes will be lost if you don't save them.").is_some(),
            "no line saying what is lost"
        );
        let (dont, cancel, save) = (at("Don't save"), at("Cancel"), at("Save"));
        let (Some(dont), Some(cancel), Some(save)) = (dont, cancel, save) else {
            panic!("buttons missing: {dont:?} {cancel:?} {save:?}");
        };
        assert!(dont < cancel && cancel < save, "{dont} {cancel} {save}");
    }

    /// Drive AE-3: Reload on the changed-on-disk strip works in every mode;
    /// in Read and Live the page margin under it took the press as a drag.
    #[test]
    fn reload_on_the_disk_strip_works_in_every_mode() {
        for mode in [Mode::Read, Mode::Live, Mode::Source] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("watched.md");
            std::fs::write(&path, "disk\n").unwrap();
            let ctx = egui::Context::default();
            crate::fonts::install(&ctx, None, None);
            let mut app = test_app();
            let big = egui::vec2(1400.0, 800.0);
            app.tabs.open_path(&path, mode).unwrap();
            app.tabs.docs[0].text = "mine\n".into();
            app.tabs.docs[0].conflict = true;
            let mut shapes = Vec::new();
            for _ in 0..3 {
                shapes = frames_at(&ctx, &mut app, vec![], big);
            }
            let reload = shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == "Reload" => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .expect("no Reload");
            let b = |pressed| egui::Event::PointerButton {
                pos: reload,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            frames_at(&ctx, &mut app, vec![egui::Event::PointerMoved(reload)], big);
            frames_at(&ctx, &mut app, vec![b(true)], big);
            frames_at(&ctx, &mut app, vec![b(false)], big);
            assert_eq!(app.tabs.docs[0].text, "disk\n", "{mode:?}");
        }
    }

    /// A refused Save as names the file that was picked and asks for another
    /// name, rather than sending the user back to Save as.
    #[test]
    fn a_refused_save_as_names_the_picked_file() {
        let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        let picked = Some(std::path::Path::new("dir/b.md"));
        let m = save_failed_message("a.md", picked, &denied, "Ctrl+Shift+S");
        assert_eq!(
            m,
            "Couldn't save b.md: it can't be changed. Pick another name."
        );
        let lossy = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "pick another name");
        let m = save_failed_message("a.md", picked, &lossy, "Ctrl+Shift+S");
        assert_eq!(m, "Couldn't save b.md: pick another name");
        let m = save_failed_message("a.md", None, &denied, "Ctrl+Shift+S");
        assert_eq!(
            m,
            "Couldn't save a.md: it can't be changed. Use Save as (Ctrl+Shift+S) to keep your changes."
        );
        let m = save_failed_message("a.md", None, &denied, "");
        assert_eq!(
            m,
            "Couldn't save a.md: it can't be changed. Use Save as to keep your changes."
        );
    }

    /// Drive AE-11: a save refused by the system says what to do instead,
    /// and Escape takes the message down.
    #[test]
    fn a_refused_save_says_what_to_do_and_escape_dismisses_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ro.md");
        std::fs::write(&path, "text\n").unwrap();
        let mut perms = std::fs::metadata(&path).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&path, perms.clone()).unwrap();
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let mut app = test_app();
        app.tabs.open_path(&path, Mode::Source).unwrap();
        app.tabs.docs[0].text = "edited\n".into();
        frames(&ctx, &mut app, vec![]);
        app.run(&ctx, Action::Save);
        let msg = app.toast.text().unwrap_or_default().to_owned();
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        std::fs::set_permissions(&path, perms).unwrap();
        assert!(msg.contains("Save as (Ctrl+Shift+S)"), "{msg}");
        assert!(!msg.contains("os error"), "{msg}");
        let esc = egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        frames(&ctx, &mut app, vec![esc]);
        assert_eq!(app.toast.text(), None, "Escape left the message up");
    }

    /// Drive E4: the find field takes the keystroke right after Ctrl+F.
    #[test]
    fn find_takes_the_very_next_keystroke() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let mut app = test_app();
        app.tabs.new_untitled(Mode::Source);
        app.tabs.docs[0].text = "plan\n".into();
        frames(&ctx, &mut app, vec![]);
        frames(&ctx, &mut app, vec![chord(None, egui::Key::F, false)]);
        frames(&ctx, &mut app, vec![egui::Event::Text("QQ".into())]);
        assert_eq!(app.tabs.docs[0].text, "plan\n", "typed into the document");
        assert_eq!(app.find.as_ref().map(|f| f.query.as_str()), Some("QQ"));
    }

    /// R-K1g (8) and R-J5: opening the settings with the Format popover up
    /// closes the popover, so one floating layer shows and the footer is in
    /// view and uncovered.
    #[test]
    fn settings_over_the_format_popover_keep_the_footer() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let mut app = test_app();
        app.tabs.new_untitled(Mode::Read);
        app.tabs.docs[0].text = "Some words here.\n".into();
        frames(&ctx, &mut app, vec![]);
        let format = egui::Id::unique("bar-format").with("popup");
        egui::Popup::open_id(&ctx, format);
        frames(&ctx, &mut app, vec![]);
        assert!(egui::Popup::is_id_open(&ctx, format), "no popover");
        let comma = chord(Some(egui::Key::Comma), egui::Key::Comma, false);
        frames(&ctx, &mut app, vec![comma]);
        for _ in 0..3 {
            frames(&ctx, &mut app, vec![]);
        }
        assert!(app.settings_open, "the settings did not open");
        assert!(
            !egui::Popup::is_id_open(&ctx, format),
            "the popover stayed open"
        );
        let f = app.popup.as_ref().unwrap().footer;
        assert!(
            f.height() > 40.0 && f.top() >= 0.0 && f.bottom() <= 700.0,
            "{f:?}"
        );
    }

    /// R-K1g (1)(a): Format, then Bold, makes the editor's selection bold.
    /// egui drops a selection when its editor loses focus, so the click on
    /// the bar must not cost it.
    #[test]
    fn the_format_popover_acts_on_the_selection() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let mut app = test_app();
        app.tabs.new_untitled(Mode::Read);
        app.tabs.docs[0].text = "Some words here.\n".into();
        let id = views::editor_id(&app.tabs.docs[0]);
        frames(&ctx, &mut app, vec![]);
        let mut st = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(5),
            egui::text::CCursor::new(10),
        )));
        st.store(&ctx, id);
        ctx.memory_mut(|m| m.request_focus(id));
        frames(&ctx, &mut app, vec![]);
        let click = |p: egui::Pos2, pressed| egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let word = ctx
            .read_response(egui::Id::unique("bar-format"))
            .expect("no Format")
            .rect
            .center();
        frames(&ctx, &mut app, vec![egui::Event::PointerMoved(word)]);
        frames(&ctx, &mut app, vec![click(word, true)]);
        frames(&ctx, &mut app, vec![click(word, false)]);
        let shapes = frames(&ctx, &mut app, vec![]);
        let bold = shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Bold" => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .expect("no popover");
        frames(&ctx, &mut app, vec![egui::Event::PointerMoved(bold)]);
        frames(&ctx, &mut app, vec![click(bold, true)]);
        frames(&ctx, &mut app, vec![click(bold, false)]);
        frames(&ctx, &mut app, vec![]);
        assert_eq!(app.tabs.docs[0].text, "Some **words** here.\n");
    }

    fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    /// An app with one tab in `mode` holding `text`, the caret at char `at`
    /// and the editor focused.
    fn focused_app(ctx: &egui::Context, mode: Mode, text: &str, at: usize) -> EzApp {
        crate::fonts::install(ctx, None, None);
        let mut app = test_app();
        app.tabs.new_untitled(mode);
        app.tabs.docs[0].text = text.into();
        let id = views::editor_id(&app.tabs.docs[0]);
        frames(ctx, &mut app, vec![]);
        let mut st = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(at),
        )));
        st.store(ctx, id);
        ctx.memory_mut(|m| m.request_focus(id));
        frames(ctx, &mut app, vec![]);
        app
    }

    /// After Ctrl+Shift+K, Tab and Tab stay in the
    /// editor (R-K1d) and the next letter is typed into the new block.
    #[test]
    fn tab_after_a_format_chord_stays_in_the_editor() {
        let ctx = egui::Context::default();
        let mut app = focused_app(&ctx, Mode::Live, "x", 1);
        let id = views::editor_id(&app.tabs.docs[0]);
        let none = egui::Modifiers::NONE;
        let mut shift = egui::Modifiers::COMMAND;
        shift.shift = true;
        for e in [
            key(egui::Key::K, shift),
            key(egui::Key::Tab, none),
            key(egui::Key::Tab, none),
            egui::Event::Text("y".into()),
        ] {
            frames(&ctx, &mut app, vec![e]);
            assert_eq!(
                ctx.memory(|m| m.focused()),
                Some(id),
                "focus left the editor"
            );
        }
        frames(&ctx, &mut app, vec![]);
        assert_eq!(app.tabs.docs[0].text, "```\nx        y\n```\n");
    }

    /// A format the place refuses says why as a failure (it
    /// stays, out of the accent, R-O1 rules 7 and 11), not as a flash.
    #[test]
    fn a_refused_format_says_why_as_a_failure() {
        let ctx = egui::Context::default();
        let mut app = focused_app(&ctx, Mode::Source, "a `code` b\n", 4);
        let mut chord = egui::Modifiers::COMMAND;
        chord.shift = true;
        frames(&ctx, &mut app, vec![key(egui::Key::X, chord)]);
        frames(&ctx, &mut app, vec![]);
        assert_eq!(app.tabs.docs[0].text, "a `code` b\n");
        assert!(app.toast.dismiss_error(), "no failure message");
    }

    /// Drive S14: setup's Serif and Sans cards draw in their own faces as
    /// soon as the faces are known, not at the next settings change; until
    /// then both drew in the reading font and looked the same.
    #[test]
    fn setup_specimens_install_without_a_settings_change() {
        let ctx = egui::Context::default();
        let mut app = test_app();
        frames(&ctx, &mut app, vec![]);
        app.specimens = vec!["A serif".into(), "A sans".into()];
        frames(&ctx, &mut app, vec![]);
        assert_eq!(
            app.specimens_installed, app.specimens,
            "the faces wait for a settings change"
        );
    }

    /// Drive S12: the first Escape in a settings field cancels the edit and
    /// leaves the field; the second closes the popup.
    #[test]
    fn escape_in_a_settings_field_leaves_the_field_first() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let mut app = test_app();
        app.settings.animations = crate::settings::Animations::Off;
        app.tabs.new_untitled(Mode::Read);
        let mut p = settings_ui::Popup::open(&ctx, egui::Rect::NOTHING, true);
        p.page = crate::settings_more::Page::All;
        app.popup = Some(p);
        app.settings_open = true;
        for _ in 0..4 {
            frames(&ctx, &mut app, vec![]);
        }
        let field = Id::unique(("list-edit", "shortcuts.save")).with("field");
        ctx.memory_mut(|m| m.request_focus(field));
        frames(&ctx, &mut app, vec![]);
        assert!(
            ctx.memory(|m| m.has_focus(field)),
            "the field took no focus"
        );
        let esc = || egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        frames(&ctx, &mut app, vec![esc()]);
        frames(&ctx, &mut app, vec![]);
        assert!(app.settings_open, "one Escape closed the popup");
        assert!(
            !ctx.memory(|m| m.has_focus(field)),
            "the field kept the keyboard"
        );
        frames(&ctx, &mut app, vec![esc()]);
        frames(&ctx, &mut app, vec![]);
        assert!(!app.settings_open, "the second Escape did not close it");
    }

    /// Finish review nit: "No settings match. Esc clears the search." is
    /// true: Escape in a search with words clears them and keeps the field;
    /// in an empty search it closes the popup, as before.
    #[test]
    fn escape_clears_a_search_before_it_closes() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let mut app = test_app();
        app.settings.animations = crate::settings::Animations::Off;
        app.tabs.new_untitled(Mode::Read);
        let mut p = settings_ui::Popup::open(&ctx, egui::Rect::NOTHING, true);
        p.page = crate::settings_more::Page::All;
        app.popup = Some(p);
        app.settings_open = true;
        for _ in 0..4 {
            frames(&ctx, &mut app, vec![]);
        }
        let field = crate::settings_more::filter_field();
        assert!(ctx.memory(|m| m.has_focus(field)), "search not focused");
        frames(&ctx, &mut app, vec![egui::Event::Text("zzqq".into())]);
        frames(&ctx, &mut app, vec![]);
        let query = || ctx.data(|d| d.get_temp::<String>(Id::unique("more-filter")));
        assert_eq!(query().as_deref(), Some("zzqq"), "the typing was dropped");
        let esc = || egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        frames(&ctx, &mut app, vec![esc()]);
        frames(&ctx, &mut app, vec![]);
        assert!(app.settings_open, "Escape closed the popup, search unread");
        assert_eq!(query().as_deref(), Some(""), "the search was kept");
        assert!(ctx.memory(|m| m.has_focus(field)), "the field let go");
        frames(&ctx, &mut app, vec![esc()]);
        frames(&ctx, &mut app, vec![]);
        assert!(!app.settings_open, "Escape in an empty search stays open");
    }

    /// Drive N2: with a dropdown list open in the settings popup, the first
    /// Escape closes only the list; the next closes the popup.
    #[test]
    fn escape_with_a_list_open_closes_only_the_list() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let mut app = test_app();
        app.settings.animations = crate::settings::Animations::Off;
        app.tabs.new_untitled(Mode::Read);
        app.popup = Some(settings_ui::Popup::open(&ctx, egui::Rect::NOTHING, true));
        app.settings_open = true;
        for _ in 0..4 {
            frames(&ctx, &mut app, vec![]);
        }
        // A list as a dropdown leaves it between frames: open in egui's memory.
        egui::Popup::open_id(&ctx, Id::unique("a-dropdown-list"));
        let esc = || egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        frames(&ctx, &mut app, vec![esc()]);
        frames(&ctx, &mut app, vec![]);
        assert!(app.settings_open, "Escape in a list closed the popup");
        frames(&ctx, &mut app, vec![esc()]);
        frames(&ctx, &mut app, vec![]);
        assert!(!app.settings_open, "the second Escape did not close it");
    }

    /// Drive S3: a settings.json broken while the app runs is said at once
    /// and stays said (R-O1 rule 11): an error message until dismissed, and
    /// the popup knows, so it can say changes are not saved. Fixed, the
    /// message goes.
    #[test]
    fn a_broken_settings_file_is_announced_until_fixed() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().to_path_buf();
        std::fs::write(d.join("settings.json"), r#"{"zoom":1.5}"#).unwrap();
        let ctx = egui::Context::default();
        let mut app = test_app();
        (app.config, app.settings) = Runtime::load_from(Some(d.clone()));
        frames(&ctx, &mut app, vec![]);
        std::fs::write(d.join("settings.json"), "{ \"theme\": \"Dark\", ").unwrap();
        app.reload_config(&ctx);
        frames(&ctx, &mut app, vec![]);
        assert!(
            crate::config::runtime::info(&ctx).broken,
            "the popup does not know"
        );
        assert!(app.toast.dismiss_error(), "no error message");
        std::fs::write(d.join("settings.json"), r#"{"zoom":1.5}"#).unwrap();
        app.toast.error(&ctx, "settings.json has an error");
        app.reload_config(&ctx);
        frames(&ctx, &mut app, vec![]);
        assert!(!crate::config::runtime::info(&ctx).broken);
        assert!(!app.toast.dismiss_error(), "the error stayed after the fix");
        // Broken again, found by the read before a save.
        std::fs::write(d.join("settings.json"), "{ \"zoom\": ").unwrap();
        app.save_settings(&ctx);
        assert!(crate::config::runtime::info(&ctx).broken, "a save hid it");
        assert!(app.toast.dismiss_error(), "no error message on save");
    }

    /// Final review H3: a settings.json reload that drops a profile (and its
    /// sans face) draws Read as a fresh start with that file does: inline
    /// code on the baseline and list numbers in place, not laid out in the
    /// old fonts and kept.
    #[test]
    fn a_reload_that_changes_fonts_draws_read_as_a_fresh_start() {
        let doc = "1. Use `code` here\n2. Two\n";
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().to_path_buf();
        let start = |json: &str| {
            std::fs::write(d.join("settings.json"), json).unwrap();
            let ctx = egui::Context::default();
            let mut app = test_app();
            app.fonts = Available::scan();
            (app.config, app.settings) = Runtime::load_from(Some(d.clone()));
            app.tabs.new_untitled(Mode::Read);
            app.tabs.docs[0].text = doc.into();
            // As `new` does, before the first frame.
            app.apply_settings(&ctx);
            for _ in 0..3 {
                frames(&ctx, &mut app, vec![]);
            }
            (ctx, app)
        };
        // What Read drew: each text's string, place and glyph baselines.
        let drawn = |shapes: Vec<egui::epaint::ClippedShape>| {
            let mut v = Vec::new();
            let mut all: Vec<egui::Shape> = shapes.into_iter().map(|c| c.shape).collect();
            while let Some(s) = all.pop() {
                match s {
                    egui::Shape::Vec(more) => all.extend(more),
                    egui::Shape::Text(t)
                        if t.galley.text().contains("Two") || t.galley.text() == "1." =>
                    {
                        let ys: Vec<f32> = (t.galley.rows.iter())
                            .flat_map(|r| r.row.glyphs.iter().map(move |g| r.pos.y + g.pos.y))
                            .collect();
                        v.push((t.galley.text().to_owned(), t.pos, t.galley.size(), ys));
                    }
                    _ => {}
                }
            }
            v.sort_by(|a, b| a.0.cmp(&b.0));
            v
        };
        let (ctx, mut app) = start(r#"{"profile":"Wide spacing"}"#);
        std::fs::write(d.join("settings.json"), "{}").unwrap();
        app.next_disk_check = 0.0;
        for _ in 0..3 {
            frames(&ctx, &mut app, vec![]);
        }
        assert_eq!(
            app.settings.reading_face,
            crate::settings::ReadingFace::Serif
        );
        let reloaded = drawn(frames(&ctx, &mut app, vec![]));
        let (ctx2, mut fresh) = start("{}");
        let fresh = drawn(frames(&ctx2, &mut fresh, vec![]));
        assert!(!fresh.is_empty(), "Read drew nothing");
        assert_eq!(reloaded, fresh);
    }

    /// Round 11 L1 (shot 34c): a reload that drops Wide spacing (and its sans
    /// face) hangs Live's wrapped list and quote lines as a fresh start with
    /// that file does, not by the marker widths of the old face.
    #[test]
    fn a_reload_that_changes_fonts_hangs_live_as_a_fresh_start() {
        let long = "Prototype the parser, then measure it in production and keep the numbers";
        let doc = format!("- {long}\n\n> {long}\n");
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().to_path_buf();
        let size = egui::vec2(520.0, 700.0);
        let start = |json: &str| {
            std::fs::write(d.join("settings.json"), json).unwrap();
            let ctx = egui::Context::default();
            let mut app = test_app();
            app.fonts = Available::scan();
            (app.config, app.settings) = Runtime::load_from(Some(d.clone()));
            app.tabs.new_untitled(Mode::Live);
            app.tabs.docs[0].text = doc.clone();
            app.apply_settings(&ctx);
            for _ in 0..3 {
                frames_at(&ctx, &mut app, vec![], size);
            }
            (ctx, app)
        };
        // Where each row of Live's galley starts.
        let rows = |ctx: &egui::Context| {
            let g = crate::views::live::last_galley(ctx, crate::views::live::Flavor::Live)
                .expect("Live drew no galley");
            (g.rows.iter())
                .map(|r| r.pos.x + r.row.glyphs.first().map_or(0.0, |g| g.pos.x))
                .collect::<Vec<f32>>()
        };
        let (ctx, mut app) = start(r#"{"profile":"Wide spacing"}"#);
        std::fs::write(d.join("settings.json"), "{}").unwrap();
        app.next_disk_check = 0.0;
        for _ in 0..4 {
            frames_at(&ctx, &mut app, vec![], size);
        }
        let reloaded = rows(&ctx);
        let (ctx2, mut fresh) = start("{}");
        frames_at(&ctx2, &mut fresh, vec![], size);
        let fresh = rows(&ctx2);
        assert!(fresh.len() > 4, "nothing wrapped: {fresh:?}");
        assert_eq!(reloaded, fresh);
    }

    /// Drive R3-1: a theme file deleted while the app runs falls back to
    /// Light everywhere (the popup's fill is egui's visuals), drops its card
    /// and says why, though settings.json did not change.
    #[test]
    fn a_deleted_theme_file_reaches_the_visuals_the_cards_and_a_notice() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().to_path_buf();
        std::fs::create_dir(d.join("themes")).unwrap();
        std::fs::write(
            d.join("themes").join("forest.json"),
            r##"{"base":"Dark","accent":"#3fa66b"}"##,
        )
        .unwrap();
        std::fs::write(d.join("settings.json"), r#"{"theme":"forest"}"#).unwrap();
        let ctx = egui::Context::default();
        let mut app = test_app();
        (app.config, app.settings) = Runtime::load_from(Some(d.clone()));
        frames(&ctx, &mut app, vec![]);
        assert_eq!(ctx.theme(), egui::Theme::Dark, "forest did not apply");
        std::fs::remove_file(d.join("themes").join("forest.json")).unwrap();
        app.reload_config(&ctx);
        frames(&ctx, &mut app, vec![]);
        assert_eq!(
            ctx.theme(),
            egui::Theme::Light,
            "the popup kept forest's fill"
        );
        let info = crate::config::runtime::info(&ctx);
        assert!(
            !(info.themes.iter()).any(|(n, _)| n.eq_ignore_ascii_case("forest")),
            "the forest card stayed"
        );
        assert!(
            app.toast
                .text()
                .is_some_and(|t| t.contains("could not be used")),
            "no notice: {:?}",
            app.toast.text()
        );
    }

    /// Drive a11y R3-3: settings the app could not use are said as a
    /// failure that stays until dismissed, not a message gone in 1.6 s.
    #[test]
    fn settings_that_could_not_be_used_stay_said() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().to_path_buf();
        std::fs::write(d.join("settings.json"), r#"{"zoom":1.5}"#).unwrap();
        let ctx = egui::Context::default();
        let mut app = test_app();
        (app.config, app.settings) = Runtime::load_from(Some(d.clone()));
        frames(&ctx, &mut app, vec![]);
        std::fs::write(d.join("settings.json"), r#"{"zoom":"big"}"#).unwrap();
        app.reload_config(&ctx);
        frames(&ctx, &mut app, vec![]);
        assert!(app.toast.has_error(), "said as {:?}", app.toast.text());
    }

    /// Drive V3: a click that dismisses a failure gives the document the
    /// keyboard back, so the next key types.
    #[test]
    fn dismissing_a_failure_gives_the_keyboard_back() {
        let ctx = egui::Context::default();
        let mut app = focused_app(&ctx, Mode::Source, "one\n", 3);
        app.toast.error(&ctx, "Couldn't save a.md");
        frames(&ctx, &mut app, vec![]);
        let r = ctx
            .memory(|m| m.area_rect(egui::Id::unique("toast")))
            .expect("no toast");
        let p = r.center();
        let button = |pressed| egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frames(&ctx, &mut app, vec![egui::Event::PointerMoved(p)]);
        frames(&ctx, &mut app, vec![button(true)]);
        frames(&ctx, &mut app, vec![button(false)]);
        frames(&ctx, &mut app, vec![]);
        assert!(!app.toast.has_error(), "not dismissed");
        frames(&ctx, &mut app, vec![egui::Event::Text("x".into())]);
        assert_eq!(app.tabs.docs[0].text, "onex\n", "the key went nowhere");
    }

    /// Drive V4: the settings failure goes once the file is fixed; any
    /// other failure up stays.
    #[test]
    fn a_fixed_settings_file_takes_its_failure_down() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().to_path_buf();
        std::fs::write(d.join("settings.json"), r#"{"zoom":"big"}"#).unwrap();
        let ctx = egui::Context::default();
        let mut app = test_app();
        (app.config, app.settings) = Runtime::load_from(Some(d.clone()));
        frames(&ctx, &mut app, vec![]);
        std::fs::write(d.join("settings.json"), r#"{"zoom":"bigger"}"#).unwrap();
        app.reload_config(&ctx);
        frames(&ctx, &mut app, vec![]);
        assert!(app.toast.has_error(), "not said: {:?}", app.toast.text());
        std::fs::write(d.join("settings.json"), r#"{"zoom":1.5}"#).unwrap();
        app.reload_config(&ctx);
        frames(&ctx, &mut app, vec![]);
        assert!(!app.toast.has_error(), "still up: {:?}", app.toast.text());
        app.toast.error(&ctx, "Couldn't save a.md");
        app.reload_config(&ctx);
        frames(&ctx, &mut app, vec![]);
        assert!(app.toast.has_error(), "another failure went too");
    }

    /// Drive R3-2: setup opened from the popup is modal. Keys never type
    /// into the document behind it and Tab stays on its cards; closed,
    /// typing goes back to the document.
    #[test]
    fn setup_is_modal_and_gives_the_keyboard_back() {
        use egui::{Key, Modifiers};
        let ctx = egui::Context::default();
        let mut app = focused_app(&ctx, Mode::Source, "one\n", 4);
        app.settings_open = true;
        frames(&ctx, &mut app, vec![]);
        app.run(&ctx, Action::RunSetup);
        frames(&ctx, &mut app, vec![]);
        frames(&ctx, &mut app, vec![egui::Event::Text("x".into())]);
        assert_eq!(app.tabs.docs[0].text, "one\n", "typed behind setup");
        let editor = views::editor_id(&app.tabs.docs[0]);
        for n in 0..6 {
            frames(&ctx, &mut app, vec![key(Key::Tab, Modifiers::NONE)]);
            frames(&ctx, &mut app, vec![]);
            let f = ctx.memory(|m| m.focused());
            let layer = f.and_then(|f| ctx.read_response(f)).map(|r| r.layer_id);
            assert!(f.is_some() && f != Some(editor), "Tab {n} went to {f:?}");
            assert_eq!(
                layer.map(|l| l.order),
                Some(egui::Order::Foreground),
                "Tab {n}"
            );
        }
        frames(&ctx, &mut app, vec![key(Key::Escape, Modifiers::NONE)]);
        assert!(app.setup.is_none(), "Escape did not close setup");
        frames(&ctx, &mut app, vec![]);
        frames(&ctx, &mut app, vec![egui::Event::Text("y".into())]);
        assert_eq!(app.tabs.docs[0].text, "one\ny", "typing did not come back");
    }

    /// Round 17 S1 (R-Q24: nothing behind the card takes input): app
    /// shortcuts do nothing while setup's card is up, as behind the close
    /// prompt.
    #[test]
    fn app_shortcuts_wait_behind_the_setup_card() {
        use egui::{Key, Modifiers};
        let ctx = egui::Context::default();
        let mut app = focused_app(&ctx, Mode::Source, "one\n", 4);
        app.run(&ctx, Action::RunSetup);
        frames(&ctx, &mut app, vec![]);
        let shift = Modifiers::COMMAND | Modifiers::SHIFT;
        frames(&ctx, &mut app, vec![key(Key::E, shift)]);
        frames(&ctx, &mut app, vec![key(Key::N, Modifiers::COMMAND)]);
        frames(&ctx, &mut app, vec![key(Key::W, Modifiers::COMMAND)]);
        frames(&ctx, &mut app, vec![]);
        assert!(app.setup.is_some(), "setup closed");
        assert_eq!(
            app.tabs.docs.len(),
            1,
            "a tab opened or closed behind setup"
        );
        assert_eq!(app.tabs.docs[0].mode, Mode::Source, "the mode changed");
    }

    /// Review 6 A6: a tooltip stays at least 8 px inside the window, even
    /// for the mode tab flush in the window's corner.
    #[test]
    fn a_tooltip_stays_8_px_inside_the_window() {
        let ctx = egui::Context::default();
        let mut app = focused_app(&ctx, Mode::Source, "one\n", 4);
        let at = egui::pos2(900.0 - 20.0, 700.0 - 10.0);
        frames(&ctx, &mut app, vec![egui::Event::PointerMoved(at)]);
        let mut shapes = Vec::new();
        for _ in 0..90 {
            shapes = frames(&ctx, &mut app, vec![]);
        }
        let text = shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().starts_with("View mode") => {
                    Some(t.visual_bounding_rect())
                }
                _ => None,
            })
            .expect("no mode tab tooltip");
        // The frame is the text plus the popup margin.
        let m = ctx.global_style().spacing.menu_margin;
        let frame = text + m;
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 700.0));
        assert!(
            window.shrink(8.0).contains_rect(frame),
            "tooltip {frame:?} not 8 px inside"
        );
    }

    /// Review 6 A8: "All settings" in the unusable-settings failure is a
    /// link: a click opens the popup on All settings and takes the failure
    /// down. The toast still takes no focus.
    #[test]
    fn the_toasts_all_settings_link_opens_all_settings() {
        let ctx = egui::Context::default();
        let mut app = focused_app(&ctx, Mode::Source, "one\n", 4);
        app.toast.error(&ctx, format!("1 setting {UNUSABLE}"));
        let mut shapes = Vec::new();
        for _ in 0..3 {
            shapes = frames(&ctx, &mut app, vec![]);
        }
        let at = shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) => {
                    let i = t.galley.text().find("All settings")?;
                    let i = t.galley.text()[..i].chars().count() + 3;
                    let r = t.galley.pos_from_cursor(egui::text::CCursor::new(i));
                    Some(t.pos + r.center().to_vec2())
                }
                _ => None,
            })
            .expect("no All settings in the toast");
        let b = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frames(&ctx, &mut app, vec![egui::Event::PointerMoved(at)]);
        frames(&ctx, &mut app, vec![b(true)]);
        frames(&ctx, &mut app, vec![b(false)]);
        frames(&ctx, &mut app, vec![]);
        assert!(!app.toast.has_error(), "the failure stayed up");
        let page = app.popup.as_ref().map(|p| p.page);
        assert!(
            app.settings_open && page == Some(crate::settings_more::Page::All),
            "open {}, page {page:?}",
            app.settings_open
        );
    }

    /// Review 6 A5: setup is modal, so it dims the window behind it with the
    /// same backdrop as the close prompt.
    #[test]
    fn setup_dims_the_window_as_the_close_prompt_does() {
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 700.0));
        let scrim = |shapes: &[egui::epaint::ClippedShape]| {
            shapes.iter().rev().find_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.rect == window && r.fill.a() < 255 => Some(r.fill),
                _ => None,
            })
        };
        let ctx = egui::Context::default();
        let mut app = focused_app(&ctx, Mode::Source, "one\n", 4);
        app.run(&ctx, Action::RunSetup);
        let mut shapes = Vec::new();
        for _ in 0..30 {
            shapes = frames(&ctx, &mut app, vec![]);
        }
        let setup = scrim(&shapes);
        frames(
            &ctx,
            &mut app,
            vec![key(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        assert!(app.setup.is_none(), "setup did not close");
        app.run(&ctx, Action::CloseActive);
        for _ in 0..30 {
            shapes = frames(&ctx, &mut app, vec![]);
        }
        let prompt = scrim(&shapes);
        assert!(prompt.is_some_and(|c| c.a() > 0), "prompt {prompt:?}");
        assert_eq!(setup, prompt, "setup's backdrop differs from the prompt's");
    }

    /// Drive R3-3: a mode picked from the mode menu by keyboard (focus on a
    /// menu row that then goes), or the current mode picked again, leaves
    /// typing in the document.
    #[test]
    fn a_mode_picked_from_the_menu_gives_the_document_the_keyboard() {
        let ctx = egui::Context::default();
        let mut app = focused_app(&ctx, Mode::Source, "one\n", 4);
        let row = egui::Id::unique("a mode menu row");
        ctx.memory_mut(|m| m.request_focus(row));
        app.run(&ctx, Action::SetMode(Mode::Source));
        frames(&ctx, &mut app, vec![]);
        frames(&ctx, &mut app, vec![egui::Event::Text("a".into())]);
        assert_eq!(app.tabs.docs[0].text, "one\na", "same mode picked again");
        ctx.memory_mut(|m| m.request_focus(row));
        app.run(&ctx, Action::SetMode(Mode::Live));
        frames(&ctx, &mut app, vec![]);
        frames(&ctx, &mut app, vec![egui::Event::Text("b".into())]);
        assert_eq!(app.tabs.docs[0].text, "one\nab", "Live picked by keyboard");
    }

    /// Ctrl+Shift+E leaves typing in the document in the view it lands on,
    /// as a mode picked from the menu does.
    #[test]
    fn cycling_the_mode_gives_the_document_the_keyboard() {
        let ctx = egui::Context::default();
        let mut app = focused_app(&ctx, Mode::Source, "one\n", 4);
        let row = egui::Id::unique("a focused control");
        ctx.memory_mut(|m| m.request_focus(row));
        app.run(&ctx, Action::CycleMode);
        frames(&ctx, &mut app, vec![]);
        frames(&ctx, &mut app, vec![egui::Event::Text("a".into())]);
        assert_eq!(app.tabs.docs[0].mode, Mode::Live);
        assert!(app.tabs.docs[0].text.contains('a'), "Live lost the key");
        ctx.memory_mut(|m| m.request_focus(row));
        app.run(&ctx, Action::CycleMode);
        frames(&ctx, &mut app, vec![]);
        frames(&ctx, &mut app, vec![egui::Event::Text("b".into())]);
        assert_eq!(app.tabs.docs[0].mode, Mode::Read);
        assert!(app.tabs.docs[0].text.contains('b'), "Read lost the key");
    }

    /// Round-9 review H1: Escape on the close question cancels it and gives
    /// the document the keyboard back, as Cancel does.
    #[test]
    fn escape_on_the_close_question_gives_the_keyboard_back() {
        let ctx = egui::Context::default();
        let mut app = focused_app(&ctx, Mode::Source, "aa", 2);
        app.run(&ctx, Action::CloseActive);
        for _ in 0..3 {
            frames(&ctx, &mut app, vec![]);
        }
        assert!(app.pending.is_some(), "no close question");
        frames(
            &ctx,
            &mut app,
            vec![key(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        frames(&ctx, &mut app, vec![]);
        assert!(app.pending.is_none(), "Escape did not cancel");
        frames(&ctx, &mut app, vec![egui::Event::Text("cc".into())]);
        assert_eq!(app.tabs.docs[0].text, "aacc", "typing was lost");
    }

    /// Round-10 review J1 and R-D5: after find, Escape gives the editor the
    /// keyboard with the match selected, in every mode.
    #[test]
    fn escape_after_find_keeps_the_match_selected() {
        for mode in [Mode::Source, Mode::Live, Mode::Read] {
            let ctx = egui::Context::default();
            let mut app = focused_app(&ctx, mode, "one porter two\n", 0);
            frames(&ctx, &mut app, vec![chord(None, egui::Key::F, false)]);
            frames(&ctx, &mut app, vec![egui::Event::Text("porter".into())]);
            frames(
                &ctx,
                &mut app,
                vec![key(egui::Key::Enter, egui::Modifiers::NONE)],
            );
            for _ in 0..2 {
                frames(&ctx, &mut app, vec![]);
            }
            frames(
                &ctx,
                &mut app,
                vec![key(egui::Key::Escape, egui::Modifiers::NONE)],
            );
            for _ in 0..2 {
                frames(&ctx, &mut app, vec![]);
            }
            assert!(app.find.is_none(), "{mode:?}: find stayed open");
            let id = views::editor_id(&app.tabs.docs[0]);
            assert_eq!(ctx.memory(|m| m.focused()), Some(id), "{mode:?}: no focus");
            let sel = egui::text_edit::TextEditState::load(&ctx, id)
                .and_then(|s| s.cursor.char_range())
                .map(|r| {
                    let [a, b] = r.sorted_cursors();
                    (a.index.0, b.index.0)
                });
            assert_eq!(sel, Some((4, 10)), "{mode:?}: the match is not selected");
        }
    }

    /// Drive edit-read F4: after the close question closes a tab (Don't
    /// save), the tab now shown takes the keyboard, so typing lands in it.
    #[test]
    fn the_tab_left_after_the_close_question_takes_the_keyboard() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let mut app = test_app();
        for t in ["aa", "bb"] {
            app.tabs.new_untitled(Mode::Source);
            app.tabs.docs.last_mut().unwrap().text = t.into();
        }
        frames(&ctx, &mut app, vec![]);
        app.run(&ctx, Action::CloseActive);
        let mut shapes = Vec::new();
        for _ in 0..3 {
            shapes = frames(&ctx, &mut app, vec![]);
        }
        let dont = shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Don't save" => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .expect("no Don't save");
        let b = |pressed| egui::Event::PointerButton {
            pos: dont,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frames(&ctx, &mut app, vec![egui::Event::PointerMoved(dont)]);
        frames(&ctx, &mut app, vec![b(true)]);
        frames(&ctx, &mut app, vec![b(false)]);
        assert_eq!(app.tabs.docs.len(), 1, "the tab did not close");
        frames(&ctx, &mut app, vec![]);
        frames(&ctx, &mut app, vec![egui::Event::Text("cc".into())]);
        // Its text was set, never typed, so its caret starts at the top (A2).
        assert_eq!(app.tabs.docs[0].text, "ccaa", "typing was lost");
    }

    /// Drive a11y R3-5: in a window with the room, the bar's Format popover
    /// shows every row, Quote and Code block included, not stopped at
    /// egui's 400 px default.
    #[test]
    fn the_format_popover_uses_the_window_height() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let mut app = test_app();
        app.tabs.new_untitled(Mode::Source);
        app.tabs.docs[0].text = "Some words here.\n".into();
        let size = egui::vec2(1100.0, 800.0);
        frames_at(&ctx, &mut app, vec![], size);
        let word = ctx
            .read_response(egui::Id::unique("bar-format"))
            .expect("no Format")
            .rect
            .center();
        let click = |pressed| egui::Event::PointerButton {
            pos: word,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frames_at(&ctx, &mut app, vec![egui::Event::PointerMoved(word)], size);
        frames_at(&ctx, &mut app, vec![click(true)], size);
        frames_at(&ctx, &mut app, vec![click(false)], size);
        frames_at(&ctx, &mut app, vec![], size);
        let shapes = frames_at(&ctx, &mut app, vec![], size);
        for row in ["Quote", "Code block"] {
            let seen = shapes.iter().any(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == row => {
                    s.clip_rect.contains_rect(t.visual_bounding_rect())
                }
                _ => false,
            });
            assert!(seen, "{row} is cut off or scrolled away");
        }
    }

    /// Drive a11y R3-4: in Read, Ctrl+End on a file ending with a newline
    /// shows the whole caret line above the bar.
    #[test]
    fn ctrl_end_in_read_shows_the_caret_line_above_the_bar() {
        // The shape of the report's nested.md: each item nested in the last.
        let mut text: String = (1..=30).map(|i| format!("Paragraph {i}.\n\n")).collect();
        text.extend((0..30).map(|i| format!("{:w$}1. ordered {i}\n", "", w = 3 * i)));
        let ctx = egui::Context::default();
        let mut app = focused_app(&ctx, Mode::Read, &text, 0);
        let size = egui::vec2(1100.0, 800.0);
        let end = text.chars().count();
        ctx.all_styles_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        let ctrl_end = key(
            egui::Key::End,
            egui::Modifiers::CTRL | egui::Modifiers::COMMAND,
        );
        frames_at(&ctx, &mut app, vec![ctrl_end], size);
        for _ in 0..5 {
            frames_at(&ctx, &mut app, vec![], size);
        }
        let d = &app.tabs.docs[0];
        let g = views::read::edit::last_galley(&ctx, d.id).unwrap();
        let rect = ctx.read_response(views::editor_id(d)).unwrap().rect;
        let caret = g.pos_from_cursor(egui::text::CCursor::new(end));
        // egui draws the caret a body row tall, whatever its row holds.
        let font = crate::fonts::body(app.settings.base_size);
        let row = ctx.fonts_mut(|f| f.row_height(&font));
        let bottom = rect.min.y + caret.min.y + row;
        let bar = size.y - app.settings.bar.height;
        assert!(
            bottom <= bar,
            "the caret ends at {bottom}, under the bar at {bar}"
        );
    }
}
