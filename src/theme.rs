//! The built-in themes as data (R-F35) and how they become egui visuals.

use crate::config::groups::Layout;
use eframe::egui::{self, Color32, CornerRadius, Stroke};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeKind {
    #[default]
    Light,
    Dark,
    Sepia,
    Dracula,
    HighContrast,
}

impl ThemeKind {
    /// Swatch order (R-Q4d); System goes in after Dark.
    pub const ALL: [ThemeKind; 5] = [
        ThemeKind::Light,
        ThemeKind::Dark,
        ThemeKind::Sepia,
        ThemeKind::Dracula,
        ThemeKind::HighContrast,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeKind::Light => "Light",
            ThemeKind::Dark => "Dark",
            ThemeKind::Dracula => "Dracula",
            ThemeKind::Sepia => "Sepia",
            ThemeKind::HighContrast => "High contrast",
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            ThemeKind::Light => LIGHT,
            ThemeKind::Dark => DARK,
            ThemeKind::Dracula => DRACULA,
            ThemeKind::Sepia => SEPIA,
            ThemeKind::HighContrast => HIGH_CONTRAST,
        }
    }
}

/// An sRGB color that serializes as `"#RRGGBB"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hex(pub Color32);

pub const fn hex(v: u32) -> Hex {
    Hex(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

impl Serialize for Hex {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let [r, g, b, _] = self.0.to_array();
        s.serialize_str(&format!("#{r:02X}{g:02X}{b:02X}"))
    }
}

impl<'de> Deserialize<'de> for Hex {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Hex, D::Error> {
        let s = String::deserialize(d)?;
        let digits = s.strip_prefix('#').unwrap_or(&s);
        match u32::from_str_radix(digits, 16) {
            Ok(v) if digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()) => {
                Ok(hex(v))
            }
            _ => Err(serde::de::Error::custom(format!(
                "not a #RRGGBB color: {s}"
            ))),
        }
    }
}

/// The panel shadow's colour, with alpha: `"#RRGGBBAA"`, or `"none"` for no
/// shadow (R-O1 rule 6, R-T2). Anything else is an error, so a theme file's bad
/// value keeps the base's colour with a notice (R-G7). Kept unmultiplied, as
/// written, so it round-trips exactly; `style::shadow` premultiplies it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shade(pub [u8; 4]);

impl Shade {
    /// No shadow: `"none"`.
    pub const NONE: Shade = Shade([0; 4]);
}

/// Black at 16%, the light themes' shadow.
pub const SHADE_LIGHT: Shade = Shade([0, 0, 0, 41]);
/// Black at 40%, the dark themes'.
pub const SHADE_DARK: Shade = Shade([0, 0, 0, 102]);

impl Serialize for Shade {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let [r, g, b, a] = self.0;
        if a == 0 {
            return s.serialize_str("none");
        }
        s.serialize_str(&format!("#{r:02X}{g:02X}{b:02X}{a:02X}"))
    }
}

impl<'de> Deserialize<'de> for Shade {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Shade, D::Error> {
        let s = String::deserialize(d)?;
        if s == "none" {
            return Ok(Shade::NONE);
        }
        let digits = s.strip_prefix('#').unwrap_or("");
        match u32::from_str_radix(digits, 16) {
            Ok(v) if digits.len() == 8 && digits.bytes().all(|b| b.is_ascii_hexdigit()) => {
                Ok(Shade(v.to_be_bytes()))
            }
            _ => Err(serde::de::Error::custom(format!(
                "not a #RRGGBBAA color or \"none\": {s}"
            ))),
        }
    }
}

/// Colors for Markdown in Live and Read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Syntax {
    pub heading: Hex,
    pub strong: Hex,
    pub emphasis: Hex,
    pub code: Hex,
    pub link: Hex,
    pub list: Hex,
    pub quote: Hex,
    /// Dimmed Markdown markers (`#`, `**`, backticks).
    pub marker: Hex,
    /// Rules, quote bars and task boxes; `None` uses the marker.
    #[serde(default)]
    pub rule: Option<Hex>,
}

/// One theme: role to color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Palette {
    pub dark: bool,
    pub page: Hex,
    pub bar: Hex,
    pub ink: Hex,
    pub muted: Hex,
    pub accent: Hex,
    pub code_bg: Hex,
    pub selection: Hex,
    /// Inactive tab labels (R-F33).
    pub tab_inactive: Hex,
    /// Errors and the close control's hover.
    pub danger: Hex,
    /// The wavy line under a word the spell checker does not know (R-Q30).
    pub spell: Hex,
    /// Block quotes in italic (Dracula, R-B3).
    pub quote_italic: bool,
    /// The corner's mode tab; `None` uses the accent (R-T3).
    pub corner_outer: Option<Hex>,
    /// The mode tab's folded corner; `None` mixes the tab half toward the
    /// lighter of page and ink (R-T3).
    pub corner_inner: Option<Hex>,
    /// The soft shadow under floating panels; `"none"` removes it.
    pub shadow: Shade,
    pub syntax: Syntax,
}

pub const LIGHT: Palette = Palette {
    dark: false,
    page: hex(0xFAFAF7),
    bar: hex(0xEDEDE8),
    ink: hex(0x1D2126),
    muted: hex(0x62666F),
    accent: hex(0x2B59C3),
    code_bg: hex(0xEFEFEA),
    selection: hex(0xD0DBF4),
    tab_inactive: hex(0x5F646D),
    danger: hex(0xB52D45),
    spell: hex(0xB52D45),
    quote_italic: false,
    corner_outer: None,
    corner_inner: None,
    shadow: SHADE_LIGHT,
    syntax: Syntax {
        heading: hex(0x1D2126),
        strong: hex(0x1D2126),
        emphasis: hex(0x1D2126),
        code: hex(0x1D2126),
        link: hex(0x2650B0),
        list: hex(0x6B7079),
        quote: hex(0x6B7079),
        marker: hex(0x6B7079),
        rule: None,
    },
};

pub const DARK: Palette = Palette {
    dark: true,
    page: hex(0x1C1E22),
    bar: hex(0x15171A),
    ink: hex(0xE4E4DF),
    muted: hex(0xB0B5BD),
    accent: hex(0x7FA7F5),
    code_bg: hex(0x24272C),
    selection: hex(0x2B3B5C),
    tab_inactive: hex(0xB0B5BD),
    danger: hex(0xF28B82),
    spell: hex(0xF28B82),
    quote_italic: false,
    corner_outer: None,
    corner_inner: None,
    shadow: SHADE_DARK,
    syntax: Syntax {
        heading: hex(0xE4E4DF),
        strong: hex(0xE4E4DF),
        emphasis: hex(0xE4E4DF),
        code: hex(0xE4E4DF),
        link: hex(0x7FA7F5),
        list: hex(0x8C919A),
        quote: hex(0x8C919A),
        marker: hex(0x8C919A),
        rule: None,
    },
};

/// The official Dracula spec colors, mapped per R-F31 to R-F33.
pub const DRACULA: Palette = Palette {
    dark: true,
    page: hex(0x282A36),
    bar: hex(0x21222C),
    ink: hex(0xF8F8F2),
    muted: hex(0xB1BAE0),
    accent: hex(0xBD93F9),
    code_bg: hex(0x343746),
    selection: hex(0x44475A),
    // Foreground at 65% over the bar.
    tab_inactive: hex(0xADADAD),
    danger: hex(0xFF5555),
    spell: hex(0xFF5555),
    quote_italic: true,
    corner_outer: None,
    corner_inner: None,
    shadow: SHADE_DARK,
    syntax: Syntax {
        heading: hex(0xBD93F9),
        strong: hex(0xFFB86C),
        emphasis: hex(0xF1FA8C),
        code: hex(0x50FA7B),
        link: hex(0x8BE9FD),
        list: hex(0x8BE9FD),
        quote: hex(0xF1FA8C),
        marker: hex(0x8791C0),
        // Canonical Comment, kept for non-text marks only (R-Q2).
        rule: Some(hex(0x6272A4)),
    },
};

/// A warm page some readers find easier (feature-evidence.md; Rello and Bigham
/// 2017). The accent is blue on purpose: a maroon link falls too close to the
/// text for protanopes. No claim about dyslexia or eye strain.
pub const SEPIA: Palette = Palette {
    dark: false,
    page: hex(0xF4ECD8),
    bar: hex(0xE9DFC6),
    ink: hex(0x2A2118),
    muted: hex(0x62564A),
    accent: hex(0x1D4F91),
    code_bg: hex(0xECE2C9),
    selection: hex(0xBFD0E8),
    tab_inactive: hex(0x62564A),
    danger: hex(0xA3241B),
    spell: hex(0xA3241B),
    quote_italic: false,
    corner_outer: None,
    corner_inner: None,
    shadow: SHADE_LIGHT,
    syntax: Syntax {
        heading: hex(0x2A2118),
        strong: hex(0x2A2118),
        emphasis: hex(0x2A2118),
        code: hex(0x2A2118),
        link: hex(0x1D4F91),
        list: hex(0x6E6255),
        quote: hex(0x6E6255),
        marker: hex(0x6E6255),
        rule: None,
    },
};

/// Every text role at 7:1 or more, for normal vision and the three simulated
/// deficiencies (WCAG 1.4.6; feature-evidence.md). Light on dark, which 71% of
/// high contrast users in the WebAIM survey choose.
pub const HIGH_CONTRAST: Palette = Palette {
    dark: true,
    page: hex(0x000000),
    bar: hex(0x1C1C1C),
    ink: hex(0xFFFFFF),
    muted: hex(0xC4C4C4),
    accent: hex(0xFFD60A),
    code_bg: hex(0x1C1C1C),
    selection: hex(0x1A4288),
    tab_inactive: hex(0xC4C4C4),
    danger: hex(0xFF9B8F),
    spell: hex(0xFF9B8F),
    quote_italic: false,
    corner_outer: None,
    corner_inner: None,
    shadow: SHADE_DARK,
    syntax: Syntax {
        heading: hex(0xFFFFFF),
        strong: hex(0xFFFFFF),
        emphasis: hex(0xFFFFFF),
        code: hex(0xFFFFFF),
        link: hex(0x8CC8FF),
        list: hex(0xA8A8A8),
        quote: hex(0xC4C4C4),
        marker: hex(0xA8A8A8),
        rule: None,
    },
};
/// WCAG 2 contrast ratio between two opaque colors, 1 to 21.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let lum = |c: Color32| {
        let ch = |v: u8| {
            let s = v as f32 / 255.0;
            if s <= 0.040_45 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

impl Palette {
    /// Rules, quote bars and task boxes: non-text marks, held to 3:1 (R-Q2).
    pub fn mark(&self) -> Color32 {
        self.syntax.rule.unwrap_or(self.syntax.marker).0
    }

    /// Muted text for the code surface (R-J1): the muted role where it reads at
    /// 4.5:1 there, else ink at 65% over the surface (Dracula).
    pub fn muted_on_code(&self) -> Color32 {
        if contrast(self.muted.0, self.code_bg.0) >= 4.5 {
            self.muted.0
        } else {
            self.code_bg.0.lerp_to_gamma(self.ink.0, 0.65)
        }
    }
}

/// A built-in theme by name, ignoring case; Light for any other name. Theme
/// files are resolved by `config::themes::Library`.
#[cfg(test)]
pub fn builtin(name: &str) -> Palette {
    ThemeKind::ALL
        .into_iter()
        .find(|k| k.label().eq_ignore_ascii_case(name))
        .unwrap_or_default()
        .palette()
}

/// Sets egui's visuals from a palette and the radius settings. Call when the
/// theme or the settings change.
pub fn apply(ctx: &egui::Context, p: &Palette, layout: &Layout) {
    let theme = if p.dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.set_theme(theme);
    ctx.set_visuals_of(theme, visuals(p, layout));
    // Floating scroll bars sit clear of the east and south resize zones (review 07 S3).
    ctx.all_styles_mut(|s| s.spacing.scroll.bar_outer_margin = crate::window::EDGE);
}

/// egui's visuals for a palette; a theme comparison sets them per column (R-T1).
pub fn visuals(p: &Palette, layout: &Layout) -> egui::Visuals {
    let mut v = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let lift = |c: Color32, t: f32| c.lerp_to_gamma(p.ink.0, t);
    v.override_text_color = Some(p.ink.0);
    v.weak_text_color = Some(p.muted.0);
    v.hyperlink_color = p.syntax.link.0;
    v.panel_fill = p.page.0;
    v.window_fill = p.bar.0;
    // R-O1 rules 4 and 6 (R-T2): floating layers have a 1 px outline (never
    // only the shadow), the one panel shadow, and the panel radius.
    v.window_stroke = crate::style::outline(p);
    v.window_shadow = crate::style::shadow(p);
    v.popup_shadow = v.window_shadow;
    let (panel, control): (CornerRadius, CornerRadius) =
        (layout.panel_radius.into(), layout.control_radius.into());
    v.window_corner_radius = panel;
    v.menu_corner_radius = panel;
    v.faint_bg_color = p.code_bg.0;
    v.extreme_bg_color = p.page.0;
    v.text_edit_bg_color = Some(p.page.0);
    v.code.bg_color = p.code_bg.0;
    v.selection.bg_fill = p.selection.0;
    v.selection.stroke = Stroke::new(1.0, p.ink.0);
    v.error_fg_color = p.danger.0;
    v.text_cursor.stroke = Stroke::new(2.0, p.accent.0);

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.bar.0;
    w.noninteractive.weak_bg_fill = p.bar.0;
    w.noninteractive.bg_stroke = Stroke::new(1.0, lift(p.bar.0, 0.12));
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.ink.0);
    w.inactive.bg_fill = lift(p.bar.0, 0.06);
    w.inactive.weak_bg_fill = lift(p.bar.0, 0.06);
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.fg_stroke = Stroke::new(1.0, p.ink.0);
    w.hovered.bg_fill = lift(p.bar.0, 0.12);
    w.hovered.weak_bg_fill = lift(p.bar.0, 0.12);
    // Keyboard focus draws with the hovered style: the accent ring makes it visible.
    w.hovered.bg_stroke = Stroke::new(1.5, p.accent.0);
    w.hovered.fg_stroke = Stroke::new(1.5, p.ink.0);
    w.active.bg_fill = lift(p.bar.0, 0.18);
    w.active.weak_bg_fill = lift(p.bar.0, 0.18);
    w.active.bg_stroke = Stroke::new(1.5, p.accent.0);
    w.active.fg_stroke = Stroke::new(2.0, p.ink.0);
    for w in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
    ] {
        w.corner_radius = control;
    }
    w.open = w.active;
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brief_table_hexes() {
        let hx = |h: Hex| serde_json::to_string(&h).unwrap();
        assert_eq!(hx(LIGHT.page), "\"#FAFAF7\"");
        assert_eq!(hx(DARK.accent), "\"#7FA7F5\"");
        assert_eq!(hx(DRACULA.code_bg), "\"#343746\"");
        assert_eq!(hx(DRACULA.syntax.heading), "\"#BD93F9\"");
    }

    /// R-O1 rules 4 and 6 (design review, R-K1g (8), R-T2): floating layers
    /// carry a 1 px outline, the one panel shadow and the panel radius.
    #[test]
    fn floating_layers_have_an_edge_a_shadow_and_8px_corners() {
        use crate::style;
        for k in ThemeKind::ALL {
            let p = k.palette();
            let v = visuals(&p, &Layout::default());
            assert!(v.window_stroke.width >= 1.0, "{k:?} no outline");
            assert_eq!(v.window_stroke, style::outline(&p), "{k:?}");
            assert_eq!(v.popup_shadow, style::shadow(&p), "{k:?}");
            assert_eq!(v.popup_shadow.offset, style::SHADOW_OFFSET, "{k:?}");
            assert_eq!(v.popup_shadow.blur, style::SHADOW_BLUR, "{k:?}");
            assert_eq!(v.window_shadow, v.popup_shadow, "{k:?}");
            assert_eq!(v.window_corner_radius, style::PANEL.into(), "{k:?}");
            assert_eq!(v.menu_corner_radius, style::PANEL.into(), "{k:?}");
        }
    }

    /// R-T2: radii are settings and reach every window, menu and widget state.
    #[test]
    fn radii_follow_the_settings() {
        let p = LIGHT;
        let check = |l: &Layout, panel: u8, control: u8| {
            let v = visuals(&p, l);
            assert_eq!(v.window_corner_radius, panel.into());
            assert_eq!(v.menu_corner_radius, panel.into());
            let w = &v.widgets;
            for s in [
                &w.noninteractive,
                &w.inactive,
                &w.hovered,
                &w.active,
                &w.open,
            ] {
                assert_eq!(s.corner_radius, control.into());
            }
            assert_eq!(crate::style::panel(&v), panel);
            assert_eq!(crate::style::control(&v), control);
        };
        check(&Layout::default(), 8, 4);
        let flat = Layout {
            panel_radius: 0,
            control_radius: 2,
            ..Layout::default()
        };
        check(&flat, 0, 2);
    }

    #[test]
    fn muted_text_is_readable_on_page_bar_and_code() {
        // R-J1: the muted role carries real text, so it meets 4.5:1.
        for k in ThemeKind::ALL {
            let p = k.palette();
            for (what, bg) in [("page", p.page), ("bar", p.bar)] {
                let r = contrast(p.muted.0, bg.0);
                assert!(r >= 4.5, "{k:?} muted on {what} is {r:.2}");
            }
            let r = contrast(p.muted_on_code(), p.code_bg.0);
            assert!(r >= 4.5, "{k:?} muted on code is {r:.2}");
        }
    }

    #[test]
    fn marker_text_reads_on_the_page_in_every_theme() {
        // R-Q2: markers are text in Live and Source, so 4.5:1 (themes-and-contrast brief).
        for k in ThemeKind::ALL {
            let p = k.palette();
            let r = contrast(p.syntax.marker.0, p.page.0);
            assert!(r >= 4.5, "{k:?} marker on page is {r:.2}");
        }
        // Dracula's canonical Comment stays for rules and task boxes, at 3:1.
        assert_eq!(DRACULA.mark(), hex(0x6272A4).0);
        assert!(contrast(DRACULA.mark(), DRACULA.page.0) >= 3.0);
        assert_eq!(LIGHT.mark(), LIGHT.syntax.marker.0);
    }

    /// R-Q30: the spell check squiggle is a non-text mark, 3:1 on the page.
    #[test]
    fn the_spell_squiggle_reads_on_the_page_in_every_theme() {
        for k in ThemeKind::ALL {
            let p = k.palette();
            let r = contrast(p.spell.0, p.page.0);
            assert!(r >= 3.0, "{k:?} spell on page is {r:.2}");
        }
    }

    /// R-Q4d order, and the new-theme targets of themes-and-contrast.md
    /// (recommendation 3): ink at 7:1, non-text marks and the accent at 3:1.
    /// Text roles at 4.5:1 are `vision::check`'s job.
    #[test]
    fn built_ins_meet_the_new_theme_targets() {
        let names: Vec<_> = ThemeKind::ALL.iter().map(|k| k.label()).collect();
        assert_eq!(
            names,
            ["Light", "Dark", "Sepia", "Dracula", "High contrast"]
        );
        for k in ThemeKind::ALL {
            let p = k.palette();
            for (what, bg) in [("page", p.page), ("bar", p.bar)] {
                let r = contrast(p.ink.0, bg.0);
                assert!(r >= 7.0, "{k:?} ink on {what} is {r:.2}");
                let r = contrast(p.accent.0, bg.0);
                assert!(r >= 3.0, "{k:?} accent on {what} is {r:.2}");
            }
            let r = contrast(p.mark(), p.page.0);
            assert!(r >= 3.0, "{k:?} rules on page are {r:.2}");
            // The mode glyph is drawn in the page colour on the accent (R-Q4h).
            let r = contrast(p.page.0, p.accent.0);
            assert!(r >= 3.0, "{k:?} glyph on accent is {r:.2}");
        }
        // High contrast holds 7:1 for every text role on page and bar.
        let h = HIGH_CONTRAST;
        let s = h.syntax;
        for c in [
            h.muted,
            h.danger,
            h.tab_inactive,
            s.link,
            s.marker,
            s.heading,
        ] {
            for bg in [h.page, h.bar] {
                assert!(contrast(c.0, bg.0) >= 7.0, "{c:?} on {bg:?}");
            }
        }
    }

    #[test]
    fn dark_theme_muted_text_meets_the_r_q2_target() {
        // R-Q2: 7:1 WCAG and APCA Lc 60 (a second opinion) on page and bar.
        for k in ThemeKind::ALL {
            let p = k.palette();
            if !p.dark {
                continue;
            }
            for (what, bg) in [("page", p.page), ("bar", p.bar)] {
                let r = contrast(p.muted.0, bg.0);
                assert!(r >= 7.0, "{k:?} muted on {what} is {r:.2}");
                let lc = crate::vision::apca(p.muted.0, bg.0);
                assert!(lc >= 59.5, "{k:?} muted on {what} is Lc {lc:.1}");
            }
        }
    }
    #[test]
    fn contrast_matches_known_pairs() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
    }
    /// R-T2: a coloured shadow comes back exactly, however many times a
    /// palette goes through JSON (theme over theme, colors over a theme).
    #[test]
    fn a_coloured_shadow_round_trips_exactly() {
        let mut j = "\"#80808029\"".to_owned();
        for _ in 0..3 {
            let s: Shade = serde_json::from_str(&j).unwrap();
            j = serde_json::to_string(&s).unwrap();
        }
        assert_eq!(j, "\"#80808029\"");
    }

    #[test]
    fn shadow_role_round_trips() {
        let to = |s: Shade| serde_json::to_string(&s).unwrap();
        let from = |j: &str| serde_json::from_str::<Shade>(j);
        assert_eq!(to(SHADE_LIGHT), "\"#00000029\"");
        assert_eq!(to(SHADE_DARK), "\"#00000066\"");
        assert_eq!(to(Shade::NONE), "\"none\"");
        assert_eq!(from("\"#00000029\"").unwrap(), SHADE_LIGHT);
        assert_eq!(from("\"none\"").unwrap(), Shade::NONE);
        for bad in [
            "\"#000\"",
            "\"#00000G29\"",
            "5",
            "null",
            "\"00000029\"",
            "\"None\"",
        ] {
            assert!(from(bad).is_err(), "{bad}");
        }
        for k in ThemeKind::ALL {
            let p = k.palette();
            let want = if p.dark { SHADE_DARK } else { SHADE_LIGHT };
            assert_eq!(p.shadow, want, "{k:?}");
        }
    }

    #[test]
    fn palettes_round_trip_as_data() {
        for k in ThemeKind::ALL {
            let json = serde_json::to_string(&k.palette()).unwrap();
            let back: Palette = serde_json::from_str(&json).unwrap();
            assert_eq!(back, k.palette());
        }
        assert!(serde_json::from_str::<Hex>("\"#12345\"").is_err());
        // A sign is not a hex digit (review 02, N10).
        assert!(serde_json::from_str::<Hex>("\"+12345\"").is_err());
        assert!(serde_json::from_str::<Hex>("\"#-12345\"").is_err());
    }
}
