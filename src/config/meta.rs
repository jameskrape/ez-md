//! One line per setting: where it lives in `settings.json`, its plain label,
//! what it does, and what values it takes. The schema, the "All settings"
//! page and the loader's range checks all read this table, and a test holds
//! it to the `Settings` struct field for field.

/// What values a setting takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Bool,
    Num(f64, f64),
    Int(f64, f64),
    /// A number, or null for "automatic".
    OptNum(f64, f64),
    /// A name, or null for "automatic" (fonts, the profile).
    OptText,
    /// One of these words.
    Choice(&'static [&'static str]),
    /// A theme name: built in or a theme file.
    Theme,
    /// A list of key chords.
    Chords,
    /// A list of words (file extensions).
    Words,
    /// Six numbers, H1 to H6.
    Scale,
    /// Palette roles laid over the theme.
    Colors,
    /// Named partial settings.
    Profiles,
    /// Kept by the app (open tabs, window place); not shown on the page.
    Internal,
}

pub struct Meta {
    pub path: &'static str,
    /// The heading it sits under on the "All settings" page.
    pub group: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: Kind,
    /// Shows in a Read column, so a comparison may vary it (R-T1c).
    pub column: bool,
}

impl Meta {
    pub fn range(&self) -> Option<(f64, f64)> {
        match self.kind {
            Kind::Num(a, b) | Kind::Int(a, b) | Kind::OptNum(a, b) => Some((a, b)),
            _ => None,
        }
    }
}

use Kind::*;

macro_rules! m {
    ($path:expr, $group:expr, $label:expr, $kind:expr, $help:expr) => {
        m!(@ $path, $group, $label, $kind, $help, false)
    };
    ($path:expr, $group:expr, $label:expr, $kind:expr, $help:expr, column) => {
        m!(@ $path, $group, $label, $kind, $help, true)
    };
    (@ $path:expr, $group:expr, $label:expr, $kind:expr, $help:expr, $column:expr) => {
        Meta {
            path: $path,
            group: $group,
            label: $label,
            help: $help,
            kind: $kind,
            column: $column,
        }
    };
}

const MODES: &[&str] = &["Source", "Live", "Read"];
const EDGES: &[&str] = &["Bottom", "Top"];
const MOTION: &[&str] = &["system", "on", "off"];
const FACES: &[&str] = &["serif", "sans"];
const COPY_PLACES: &[&str] = &["bar", "page", "hidden"];
const UNDO_PLACES: &[&str] = &["bar", "hidden"];
const READ_MARKERS: &[&str] = &["never", "caret_block"];
const FORMAT_PLACES: &[&str] = &["bar", "hidden"];
const FIGURES: &[&str] = &["auto", "body"];
const NUMBER_ALIGN: &[&str] = &["auto", "markdown"];
const CLICKS: &[&str] = &["menu", "cycle", "icons"];
const BUBBLE: &[&str] = &["selection", "off"];

/// Every setting, in page order.
pub const SETTINGS: &[Meta] = &[
    m!(
        "profile",
        "Profile",
        "Active profile",
        OptText,
        "The profile in use: \"Wide spacing\" (built in) or a name from profiles; null for none."
    ),
    m!(
        "profiles",
        "Profile",
        "Profiles",
        Profiles,
        "Named sets of settings that override the ones here while active."
    ),
    m!(
        "theme",
        "Look",
        "Theme",
        Theme,
        "Light, Dark, System (follows the system's light or dark), Sepia, Dracula, High contrast, or the name of a theme file in the themes folder.",
        column
    ),
    m!(
        "colors",
        "Look",
        "Color overrides",
        Colors,
        "Palette roles laid over the theme, same keys as a theme file.",
        column
    ),
    m!(
        "body_font",
        "Look",
        "Reading font",
        OptText,
        "A font family installed on this computer; with none named, the reading face picks one (Serif or Sans, as in the popup's Reading font list).",
        column
    ),
    m!(
        "reading_face",
        "Look",
        "Reading face",
        Choice(FACES),
        "Serif or Sans: the same choice as Serif and Sans in the popup's Reading font list. A named reading font wins.",
        column
    ),
    m!(
        "mono_font",
        "Look",
        "Code font",
        OptText,
        "A monospace family installed on this computer; null picks one automatically.",
        column
    ),
    m!(
        "ui_font",
        "Look",
        "Interface font",
        OptText,
        "The font of the bar, menus, popup and messages; null picks the system sans (Segoe UI on Windows)."
    ),
    m!(
        "base_size",
        "Look",
        "Text size",
        Num(8.0, 48.0),
        "Body text size in points; headings scale from it.",
        column
    ),
    m!(
        "zoom",
        "Look",
        "Zoom",
        Num(0.5, 4.0),
        "Scales everything, the bar included. 1 is 100%. Past what the window can show of the settings panel, the rest enlarges the document text."
    ),
    m!(
        "follow_os_text_scale",
        "Look",
        "Follow Windows text size",
        Bool,
        "On multiplies the zoom by the text size set in Windows Settings, Accessibility."
    ),
    m!(
        "zoom_step",
        "Look",
        "Zoom step",
        Num(0.01, 1.0),
        "How much Ctrl+= and Ctrl+- change the zoom."
    ),
    m!(
        "animations",
        "Look",
        "Animations",
        Choice(MOTION),
        "Motion that answers an action, like the popup unfolding: System follows the Windows animation setting, On and Off decide here."
    ),
    m!(
        "caret_width",
        "Look",
        "Caret width",
        Num(1.0, 6.0),
        "The text caret's width, in points."
    ),
    m!(
        "caret_blink",
        "Look",
        "Blinking caret",
        Bool,
        "Off keeps the caret steady. It never blinks while Animations is off."
    ),
    m!(
        "layout.panel_radius",
        "Look",
        "Panel corners",
        Int(0.0, 16.0),
        "Corner radius of floating panels and dialogs, in points. 0 is square."
    ),
    m!(
        "layout.control_radius",
        "Look",
        "Control corners",
        Int(0.0, 16.0),
        "Corner radius of buttons, fields and code blocks, in points. 0 is square."
    ),
    m!(
        "typography.heading_scale",
        "Type",
        "Heading sizes",
        Scale,
        "H1 to H6 as multiples of the text size.",
        column
    ),
    m!(
        "typography.body_line_height",
        "Type",
        "Line height",
        Num(1.0, 3.0),
        "Body line height, a multiple of the font size.",
        column
    ),
    m!(
        "typography.code_line_height",
        "Type",
        "Code line height",
        Num(1.0, 3.0),
        "Line height in code and Source mode.",
        column
    ),
    m!(
        "typography.heading_line_height",
        "Type",
        "Heading line height",
        Num(1.0, 3.0),
        "Line height of headings.",
        column
    ),
    m!(
        "typography.code_size",
        "Type",
        "Code size",
        Num(0.5, 1.5),
        "Code and Source text size in Source and Live, a multiple of the text around it.",
        column
    ),
    m!(
        "typography.read_code_size",
        "Type",
        "Code size in Read",
        Num(0.5, 1.5),
        "Code text size in Read, a multiple of the text around it.",
        column
    ),
    m!(
        "typography.space_above_h1_h2",
        "Type",
        "Space above H1 and H2",
        Num(0.0, 5.0),
        "In multiples of the text size.",
        column
    ),
    m!(
        "typography.space_above_heading",
        "Type",
        "Space above other headings",
        Num(0.0, 5.0),
        "In multiples of the text size.",
        column
    ),
    m!(
        "typography.space_below_heading",
        "Type",
        "Space below headings",
        Num(0.0, 5.0),
        "In multiples of the text size.",
        column
    ),
    m!(
        "typography.paragraph_spacing",
        "Type",
        "Space between blocks",
        Num(0.0, 5.0),
        "Between paragraphs, lists and code, in multiples of the text size.",
        column
    ),
    m!(
        "typography.list_item_spacing",
        "Type",
        "Space between list items",
        Num(0.0, 3.0),
        "In multiples of the text size.",
        column
    ),
    m!(
        "typography.top_space",
        "Type",
        "Space above the document",
        Num(0.0, 5.0),
        "Room above the first block in Read, in multiples of the text size.",
        column
    ),
    m!(
        "typography.italics",
        "Type",
        "Italics",
        Bool,
        "Off draws emphasis upright and bold, and quotes upright.",
        column
    ),
    m!(
        "typography.letter_spacing",
        "Type",
        "Text spacing",
        Num(0.0, 0.36),
        "Extra space between letters of prose, in multiples of the text size; word spacing follows. 0.12 is the WCAG text spacing value. Helps some readers, not all. Tabs over 64 KB draw without it.",
        column
    ),
    m!(
        "typography.word_spacing",
        "Type",
        "Word spacing",
        OptNum(0.0, 0.6),
        "Extra space between words, in multiples of the text size; null follows text spacing at 1.33 times. Keep it above text spacing: wider letters alone slow reading.",
        column
    ),
    m!(
        "typography.table_figures",
        "Type",
        "Numbers in tables",
        Choice(FIGURES),
        "Auto: a Read table column of numbers draws them in the interface font when the reading font's figures dip below the line (old-style), so they line up. Body: always the reading font.",
        column
    ),
    m!(
        "typography.table_number_align",
        "Type",
        "Align table numbers",
        Choice(NUMBER_ALIGN),
        "Auto: a Read table column of numbers with no alignment in its delimiter row (---) lines up on the right, header too. Markdown: only the colons in the file align a column. The file is never changed.",
        column
    ),
    m!(
        "default_mode",
        "Editing",
        "New tabs open in",
        Choice(MODES),
        "Source, Live or Read."
    ),
    m!(
        "line_width",
        "Editing",
        "Line width",
        Int(30.0, 400.0),
        "Text column cap in Live and Read, in characters.",
        column
    ),
    m!(
        "word_wrap",
        "Editing",
        "Wrap long lines",
        Bool,
        "Off scrolls sideways in Source and Live."
    ),
    m!(
        "line_numbers",
        "Editing",
        "Line numbers",
        Bool,
        "On: numbers each line in Source and Live, in the margin left of the text."
    ),
    m!(
        "autoscroll",
        "Editing",
        "Middle-click scrolling",
        Bool,
        "On: a middle click on the page, then moving the pointer up or down, scrolls at a speed that follows the distance."
    ),
    m!(
        "spell_check",
        "Editing",
        "Spell check",
        Bool,
        "On: a wavy line under words the Windows dictionary does not know, in prose only; right-click one for suggestions. Windows only."
    ),
    m!(
        "spell_language",
        "Editing",
        "Spell check language",
        OptText,
        "A language tag such as \"en-GB\" for spell check; null follows the Windows language."
    ),
    m!(
        "tab_width",
        "Editing",
        "Tab width",
        Int(1.0, 8.0),
        "Spaces Tab inserts outside a list. In a list, Tab nests the item."
    ),
    m!(
        "read_markers",
        "Editing",
        "Markers in Read",
        Choice(READ_MARKERS),
        "Never: Read hides every Markdown marker, as a word processor. With the caret: the block with the caret shows its Markdown."
    ),
    m!(
        "layout.edge_inset",
        "Editing",
        "Source margin",
        Num(0.0, 60.0),
        "Space between the window edge and the text, in points."
    ),
    m!(
        "layout.top_padding",
        "Editing",
        "Top padding",
        Num(0.0, 200.0),
        "Space above the text, in points."
    ),
    m!(
        "layout.bottom_padding",
        "Editing",
        "Bottom padding",
        Num(0.0, 400.0),
        "Space below the text, in points."
    ),
    m!(
        "layout.ui_text_size",
        "Editing",
        "Notice text size",
        Num(9.0, 24.0),
        "Notices, the copy control and messages, in points."
    ),
    m!(
        "format_bubble",
        "Editing",
        "Format bubble",
        Choice(BUBBLE),
        "Selection: in Read, a small bar of formats shows above text you select with the mouse. Off: it never shows."
    ),
    m!(
        "bar_position",
        "Bar",
        "Bar position",
        Choice(EDGES),
        "Bottom or Top."
    ),
    m!(
        "copy_button",
        "Bar",
        "Copy button",
        Choice(COPY_PLACES),
        "Where the button that copies the whole document sits: in the bar, over the page, or hidden (Ctrl+Shift+C still copies)."
    ),
    m!(
        "undo_buttons",
        "Bar",
        "Undo buttons",
        Choice(UNDO_PLACES),
        "Undo and Redo as words in the bar, or hidden (Ctrl+Z and Ctrl+Y still work)."
    ),
    m!(
        "format_button",
        "Bar",
        "Format button",
        Choice(FORMAT_PLACES),
        "The Format word in the bar, which lists every formatting command, or hidden (the shortcuts and the right-click menu still work)."
    ),
    m!(
        "bar.height",
        "Bar",
        "Bar height",
        Num(24.0, 64.0),
        "In points. The mode tab and the settings cell match it."
    ),
    m!(
        "bar.text_size",
        "Bar",
        "Tab text size",
        Num(9.0, 24.0),
        "In points; zoom scales it."
    ),
    m!(
        "bar.control_width",
        "Bar",
        "Window button size",
        Num(20.0, 60.0),
        "Minimize, maximize and close, in points."
    ),
    m!(
        "bar.double_click_maximizes",
        "Bar",
        "Double-click maximizes",
        Bool,
        "On: double-click empty bar space to maximize or restore."
    ),
    m!(
        "tabs.middle_click_closes",
        "Bar",
        "Middle-click closes a tab",
        Bool,
        "On: the middle mouse button on a tab closes it."
    ),
    m!(
        "tabs.close_button",
        "Bar",
        "Close cross on tabs",
        Bool,
        "On: a hovered tab shows its close cross."
    ),
    m!(
        "corner.hover_lift",
        "Corner",
        "Corner highlight on hover",
        Num(0.0, 1.0),
        "How far the mode tab moves toward the text color under the pointer."
    ),
    m!(
        "corner.press_darken",
        "Corner",
        "Corner shade when pressed",
        Num(0.0, 1.0),
        "How much the mode tab darkens while pressed."
    ),
    m!(
        "corner.click",
        "Corner",
        "Mode button",
        Choice(CLICKS),
        "Menu: a click lists Source, Live and Read. Cycle: a click moves to the next mode. Icons: three icons, one click picks a mode."
    ),
    m!(
        "frame.resize_edge",
        "Window",
        "Resize edge",
        Num(2.0, 20.0),
        "Width of the resize grab along each edge, in points."
    ),
    m!(
        "frame.resize_corner",
        "Window",
        "Resize corner",
        Num(4.0, 40.0),
        "Size of the resize grab at each corner, in points."
    ),
    m!(
        "frame.outline",
        "Window",
        "Window outline",
        Bool,
        "On: a 1 px edge when not maximized."
    ),
    m!(
        "frame.outline_tint",
        "Window",
        "Window edge contrast",
        Num(0.0, 1.0),
        "How far the outline sits off the page color."
    ),
    m!(
        "startup.width",
        "Window",
        "First window width",
        Num(200.0, 8000.0),
        "Before a size is remembered, in points."
    ),
    m!(
        "startup.height",
        "Window",
        "First window height",
        Num(120.0, 8000.0),
        "Before a size is remembered, in points."
    ),
    m!(
        "startup.min_width",
        "Window",
        "Smallest width",
        Num(200.0, 2000.0),
        "In points. Applies at the next start."
    ),
    m!(
        "startup.min_height",
        "Window",
        "Smallest height",
        Num(120.0, 2000.0),
        "In points. Applies at the next start."
    ),
    m!(
        "reopen_session",
        "Startup",
        "Reopen last tabs",
        Bool,
        "On: opens the files that were open when the app last closed."
    ),
    m!(
        "onboarding",
        "Startup",
        "Show setup on first start",
        Bool,
        "On: offers setup when ez-md starts with no settings file."
    ),
    m!(
        "session",
        "Startup",
        "Open tabs",
        Internal,
        "The files open when the app last closed. Kept by the app."
    ),
    m!(
        "window",
        "Startup",
        "Window place",
        Internal,
        "Where the window was when it last closed. Kept by the app."
    ),
    m!(
        "timing.message_seconds",
        "Timing",
        "Message time",
        Num(0.3, 30.0),
        "How long messages like Copied stay, in seconds."
    ),
    m!(
        "timing.error_seconds",
        "Timing",
        "Error time",
        Num(0.0, 120.0),
        "How long a message about something that failed stays, in seconds; 0 keeps it until you dismiss it."
    ),
    m!(
        "timing.mode_flash_seconds",
        "Timing",
        "Confirmation time",
        Num(0.0, 10.0),
        "How long a confirmation such as \"Bold on\" shows beside the corner, in seconds. Never shorter than Message time, or 0.9."
    ),
    m!(
        "timing.settings_save_delay",
        "Timing",
        "Settings save delay",
        Num(0.0, 10.0),
        "Wait after a change before settings.json is written, in seconds."
    ),
    m!(
        "timing.disk_check_seconds",
        "Timing",
        "Disk check interval",
        Num(0.2, 60.0),
        "How often open files, settings and themes are checked for changes, in seconds."
    ),
    m!(
        "timing.recovery_delay",
        "Timing",
        "Recovery copy delay",
        Num(0.5, 120.0),
        "Wait after typing before unsaved work is copied for crash recovery, in seconds."
    ),
    m!(
        "timing.autosave_delay",
        "Timing",
        "Save as you type delay",
        Num(0.5, 120.0),
        "Wait after typing before Save as you type saves, in seconds."
    ),
    m!(
        "timing.popup_unfold_seconds",
        "Timing",
        "Popup unfold time",
        Num(0.0, 2.0),
        "How long the settings popup takes to unfold, in seconds."
    ),
    m!(
        "files.max_file_mb",
        "Files",
        "Largest file",
        Int(1.0, 2000.0),
        "Files larger than this many MB are refused."
    ),
    m!(
        "files.live_max_kb",
        "Files",
        "Live styling up to",
        Int(10.0, 100000.0),
        "Above this many KB a file in Live shows as Source."
    ),
    m!(
        "files.open_extensions",
        "Files",
        "Open dialog types",
        Words,
        "Extensions the Open dialog lists first, without dots."
    ),
    m!(
        "files.save_extensions",
        "Files",
        "Save dialog types",
        Words,
        "Extensions the Save as dialog offers, without dots."
    ),
    m!(
        "files.live_reload",
        "Files",
        "Reload settings live",
        Bool,
        "On: rereads settings.json and theme files when they change on disk."
    ),
    m!(
        "files.autosave",
        "Files",
        "Save as you type",
        Bool,
        "On: saves a file with a name after a pause in typing; never an untitled or read-only one, or one changed on disk."
    ),
    m!(
        "shortcuts.new",
        "Shortcuts",
        "New",
        Chords,
        "Key chords like \"Ctrl+N\"; an empty list turns it off."
    ),
    m!("shortcuts.open", "Shortcuts", "Open", Chords, "Key chords."),
    m!("shortcuts.save", "Shortcuts", "Save", Chords, "Key chords."),
    m!(
        "shortcuts.save_as",
        "Shortcuts",
        "Save as",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.close_tab",
        "Shortcuts",
        "Close tab",
        Chords,
        "Key chords."
    ),
    m!("shortcuts.quit", "Shortcuts", "Quit", Chords, "Key chords."),
    m!(
        "shortcuts.next_tab",
        "Shortcuts",
        "Next tab",
        Chords,
        "Key chords. \"Control\" is the Control key even on macOS."
    ),
    m!(
        "shortcuts.prev_tab",
        "Shortcuts",
        "Previous tab",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.cycle_mode",
        "Shortcuts",
        "Change view mode",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.settings",
        "Shortcuts",
        "Settings",
        Chords,
        "Key chords."
    ),
    m!("shortcuts.find", "Shortcuts", "Find", Chords, "Key chords."),
    m!(
        "shortcuts.copy_all",
        "Shortcuts",
        "Copy the Markdown",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.zoom_in",
        "Shortcuts",
        "Zoom in",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.zoom_out",
        "Shortcuts",
        "Zoom out",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.zoom_reset",
        "Shortcuts",
        "Reset zoom",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.close_popup",
        "Shortcuts",
        "Close popup",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.mode_source",
        "Shortcuts",
        "Switch to Source",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.mode_live",
        "Shortcuts",
        "Switch to Live",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.mode_read",
        "Shortcuts",
        "Switch to Read",
        Chords,
        "Key chords."
    ),
    m!("shortcuts.bold", "Shortcuts", "Bold", Chords, "Key chords."),
    m!(
        "shortcuts.italic",
        "Shortcuts",
        "Italic",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.inline_code",
        "Shortcuts",
        "Inline code",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.strikethrough",
        "Shortcuts",
        "Strikethrough",
        Chords,
        "Key chords."
    ),
    m!("shortcuts.link", "Shortcuts", "Link", Chords, "Key chords."),
    m!(
        "shortcuts.normal_text",
        "Shortcuts",
        "Normal text",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.heading_1",
        "Shortcuts",
        "Heading 1",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.heading_2",
        "Shortcuts",
        "Heading 2",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.heading_3",
        "Shortcuts",
        "Heading 3",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.heading_4",
        "Shortcuts",
        "Heading 4",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.heading_5",
        "Shortcuts",
        "Heading 5",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.heading_6",
        "Shortcuts",
        "Heading 6",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.numbered_list",
        "Shortcuts",
        "Numbered list",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.bullet_list",
        "Shortcuts",
        "Bullet list",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.task_list",
        "Shortcuts",
        "Task list",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.quote",
        "Shortcuts",
        "Quote",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.code_block",
        "Shortcuts",
        "Code block",
        Chords,
        "Key chords."
    ),
    m!(
        "shortcuts.toggle_task_done",
        "Shortcuts",
        "Tick or untick a task",
        Chords,
        "Key chords."
    ),
];

/// Every palette role of a theme file (and of `colors`).
pub const PALETTE: &[(&str, &str, &str)] = &[
    (
        "dark",
        "Dark style",
        "true for a dark theme: sets egui's dark widget style.",
    ),
    ("page", "Page", "The document background."),
    ("bar", "Bar", "The bar and popup background."),
    ("ink", "Text", "Body text."),
    ("muted", "Muted text", "Secondary text and H6."),
    (
        "accent",
        "Accent",
        "The corner's mode tab, the active tab, focus rings, heading markers.",
    ),
    (
        "code_bg",
        "Code background",
        "Behind code blocks and inline code.",
    ),
    ("selection", "Selection", "Selected text background."),
    ("tab_inactive", "Inactive tabs", "Inactive tab labels."),
    ("danger", "Errors", "Errors and the close button's hover."),
    (
        "spell",
        "Spelling",
        "The wavy line under words the spell checker does not know.",
    ),
    (
        "quote_italic",
        "Italic quotes",
        "true sets block quotes in italic.",
    ),
    (
        "corner_outer",
        "Mode tab",
        "The corner's mode tab; null uses accent.",
    ),
    (
        "corner_inner",
        "Mode tab fold",
        "The folded corner of the mode tab; null mixes the tab toward the lighter of page and text.",
    ),
    (
        "shadow",
        "Panel shadow",
        "The soft shadow under floating panels, as #RRGGBBAA; \"none\" removes it. The 1 px outline stays.",
    ),
    ("syntax.heading", "Headings", "Headings."),
    ("syntax.strong", "Bold", "Bold text."),
    ("syntax.emphasis", "Italic", "Italic text."),
    ("syntax.code", "Code", "Code text."),
    ("syntax.link", "Links", "Links."),
    ("syntax.list", "List markers", "List markers."),
    ("syntax.quote", "Quotes", "Block quote text."),
    (
        "syntax.marker",
        "Markers",
        "Dimmed Markdown markers such as # and **.",
    ),
    (
        "syntax.rule",
        "Rules",
        "Rules, table lines and task boxes; null uses the marker color.",
    ),
];

/// The help All settings shows for `path` (a setting or a palette role).
/// `help` speaks settings.json for the schema and the agent guide; where
/// that means null, true or a stored word, the page says what its control
/// shows instead (round 14 S1).
pub fn page_help(path: &str, help: &'static str) -> &'static str {
    match path {
        "profile" => {
            "The profile in use: Wide spacing (built in) or one you named. None uses these settings alone."
        }
        "mono_font" => {
            "A monospace family installed on this computer. Left empty, the field reads Automatic and one is picked for you."
        }
        "ui_font" => {
            "The font of the bar, menus, popup and messages. Left empty, the field reads Automatic and the system sans is used (Segoe UI on Windows)."
        }
        "zoom" => {
            "Scales everything, the bar included. Past what the window can show of the settings panel, the rest enlarges the document text."
        }
        "typography.letter_spacing" => {
            "Extra space between letters of prose, as a percent of the text size; word spacing follows. 12% is the WCAG text spacing value. Helps some readers, not all. Tabs over 64 KB draw without it."
        }
        "typography.word_spacing" => {
            "Extra space between words, as a percent of the text size. With Follow text spacing on, it is 1.33 times the text spacing; off, the number beside it. Keep it above text spacing: wider letters alone slow reading."
        }
        "shortcuts.new" => "Key chords such as Ctrl+N, separated by commas. Empty turns it off.",
        "spell_language" => {
            "A language tag such as en-GB. Left empty, spell check follows the Windows language."
        }
        "spell_check" if !cfg!(windows) => {
            "On does nothing on this system: spell check uses the Windows dictionary."
        }
        "dark" => "On: a dark theme, with dark controls.",
        "quote_italic" => "On: block quotes in italic.",
        "corner_outer" => "The corner's mode tab. Until you pick a color, it uses Accent.",
        "corner_inner" => {
            "The folded corner of the mode tab. Until you pick a color, the tab's color mixed toward the lighter of Page and Text."
        }
        "shadow" => {
            "On: a soft shadow under floating panels, in the theme's color. Off: none. The 1 px outline stays either way."
        }
        "syntax.rule" => {
            "Rules, table lines and task boxes. Until you pick a color, they use Markers."
        }
        _ => help,
    }
}

pub fn find(path: &str) -> Option<&'static Meta> {
    SETTINGS.iter().find(|m| m.path == path)
}

/// The top-level keys a comparison candidate may set (R-T1c): the first
/// segments of the `column` rows, in table order.
pub fn column_keys() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for m in SETTINGS.iter().filter(|m| m.column) {
        let k = m.path.split('.').next().unwrap_or(m.path);
        if !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

/// The dotted paths of every leaf in a JSON value, stopping at table entries.
pub fn leaves(v: &serde_json::Value, prefix: &str, out: &mut Vec<String>) {
    match v {
        serde_json::Value::Object(o) if find(prefix).is_none() => {
            for (k, v) in o {
                let p = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                leaves(v, &p, out);
            }
        }
        _ => out.push(prefix.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The README states both counts; they must match the code.
    #[test]
    fn the_readme_counts_match_the_settings_and_palette() {
        let readme = include_str!("../../README.md");
        let claim = format!(
            "{} settings and {} palette roles",
            SETTINGS.len(),
            PALETTE.len()
        );
        assert!(readme.contains(&claim), "README should say \"{claim}\"");
    }
    use crate::settings::Settings;

    #[test]
    fn every_setting_has_one_entry_and_every_entry_a_setting() {
        let mut found = Vec::new();
        leaves(
            &serde_json::to_value(Settings::default()).unwrap(),
            "",
            &mut found,
        );
        for p in &found {
            assert!(find(p).is_some(), "no meta entry for {p}");
        }
        for m in SETTINGS {
            assert!(
                found.iter().any(|p| p == m.path),
                "stale meta entry {}",
                m.path
            );
            assert!(!m.label.is_empty() && !m.help.is_empty());
        }
        assert_eq!(found.len(), SETTINGS.len());
    }

    /// Drive N6: All settings draws a heading where the group changes, so
    /// each group's entries sit together: one "Bar" heading, not two.
    #[test]
    fn each_group_is_one_run() {
        let mut seen: Vec<&str> = Vec::new();
        for m in SETTINGS {
            if seen.last() != Some(&m.group) {
                assert!(!seen.contains(&m.group), "{} splits {}", m.path, m.group);
                seen.push(m.group);
            }
        }
    }

    /// Drive N10: the label names what the time is for now (R-T3 dropped
    /// the mode name flash).
    #[test]
    fn the_confirmation_time_is_named_for_what_it_times() {
        let m = find("timing.mode_flash_seconds").unwrap();
        assert_eq!(m.label, "Confirmation time");
        assert!(!m.help.contains("mode's name"), "{}", m.help);
    }

    /// Drive S13: help names a choice as the page shows it ("Selection"),
    /// never as the stored word ("selection:").
    #[test]
    fn help_names_choices_as_the_page_shows_them() {
        for m in SETTINGS {
            if let Kind::Choice(words) = m.kind {
                // A stored word already in capitals reads the same on the page.
                for w in words.iter().filter(|w| w.starts_with(char::is_lowercase)) {
                    assert!(
                        !m.help.starts_with(w) && !m.help.contains(&format!("{w}:")),
                        "{}: \"{w}\" in {}",
                        m.path,
                        m.help
                    );
                }
            }
        }
    }

    #[test]
    fn every_palette_role_is_listed() {
        let mut found = Vec::new();
        leaves(
            &serde_json::to_value(crate::theme::LIGHT).unwrap(),
            "",
            &mut found,
        );
        found.sort();
        let mut listed: Vec<String> = PALETTE.iter().map(|(p, ..)| p.to_string()).collect();
        listed.sort();
        assert_eq!(found, listed);
    }

    /// R-T1c: a comparison may vary only what a Read column shows.
    #[test]
    fn column_keys_are_what_a_read_column_shows() {
        assert_eq!(
            column_keys(),
            [
                "theme",
                "colors",
                "body_font",
                "reading_face",
                "mono_font",
                "base_size",
                "typography",
                "line_width"
            ]
        );
        for m in SETTINGS {
            let typo = m.path.starts_with("typography.");
            let named = [
                "theme",
                "colors",
                "body_font",
                "reading_face",
                "mono_font",
                "base_size",
                "line_width",
            ]
            .contains(&m.path);
            assert_eq!(m.column, typo || named, "{}", m.path);
            let top = m.path.split('.').next().unwrap();
            assert!(
                !(m.column && crate::config::profiles::KEEP.contains(&top)),
                "{}",
                m.path
            );
        }
    }

    #[test]
    fn defaults_sit_inside_their_ranges() {
        let v = serde_json::to_value(Settings::default()).unwrap();
        for m in SETTINGS {
            if let Some((lo, hi)) = m.range() {
                let x = m.path.split('.').fold(&v, |v, k| &v[k]);
                if let Some(n) = x.as_f64() {
                    assert!((lo..=hi).contains(&n), "{} = {n}", m.path);
                }
            }
        }
    }
}
