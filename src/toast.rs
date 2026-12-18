//! A brief one-line message ("Copied", "Couldn't save notes.md: ...").

use crate::theme::Palette;
use eframe::egui::{self, Align2, Area, Id, Margin, Order, Pos2, RichText, Stroke};

/// The place a failure can name; drawn as a link that opens it (review 6 A8).
pub const ALL_SETTINGS: &str = "\"All settings\"";

/// What a click on the toast did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    None,
    /// A failure was taken down.
    Dismissed,
    /// The "All settings" link: the failure goes and All settings opens.
    AllSettings,
}

/// How long a plain message stays up, in seconds.
const SHOW_FOR: f64 = 1.6;

#[derive(Debug)]
pub struct Toast {
    /// Text, when it goes, and whether it reports a failure.
    msg: Option<(String, f64, bool)>,
    /// Seconds a plain message stays up (`timing.message_seconds`).
    pub show_for: f64,
    /// Seconds a failure stays up; 0 is until dismissed (`timing.error_seconds`,
    /// R-O1 rule 11).
    pub error_for: f64,
}

impl Default for Toast {
    fn default() -> Self {
        Toast {
            msg: None,
            show_for: SHOW_FOR,
            error_for: 0.0,
        }
    }
}

/// Where a toast whose top-right corner is `anchor` goes so it does not cover
/// `avoid` (the settings popup): just left of it, at the same height.
pub fn clear_of(anchor: Pos2, avoid: Option<egui::Rect>) -> Pos2 {
    // A toast is about 30 pt tall; check the band it would cover.
    match avoid {
        Some(r)
            if r.x_range().contains(anchor.x)
                && r.top() < anchor.y + 36.0
                && r.bottom() > anchor.y =>
        {
            Pos2::new(r.left() - 8.0, anchor.y)
        }
        _ => anchor,
    }
}

impl Toast {
    /// Whether a message is up.
    #[cfg(test)]
    pub fn is_showing(&self) -> bool {
        self.msg.is_some()
    }

    /// Whether a message is up at `now` (seconds).
    #[cfg(test)]
    fn showing_at(&self, now: f64) -> bool {
        self.msg.as_ref().is_some_and(|(_, until, _)| now < *until)
    }

    /// The message up, if any.
    #[cfg(test)]
    pub fn text(&self) -> Option<&str> {
        self.msg.as_ref().map(|(t, _, _)| t.as_str())
    }

    /// Whether a failure is up, for Escape to take down (drive AE-11).
    pub fn has_error(&self) -> bool {
        matches!(self.msg, Some((_, _, true)))
    }

    /// Takes down a failure (Escape, a click, its close control). Returns
    /// whether one was up.
    pub fn dismiss_error(&mut self) -> bool {
        let up = matches!(self.msg, Some((_, _, true)));
        if up {
            self.msg = None;
        }
        up
    }

    /// The action that failed has now succeeded: its failure goes.
    pub fn clear_error(&mut self) {
        self.dismiss_error();
    }

    /// Takes down the failure up only when it ends with `end`.
    pub fn clear_error_saying(&mut self, end: &str) {
        if matches!(&self.msg, Some((t, _, true)) if t.ends_with(end)) {
            self.msg = None;
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, msg: impl Into<String>) {
        self.put(ctx, msg.into(), false);
    }

    /// A failure: stays longer and carries the danger mark.
    pub fn error(&mut self, ctx: &egui::Context, msg: impl Into<String>) {
        self.put(ctx, msg.into(), true);
    }

    fn put(&mut self, ctx: &egui::Context, msg: String, error: bool) {
        let secs = match error {
            true if self.error_for <= 0.0 => f64::INFINITY,
            true => self.error_for,
            false => self.show_for,
        };
        let until = ctx.input(|i| i.time) + secs;
        self.msg = Some((msg, until, error));
        ctx.request_repaint();
    }

    /// Draws the message with its top-right corner at `anchor`. Returns
    /// what a click on it did.
    pub fn draw(&mut self, ctx: &egui::Context, anchor: Pos2, pal: &Palette) -> Hit {
        let now = ctx.input(|i| i.time);
        let Some((msg, until, error)) = &self.msg else {
            return Hit::None;
        };
        if now >= *until {
            self.msg = None;
            return Hit::None;
        }
        if until.is_finite() {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(until - now));
        }
        let error = *error;
        let mut dismissed = false;
        let mut opened = false;
        // Where the "All settings" link was drawn, if it was.
        let mut link: Option<egui::Rect> = None;
        // A failure takes clicks so it can be dismissed; it never takes focus.
        Area::new(Id::unique("toast"))
            .order(Order::Tooltip)
            .pivot(Align2::RIGHT_TOP)
            .fixed_pos(anchor)
            .interactable(error)
            .show(ctx, |ui| {
                let frame = crate::style::panel_frame(ui.style(), crate::style::Touch::None)
                    .inner_margin(Margin::symmetric(
                        crate::style::S3 as i8,
                        crate::style::S2 as i8,
                    ))
                    .show(ui, |ui| {
                        // Wraps rather than run off screen or over the popup (R-O1 rule 9).
                        ui.set_max_width((anchor.x - 28.0).clamp(120.0, 420.0));
                        ui.horizontal_top(|ui| {
                            if error {
                                // A leading mark, not a side stripe on a rounded box.
                                let (r, _) = ui.allocate_exact_size(
                                    egui::vec2(8.0, 14.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().circle_filled(r.center(), 4.0, pal.danger.0);
                            }
                            let text = RichText::new(msg).size(13.0).color(pal.ink.0);
                            if error {
                                // Room for the close mark after the text.
                                let w = ui.available_width() - 16.0 - ui.spacing().item_spacing.x;
                                ui.scope(|ui| {
                                    ui.set_max_width(w.max(40.0));
                                    match msg.split_once(ALL_SETTINGS) {
                                        Some((before, after)) => {
                                            link = Some(linked(ui, before, after, pal));
                                        }
                                        None => {
                                            ui.add(egui::Label::new(text).wrap());
                                        }
                                    }
                                });
                            } else {
                                ui.add(egui::Label::new(text).wrap());
                            }
                            if error {
                                let (r, x) = ui.allocate_exact_size(
                                    egui::vec2(16.0, 16.0),
                                    // No Tab stop: Escape dismisses (drive V7).
                                    egui::Sense::CLICK,
                                );
                                let c = if x.hovered() { pal.ink.0 } else { pal.muted.0 };
                                let g = r.shrink(4.5);
                                let s = Stroke::new(1.2, c);
                                ui.painter()
                                    .line_segment([g.left_top(), g.right_bottom()], s);
                                ui.painter()
                                    .line_segment([g.right_top(), g.left_bottom()], s);
                                let x = x.on_hover_text("Dismiss (Esc)");
                                x.widget_info(|| {
                                    egui::WidgetInfo::labeled(egui::Role::Button, true, "Dismiss")
                                });
                                dismissed |= x.clicked();
                            }
                        });
                    });
                // The frame takes the click over its text; one on the link opens it.
                let click = frame.response.interact(egui::Sense::CLICK);
                let on_link = |p: Pos2| link.is_some_and(|r| r.contains(p));
                if error && click.clicked() {
                    match click.interact_pointer_pos().is_some_and(on_link) {
                        true => opened = true,
                        false => dismissed = true,
                    }
                }
            });
        if dismissed || opened {
            self.msg = None;
        }
        match (opened, dismissed) {
            (true, _) => Hit::AllSettings,
            (false, true) => Hit::Dismissed,
            _ => Hit::None,
        }
    }
}

/// `before`, "All settings" in its quotes (R-M1) as a link in the accent,
/// then `after`, as one line of text. The toast's frame takes the click
/// and checks it against the link's rect, returned here; nothing takes the
/// focus (R-O1 rule 11).
fn linked(ui: &mut egui::Ui, before: &str, after: &str, pal: &Palette) -> egui::Rect {
    let words = |t: &str| RichText::new(t).size(13.0).color(pal.ink.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add(egui::Label::new(words(&format!("{before}\""))).wrap());
        let name = RichText::new("All settings").size(13.0).color(pal.accent.0);
        let l = ui.add(egui::Label::new(name));
        if l.contains_pointer() {
            let r = l.rect;
            let s = Stroke::new(1.0, pal.accent.0);
            ui.painter().hline(r.x_range(), r.bottom() - 1.0, s);
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        l.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "All settings"));
        ui.add(egui::Label::new(words(&format!("\"{after}"))).wrap());
        l.rect
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    /// R-O1 rule 11: a failure stays until dismissed (error_seconds 0), a
    /// newer message replaces it, a success of the same action clears it; a
    /// plain message is timed.
    #[test]
    fn errors_stay_until_dismissed() {
        let ctx = egui::Context::default();
        let mut t = Toast::default();
        t.error(&ctx, "Couldn't save a.md");
        assert!(t.showing_at(1e6), "an error went by itself");
        assert!(t.dismiss_error());
        assert!(!t.showing_at(0.0));
        t.error(&ctx, "Couldn't save a.md");
        t.clear_error();
        assert!(!t.showing_at(0.0), "a success did not clear it");
        t.error(&ctx, "x");
        t.show(&ctx, "Theme set to Dark");
        assert!(!t.dismiss_error(), "a newer message did not replace it");
        assert!(!t.showing_at(t.show_for + 0.01), "a plain message stayed");
        // A set time still applies.
        t.error_for = 5.0;
        t.error(&ctx, "x");
        assert!(t.showing_at(4.9) && !t.showing_at(5.1));
    }

    /// Drive V7: a failure takes clicks but never the focus, so Tab inside a
    /// modal (setup) never stops on the toast's close mark.
    #[test]
    fn a_failure_is_no_tab_stop() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let pal = crate::theme::builtin("Light");
        let mut t = Toast::default();
        t.error(&ctx, "1 setting could not be used.");
        for _ in 0..4 {
            let input = egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Tab,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                t.draw(ui.ctx(), Pos2::new(400.0, 40.0), &pal);
            });
            full.textures_delta.clear();
            let f = ctx.memory(|m| m.focused());
            assert_eq!(f, None, "Tab stopped on the toast");
        }
    }

    /// Review 09 S10: a toast never sits on the settings popup.
    #[test]
    fn a_toast_moves_left_of_the_popup() {
        let a = Pos2::new(960.0, 40.0);
        assert_eq!(clear_of(a, None), a);
        let popup = egui::Rect::from_min_max(Pos2::new(650.0, 6.0), Pos2::new(975.0, 680.0));
        assert_eq!(clear_of(a, Some(popup)), Pos2::new(642.0, 40.0));
        // A popup elsewhere (top bar, far below) leaves it alone.
        let low = egui::Rect::from_min_max(Pos2::new(650.0, 300.0), Pos2::new(975.0, 680.0));
        assert_eq!(clear_of(a, Some(low)), a);
    }

    /// R-O1 rules 9 and 11: a long failure at 200% (490 points wide) wraps and
    /// stays whole on screen, its close mark included, wherever it is anchored.
    #[test]
    fn a_long_failure_fits_at_200_percent() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let pal = crate::theme::builtin("Light");
        let screen = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(490.0, 360.0));
        let msg = "Restored. The recovery copies are kept: new ones could not be written";
        for anchor in [Pos2::new(476.0, 40.0), Pos2::new(154.0, 40.0)] {
            let mut t = Toast::default();
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                let mut full = ctx.run_ui(input, |ui| {
                    if !t.is_showing() {
                        t.error(ui.ctx(), msg);
                    }
                    t.draw(ui.ctx(), anchor, &pal);
                });
                full.textures_delta.clear();
            }
            let r = ctx.memory(|m| m.area_rect(Id::unique("toast"))).unwrap();
            assert!(screen.contains_rect(r), "{r:?} off screen at {anchor:?}");
            assert!(
                r.right() <= anchor.x + 0.5,
                "{r:?} past its anchor {anchor:?}"
            );
        }
        // A short failure stays short.
        let mut t = Toast::default();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                if !t.is_showing() {
                    t.error(ui.ctx(), "Couldn't save a.md");
                }
                t.draw(ui.ctx(), Pos2::new(476.0, 40.0), &pal);
            });
            full.textures_delta.clear();
        }
        let r = ctx.memory(|m| m.area_rect(Id::unique("toast"))).unwrap();
        assert!(r.width() < 200.0, "{r:?}");
    }

    /// R-T2: a toast floats, so it takes the panel radius on all four corners.
    #[test]
    fn a_toast_rounds_at_the_panel_radius() {
        let pal = crate::theme::builtin("Light");
        let ctx = crate::style::tests::still_ctx(&pal);
        let mut t = Toast::default();
        let mut shapes = Vec::new();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(800.0, 600.0),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                if !t.is_showing() {
                    t.show(ui.ctx(), "Saved");
                }
                t.draw(ui.ctx(), Pos2::new(780.0, 40.0), &pal);
            });
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        let frame = crate::style::tests::rects(&shapes)
            .into_iter()
            .find(|r| r.fill == pal.bar.0)
            .expect("no toast");
        assert_eq!(frame.corner_radius, crate::style::PANEL.into());
    }
}
