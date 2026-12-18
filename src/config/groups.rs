//! The nested groups of `Settings`. Every default is the value the app was
//! designed with; changing one here changes the app for everyone.

use serde::{Deserialize, Serialize};

/// Type scale and rhythm. Heading sizes are multiples of the base size, line
/// heights multiples of the font size, spacing multiples of the base size.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Typography {
    /// H1 to H6.
    pub heading_scale: [f32; 6],
    pub body_line_height: f32,
    pub code_line_height: f32,
    pub heading_line_height: f32,
    /// Code and Source text size, as a multiple of the text around it.
    pub code_size: f32,
    /// Code size in Read, a multiple of the text size.
    pub read_code_size: f32,
    pub space_above_h1_h2: f32,
    pub space_above_heading: f32,
    pub space_below_heading: f32,
    pub paragraph_spacing: f32,
    pub list_item_spacing: f32,
    /// Room above the first block in Read.
    pub top_space: f32,
    /// Italic emphasis and quotes; off draws emphasis upright and bold (R-Q4a).
    pub italics: bool,
    /// Extra space after each letter of prose, a multiple of its size (R-Q4c).
    pub letter_spacing: f32,
    /// Extra space after each space of prose; `None` follows letter spacing.
    pub word_spacing: Option<f32>,
    /// Numbers in Read tables: lining figures from the interface face when
    /// the reading face's are old-style, or the body face as is (R-Q11).
    pub table_figures: TableFigures,
    /// A Read table column of numbers whose delimiter sets no alignment is
    /// right-aligned, or follows the Markdown as written (R-Q16).
    pub table_number_align: TableNumberAlign,
}

/// How Read tables set numbers (R-Q11).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TableFigures {
    #[default]
    Auto,
    Body,
}

/// How Read tables align a column of numbers with no alignment (R-Q16).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TableNumberAlign {
    #[default]
    Auto,
    Markdown,
}

impl Default for Typography {
    fn default() -> Self {
        Typography {
            heading_scale: [2.0, 1.6, 1.3, 1.15, 1.0, 0.9],
            body_line_height: 1.55,
            code_line_height: 1.45,
            heading_line_height: 1.2,
            code_size: 0.9,
            read_code_size: 0.88,
            space_above_h1_h2: 1.7,
            space_above_heading: 1.3,
            space_below_heading: 0.45,
            paragraph_spacing: 0.85,
            list_item_spacing: 0.3,
            top_space: 0.75,
            italics: true,
            letter_spacing: 0.0,
            word_spacing: None,
            table_figures: TableFigures::Auto,
            table_number_align: TableNumberAlign::Auto,
        }
    }
}

impl Typography {
    /// Word spacing in use: the set value, or 1.33 times the letter spacing,
    /// WCAG 1.4.12's ratio of 0.16 to 0.12 (a convention, untested).
    pub fn word_space(&self) -> f32 {
        self.word_spacing.unwrap_or(self.letter_spacing * 4.0 / 3.0)
    }

    /// Size multiplier of heading `level` (1 to 6); anything else is body size.
    pub fn heading(&self, level: u8) -> f32 {
        match level {
            1..=6 => {
                let (lo, hi) = super::SCALE;
                let h = self.heading_scale[level as usize - 1];
                if h.is_finite() {
                    h.clamp(lo as f32, hi as f32)
                } else {
                    1.0
                }
            }
            _ => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    /// Bar height in points (R-F9).
    pub height: f32,
    /// Tab label size in points, scaled only by zoom (R-F13).
    pub text_size: f32,
    /// Width of each window control (minimize, maximize, close).
    pub control_width: f32,
    pub double_click_maximizes: bool,
}

impl Default for Bar {
    fn default() -> Self {
        Bar {
            height: 32.0,
            text_size: 13.0,
            control_width: 30.0,
            double_click_maximizes: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Corner {
    /// How far a hovered mode tab moves toward ink.
    pub hover_lift: f32,
    pub press_darken: f32,
    /// What a left click on the mode tab does (R-Q12).
    pub click: CornerClick,
}

/// A left click on the mode tab: open the mode menu (default), cycle to the
/// next mode as R-T3 first built it (R-Q12), or pick one of three icon
/// segments (R-M7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CornerClick {
    #[default]
    Menu,
    Cycle,
    Icons,
}

impl Default for Corner {
    fn default() -> Self {
        Corner {
            hover_lift: 0.12,
            press_darken: 0.15,
            click: CornerClick::Menu,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TabBehavior {
    pub middle_click_closes: bool,
    /// Show the close cross on a hovered tab.
    pub close_button: bool,
}

impl Default for TabBehavior {
    fn default() -> Self {
        TabBehavior {
            middle_click_closes: true,
            close_button: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    /// Inset from the window edges so the resize zones never cover text.
    pub edge_inset: f32,
    pub top_padding: f32,
    pub bottom_padding: f32,
    /// Size of small interface text: notices, the copy control, messages.
    pub ui_text_size: f32,
    /// Corner radius of floating panels and dialogs (R-O1 rule 4, R-T2).
    pub panel_radius: u8,
    /// Corner radius of buttons, fields and code blocks.
    pub control_radius: u8,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            edge_inset: crate::ui_bar::TAB_INSET,
            top_padding: 16.0,
            bottom_padding: 48.0,
            ui_text_size: 13.0,
            panel_radius: crate::style::PANEL,
            control_radius: crate::style::CONTROL,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowFrame {
    /// Resize grab width along each edge (R-F10).
    pub resize_edge: f32,
    pub resize_corner: f32,
    /// The 1 px outline when not maximized (R-F11).
    pub outline: bool,
    pub outline_tint: f32,
}

impl Default for WindowFrame {
    fn default() -> Self {
        WindowFrame {
            resize_edge: 5.0,
            resize_corner: 10.0,
            outline: true,
            outline_tint: 0.14,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Startup {
    /// First window size, before one is remembered.
    pub width: f32,
    pub height: f32,
    pub min_width: f32,
    pub min_height: f32,
}

impl Default for Startup {
    fn default() -> Self {
        Startup {
            width: 980.0,
            height: 720.0,
            min_width: 360.0,
            min_height: 240.0,
        }
    }
}

/// Durations, in seconds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Timing {
    pub message_seconds: f64,
    /// How long a failure stays; 0 is until dismissed (R-O1 rule 11).
    pub error_seconds: f64,
    /// How long the mode name shows after a change; 0 is off (R-O1 (b)).
    pub mode_flash_seconds: f64,
    /// Wait after the last change before writing settings.json (R-F23).
    pub settings_save_delay: f64,
    /// How often open files, settings and themes are checked on disk (R-F4).
    pub disk_check_seconds: f64,
    /// Wait after the last edit before a crash recovery copy (R-F22).
    pub recovery_delay: f64,
    /// Wait after the last edit before an autosave, when on (R-Q7).
    pub autosave_delay: f64,
    /// The settings popup unfolding (R-F34).
    pub popup_unfold_seconds: f64,
}

impl Default for Timing {
    fn default() -> Self {
        Timing {
            message_seconds: 1.6,
            error_seconds: 0.0,
            mode_flash_seconds: 0.9,
            settings_save_delay: 0.3,
            disk_check_seconds: 1.0,
            recovery_delay: 2.0,
            autosave_delay: 1.5,
            popup_unfold_seconds: 0.12,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Files {
    /// Files larger than this are refused (R-E6).
    pub max_file_mb: u32,
    /// Live styling turns off above this size (R-A1).
    pub live_max_kb: u32,
    /// Extensions the Open dialog lists first.
    pub open_extensions: Vec<String>,
    /// Extensions the Save as dialog offers.
    pub save_extensions: Vec<String>,
    /// Reread settings.json and theme files when they change on disk.
    pub live_reload: bool,
    /// Save a titled file after a pause in typing (R-Q7); off by default.
    pub autosave: bool,
}

impl Default for Files {
    fn default() -> Self {
        Files {
            max_file_mb: 50,
            live_max_kb: 300,
            open_extensions: vec!["md".into(), "markdown".into(), "txt".into()],
            save_extensions: vec!["md".into(), "markdown".into()],
            live_reload: true,
            autosave: false,
        }
    }
}
