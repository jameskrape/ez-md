//! Middle-click autoscroll (R-M5): a middle press on the page drops an
//! anchor; the pointer's distance above or below it sets the scroll speed.
//! A second middle click, any other click, a key or Escape ends it; a press
//! held and dragged ends on release.

use eframe::egui::{self, Id, Pos2, Rect};

/// Points around the anchor where nothing scrolls.
pub const DEAD: f32 = 10.0;
/// Scroll speed per point of distance past the dead zone, in points a second.
const GAIN: f32 = 8.0;
/// The fastest scroll, in points a second.
const MAX: f32 = 8000.0;

/// How far to scroll this frame (down is positive) for a pointer `dy` points
/// below the anchor, over a frame of `dt` seconds: none inside the dead zone,
/// then a speed that grows with the distance, so it reads the same at any
/// frame rate.
pub fn step(dy: f32, dt: f32) -> f32 {
    let past = dy.abs() - DEAD;
    if past <= 0.0 {
        return 0.0;
    }
    (past * GAIN).min(MAX) * dy.signum() * dt.clamp(0.0, 0.1)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub anchor: Pos2,
    /// The middle button is still down from the press that started it.
    held: bool,
    /// The pointer left the dead zone while held: releasing then ends it.
    dragged: bool,
}

fn id(doc: u64) -> Id {
    Id::unique(("autoscroll", doc))
}

pub fn get(ctx: &egui::Context, doc: u64) -> Option<State> {
    ctx.data(|d| d.get_temp::<State>(id(doc)))
}

/// The scroll this frame for tab `doc`, if autoscroll is on.
pub fn delta(ctx: &egui::Context, doc: u64) -> Option<f32> {
    let s = get(ctx, doc)?;
    let p = ctx.input(|i| i.pointer.latest_pos())?;
    ctx.request_repaint();
    Some(step(p.y - s.anchor.y, ctx.input(|i| i.stable_dt)))
}

/// Starts, keeps or ends autoscroll for tab `doc` from this frame's input.
/// `area` is the page; `blocked` is true when the press is on a link.
pub fn update(ctx: &egui::Context, doc: u64, area: Rect, enabled: bool, blocked: bool) {
    let key = id(doc);
    let cur = get(ctx, doc);
    let (middle_press, middle_release, other_press, key_down, pos) = ctx.input(|i| {
        let p = &i.pointer;
        (
            p.button_pressed(egui::PointerButton::Middle),
            p.button_released(egui::PointerButton::Middle),
            p.primary_pressed() || p.secondary_pressed(),
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::Key { pressed: true, .. })),
            p.interact_pos(),
        )
    });
    let next = match cur {
        None => {
            let start =
                enabled && middle_press && !blocked && pos.is_some_and(|p| area.contains(p));
            start.then(|| State {
                anchor: pos.unwrap_or_default(),
                held: true,
                dragged: false,
            })
        }
        Some(_) if middle_press || other_press || key_down || !enabled => None,
        Some(mut s) => {
            if s.held {
                if pos.is_some_and(|p| (p.y - s.anchor.y).abs() > DEAD) {
                    s.dragged = true;
                }
                if middle_release {
                    s.held = false;
                    if s.dragged {
                        ctx.data_mut(|d| d.remove::<State>(key));
                        return;
                    }
                }
            }
            Some(s)
        }
    };
    if next.is_some() {
        ctx.set_cursor_icon(egui::CursorIcon::AllScroll);
    }
    ctx.data_mut(|d| match next {
        Some(s) => {
            d.insert_temp(key, s);
        }
        None => {
            d.remove::<State>(key);
        }
    });
}

/// The quiet anchor mark: a small ring with a dot (R-O1).
pub fn paint(ctx: &egui::Context, doc: u64, color: egui::Color32) {
    let Some(s) = get(ctx, doc) else { return };
    let p = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        Id::unique("autoscroll-mark"),
    ));
    p.circle_stroke(s.anchor, 9.0, egui::Stroke::new(1.2, color));
    p.circle_filled(s.anchor, 1.8, color);
    let up = [
        s.anchor + egui::vec2(-3.0, -4.0),
        s.anchor + egui::vec2(0.0, -6.5),
        s.anchor + egui::vec2(3.0, -4.0),
    ];
    let down = [
        s.anchor + egui::vec2(-3.0, 4.0),
        s.anchor + egui::vec2(0.0, 6.5),
        s.anchor + egui::vec2(3.0, 4.0),
    ];
    p.line(up.to_vec(), egui::Stroke::new(1.2, color));
    p.line(down.to_vec(), egui::Stroke::new(1.2, color));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dead_zone_holds_still_and_speed_grows_with_distance() {
        assert_eq!(step(0.0, 1.0 / 60.0), 0.0);
        assert_eq!(step(DEAD, 1.0 / 60.0), 0.0);
        assert_eq!(step(-DEAD, 1.0 / 60.0), 0.0);
        let near = step(DEAD + 10.0, 1.0);
        let far = step(DEAD + 100.0, 1.0);
        assert!(near > 0.0 && far > near * 5.0, "{near} {far}");
        assert!(step(-(DEAD + 50.0), 1.0) < 0.0, "above scrolls up");
        assert!(step(1e6, 1.0) <= MAX);
    }

    #[test]
    fn a_second_reads_the_same_at_any_frame_rate() {
        let at = |hz: f32| (0..hz as usize).map(|_| step(60.0, 1.0 / hz)).sum::<f32>();
        assert!(
            (at(30.0) - at(144.0)).abs() < 0.5,
            "{} {}",
            at(30.0),
            at(144.0)
        );
        // A stall is not a jump: one frame never counts more than 0.1 s.
        assert_eq!(step(60.0, 5.0), step(60.0, 0.1));
    }
}
