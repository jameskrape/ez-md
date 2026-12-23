//! The corner (R-T3): at the bar's far end, the current mode's name in an
//! accent tab flush in the window's corner, its document-side corner folded
//! back as a dog-ear. A click opens the mode menu (R-Q12), or cycles with
//! `corner.click = "cycle"`.
//! Just left of it, a 32 pt cell of three dots opens the settings popup.

use crate::app::Action;
use crate::config::groups::CornerClick;
use crate::config::shortcuts::Shortcuts;
use crate::doc::Mode;
use crate::theme::{Palette, contrast};
use crate::window::zones;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, pos2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The accent tab in the window's corner: the view mode and its menu.
    Mode,
    /// The dots cell left of it: opens settings.
    Settings,
}

/// Width of the settings cell, in points.
pub const CELL: f32 = 32.0;
/// Legs of the dog-ear at the default 32 pt bar; `fold` scales it.
pub const FOLD: f32 = 10.0;
/// Space each side of the widest mode name inside the tab.
const PAD: f32 = 14.0;

/// The tab's width for `widest`, the widest mode name ("Source") in the bar's
/// text size, on a 4 pt step so it never shifts between modes.
pub fn tab_width(widest: f32) -> f32 {
    ((widest + 2.0 * PAD) / 4.0).ceil() * 4.0
}

/// The settings cell and the mode tab at the far end of `bar`: (cell, tab).
/// Both are the bar's full height.
pub fn layout(bar: Rect, tab_w: f32) -> (Rect, Rect) {
    let tab = Rect::from_x_y_ranges(bar.right() - tab_w..=bar.right(), bar.y_range());
    let cell = Rect::from_x_y_ranges(tab.left() - CELL..=tab.left(), bar.y_range());
    (cell, tab)
}

/// What the pointer at `p` would press. A point in one of the window's resize
/// zones hits nothing (R-F10, R-C6); `window` is `None` when maximized.
pub fn hit(cell: Rect, tab: Rect, p: Pos2, at_bottom: bool, window: Option<Rect>) -> Option<Part> {
    if window.is_some_and(|w| zones(w, at_bottom).iter().any(|(_, z)| z.contains(p))) {
        None
    } else if tab.contains(p) {
        Some(Part::Mode)
    } else if cell.contains(p) {
        Some(Part::Settings)
    } else {
        None
    }
}

/// The tab's fill: the theme's `corner_outer`, else its accent.
pub fn fill(pal: &Palette) -> Color32 {
    pal.corner_outer.map_or(pal.accent.0, |c| c.0)
}

/// The mode name's ink on the tab: the page colour, which reads on the
/// accent in every built-in theme (tested).
pub fn ink(pal: &Palette) -> Color32 {
    pal.page.0
}

/// The three dots: muted ink, at least 3:1 on the bar in every built-in theme.
pub fn dots_ink(pal: &Palette) -> Color32 {
    pal.muted.0
}

/// The folded flap: the theme's `corner_inner`, else the fill mixed half
/// toward the lighter of page and ink, as the back of the page.
pub fn flap(pal: &Palette) -> Color32 {
    let lighter = if contrast(pal.page.0, Color32::BLACK) > contrast(pal.ink.0, Color32::BLACK) {
        pal.page.0
    } else {
        pal.ink.0
    };
    pal.corner_inner
        .map_or(fill(pal).lerp_to_gamma(lighter, 0.5), |c| c.0)
}

/// The tab's outline with its document-side corner cut, and the flap folded
/// into that cut. The document is above a bottom bar and below a top one.
fn dog_ear(tab: Rect, at_bottom: bool, fold: f32) -> ([Pos2; 5], [Pos2; 3]) {
    // Mirror the bottom-bar shape for a top bar.
    let y = |dy: f32| {
        if at_bottom {
            tab.top() + dy
        } else {
            tab.bottom() - dy
        }
    };
    let (l, r, h) = (tab.left(), tab.right(), tab.height());
    (
        [
            pos2(l + fold, y(0.0)),
            pos2(r, y(0.0)),
            pos2(r, y(h)),
            pos2(l, y(h)),
            pos2(l, y(fold)),
        ],
        [
            pos2(l, y(fold)),
            pos2(l + fold, y(0.0)),
            pos2(l + fold, y(fold)),
        ],
    )
}

/// The dog-ear's legs for a bar `height` tall: 10 pt at the default 32.
pub fn fold(height: f32) -> f32 {
    (height * FOLD / 32.0).round()
}

/// One icon segment's width for a bar `height` tall (R-M7): the bar's
/// height, kept between the 24 pt target and 32 pt.
fn segment_width(height: f32) -> f32 {
    height.clamp(24.0, 32.0)
}

/// The mode tab's width with `corner.click = "icons"` (R-M7): the fold's
/// strip, so no icon sits under the flap, and three segments, on a 4 pt
/// step as the named tab is.
pub fn icons_width(height: f32) -> f32 {
    ((fold(height) + 3.0 * segment_width(height)) / 4.0).ceil() * 4.0
}

/// The drawn part of an icon segment: its last segment width, so the
/// first segment's share of the fold strip stays bare.
fn drawn(segment: Rect) -> Rect {
    segment.with_min_x(segment.right() - segment_width(segment.height()))
}

/// The icon segments' targets, Source, Live and Read from the left; the
/// first takes the fold's strip too, so the whole tab picks a mode.
pub fn segments(tab: Rect) -> [Rect; 3] {
    let w = segment_width(tab.height());
    let x = |i: f32| tab.right() - (3.0 - i) * w;
    let seg = |l: f32, r: f32| Rect::from_x_y_ranges(l..=r, tab.y_range());
    [
        seg(tab.left(), x(1.0)),
        seg(x(1.0), x(2.0)),
        seg(x(2.0), tab.right()),
    ]
}

/// The mode whose icon segment is under `p`, if any.
pub fn segment_at(tab: Rect, p: Pos2) -> Option<Mode> {
    let i = segments(tab).iter().position(|r| r.contains(p))?;
    Some(Mode::ALL[i])
}

/// Draws `mode`'s icon, about 14 pt square at a 32 pt bar, centred on
/// `c`, in `ink`: coarse flat strokes, ez-md's own (R-O1 rule 14). Source:
/// angle brackets; Live: lines of text with an upright caret; Read: an
/// open book.
fn icon(painter: &egui::Painter, mode: Mode, c: Pos2, size: f32, ink: Color32) {
    let s = size / 14.0;
    let p = |x: f32, y: f32| c + vec2(x * s, y * s);
    let line = Stroke::new(1.5 * s.max(1.0), ink);
    match mode {
        Mode::Source => {
            painter.add(Shape::line(
                vec![p(-2.5, -5.0), p(-7.0, 0.0), p(-2.5, 5.0)],
                line,
            ));
            painter.add(Shape::line(
                vec![p(2.5, -5.0), p(7.0, 0.0), p(2.5, 5.0)],
                line,
            ));
        }
        Mode::Live => {
            for y in [-4.0, 0.0, 4.0] {
                painter.line_segment([p(-7.0, y), p(1.0, y)], line);
            }
            // A caret shorter than the lines' block, clear of their ends.
            painter.line_segment([p(5.0, -5.5), p(5.0, 5.5)], line);
        }
        Mode::Read => {
            for x in [-1.0, 1.0] {
                painter.add(Shape::closed_line(
                    vec![p(0.0, -3.5), p(7.0 * x, -5.5), p(7.0 * x, 4.5), p(0.0, 6.5)],
                    line,
                ));
            }
        }
    }
}

/// The mode tab's tooltip. With the menu (R-Q12) it states what the tab is
/// and the cycling chord; with `corner.click = "cycle"` it names the next
/// mode and the menu, as R-T3 built it. `chord` is the cycle shortcut.
pub fn tip(mode: Mode, click: CornerClick, chord: &str) -> String {
    match (click, chord) {
        (CornerClick::Menu | CornerClick::Icons, c) => crate::style::tip("View mode", c),
        (CornerClick::Cycle, c) => format!(
            "{}. Right-click for all modes",
            crate::style::tip(&format!("Switch to {}", mode.next().label()), c)
        ),
    }
}

/// Whether a keypress at `now` starts a new typing burst (R-F17): the last
/// one was more than `BURST_GAP` seconds ago.
pub fn starts_burst(last: Option<f64>, now: f64) -> bool {
    last.is_none_or(|t| now - t > BURST_GAP)
}

/// Seconds without a keypress that end a typing burst.
pub const BURST_GAP: f64 = 1.0;

/// Seconds the read-only hint shows (R-F17).
const HINT: f64 = 1.6;
/// Seconds of fade at the end of a callout, when animations are on.
const FADE: f64 = 0.2;

/// Where other parts of the app leave words for the corner's slot.
fn flash_id() -> egui::Id {
    egui::Id::unique("corner-flash")
}

/// Shows `words` beside the corner for [`words_seconds`] (R-K1g: "Bold on").
pub fn flash(ctx: &egui::Context, words: String) {
    ctx.data_mut(|d| d.insert_temp(flash_id(), words));
}

/// How long words beside the corner show: `timing.mode_flash_seconds`, but
/// never less than a message (a hint is a sentence to read, round 18 N1),
/// nor 900 ms.
pub fn words_seconds(t: &crate::settings::Timing) -> f64 {
    t.mode_flash_seconds.max(t.message_seconds).max(0.9)
}

/// What the corner remembers between frames.
#[derive(Clone, Default)]
struct Memory {
    /// The words beside the corner and the time they go away.
    callout: Option<(String, f64)>,
    /// When a key was last typed in Read mode.
    last_key: Option<f64>,
    /// The icon segment the keyboard is on while the tab has the focus
    /// (R-M7): 0 to 2, Source to Read.
    segment: Option<usize>,
}

/// Draws the settings cell and the mode tab and pushes the actions their
/// clicks and keys ask for. `callout_right` is where the read-only hint and
/// R-K1g's words end, in the bar. `read_only`: the active tab's view takes
/// no typing. `window` is the window's rect, `None` when maximized. `words`
/// is how long R-K1g's words show.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    cell: Rect,
    tab: Rect,
    callout_right: f32,
    mode: Option<Mode>,
    read_only: bool,
    at_bottom: bool,
    window: Option<Rect>,
    animate: bool,
    look: &crate::settings::Corner,
    keys: &Shortcuts,
    words: f64,
    pal: &Palette,
    actions: &mut Vec<Action>,
) {
    let ctx = ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    let id = ui.scope_id().with("corner");
    let mut mem: Memory = ctx.data(|d| d.get_temp(id)).unwrap_or_default();

    // Two plain buttons: each is a Tab stop, and Enter or Space clicks it
    // (requirement 12).
    let set_resp = ui.interact(cell, id.with("settings"), Sense::click());
    // With no document there is no mode: nothing to press or reach.
    let sense = if mode.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let tab_resp = ui.interact(tab, id.with("mode"), sense);
    crate::ui_bar::hold_arrows(ui, &set_resp);
    crate::ui_bar::hold_arrows(ui, &tab_resp);
    let mode_name = mode.map_or("No document", Mode::label);
    tab_resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            mode.is_some(),
            format!("View mode: {mode_name}"),
        )
    });
    set_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Settings"));

    // The press position while a button is held, so the pressed state shows
    // even when hover is not reported.
    let over = |r: &egui::Response| r.hovered() || r.is_pointer_button_down_on();
    let pointer = ctx.input(|i| i.pointer.interact_pos());
    let part = pointer
        .filter(|_| over(&tab_resp) || over(&set_resp))
        .and_then(|p| hit(cell, tab, p, at_bottom, window));
    // R-M7: three icon segments in the tab, one Tab stop; the arrows move
    // the keyboard between them, starting on the current mode.
    let icons = look.click == CornerClick::Icons && mode.is_some();
    let current = Mode::ALL.iter().position(|m| Some(*m) == mode);
    mem.segment = if icons && tab_resp.has_focus() {
        let at = mem.segment.or(current).unwrap_or(0);
        let step = ui.input_mut(|i| {
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) as i32
                - i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) as i32
        });
        Some(at.saturating_add_signed(step as isize).min(2))
    } else {
        None
    };
    // Review of R-M7, fix 2: the segment the keyboard is on reads as a radio
    // button named for its view, checked when it is the current mode.
    if let Some(i) = mem.segment {
        let name = format!("{} view", Mode::ALL[i].label());
        tab_resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::RadioButton, true, current == Some(i), &name)
        });
    }
    let hot_segment = pointer
        .filter(|_| part == Some(Part::Mode))
        .and_then(|p| segment_at(tab, p));
    let tone = |base: Color32, toward: Color32, hot: bool, pressed: bool| {
        if pressed {
            base.lerp_to_gamma(Color32::BLACK, look.press_darken)
        } else if hot {
            base.lerp_to_gamma(toward, look.hover_lift)
        } else {
            base
        }
    };
    let painter = ui.painter();

    // The settings cell: no fill at rest; a tone toward ink on hover, a
    // deeper one while pressed.
    let set_hot = part == Some(Part::Settings);
    let set_down = set_hot && set_resp.is_pointer_button_down_on();
    if set_hot {
        let t = if set_down { 0.16 } else { 0.08 };
        painter.rect_filled(cell, 0.0, pal.bar.0.lerp_to_gamma(pal.ink.0, t));
    }
    let dot = if set_hot || set_resp.has_focus() {
        pal.ink.0
    } else {
        dots_ink(pal)
    };
    for i in [-1.0, 0.0, 1.0] {
        painter.circle_filled(cell.center() + vec2(i * 5.0, 0.0), 1.5, dot);
    }
    if set_resp.has_focus() {
        crate::ui_bar::focus_ring(painter, cell, pal);
    }

    // The tab, its cut corner left in the bar's colour, and the flap; with
    // no document, nothing (the bar shows through).
    if let Some(m) = mode {
        let tab_hot = part == Some(Part::Mode);
        let tab_down = tab_hot && tab_resp.is_pointer_button_down_on();
        let f = fold(tab.height());
        let (outline, ear) = dog_ear(tab, at_bottom, f);
        painter.add(Shape::convex_polygon(
            outline.to_vec(),
            tone(fill(pal), pal.ink.0, tab_hot && !icons, tab_down && !icons),
            Stroke::NONE,
        ));
        if icons {
            let size = (tab.height() * 14.0 / 32.0).round();
            for (i, (r, mode_i)) in segments(tab).into_iter().zip(Mode::ALL).enumerate() {
                // The part of the segment clear of the fold, the same size on all three.
                let clear = drawn(r);
                if hot_segment == Some(mode_i) {
                    let toned = tone(fill(pal), pal.ink.0, true, tab_down);
                    painter.rect_filled(clear, 0.0, toned);
                }
                // The current mode: a plate in the page colour, the icon in
                // the tab's fill on it (a shape, not only a colour, R-O1 rule 7).
                let selected = current == Some(i);
                if selected {
                    let plate = clear.shrink(crate::style::S1);
                    painter.rect_filled(plate, crate::style::CONTROL, ink(pal));
                }
                let color = if selected { fill(pal) } else { ink(pal) };
                icon(painter, mode_i, clear.center(), size, color);
                if mem.segment == Some(i) {
                    painter.rect_stroke(
                        clear.shrink(2.0),
                        crate::style::MARK,
                        Stroke::new(crate::style::FOCUS_WIDTH, ink(pal)),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        } else if tab_resp.has_focus() {
            // The accent ring would vanish on the accent: the page colour,
            // under the flap so the fold stays on top.
            painter.rect_stroke(
                tab.shrink(3.0),
                crate::style::MARK,
                Stroke::new(1.5, ink(pal)),
                egui::StrokeKind::Inside,
            );
        }
        painter.add(Shape::convex_polygon(ear.to_vec(), flap(pal), Stroke::NONE));
        // Centred in the part of the tab clear of the fold.
        if !icons {
            let clear = Rect::from_x_y_ranges(tab.left() + f..=tab.right(), tab.y_range());
            painter.text(
                clear.center(),
                egui::Align2::CENTER_CENTER,
                m.label(),
                egui::FontId::proportional(crate::ui_bar::TEXT),
                ink(pal),
            );
        }
    }

    let set_resp = set_resp.on_hover_text("Settings (Ctrl+,)");
    if set_resp.clicked() {
        actions.push(Action::ToggleSettings);
    }
    let tab_resp = match (mode, hot_segment) {
        // R-M7: each segment names its mode and its own shortcut.
        (Some(_), Some(s)) if icons => tab_resp.on_hover_text(crate::style::tip(
            s.label(),
            &keys.label(Action::SetMode(s)),
        )),
        (Some(_), _) if icons => tab_resp,
        (Some(m), _) => tab_resp.on_hover_text(tip(m, look.click, &keys.label(Action::CycleMode))),
        (None, _) => tab_resp,
    };
    // R-Q12: a click (or Enter or Space) opens the mode menu, a pop-up
    // button; `corner.click = "cycle"` keeps R-T3's cycle; with the icons
    // (R-M7) a click picks the segment under the pointer, Enter or Space the
    // keyboard's.
    let menu_click = look.click == CornerClick::Menu;
    if tab_resp.clicked() && mode.is_some() && look.click == CornerClick::Cycle {
        actions.push(Action::CycleMode);
    }
    if tab_resp.clicked() && icons {
        let by_pointer = ctx.input(|i| i.pointer.any_released());
        let picked = if by_pointer {
            pointer.and_then(|p| segment_at(tab, p))
        } else {
            mem.segment.map(|i| Mode::ALL[i])
        };
        if let Some(m) = picked {
            actions.push(Action::SetMode(m));
        }
    }
    // The mode menu: a right-click, or Alt+Down, Shift+F10 or the Menu key
    // on the focused tab (the platform's ways to open a pop-up or context
    // menu). The tab has its own rect, so it is called every frame.
    let by_key = tab_resp.has_focus()
        && ui.input_mut(|i| {
            i.consume_key(egui::Modifiers::ALT, egui::Key::ArrowDown)
                || i.consume_key(egui::Modifiers::SHIFT, egui::Key::F10)
                || i.consume_key(egui::Modifiers::NONE, egui::Key::Menu)
        });
    let open = if tab_resp.secondary_clicked() || by_key {
        Some(egui::SetOpenCommand::Bool(true))
    } else if tab_resp.clicked() && menu_click {
        Some(egui::SetOpenCommand::Toggle)
    } else if tab_resp.clicked() {
        Some(egui::SetOpenCommand::Bool(false))
    } else {
        None
    };
    // Opened from the keyboard, the menu takes the focus on the current row.
    let by_pointer = ctx.input(|i| i.pointer.any_released());
    let kb_open = by_key || (tab_resp.clicked() && tab_resp.has_focus() && !by_pointer);
    let menu_id = egui::Popup::default_response_id(&tab_resp);
    let was_open = egui::Popup::is_id_open(&ctx, menu_id);
    if mode.is_some() {
        let align = if at_bottom {
            egui::RectAlign::TOP_END
        } else {
            egui::RectAlign::BOTTOM_END
        };
        // As far off the bar and the window's edge as the settings popup.
        let gap = crate::ui_bar::POPOVER_GAP;
        egui::Popup::menu(&tab_resp)
            .open_memory(open)
            .frame(crate::ui_bar::menu_frame(ui.style()))
            .anchor(tab_resp.rect.translate(vec2(-gap, 0.0)))
            .gap(gap)
            .align(align)
            .align_alternatives(&[])
            .show(|ui| {
                ui.set_width(160.0);
                let rows: Vec<egui::Response> = Mode::ALL
                    .iter()
                    .map(|&m| {
                        let chord = keys.label(Action::SetMode(m));
                        crate::views::format::row(ui, m.label(), &chord, mode == Some(m), true)
                    })
                    .collect();
                let current = Mode::ALL.iter().position(|m| Some(*m) == mode);
                crate::ui_bar::menu_keys(ui, &rows, current, kb_open && !was_open);
                for (m, r) in Mode::ALL.iter().zip(&rows) {
                    if r.clicked() {
                        actions.push(Action::SetMode(*m));
                        ui.close();
                    }
                }
            });
        // Esc closes the menu and hands the focus back to the tab.
        if was_open
            && !egui::Popup::is_id_open(&ctx, menu_id)
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            tab_resp.request_focus();
        }
    }

    // R-F17: typing into Read mode says why nothing happens, once per burst.
    let typed = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(_))));
    // Only when nothing has focus: Space on a tab, a control or Copy is not typing
    // (review 07 N6).
    let unfocused = ctx.memory(|m| m.focused().is_none());
    if mode == Some(Mode::Read) && read_only && typed && unfocused {
        if starts_burst(mem.last_key, now) {
            mem.callout = Some(("Read only. Ctrl+Shift+E to edit".to_owned(), now + HINT));
        }
        mem.last_key = Some(now);
    }
    if let Some(w) = ctx.data_mut(|d| d.remove_temp::<String>(flash_id())) {
        mem.callout = Some((w, now + words));
    }
    if let Some((text, until)) = mem.callout.clone() {
        let left = until - now;
        if left <= 0.0 {
            mem.callout = None;
        } else {
            let alpha = if animate {
                (left / FADE).min(1.0) as f32
            } else {
                1.0
            };
            callout(ui, tab, callout_right, &text, alpha, pal);
            if animate && left < FADE {
                ctx.request_repaint();
            } else {
                let wait = if animate { left - FADE } else { left };
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
            }
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, mem));
}

/// Words in the bar, right-aligned at `right`, on the bar's own fill so they
/// cover any tab text under them.
fn callout(ui: &egui::Ui, bar: Rect, right: f32, text: &str, alpha: f32, pal: &Palette) {
    let painter = ui.painter();
    let galley = painter.layout_no_wrap(
        text.to_owned(),
        egui::FontId::proportional(crate::ui_bar::TEXT),
        pal.accent.0.gamma_multiply(alpha),
    );
    let w = galley.size().x;
    // Clear of the bar's 2 pt edges, where the active tab's accent stroke
    // runs (review 07 N1).
    let back = Rect::from_min_max(
        pos2(right - w - 24.0, bar.top() + 2.0),
        pos2(right, bar.bottom() - 2.0),
    );
    painter.rect_filled(back, 0.0, pal.bar.0.gamma_multiply(alpha));
    let at = pos2(right - 12.0 - w, bar.center().y - galley.size().y / 2.0);
    painter.galley(at, galley, pal.accent.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeKind;

    /// A 600 by 300 window with the bar at the bottom or top, 32 pt tall.
    fn bar(at_bottom: bool) -> Rect {
        let y = if at_bottom { 268.0 } else { 0.0 };
        Rect::from_min_size(pos2(0.0, y), vec2(600.0, 32.0))
    }

    /// R-T3: the cell sits just left of the tab, the tab flush in the
    /// window's corner, both the bar's full height; the tab holds "Source"
    /// with its padding and lands on a 4 pt step.
    #[test]
    fn the_tab_is_flush_in_the_corner_and_the_cell_left_of_it() {
        assert_eq!(tab_width(39.3), 68.0);
        assert_eq!(tab_width(40.0), 68.0);
        assert_eq!(tab_width(40.1), 72.0);
        for at_bottom in [true, false] {
            let b = bar(at_bottom);
            let (cell, tab) = layout(b, 68.0);
            assert_eq!(tab.right(), b.right());
            assert_eq!(tab.y_range(), b.y_range());
            assert_eq!(tab.width(), 68.0);
            assert_eq!(cell.right(), tab.left());
            assert_eq!(cell.y_range(), b.y_range());
            assert_eq!(cell.width(), CELL);
        }
    }

    /// WCAG 2.2 SC 2.5.8 as an analogue, and HIG's 28 by 28 desktop default:
    /// both drawn targets hold 32 by 32 at the default bar height.
    #[test]
    fn both_targets_are_at_least_32_square() {
        let (cell, tab) = layout(bar(true), tab_width(40.0));
        for r in [cell, tab] {
            assert!(r.width() >= 32.0 && r.height() >= 32.0, "{r:?}");
        }
    }

    /// The tab and the cell split at one line; left of the cell (the window
    /// controls) and outside the bar hit nothing; the resize zone in the
    /// window's corner wins over the tab, but not when maximized.
    #[test]
    fn hits_split_tab_dots_and_window_controls() {
        for at_bottom in [true, false] {
            let b = bar(at_bottom);
            let (cell, tab) = layout(b, 68.0);
            let win = Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 300.0)));
            let y = b.center().y;
            let h = |x: f32, w| hit(cell, tab, pos2(x, y), at_bottom, w);
            assert_eq!(h(tab.center().x, win), Some(Part::Mode));
            assert_eq!(h(tab.left() + 0.5, win), Some(Part::Mode));
            assert_eq!(h(cell.right() - 0.5, win), Some(Part::Settings));
            assert_eq!(h(cell.center().x, win), Some(Part::Settings));
            assert_eq!(h(cell.left() - 0.5, win), None, "a window control");
            assert_eq!(hit(cell, tab, pos2(590.0, 150.0), at_bottom, win), None);
            // The window's corner pixel under the tab.
            let corner = pos2(599.5, if at_bottom { 299.5 } else { 0.5 });
            assert_eq!(hit(cell, tab, corner, at_bottom, win), None);
            assert_eq!(hit(cell, tab, corner, at_bottom, None), Some(Part::Mode));
        }
    }

    /// The mode name in its ink on the tab reads at 4.5:1 (WCAG 1.4.3) and
    /// the dots on the bar at 3:1 (WCAG 1.4.11), in every built-in theme.
    #[test]
    fn the_word_and_the_dots_read_in_every_builtin_theme() {
        for k in ThemeKind::ALL {
            let p = k.palette();
            let word = contrast(ink(&p), fill(&p));
            assert!(word >= 4.5, "{k:?}: the mode name at {word:.2}");
            let dots = contrast(dots_ink(&p), p.bar.0);
            assert!(dots >= 3.0, "{k:?}: the dots at {dots:.2}");
        }
    }

    /// The fold sits on the tab's document side: the top-left corner for a
    /// bottom bar, the bottom-left for a top bar.
    #[test]
    fn the_dog_ear_faces_the_document() {
        let tab = Rect::from_min_size(pos2(500.0, 268.0), vec2(68.0, 32.0));
        let (outline, ear) = dog_ear(tab, true, FOLD);
        assert!(!outline.contains(&tab.left_top()));
        assert!(outline.contains(&tab.left_bottom()));
        assert!(ear.iter().all(|p| p.y <= tab.top() + FOLD));
        let (outline, ear) = dog_ear(tab, false, FOLD);
        assert!(!outline.contains(&tab.left_bottom()));
        assert!(ear.iter().all(|p| p.y >= tab.bottom() - FOLD));
    }

    /// Round 18 N1: a hint in the slot is a sentence, so it stays at least
    /// as long as a message such as Copied, and never under 900 ms.
    #[test]
    fn words_beside_the_corner_stay_as_long_as_a_message() {
        let mut t = crate::settings::Timing::default();
        assert_eq!(words_seconds(&t), t.message_seconds);
        t.mode_flash_seconds = 5.0;
        assert_eq!(words_seconds(&t), 5.0);
        t.mode_flash_seconds = 0.0;
        t.message_seconds = 0.3;
        assert_eq!(words_seconds(&t), 0.9);
    }

    #[test]
    fn typing_bursts_split_on_a_pause() {
        assert!(starts_burst(None, 5.0));
        assert!(!starts_burst(Some(5.0), 5.4));
        assert!(starts_burst(Some(5.0), 5.0 + BURST_GAP + 0.1));
    }

    /// One headless frame of the corner in a 400 by 300 window, bar at the
    /// bottom, mode Live: the actions it pushed and the shapes it drew.
    fn run(ctx: &egui::Context, events: Vec<egui::Event>) -> (Vec<Action>, Vec<egui::Shape>) {
        run_mode(ctx, events, Some(Mode::Live))
    }

    /// As `run`, with the active tab in `mode` (`None`: no document).
    fn run_mode(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        mode: Option<Mode>,
    ) -> (Vec<Action>, Vec<egui::Shape>) {
        run_view(ctx, events, mode, false)
    }

    /// As `run_mode`, saying whether the active view takes typing.
    fn run_view(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        mode: Option<Mode>,
        read_only: bool,
    ) -> (Vec<Action>, Vec<egui::Shape>) {
        run_look(ctx, events, mode, read_only, &Default::default())
    }

    /// As `run_view`, with the corner settings `look`.
    fn run_look(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        mode: Option<Mode>,
        read_only: bool,
        look: &crate::settings::Corner,
    ) -> (Vec<Action>, Vec<egui::Shape>) {
        run_side(ctx, events, mode, read_only, look, true)
    }

    /// As `run_look`, with the bar at the bottom or the top.
    fn run_side(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        mode: Option<Mode>,
        read_only: bool,
        look: &crate::settings::Corner,
        at_bottom: bool,
    ) -> (Vec<Action>, Vec<egui::Shape>) {
        run_page(ctx, events, mode, read_only, look, at_bottom, false)
    }

    /// As `run_side`; `page` puts a focusable page (`page_id`) above the bar,
    /// as the app's editor is.
    fn run_page(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        mode: Option<Mode>,
        read_only: bool,
        look: &crate::settings::Corner,
        at_bottom: bool,
        page: bool,
    ) -> (Vec<Action>, Vec<egui::Shape>) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))),
            events,
            ..Default::default()
        };
        let pal = ThemeKind::Light.palette();
        let mut actions = Vec::new();
        let mut out = ctx.run_ui(input, |ui| {
            if page {
                let r = Rect::from_min_size(pos2(0.0, 40.0), vec2(400.0, 60.0));
                ui.interact(r, page_id(), egui::Sense::click());
            }
            let y = if at_bottom { 268.0 } else { 0.0 };
            let w = match look.click {
                CornerClick::Icons => icons_width(32.0),
                _ => 68.0,
            };
            let (cell, tab) = layout(Rect::from_min_size(pos2(0.0, y), vec2(400.0, 32.0)), w);
            show(
                ui,
                cell,
                tab,
                260.0,
                mode,
                read_only,
                at_bottom,
                None,
                false,
                look,
                &Shortcuts::default(),
                0.9,
                &pal,
                &mut actions,
            );
        });
        out.textures_delta.clear();
        (actions, out.shapes.into_iter().map(|c| c.shape).collect())
    }

    fn press(p: Pos2, button: egui::PointerButton, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: p,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    const TAB: Pos2 = pos2(370.0, 284.0);
    fn page_id() -> egui::Id {
        egui::Id::unique("page")
    }
    const DOTS: Pos2 = pos2(316.0, 284.0);

    /// A left click at `at` with the corner settings `look`: the actions of
    /// the release frame, and the shapes of the frame after.
    fn click(
        ctx: &egui::Context,
        at: Pos2,
        look: &crate::settings::Corner,
    ) -> (Vec<Action>, Vec<Shape>) {
        use egui::PointerButton::Primary;
        let live = Some(Mode::Live);
        run_look(ctx, vec![], live, false, look);
        run_look(ctx, vec![egui::Event::PointerMoved(at)], live, false, look);
        run_look(ctx, vec![press(at, Primary, true)], live, false, look);
        let (got, _) = run_look(ctx, vec![press(at, Primary, false)], live, false, look);
        let (_, shapes) = run_look(ctx, vec![], live, false, look);
        (got, shapes)
    }

    /// Where the menu drew `word`: the text above the bar (the tab draws its
    /// own mode name in the bar).
    fn menu_row(shapes: &[Shape], word: &str) -> Option<Rect> {
        shapes.iter().find_map(|s| match s {
            Shape::Text(t) if t.galley.text() == word && t.pos.y < 268.0 => {
                Some(t.visual_bounding_rect())
            }
            _ => None,
        })
    }

    /// Gate review of R-Q12: the mode menu stands as far off the bar and
    /// the window's edge as the settings popup does, with the bar at the
    /// bottom (the menu opens up) and at the top (down).
    #[test]
    fn the_mode_menu_stands_off_the_bar_and_the_edge() {
        use egui::PointerButton::Primary;
        let gap = crate::ui_bar::POPOVER_GAP;
        for at_bottom in [true, false] {
            let ctx = egui::Context::default();
            let look = crate::settings::Corner::default();
            let at = if at_bottom { TAB } else { pos2(TAB.x, 16.0) };
            let live = Some(Mode::Live);
            let run = |e| run_side(&ctx, e, live, false, &look, at_bottom);
            run(vec![]);
            run(vec![egui::Event::PointerMoved(at)]);
            run(vec![press(at, Primary, true)]);
            run(vec![press(at, Primary, false)]);
            run(vec![]);
            let menu = ctx
                .memory(|m| {
                    m.areas()
                        .visible_layer_ids()
                        .into_iter()
                        .filter(|l| l.order == egui::Order::Foreground)
                        .find_map(|l| m.area_rect(l.id))
                })
                .expect("no menu");
            assert!(
                (400.0 - menu.right() - gap).abs() < 0.5,
                "bottom {at_bottom}: {menu:?} not {gap} off the edge"
            );
            let off_bar = if at_bottom {
                268.0 - menu.bottom()
            } else {
                menu.top() - 32.0
            };
            assert!(
                (off_bar - gap).abs() < 0.5,
                "bottom {at_bottom}: {menu:?} is {off_bar} off the bar"
            );
        }
    }

    /// R-Q12 (was R-T3's cycle): a click on the tab opens the mode menu and
    /// leaves the mode alone; a click on the dots opens settings.
    #[test]
    fn a_click_on_the_tab_opens_the_menu_and_on_the_dots_opens_settings() {
        let look = crate::settings::Corner::default();
        let ctx = egui::Context::default();
        let (got, shapes) = click(&ctx, TAB, &look);
        assert_eq!(got, [], "a click on the tab changed something");
        for m in Mode::ALL {
            assert!(
                menu_row(&shapes, m.label()).is_some(),
                "no {} row after a click",
                m.label()
            );
        }
        let ctx = egui::Context::default();
        let (got, _) = click(&ctx, DOTS, &look);
        assert_eq!(got, [Action::ToggleSettings]);
    }

    /// R-Q12: `corner.click = "cycle"` restores R-T3's click: the next mode,
    /// no menu.
    #[test]
    fn corner_click_cycle_restores_the_cycle() {
        let look = crate::settings::Corner {
            click: CornerClick::Cycle,
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let (got, shapes) = click(&ctx, TAB, &look);
        assert_eq!(got, [Action::CycleMode]);
        assert!(menu_row(&shapes, "Source").is_none(), "a menu on cycle");
    }

    /// R-Q12, C14, N13: the menu lists Source, Live and Read in that order,
    /// and the one checkmark sits on the current mode's row.
    #[test]
    fn the_checked_row_is_the_current_mode() {
        use egui::PointerButton::Primary;
        for mode in Mode::ALL {
            let ctx = egui::Context::default();
            let m = Some(mode);
            let look = crate::settings::Corner::default();
            run_look(&ctx, vec![], m, false, &look);
            run_look(&ctx, vec![egui::Event::PointerMoved(TAB)], m, false, &look);
            run_look(&ctx, vec![press(TAB, Primary, true)], m, false, &look);
            run_look(&ctx, vec![press(TAB, Primary, false)], m, false, &look);
            let (_, shapes) = run_look(&ctx, vec![], m, false, &look);
            let rows: Vec<Rect> = Mode::ALL
                .iter()
                .map(|x| menu_row(&shapes, x.label()).expect("no menu row"))
                .collect();
            assert!(
                rows[0].top() < rows[1].top() && rows[1].top() < rows[2].top(),
                "rows out of order: {rows:?}"
            );
            // The tick: two 1.5 pt strokes left of a row's words.
            let ticks: Vec<f32> = shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::LineSegment { points, stroke }
                        if stroke.width == 1.5 && points[0].y < 268.0 =>
                    {
                        Some((points[0].y + points[1].y) / 2.0)
                    }
                    _ => None,
                })
                .collect();
            assert!(!ticks.is_empty(), "{mode:?}: no checkmark");
            let row = rows[Mode::ALL.iter().position(|x| *x == mode).unwrap()];
            for y in ticks {
                assert!(
                    (y - row.center().y).abs() < 8.0,
                    "{mode:?}: a tick at {y}, the row at {row:?}"
                );
            }
        }
    }

    /// While the button is held on the tab, the tab draws its pressed tone.
    #[test]
    fn a_held_press_shows_on_the_tab() {
        let ctx = egui::Context::default();
        let pal = ThemeKind::Light.palette();
        let look = crate::settings::Corner::default();
        run(&ctx, vec![]);
        run(&ctx, vec![egui::Event::PointerMoved(TAB)]);
        run(&ctx, vec![press(TAB, egui::PointerButton::Primary, true)]);
        let (_, shapes) = run(&ctx, vec![]);
        let down = fill(&pal).lerp_to_gamma(Color32::BLACK, look.press_darken);
        assert!(
            shapes
                .iter()
                .any(|s| matches!(s, Shape::Path(p) if p.fill == down)),
            "no pressed tab"
        );
    }

    /// Review 07 S6: the real menu, not just `wants_menu`. A right-click on
    /// the tab opens it, it stays while the pointer moves onto it, and
    /// picking a mode there sets it.
    #[test]
    fn the_mode_menu_stays_under_the_pointer_and_picks() {
        use egui::PointerButton::{Primary, Secondary};
        let ctx = egui::Context::default();
        let read = |shapes: &[Shape]| {
            shapes.iter().find_map(|s| match s {
                Shape::Text(t) if t.galley.text() == "Read" => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
        };
        run(&ctx, vec![]);
        run(&ctx, vec![egui::Event::PointerMoved(TAB)]);
        run(&ctx, vec![press(TAB, Secondary, true)]);
        run(&ctx, vec![press(TAB, Secondary, false)]);
        let (_, shapes) = run(&ctx, vec![]);
        let at = read(&shapes).expect("no menu after a right-click");
        // Off the tab and onto the menu: it stays.
        run(&ctx, vec![egui::Event::PointerMoved(at)]);
        let (_, shapes) = run(&ctx, vec![]);
        assert!(
            read(&shapes).is_some(),
            "the menu closed when the pointer reached it"
        );
        run(&ctx, vec![press(at, Primary, true)]);
        let (picked, _) = run(&ctx, vec![press(at, Primary, false)]);
        assert_eq!(picked, [Action::SetMode(Mode::Read)]);
    }

    /// Tab reaches the dots, then the tab; Space opens settings, Enter on
    /// the tab opens the mode menu (R-Q12), or cycles with
    /// `corner.click = "cycle"` (R-T3).
    #[test]
    fn tab_reaches_each_control_and_enter_activates_it() {
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        for click in [CornerClick::Menu, CornerClick::Cycle] {
            let look = crate::settings::Corner {
                click,
                ..Default::default()
            };
            let live = Some(Mode::Live);
            let run = |ctx: &egui::Context, e| run_look(ctx, e, live, false, &look);
            let ctx = egui::Context::default();
            assert!(run(&ctx, vec![]).0.is_empty());
            assert!(run(&ctx, vec![key(egui::Key::Tab)]).0.is_empty());
            assert_eq!(
                run(&ctx, vec![key(egui::Key::Space)]).0,
                [Action::ToggleSettings]
            );
            assert!(run(&ctx, vec![key(egui::Key::Tab)]).0.is_empty());
            let (got, _) = run(&ctx, vec![key(egui::Key::Enter)]);
            let (_, shapes) = run(&ctx, vec![]);
            if click == CornerClick::Cycle {
                assert_eq!(got, [Action::CycleMode]);
            } else {
                assert_eq!(got, [], "Enter changed the mode");
                assert!(menu_row(&shapes, "Source").is_some(), "no menu on Enter");
            }
        }
    }

    fn key_with(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    /// The tab the headless frames draw.
    fn the_tab() -> Rect {
        layout(
            Rect::from_min_size(pos2(0.0, 268.0), vec2(400.0, 32.0)),
            68.0,
        )
        .1
    }

    /// Review of R-T3, fix 2: with the tab focused, Alt+Down, Shift+F10 or
    /// the Menu key opens the mode menu, as a right-click does.
    #[test]
    fn the_mode_menu_opens_from_the_keyboard() {
        use egui::{Key, Modifiers};
        for (key, m) in [
            (Key::ArrowDown, Modifiers::ALT),
            (Key::F10, Modifiers::SHIFT),
            (Key::Menu, Modifiers::NONE),
            (Key::Enter, Modifiers::NONE),
            (Key::Space, Modifiers::NONE),
        ] {
            let ctx = egui::Context::default();
            run(&ctx, vec![]);
            run(&ctx, vec![key_with(Key::Tab, Modifiers::NONE)]);
            run(&ctx, vec![key_with(Key::Tab, Modifiers::NONE)]);
            run(&ctx, vec![key_with(key, m)]);
            let (_, shapes) = run(&ctx, vec![]);
            let menu = shapes
                .iter()
                .any(|s| matches!(s, Shape::Text(t) if t.galley.text() == "Read"));
            assert!(menu, "no mode menu after {m:?} {key:?}");
        }
    }

    /// R-Q12: opened from the keyboard, the menu takes the focus on the
    /// current mode's row; the arrows move, Enter picks, and Esc closes it
    /// and gives the focus back to the tab.
    #[test]
    fn the_mode_menu_takes_arrows_enter_and_esc() {
        use egui::{Key, Modifiers};
        let none = Modifiers::NONE;
        let open = |ctx: &egui::Context| {
            run(ctx, vec![]);
            run(ctx, vec![key_with(Key::Tab, none)]);
            run(ctx, vec![key_with(Key::Tab, none)]);
            run(ctx, vec![key_with(Key::Enter, none)]);
            run(ctx, vec![]);
        };
        let ctx = egui::Context::default();
        open(&ctx);
        run(&ctx, vec![key_with(Key::ArrowDown, none)]);
        run(&ctx, vec![]);
        let (got, _) = run(&ctx, vec![key_with(Key::Enter, none)]);
        assert_eq!(got, [Action::SetMode(Mode::Read)], "Down, Enter from Live");

        let ctx = egui::Context::default();
        open(&ctx);
        run(&ctx, vec![key_with(Key::Escape, none)]);
        let (_, shapes) = run(&ctx, vec![]);
        assert!(
            menu_row(&shapes, "Source").is_none(),
            "Esc left the menu open"
        );
        let ring = shapes.iter().any(|s| {
            matches!(s, Shape::Rect(r) if r.stroke.width > 0.0 && r.rect == the_tab().shrink(3.0))
        });
        assert!(ring, "the focus did not come back to the tab");
    }

    /// Final review F2: opened by a click, no row has the focus; Up enters
    /// the menu at its last row and Down at its first.
    #[test]
    fn a_clicked_mode_menu_takes_up_and_down() {
        use egui::{Key, Modifiers};
        let none = Modifiers::NONE;
        let look = crate::settings::Corner::default();
        for (key, want) in [(Key::ArrowUp, Mode::Read), (Key::ArrowDown, Mode::Source)] {
            let ctx = egui::Context::default();
            let live = Some(Mode::Live);
            let run = |events| run_page(&ctx, events, live, false, &look, true, true);
            run(vec![]);
            // In the app the page's editor keeps the focus through the click.
            ctx.memory_mut(|m| m.request_focus(page_id()));
            run(vec![egui::Event::PointerMoved(TAB)]);
            run(vec![press(TAB, egui::PointerButton::Primary, true)]);
            run(vec![press(TAB, egui::PointerButton::Primary, false)]);
            ctx.memory_mut(|m| m.request_focus(page_id()));
            run(vec![]);
            run(vec![key_with(key, none)]);
            run(vec![]);
            let (got, _) = run(vec![key_with(Key::Enter, none)]);
            assert_eq!(got, [Action::SetMode(want)], "{key:?}, Enter");
        }
    }

    /// Review of R-T3, fix 1: the focus ring is the tab inset 3 pt, drawn
    /// before the flap so the fold stays on top.
    #[test]
    fn the_focus_ring_sits_inside_the_tab_under_the_flap() {
        use egui::{Key, Modifiers};
        let ctx = egui::Context::default();
        let pal = ThemeKind::Light.palette();
        run(&ctx, vec![]);
        run(&ctx, vec![key_with(Key::Tab, Modifiers::NONE)]);
        let (_, shapes) = run(&ctx, vec![key_with(Key::Tab, Modifiers::NONE)]);
        let ring = shapes
            .iter()
            .position(|s| matches!(s, Shape::Rect(r) if r.stroke.width > 0.0 && r.rect == the_tab().shrink(3.0)))
            .expect("no ring at the tab inset 3 pt");
        let ear = shapes
            .iter()
            .position(|s| matches!(s, Shape::Path(p) if p.fill == flap(&pal)))
            .expect("no flap");
        assert!(ring < ear, "the ring is drawn over the flap");
    }

    /// Review of R-T3, fix 3: with no document there is no mode to name, so
    /// no accent tab and no flap are painted.
    #[test]
    fn no_document_draws_no_accent_tab() {
        let ctx = egui::Context::default();
        let pal = ThemeKind::Light.palette();
        run_mode(&ctx, vec![], None);
        let (_, shapes) = run_mode(&ctx, vec![], None);
        assert!(
            !shapes.iter().any(
                |s| matches!(s, Shape::Path(p) if p.fill == fill(&pal) || p.fill == flap(&pal))
            ),
            "an accent tab with no document"
        );
    }

    /// Review of R-T3, fix 7: the fold is 10/32 of the bar's height, whole
    /// points, and the dog-ear uses it.
    #[test]
    fn the_fold_scales_with_the_bar() {
        assert_eq!(fold(32.0), 10.0);
        assert_eq!(fold(24.0), 8.0);
        assert_eq!(fold(64.0), 20.0);
        let tab = Rect::from_min_size(pos2(500.0, 276.0), vec2(68.0, 24.0));
        let (_, ear) = dog_ear(tab, true, fold(24.0));
        assert!(
            ear.contains(&pos2(tab.left() + 8.0, tab.top() + 8.0)),
            "{ear:?}"
        );
    }

    /// Review 6 A6: every tooltip with a shortcut reads "Name (Shortcut)".
    #[test]
    fn tooltips_name_then_shortcut_in_parentheses() {
        assert_eq!(crate::text_menu::tip("Undo"), "Undo (Ctrl+Z)");
        assert_eq!(crate::style::tip("Settings", "Ctrl+,"), "Settings (Ctrl+,)");
        assert_eq!(crate::style::tip("Format the text", ""), "Format the text");
    }

    /// R-Q12: with the menu the tooltip states what the tab is and the
    /// cycling chord, without commanding; with `corner.click = "cycle"` it
    /// names the next mode and the menu (review of R-T3, fix 6).
    #[test]
    fn the_tooltip_names_the_next_mode() {
        let chord = "Ctrl+Shift+E";
        assert_eq!(
            tip(Mode::Live, CornerClick::Menu, chord),
            "View mode (Ctrl+Shift+E)"
        );
        assert_eq!(tip(Mode::Live, CornerClick::Menu, ""), "View mode");
        assert_eq!(
            tip(Mode::Live, CornerClick::Cycle, chord),
            "Switch to Read (Ctrl+Shift+E). Right-click for all modes"
        );
        assert_eq!(
            tip(Mode::Read, CornerClick::Cycle, chord),
            "Switch to Source (Ctrl+Shift+E). Right-click for all modes"
        );
    }

    fn icons() -> crate::settings::Corner {
        crate::settings::Corner {
            click: CornerClick::Icons,
            ..Default::default()
        }
    }

    /// The icon tab the headless frames draw, bar at the bottom or the top.
    fn icons_tab(at_bottom: bool) -> Rect {
        let y = if at_bottom { 268.0 } else { 0.0 };
        let bar = Rect::from_min_size(pos2(0.0, y), vec2(400.0, 32.0));
        layout(bar, icons_width(32.0)).1
    }

    /// R-M7: Source, Live and Read from the left, each at least 24 pt wide
    /// and the bar's height tall, the first taking the fold's strip too; a
    /// point picks the segment under it with the bar at either edge and at
    /// any bar height.
    #[test]
    fn icon_segments_hit_their_modes() {
        for h in [24.0, 32.0, 48.0] {
            for at_bottom in [true, false] {
                let y = if at_bottom { 300.0 - h } else { 0.0 };
                let b = Rect::from_min_size(pos2(0.0, y), vec2(600.0, h));
                let (_, tab) = layout(b, icons_width(h));
                let segs = segments(tab);
                assert_eq!(segs[0].left(), tab.left());
                assert_eq!(segs[2].right(), tab.right());
                for (r, m) in segs.iter().zip(Mode::ALL) {
                    assert!(r.width() >= 24.0 && r.height() == h, "{h}: {r:?}");
                    assert_eq!(segment_at(tab, r.center()), Some(m), "{h} {at_bottom}");
                    let edge = pos2(r.right() - 0.5, r.center().y);
                    assert_eq!(segment_at(tab, edge), Some(m), "{h} {at_bottom}");
                }
                let mid = b.center().y;
                let strip = pos2(tab.left() + 1.0, mid);
                assert_eq!(segment_at(tab, strip), Some(Mode::Source), "the fold");
                assert_eq!(segment_at(tab, pos2(tab.left() - 1.0, mid)), None);
                assert_eq!(segment_at(tab, pos2(tab.center().x, 150.0)), None);
            }
        }
    }

    /// R-M7: with `corner.click = "icons"` one click on a segment sets
    /// that mode, with the bar at the bottom and the top, and opens no menu.
    #[test]
    fn a_click_on_an_icon_segment_sets_that_mode() {
        use egui::PointerButton::Primary;
        let look = icons();
        for at_bottom in [true, false] {
            for (r, m) in segments(icons_tab(at_bottom)).into_iter().zip(Mode::ALL) {
                let ctx = egui::Context::default();
                let at = r.center();
                let run = |e| run_side(&ctx, e, Some(Mode::Live), false, &look, at_bottom);
                run(vec![]);
                run(vec![egui::Event::PointerMoved(at)]);
                run(vec![press(at, Primary, true)]);
                let (got, _) = run(vec![press(at, Primary, false)]);
                let (_, shapes) = run(vec![]);
                assert_eq!(got, [Action::SetMode(m)], "bottom {at_bottom}");
                let menu = shapes
                    .iter()
                    .any(|s| matches!(s, Shape::Text(t) if t.galley.text() == "Source"));
                assert!(!menu, "a menu opened");
            }
        }
    }

    /// R-M7, R-O1 rule 7: the current mode's segment differs by more than
    /// colour: it alone holds a plate, a filled shape big enough to hold
    /// its icon.
    #[test]
    fn the_selected_segment_differs_by_more_than_colour() {
        let pal = ThemeKind::Light.palette();
        let look = icons();
        for (i, mode) in Mode::ALL.into_iter().enumerate() {
            let ctx = egui::Context::default();
            run_look(&ctx, vec![], Some(mode), false, &look);
            let (_, shapes) = run_look(&ctx, vec![], Some(mode), false, &look);
            let plates: Vec<Rect> = shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Rect(r) if r.fill == ink(&pal) => Some(r.rect),
                    _ => None,
                })
                .collect();
            assert_eq!(plates.len(), 1, "{mode:?}: plates {plates:?}");
            // Review of R-M7, fix 1: one plate size on every segment, 4 pt
            // inside the part clear of the fold, big enough for the icon.
            assert_eq!(plates[0], clears()[i].shrink(4.0), "{mode:?}");
            assert!(plates[0].width() >= 16.0, "{plates:?}");
        }
    }

    /// The parts of the bottom bar's icon segments clear of the fold.
    fn clears() -> [Rect; 3] {
        segments(icons_tab(true)).map(|r| r.with_min_x(r.right() - 32.0))
    }

    /// Review of R-M7, fix 2: with the keyboard on a segment, the tab
    /// reports it to assistive tech as a radio button named for its view,
    /// checked when it is the current mode.
    #[cfg(debug_assertions)] // reads widget info, which egui keeps only with debug assertions
    #[test]
    fn the_keyboard_segment_is_reported_as_a_radio_button() {
        use egui::Key::{ArrowRight, Tab};
        let none = egui::Modifiers::NONE;
        let look = icons();
        let ctx = egui::Context::default();
        // Keeps each widget's role and label (debug builds only).
        ctx.global_style_mut(|st| st.debug.show_interactive_widgets = true);
        let run = |e| run_look(&ctx, e, Some(Mode::Live), false, &look);
        run(vec![]);
        run(vec![key_with(Tab, none)]);
        run(vec![key_with(Tab, none)]);
        run(vec![]);
        let info = |ctx: &egui::Context| {
            ctx.viewport(|v| {
                let w = &v.prev_pass.widgets;
                (w.layers())
                    .flat_map(|(_, rs)| rs.iter())
                    .filter_map(|r| w.info(r.id).cloned())
                    .find(|i| i.role == egui::Role::RadioButton)
            })
        };
        let live = info(&ctx).expect("no radio button on the Live segment");
        assert_eq!(live.label.as_deref(), Some("Live view"));
        assert_eq!(live.selected, Some(true));
        run(vec![key_with(ArrowRight, none)]);
        run(vec![]);
        let read = info(&ctx).expect("no radio button on the Read segment");
        assert_eq!(read.label.as_deref(), Some("Read view"));
        assert_eq!(read.selected, Some(false));
    }

    /// R-M7: Tab reaches the segments as one stop, on the current mode; the
    /// arrows move between them with the ring, and Enter or Space picks.
    #[test]
    fn arrows_move_between_icon_segments_and_enter_picks() {
        use egui::Key::{ArrowLeft, ArrowRight, Enter, Space, Tab};
        let none = egui::Modifiers::NONE;
        let look = icons();
        for (moves, pick, want) in [
            (vec![], Enter, Mode::Live),
            (vec![ArrowRight], Enter, Mode::Read),
            (vec![ArrowLeft], Space, Mode::Source),
            (vec![ArrowRight, ArrowRight], Enter, Mode::Read),
            (vec![ArrowLeft, ArrowLeft, ArrowRight], Enter, Mode::Live),
        ] {
            let ctx = egui::Context::default();
            let run = |e| run_look(&ctx, e, Some(Mode::Live), false, &look);
            run(vec![]);
            run(vec![key_with(Tab, none)]);
            run(vec![key_with(Tab, none)]);
            // A frame with the focus on the tab, as the app repaints after Tab.
            run(vec![]);
            for k in &moves {
                run(vec![key_with(*k, none)]);
            }
            let (_, shapes) = run(vec![]);
            let at = Mode::ALL.iter().position(|m| *m == want).unwrap();
            let ring = shapes.iter().any(|s| {
                matches!(s, Shape::Rect(r) if r.stroke.width > 0.0 && r.rect == clears()[at].shrink(2.0))
            });
            assert!(ring, "{moves:?}: no ring on {want:?}");
            let (got, _) = run(vec![key_with(pick, none)]);
            assert_eq!(got, [Action::SetMode(want)], "{moves:?} then {pick:?}");
        }
    }

    /// R-M7, R-O1 rule 14: the icons and the plate read in every built-in
    /// theme: the page colour on the tab and the tab's fill on the plate,
    /// at least 3:1 (WCAG 1.4.11, graphics).
    #[test]
    fn the_icons_read_in_every_builtin_theme() {
        for k in ThemeKind::ALL {
            let p = k.palette();
            let c = contrast(ink(&p), fill(&p));
            assert!(c >= 3.0, "{k:?}: icons at {c:.2}");
        }
    }

    /// R-F17, drive C1: typing with nothing focused says "Read only" only
    /// when the Read view really takes no typing; editable Read stays quiet.
    #[test]
    fn the_read_only_hint_is_for_read_only_views() {
        let said = |read_only| {
            let ctx = egui::Context::default();
            run_view(&ctx, vec![], Some(Mode::Read), read_only);
            let typed = vec![egui::Event::Text("x".into())];
            run_view(&ctx, typed, Some(Mode::Read), read_only);
            let (_, shapes) = run_view(&ctx, vec![], Some(Mode::Read), read_only);
            shapes.iter().any(|s| match s {
                egui::Shape::Text(t) => t.galley.text().starts_with("Read only"),
                _ => false,
            })
        };
        assert!(said(true), "no hint for a read-only view");
        assert!(!said(false), "the hint showed for editable Read");
    }

    /// Review 07 N1: the callout's backing leaves the bar's 2 pt edges alone,
    /// so the active tab's accent stroke stays visible under it.
    #[test]
    fn the_callout_leaves_the_tab_stroke_visible() {
        let ctx = egui::Context::default();
        let pal = ThemeKind::Light.palette();
        let bar = Rect::from_min_size(pos2(0.0, 268.0), vec2(400.0, 32.0));
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| callout(ui, bar, 360.0, "Live", 1.0, &pal));
        out.textures_delta.clear();
        let fills: Vec<Rect> = (out.shapes.iter())
            .filter_map(|c| match &c.shape {
                egui::Shape::Rect(r) => Some(r.rect),
                _ => None,
            })
            .collect();
        assert!(!fills.is_empty(), "no backing drawn");
        for f in fills {
            assert!(
                f.top() >= bar.top() + 2.0 && f.bottom() <= bar.bottom() - 2.0,
                "{f:?}"
            );
        }
    }
}
