//! The chrome's one scale (R-O1 rules 4, 5, 6 and 12; R-T2): every radius
//! and shadow value, and the named spacing scale, live here, plus the shared
//! field and button. A test (`no_radius_or_shadow_literal_outside_style`)
//! fails on the radius and shadow literal forms `scan` knows anywhere else in
//! `src/`; a radius passed through a variable or arithmetic is a known gap.

use crate::theme::Palette;
use eframe::egui::{
    self, CornerRadius, Frame, Margin, Rect, Response, RichText, Stroke, StrokeKind, TextEdit, Ui,
    text_edit::TextEditOutput,
};

/// Floating panels and dialogs (`layout.panel_radius`'s default).
pub const PANEL: u8 = 8;
/// Buttons, fields and in-page blocks (`layout.control_radius`'s default).
pub const CONTROL: u8 = 4;
/// Find-match tint, the format band and the bar's focus ring.
pub const MARK: f32 = 2.0;
/// A task box in Live and Read.
pub const TASK_BOX: f32 = 3.0;
/// A block quote's bar.
pub const QUOTE_BAR: f32 = 1.5;
/// The rounding of a theme thumbnail's text lines.
pub const THUMB_LINE: f32 = 1.0;
/// Every focus stroke and ring.
pub const FOCUS_WIDTH: f32 = 1.5;
/// The panel shadow: 4 px down, 16 px blur (R-O1 rule 6; the colour is a theme role).
pub const SHADOW_OFFSET: [i8; 2] = [0, 4];
pub const SHADOW_BLUR: u8 = 16;

/// Chrome spacing, in 4 px steps (R-O1 rule 5, taste).
pub const S1: f32 = 4.0;
pub const S2: f32 = 8.0;
pub const S3: f32 = 12.0;
pub const S4: f32 = 16.0;
pub const S6: f32 = 24.0;
/// Text sits 12 px from a floating panel's edge.
pub const PAD_PANEL: f32 = S3;
/// And 16 px from a dialog's or onboarding's.
pub const PAD_DIALOG: f32 = S4;
/// A tooltip: "Name (Shortcut)", or the name alone (review 6 A6).
pub fn tip(name: &str, chord: &str) -> String {
    match chord {
        "" => name.to_owned(),
        c => format!("{name} ({c})"),
    }
}

/// How far inside the window a tooltip stays (review 6 A6).
pub const TOOLTIP_INSET: f32 = S2;

/// Moves each tooltip shown this frame `TOOLTIP_INSET` clear of the window's
/// edge: egui keeps a tooltip inside the window, but flush against it.
/// Call once a frame, after everything is drawn.
pub fn inset_tooltips(ctx: &egui::Context) {
    let inside = ctx.content_rect().shrink(TOOLTIP_INSET);
    let shown: Vec<(egui::LayerId, Rect)> = ctx.memory(|m| {
        (m.areas().visible_layer_ids().into_iter())
            .filter(|l| l.order == egui::Order::Tooltip)
            .filter_map(|l| Some((l, m.area_rect(l.id)?)))
            .collect()
    });
    for (layer, r) in shown {
        let dx = (inside.left() - r.left()).max(0.0) + (inside.right() - r.right()).min(0.0);
        let dy = (inside.top() - r.top()).max(0.0) + (inside.bottom() - r.bottom()).min(0.0);
        let shift = egui::emath::TSTransform::from_translation(egui::vec2(dx, dy));
        ctx.set_transform_layer(layer, shift);
    }
}

/// The dim behind a modal layer, shared by the close prompt and setup
/// (review 6 A5).
pub const MODAL_BACKDROP: egui::Color32 = egui::Color32::from_black_alpha(100);
/// A panel's 1 px outline: the bar moved this far toward ink.
pub const OUTLINE_TINT: f32 = 0.12;

/// What a panel's corners meet: square where it touches the invoker, the bar or
/// a window edge (R-O1 rule 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    /// Floats free: all four corners round.
    None,
    /// Sits on something below it: both bottom corners square.
    Bottom,
    /// Hangs from something above it: both top corners square.
    Top,
    /// Unfolds from the corner below and right of it (R-D4).
    FoldSE,
    /// Unfolds from the corner above and right of it.
    FoldNE,
}

/// `r` on every corner except those `touch` squares.
pub fn panel_radius(r: u8, touch: Touch) -> CornerRadius {
    let mut c = CornerRadius::same(r);
    match touch {
        Touch::None => {}
        Touch::Bottom => (c.sw, c.se) = (0, 0),
        Touch::Top => (c.nw, c.ne) = (0, 0),
        Touch::FoldSE => c.se = 0,
        Touch::FoldNE => c.ne = 0,
    }
    c
}

/// The panel radius in use (`layout.panel_radius`, carried by the visuals).
pub fn panel(v: &egui::Visuals) -> u8 {
    v.window_corner_radius.nw
}

/// The control radius in use (`layout.control_radius`).
pub fn control(v: &egui::Visuals) -> u8 {
    v.widgets.inactive.corner_radius.nw
}

/// A pill: fully round ends.
pub fn pill(r: Rect) -> f32 {
    r.height() / 2.0
}

/// A floating layer's 1 px outline, kept whatever the shadow.
pub fn outline(p: &Palette) -> Stroke {
    Stroke::new(1.0, p.bar.0.lerp_to_gamma(p.ink.0, OUTLINE_TINT))
}

/// No shadow: what a `"shadow": "none"` theme gets.
pub const NO_SHADOW: egui::Shadow = egui::Shadow::NONE;

/// The one panel shadow, in the theme's `shadow` role (R-G7); none when the
/// role is `"none"`.
pub fn shadow(p: &Palette) -> egui::Shadow {
    let [r, g, b, a] = p.shadow.0;
    if a == 0 {
        return NO_SHADOW;
    }
    egui::Shadow {
        offset: SHADOW_OFFSET,
        blur: SHADOW_BLUR,
        spread: 0,
        color: egui::Color32::from_rgba_unmultiplied(r, g, b, a),
    }
}

/// The one keyboard focus stroke.
pub fn focus_stroke(p: &Palette) -> Stroke {
    Stroke::new(FOCUS_WIDTH, p.accent.0)
}

/// The scroll bar of the settings popup and every menu: solid, 6 pt, in the
/// widget colours, in its own gutter (drive S9, a11y R3-7).
pub fn panel_scroll() -> egui::style::ScrollStyle {
    egui::style::ScrollStyle {
        bar_width: 6.0,
        bar_inner_margin: 4.0,
        bar_outer_margin: 0.0,
        ..egui::style::ScrollStyle::solid()
    }
}

/// A floating panel: fill, outline and shadow from the visuals, the panel
/// radius squared where it touches, text 12 px in.
pub fn panel_frame(style: &egui::Style, touch: Touch) -> Frame {
    Frame::popup(style)
        .corner_radius(panel_radius(panel(&style.visuals), touch))
        .inner_margin(PAD_PANEL)
}

/// The accent, from the caret's colour: scopes that restyle the widget
/// strokes (settings_ui's combo_style) leave it alone.
fn accent(v: &egui::Visuals) -> egui::Color32 {
    v.text_cursor.stroke.color
}

/// Set by a capture run (`EZ_MD_CAPTURE_UI=focus:<state>`) to the id of the
/// shared field to paint as focused: the capture window holds no focus.
pub fn capture_focus_id() -> egui::Id {
    egui::Id::unique("capture-focus")
}

/// The shared text field: the page tone, the control radius and one accent
/// stroke while it has the keyboard. A visible focus indicator is required
/// (WCAG 2.4.7, docs/research/inclusive-reading.md); one shared 1.5 px accent
/// stroke at the control radius is taste.
pub fn field(ui: &mut Ui, edit: TextEdit) -> TextEditOutput {
    field_in(ui, edit, Margin::symmetric(S2 as i8, S1 as i8))
}

/// The shared field with its own text margin, for a field that must fit a
/// fixed band (the code language label).
pub fn field_in(ui: &mut Ui, edit: TextEdit, margin: Margin) -> TextEditOutput {
    let v = ui.visuals();
    let r = control(v);
    let frame = Frame::new()
        .fill(v.text_edit_bg_color())
        .corner_radius(r)
        .inner_margin(margin);
    let out = edit.frame(frame).show(ui);
    let capture = ui.data(|d| d.get_temp::<egui::Id>(capture_focus_id())) == Some(out.response.id);
    if out.response.has_focus() || capture {
        let s = Stroke::new(FOCUS_WIDTH, accent(ui.visuals()));
        ui.painter()
            .rect_stroke(out.response.rect, r, s, StrokeKind::Inside);
    }
    out
}

/// The shared button's look: 13 px text in ink, the control radius; `primary`
/// lifts it and gives it an edge. Callers may add a size or wrap mode, then
/// show it with `show_button`.
pub fn button_look(ui: &Ui, label: &str, primary: bool) -> egui::Button<'static> {
    let v = ui.visuals();
    let ink = v.override_text_color.unwrap_or(v.text_color());
    let bar = v.window_fill;
    let b = egui::Button::new(RichText::new(label).size(13.0).color(ink)).corner_radius(control(v));
    if primary {
        b.fill(bar.lerp_to_gamma(ink, 0.10))
            .stroke(Stroke::new(1.0, bar.lerp_to_gamma(ink, 0.16)))
    } else {
        // No edge, so focus shows only the one ring below, not egui's too;
        // the panel's own fill at rest, so the primary stands out (R-T2).
        b.stroke(Stroke::NONE).frame_when_inactive(false)
    }
}

/// Adds a button and, while it has the keyboard, the accent ring 2 px out at
/// the control radius plus 2.
pub fn show_button(ui: &mut Ui, b: egui::Button) -> Response {
    let resp = ui.add(b);
    if resp.has_focus() {
        let ring = Stroke::new(FOCUS_WIDTH, accent(ui.visuals()));
        ui.painter().rect_stroke(
            resp.rect.expand(2.0),
            control(ui.visuals()).saturating_add(2),
            ring,
            StrokeKind::Outside,
        );
    }
    resp
}

/// The shared button (R-O1 rule 12): dialogs, cards and onboarding.
/// Its width is fixed: egui pads a frame by the state's own edge, so a
/// button grew 2 px as the keyboard left it and its row shifted (drive N6).
pub fn button(ui: &mut Ui, label: &str, primary: bool) -> Response {
    let w = button_width(ui, label);
    let mut b = button_look(ui, label, primary).min_size(egui::vec2(w, 0.0));
    // Focus alone shows the ring, never a fill, so only the default ever
    // looks like the default (drive N6); hover still fills.
    let hovered = (ui.ctx().read_response(ui.next_auto_id())).is_some_and(|r| r.hovered());
    if !primary && !hovered {
        b = b.fill(egui::Color32::TRANSPARENT);
    }
    show_button(ui, b)
}

/// A button's fixed width: its 13 px label plus padding.
fn button_width(ui: &Ui, label: &str) -> f32 {
    let font = egui::FontId::proportional(13.0);
    let text = ui.fonts_mut(|f| f.layout_no_wrap(label.to_owned(), font, egui::Color32::WHITE));
    text.size().x + 2.0 * ui.spacing().button_padding.x + 4.0
}

/// A dialog default's fill and label (ruling A3): the mode tab's pairing,
/// the label falling back to ink where the page colour reads under 4.5:1 on
/// the fill (a user theme); `None` where neither reads.
pub fn default_colours(pal: &Palette) -> Option<(egui::Color32, egui::Color32)> {
    let fill = crate::corner::fill(pal);
    [crate::corner::ink(pal), pal.ink.0]
        .into_iter()
        .find(|&t| crate::theme::contrast(t, fill) >= 4.5)
        .map(|t| (fill, t))
}

/// A modal dialog's default button (ruling A3): accent-filled with a
/// page-coloured label, a small mix away from the label on hover and press,
/// and the shared ring 2 px out on focus. Falls back to the shared primary
/// where no label reads on the accent.
pub fn dialog_default(ui: &mut Ui, label: &str, pal: &Palette) -> Response {
    let Some((fill, text)) = default_colours(pal) else {
        return button(ui, label, true);
    };
    let away = if text == pal.ink.0 {
        pal.page.0
    } else {
        pal.ink.0
    };
    let mix = match ui.ctx().read_response(ui.next_auto_id()) {
        Some(r) if r.is_pointer_button_down_on() => 0.20,
        Some(r) if r.hovered() => 0.10,
        _ => 0.0,
    };
    let b = egui::Button::new(RichText::new(label).size(13.0).color(text))
        .corner_radius(control(ui.visuals()))
        .fill(fill.lerp_to_gamma(away, mix))
        .stroke(Stroke::NONE)
        .min_size(egui::vec2(button_width(ui, label), 0.0));
    show_button(ui, b)
}

/// Every radius or shadow number in `src`, with its line: `CornerRadius`
/// built by hand, any `Shadow`, `corner_radius(` with a number, and
/// `rect_filled(`/`rect_stroke(` whose second argument is a non-zero number.
/// shortcut: a radius passed through a variable (`let r = 6.0;`) or
/// arithmetic (`2.0 * s`), or `6.into()`, is not caught; upgrade to a syn
/// pass if one slips through review.
#[cfg(test)]
fn scan(src: &str) -> Vec<(usize, String)> {
    // Line comments out, so prose may name these types; a `//` inside a
    // string (a URL) is not a comment.
    let code: String = src
        .lines()
        .map(strip_comment)
        .collect::<Vec<_>>()
        .join("\n");
    let line_of = |at: usize| code[..at].matches('\n').count() + 1;
    let mut hits = Vec::new();
    for pat in [
        "CornerRadius::same(",
        "CornerRadius::from(",
        "CornerRadius {",
        "Shadow {",
        "Shadow::",
    ] {
        for (at, _) in code.match_indices(pat) {
            hits.push((
                line_of(at),
                pat.trim_end_matches(['(', ' ', '{']).to_owned(),
            ));
        }
    }
    for (at, _) in code.match_indices("corner_radius(") {
        let arg = code[at + "corner_radius(".len()..].trim_start();
        if arg.starts_with(|c: char| c.is_ascii_digit()) {
            hits.push((line_of(at), "corner_radius".into()));
        }
    }
    for pat in ["rect_filled(", "rect_stroke("] {
        for (at, _) in code.match_indices(pat) {
            let args = &code[at + pat.len()..];
            if let Some(second) = top_level_arg(args, 1)
                && nonzero_number(second.trim())
            {
                hits.push((line_of(at), pat.trim_end_matches('(').into()));
            }
        }
    }
    hits.sort();
    hits
}

/// `line` up to its `//` comment, skipping strings and the char `'"'`.
#[cfg(test)]
fn strip_comment(line: &str) -> &str {
    let (b, mut in_str, mut i) = (line.as_bytes(), false, 0);
    while i < b.len() {
        match b[i] {
            b'\\' if in_str => i += 1,
            b'"' => in_str = !in_str,
            b'\'' if !in_str && b.get(i + 1) == Some(&b'"') => i += 2,
            b'/' if !in_str && b.get(i + 1) == Some(&b'/') => return &line[..i],
            _ => {}
        }
        i += 1;
    }
    line
}

/// The `n`th comma-separated argument of a call, from just after its `(`.
#[cfg(test)]
fn top_level_arg(args: &str, n: usize) -> Option<&str> {
    let (mut depth, mut start, mut i) = (0i32, 0, 0);
    for (at, ch) in args.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => return (i == n).then(|| &args[start..at]),
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                if i == n {
                    return Some(&args[start..at]);
                }
                i += 1;
                start = at + 1;
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
fn nonzero_number(s: &str) -> bool {
    let s = s.trim_end_matches("f32").trim_end_matches("u8");
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == '_')
        && s.chars().any(|c| c.is_ascii_digit() && c != '0')
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Every rect a frame of shapes paints, nested `Vec`s flattened.
    pub(crate) fn rects(shapes: &[egui::epaint::ClippedShape]) -> Vec<egui::epaint::RectShape> {
        fn walk(s: &egui::Shape, out: &mut Vec<egui::epaint::RectShape>) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                egui::Shape::Rect(r) => out.push(r.clone()),
                _ => {}
            }
        }
        let mut out = Vec::new();
        shapes.iter().for_each(|c| walk(&c.shape, &mut out));
        out
    }

    #[test]
    fn no_radius_or_shadow_literal_outside_style() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut bad = Vec::new();
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let path = e.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|x| x == "rs")
                    && path != root.join("style.rs")
                {
                    let src = std::fs::read_to_string(&path).unwrap();
                    let rel = path.strip_prefix(root.parent().unwrap()).unwrap();
                    for (line, what) in scan(&src) {
                        bad.push(format!(
                            "{}:{line}: move this value to src/style.rs ({what})",
                            rel.display()
                        ));
                    }
                }
            }
        }
        bad.sort();
        assert!(bad.is_empty(), "\n{}", bad.join("\n"));
    }

    #[test]
    fn scan_catches_wrapped_and_inline_literals() {
        let planted = "a.rect_stroke(\n r,\n 3.0,\n s,\n k);\n\
                       f.corner_radius(6)\n\
                       let c = CornerRadius::same(8);\n\
                       let d = CornerRadius { nw: 8, ne: 0, sw: 0, se: 0 };\n\
                       let s = egui::Shadow {\n";
        let lines: Vec<usize> = scan(planted).into_iter().map(|(l, _)| l).collect();
        assert_eq!(lines, vec![1, 6, 7, 8, 9]);
        let clean = "p.rect_filled(rect, 0.0, c);\n\
                     p.rect_filled(rect.expand2(vec2(8.0, 4.0)), style::MARK, c);\n\
                     let s = Stroke::new(1.5, c);\n\
                     p.rect_stroke(r, 0, s, k);\n\
                     f.corner_radius(radius)\n\
                     // Shadow { in a comment\n";
        assert_eq!(scan(clean), vec![]);
    }

    /// R-T2: a URL in a string does not hide the rest of its line, and
    /// `CornerRadius::from(` is caught like `CornerRadius::same(`.
    #[test]
    fn scan_reads_past_a_url_and_catches_from() {
        let planted = "let u = \"https://x.y\"; p.rect_filled(r, 6.0, c);\n\
                       let c = CornerRadius::from(6);\n\
                       let q = '\"'; p.rect_stroke(r, 2.0, s, k); // 3.0\n";
        let lines: Vec<usize> = scan(planted).into_iter().map(|(l, _)| l).collect();
        assert_eq!(lines, vec![1, 2, 3]);
    }

    /// R-O1 rule 5 (taste): chrome spacing is a 4 px table, pinned here.
    #[test]
    fn spacing_is_4_8_12_16_24() {
        assert_eq!([S1, S2, S3, S4, S6], [4.0, 8.0, 12.0, 16.0, 24.0]);
        assert_eq!((PAD_PANEL, PAD_DIALOG), (12.0, 16.0));
        for s in [S1, S2, S3, S4, S6, PAD_PANEL, PAD_DIALOG] {
            assert_eq!(s % 4.0, 0.0);
        }
    }

    #[test]
    fn the_scale_is_8_4_0() {
        assert_eq!((PANEL, CONTROL), (8, 4));
        assert_eq!(
            (MARK, TASK_BOX, QUOTE_BAR, FOCUS_WIDTH),
            (2.0, 3.0, 1.5, 1.5)
        );
        assert_eq!((SHADOW_OFFSET, SHADOW_BLUR), ([0, 4], 16));
        let r = |t| {
            let c = panel_radius(8, t);
            [c.nw, c.ne, c.sw, c.se]
        };
        assert_eq!(r(Touch::None), [8, 8, 8, 8]);
        assert_eq!(r(Touch::Bottom), [8, 8, 0, 0]);
        assert_eq!(r(Touch::Top), [0, 0, 8, 8]);
        assert_eq!(r(Touch::FoldSE), [8, 8, 8, 0]);
        assert_eq!(r(Touch::FoldNE), [8, 0, 8, 8]);
    }

    /// A context with the Light theme and no fades, so painted colours are exact.
    pub(crate) fn still_ctx(pal: &Palette) -> egui::Context {
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx, pal, &Default::default());
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        ctx
    }

    /// Runs `draw` with the keyboard in the field `id` (or nowhere) and returns
    /// the accent strokes painted in its last frame.
    pub(crate) fn accent_strokes(
        id: Option<egui::Id>,
        mut draw: impl FnMut(&mut Ui),
    ) -> Vec<egui::epaint::RectShape> {
        let pal = crate::theme::ThemeKind::Light.palette();
        let ctx = still_ctx(&pal);
        let mut shapes = Vec::new();
        for _ in 0..3 {
            if let Some(id) = id {
                ctx.memory_mut(|m| m.request_focus(id));
            }
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900.0, 600.0),
                )),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| draw(ui));
            full.textures_delta.clear();
            shapes = full.shapes;
        }
        rects(&shapes)
            .into_iter()
            .filter(|r| r.stroke == focus_stroke(&pal))
            .collect()
    }

    /// R-O1 rule 12: the dialog and the shared button paint the same radius
    /// and the same focus ring; the cards and onboarding call the same code.
    #[test]
    fn buttons_share_one_look() {
        let pal = crate::theme::ThemeKind::Light.palette();
        let id = egui::Id::unique("a-button");
        let ring = |rects: Vec<egui::epaint::RectShape>| -> Vec<CornerRadius> {
            rects.iter().map(|r| r.corner_radius).collect()
        };
        let lone = ring(accent_strokes(None, |ui| {
            ui.push_id(id, |ui| {
                let b = button_look(ui, "Remove", false);
                let r = show_button(ui, b);
                ui.memory_mut(|m| m.request_focus(r.id));
            });
        }));
        let want = CornerRadius::same(CONTROL + 2);
        assert_eq!(lone, vec![want]);
        let dialog = ring(accent_strokes(None, |ui| {
            crate::prompts::ask(ui.ctx(), &pal, "t", "Save?", None, &["Save", "Cancel"], 0);
        }));
        assert_eq!(dialog, vec![want], "the dialog's default button");
        // The fill shape of an unfocused shared button takes the control radius.
        let ctx = still_ctx(&pal);
        let mut shapes = Vec::new();
        for _ in 0..2 {
            let mut full = ctx.run_ui(Default::default(), |ui| {
                button(ui, "Open", true);
            });
            full.textures_delta.clear();
            shapes = full.shapes;
        }
        let fill = rects(&shapes)
            .into_iter()
            .find(|r| r.stroke.width == 1.0)
            .expect("no button");
        assert_eq!(fill.corner_radius, CornerRadius::same(CONTROL));
    }

    #[test]
    fn a_focused_field_paints_the_accent_stroke() {
        let id = egui::Id::unique("a-field");
        let draw = |ui: &mut Ui| {
            let mut s = String::from("x");
            field(ui, TextEdit::singleline(&mut s).id(id));
        };
        let on = accent_strokes(Some(id), draw);
        assert_eq!(on.len(), 1, "{on:?}");
        assert_eq!(on[0].corner_radius, CornerRadius::same(CONTROL));
        assert!(accent_strokes(None, draw).is_empty());
    }

    /// R-T2: a scope that clears the widget strokes (settings_ui's
    /// combo_style) still gets an accent focus stroke on a field or button.
    #[test]
    fn the_focus_stroke_survives_a_cleared_widget_stroke() {
        let id = egui::Id::unique("a-field");
        let clear = |ui: &mut Ui| {
            let w = &mut ui.visuals_mut().widgets;
            for w in [&mut w.active, &mut w.inactive, &mut w.hovered] {
                w.bg_stroke = Stroke::NONE;
            }
        };
        let on = accent_strokes(Some(id), |ui| {
            clear(ui);
            let mut s = String::from("x");
            field(ui, TextEdit::singleline(&mut s).id(id));
        });
        assert_eq!(on.len(), 1, "field: {on:?}");
        let on = accent_strokes(None, |ui| {
            clear(ui);
            let r = show_button(ui, button_look(ui, "Remove", false));
            ui.memory_mut(|m| m.request_focus(r.id));
        });
        assert_eq!(on.len(), 1, "button: {on:?}");
    }

    /// Ruling A3: a dialog default's page-coloured label reads at 4.5:1 on
    /// the accent in every built-in theme; a user theme whose page colour
    /// does not read on its accent falls back to ink.
    #[test]
    fn the_dialog_default_label_reads_on_the_accent() {
        use crate::theme::{Hex, ThemeKind, contrast};
        for k in ThemeKind::ALL {
            let p = k.palette();
            let (fill, label) = default_colours(&p).expect("no default colours");
            assert_eq!(label, p.page.0, "{k:?}: the label is not the page colour");
            let c = contrast(label, fill);
            println!("{k:?}: {c:.2}:1");
            assert!(c >= 4.5, "{k:?}: the default's label at {c:.2}");
        }
        let mut p = ThemeKind::Light.palette();
        p.corner_outer = None;
        p.accent = Hex(egui::Color32::from_rgb(0xE6, 0xE8, 0xF5));
        assert_eq!(
            default_colours(&p).map(|c| c.1),
            Some(p.ink.0),
            "no fallback"
        );
    }

    /// R-T2 (design review, onboarding captures): a secondary button rests on
    /// the panel's own fill, so the primary's lifted fill and edge stand out.
    #[test]
    fn a_secondary_button_rests_unlifted() {
        let pal = crate::theme::ThemeKind::Light.palette();
        let ctx = still_ctx(&pal);
        let mut shapes = Vec::new();
        for _ in 0..2 {
            let mut full = ctx.run_ui(Default::default(), |ui| {
                button(ui, "Back", false);
            });
            full.textures_delta.clear();
            shapes = full.shapes;
        }
        let fills: Vec<_> = rects(&shapes).into_iter().map(|r| r.fill).collect();
        assert!(
            fills.iter().all(|f| *f == egui::Color32::TRANSPARENT),
            "{fills:?}"
        );
    }

    /// R-T2: a capture run can show the focus stroke without real focus.
    #[test]
    fn a_capture_paints_fields_focused() {
        let (mut s, id) = (String::from("x"), egui::Id::unique("shown-focused"));
        let on = accent_strokes(None, |ui| {
            ui.data_mut(|d| d.insert_temp(capture_focus_id(), id));
            field(ui, TextEdit::singleline(&mut s).id(id));
            field(ui, TextEdit::singleline(&mut s));
        });
        assert_eq!(on.len(), 1, "{on:?}");
    }
}
