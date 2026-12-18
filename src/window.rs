//! The borderless window's edges: resize zones (R-F10) and outline (R-F11).

use crate::theme::Palette;
use eframe::egui::{
    self, CursorIcon, Id, LayerId, Order, Rect, ResizeDirection, Sense, Stroke, UiBuilder,
    ViewportCommand, pos2, vec2,
};

/// Edge grab width and corner grab size, in points (defaults; `frame.resize_*`).
pub const EDGE: f32 = 5.0;
pub const CORNER: f32 = 10.0;
/// The corner zone under the mode tab is smaller (R-C6, R-T3).
pub const CORNER_UNDER_TRIANGLE: f32 = 6.0;

// The grab sizes in use, as f32 bits, so `zones` stays a plain function that
// the corner's hit test can call too.
static GRAB: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(((CORNER.to_bits() as u64) << 32) | EDGE.to_bits() as u64);

/// Sets the resize grab sizes (`frame.resize_edge`, `frame.resize_corner`).
pub fn set_grab(edge: f32, corner: f32) {
    let v = ((corner.to_bits() as u64) << 32) | edge.to_bits() as u64;
    GRAB.store(v, std::sync::atomic::Ordering::Relaxed);
}

fn grab() -> (f32, f32) {
    let v = GRAB.load(std::sync::atomic::Ordering::Relaxed);
    (f32::from_bits((v >> 32) as u32), f32::from_bits(v as u32))
}

/// The resize zones of a window rect. They do not overlap: egui gives an
/// overlap to the zone interacted last, which would turn corners into edges.
/// The corner under the mode tab (bottom right for a bottom bar, top
/// right for a top bar) is `CORNER_UNDER_TRIANGLE`.
pub fn zones(r: Rect, at_bottom: bool) -> [(ResizeDirection, Rect); 8] {
    use ResizeDirection::*;
    let (l, t, rt, b) = (r.left(), r.top(), r.right(), r.bottom());
    let (c, e) = grab();
    let (ne, se) = if at_bottom {
        (c, CORNER_UNDER_TRIANGLE)
    } else {
        (CORNER_UNDER_TRIANGLE, c)
    };
    let rect = |x0, y0, x1, y1| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
    [
        (NorthWest, rect(l, t, l + c, t + c)),
        (NorthEast, rect(rt - ne, t, rt, t + ne)),
        (SouthWest, rect(l, b - c, l + c, b)),
        (SouthEast, rect(rt - se, b - se, rt, b)),
        (North, rect(l + c, t, rt - ne, t + e)),
        (South, rect(l + c, b - e, rt - se, b)),
        (West, rect(l, t + c, l + e, b - c)),
        (East, rect(rt - e, t + ne, rt, b - se)),
    ]
}

/// A restored bar counts as reachable when this much of its width, in pixels,
/// and all of its height lie in one work area (R-C5).
const MIN_BAR: f32 = 120.0;

/// Moves (and if needed shrinks) a restored window into the work area nearest
/// to its bar when the bar, its only handle, is not reachable on any monitor
/// (R-F12, R-C5). `monitors` are work areas (taskbar excluded); pixels in and out.
pub fn clamp_to_monitors(win: Rect, bar_h: f32, at_bottom: bool, monitors: &[Rect]) -> Rect {
    let bar = if at_bottom {
        Rect::from_min_max(pos2(win.left(), win.bottom() - bar_h), win.max)
    } else {
        Rect::from_min_max(win.min, pos2(win.right(), win.top() + bar_h))
    };
    let visible = |m: &Rect| {
        let o = bar.intersect(*m);
        o.width() >= MIN_BAR && o.height() >= bar.height() - 0.5
    };
    if monitors.iter().any(visible) {
        return win;
    }
    let Some(m) = monitors.iter().min_by(|a, b| {
        let (da, db) = (
            a.distance_sq_to_pos(bar.center()),
            b.distance_sq_to_pos(bar.center()),
        );
        da.total_cmp(&db)
    }) else {
        return win;
    };
    let size = win.size().min(m.size());
    let x = win.left().clamp(m.left(), m.right() - size.x);
    let y = win.top().clamp(m.top(), m.bottom() - size.y);
    Rect::from_min_size(pos2(x, y), size)
}

/// Pulls a restored window back onto a monitor at start (R-F12, R-C5), in
/// physical pixels, through the winit window eframe hands the app. A window
/// that starts maximized gets its saved normal rect clamped instead, so
/// restoring it later does not send it off screen (review 07 S9).
pub fn clamp_on_start(cc: &eframe::CreationContext<'_>, settings: &mut crate::settings::Settings) {
    // Test and capture runs sit off-screen on purpose (so they never take the screen).
    if crate::instance::background() {
        return;
    }
    let Some(w) = cc.winit_window() else {
        return;
    };
    let sf = w.scale_factor() as f32;
    let zoom = crate::os::zoom_for(
        settings.zoom,
        settings.follow_os_text_scale,
        crate::os::scale(),
    );
    let bar_h = settings.bar.height * zoom * sf;
    let at_bottom = settings.bar_position == crate::settings::BarPosition::Bottom;
    #[cfg(windows)]
    let areas = work_areas();
    // Elsewhere: each monitor less 48 logical px at the bottom for a taskbar (R-C5).
    #[cfg(not(windows))]
    let areas: Vec<Rect> = w
        .available_monitors()
        .map(|m| {
            let (p, s) = (m.position(), m.size());
            let taskbar = 48.0 * m.scale_factor() as f32;
            Rect::from_min_size(
                pos2(p.x as f32, p.y as f32),
                vec2(s.width as f32, s.height as f32 - taskbar),
            )
        })
        .collect();
    if w.is_maximized() {
        if let Some(s) = settings.window.as_mut() {
            let win = Rect::from_min_size(pos2(s.x, s.y), vec2(s.w, s.h));
            let to = clamp_to_monitors(win * sf, bar_h, at_bottom, &areas) * (1.0 / sf);
            (s.x, s.y, s.w, s.h) = (to.left(), to.top(), to.width(), to.height());
        }
        return;
    }
    let Ok(pos) = w.outer_position() else {
        return;
    };
    let size = w.outer_size();
    let win = Rect::from_min_size(
        pos2(pos.x as f32, pos.y as f32),
        vec2(size.width as f32, size.height as f32),
    );
    let to = clamp_to_monitors(win, bar_h, at_bottom, &areas);
    if to == win {
        return;
    }
    if to.size() != win.size() {
        let mut s = w.inner_size();
        s.width = to.width() as u32;
        s.height = to.height() as u32;
        let _ = w.request_inner_size(s);
    }
    let mut p = pos;
    p.x = to.left() as i32;
    p.y = to.top() as i32;
    w.set_outer_position(p);
}

/// Each monitor's work area (the part the taskbar leaves), in physical pixels.
#[cfg(windows)]
fn work_areas() -> Vec<Rect> {
    use windows_sys::Win32::Foundation::{LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
    };
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> i32 {
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..unsafe { std::mem::zeroed() }
        };
        // SAFETY: `m` comes from EnumDisplayMonitors and `info` is sized above;
        // `out` is the Vec passed below, alive for the whole enumeration.
        if unsafe { GetMonitorInfoW(m, &mut info) } != 0 {
            let r = info.rcWork;
            let v = unsafe { &mut *(out as *mut Vec<Rect>) };
            v.push(Rect::from_min_max(
                pos2(r.left as f32, r.top as f32),
                pos2(r.right as f32, r.bottom as f32),
            ));
        }
        1
    }
    let mut out: Vec<Rect> = Vec::new();
    // SAFETY: a null DC and clip rect enumerate every monitor; the callback
    // only writes to `out`, which outlives the call.
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(each),
            &mut out as *mut Vec<Rect> as LPARAM,
        );
    }
    out
}

fn cursor(d: ResizeDirection) -> CursorIcon {
    use ResizeDirection::*;
    match d {
        North => CursorIcon::ResizeNorth,
        South => CursorIcon::ResizeSouth,
        East => CursorIcon::ResizeEast,
        West => CursorIcon::ResizeWest,
        NorthEast => CursorIcon::ResizeNorthEast,
        SouthEast => CursorIcon::ResizeSouthEast,
        NorthWest => CursorIcon::ResizeNorthWest,
        SouthWest => CursorIcon::ResizeSouthWest,
    }
}

/// Draws the outline and resize zones on a layer above everything else.
/// Call after the rest of the frame so the zones win hit testing.
/// `corner` is the mode tab: the outline stops at it (R-C7, R-T3).
pub fn edges(
    ctx: &egui::Context,
    pal: &Palette,
    frame: &crate::settings::WindowFrame,
    maximized: bool,
    corner: Rect,
    at_bottom: bool,
) {
    if maximized {
        return;
    }
    let screen = ctx.content_rect();
    let layer = LayerId::new(Order::Foreground, Id::unique("window-edges"));
    let ui = egui::Ui::new(
        ctx.clone(),
        Id::unique("window-edges"),
        UiBuilder::new().layer_id(layer).max_rect(screen),
    );
    let r = screen.shrink(0.5);
    let stroke = Stroke::new(1.0, pal.page.0.lerp_to_gamma(pal.ink.0, frame.outline_tint));
    // The right edge and the bar's edge end where the corner square begins.
    let (top_end, bottom_end) = if at_bottom {
        (r.right(), corner.left().min(r.right()))
    } else {
        (corner.left().min(r.right()), r.right())
    };
    let (right_top, right_bottom) = if at_bottom {
        (r.top(), corner.top().min(r.bottom()))
    } else {
        (corner.bottom().max(r.top()), r.bottom())
    };
    if frame.outline {
        let p = ui.painter();
        p.line_segment([r.left_top(), pos2(top_end, r.top())], stroke);
        p.line_segment([r.left_bottom(), pos2(bottom_end, r.bottom())], stroke);
        p.line_segment([r.left_top(), r.left_bottom()], stroke);
        p.line_segment(
            [pos2(r.right(), right_top), pos2(r.right(), right_bottom)],
            stroke,
        );
    }
    for (dir, rect) in zones(screen, at_bottom) {
        let resp = ui.interact(rect, Id::unique(("resize", dir as u8)), Sense::DRAG);
        if resp.hovered() || resp.dragged() {
            ctx.set_cursor_icon(cursor(dir));
        }
        if resp.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_sit_on_the_edges() {
        let r = Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 600.0));
        let z = zones(r, true);
        assert!(z.iter().all(|(_, zr)| r.contains_rect(*zr)));
        let at = |p| z.iter().find(|(_, zr)| zr.contains(p)).map(|(d, _)| *d);
        assert_eq!(at(pos2(798.0, 598.0)), Some(ResizeDirection::SouthEast));
        assert_eq!(at(pos2(400.0, 2.0)), Some(ResizeDirection::North));
        assert_eq!(at(pos2(400.0, 300.0)), None);
    }

    #[test]
    fn zones_do_not_overlap() {
        // egui gives an overlap to the zone interacted last, so an edge that
        // covered a corner turned diagonal resizes into one-axis ones (B7 run).
        let z = zones(
            Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 600.0)),
            false,
        );
        for (i, (da, a)) in z.iter().enumerate() {
            for (db, b) in &z[i + 1..] {
                let o = a.intersect(*b);
                assert!(
                    o.width() <= 0.0 || o.height() <= 0.0,
                    "{da:?} overlaps {db:?}"
                );
            }
        }
    }

    fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(x, y), vec2(w, h))
    }

    #[test]
    fn clamp_keeps_a_window_whose_bar_is_reachable() {
        let mons = [r(0.0, 0.0, 1920.0, 1032.0), r(1920.0, 0.0, 2560.0, 1400.0)];
        let inside = r(100.0, 100.0, 800.0, 600.0);
        assert_eq!(clamp_to_monitors(inside, 32.0, true, &mons), inside);
        // Straddling two monitors, or the body hanging off an edge, is fine.
        let straddle = r(1500.0, 100.0, 800.0, 600.0);
        assert_eq!(clamp_to_monitors(straddle, 32.0, true, &mons), straddle);
        let off_left = r(-500.0, 100.0, 800.0, 600.0);
        assert_eq!(clamp_to_monitors(off_left, 32.0, true, &mons), off_left);
        // A top bar is reachable with the bottom of the window off screen.
        let low = r(100.0, 900.0, 800.0, 600.0);
        assert_eq!(clamp_to_monitors(low, 32.0, false, &mons), low);
        assert_eq!(clamp_to_monitors(inside, 32.0, true, &[]), inside);
    }

    #[test]
    fn clamp_brings_back_a_bar_off_screen_or_under_the_taskbar() {
        // Work areas: the 1080 px monitor loses 48 px to the taskbar.
        let mons = [r(0.0, 0.0, 1920.0, 1032.0), r(1920.0, 0.0, 2560.0, 1400.0)];
        // Review 07 B1: the bottom bar sat 420 px below the screen.
        let hanging = r(-500.0, 900.0, 800.0, 600.0);
        assert_eq!(
            clamp_to_monitors(hanging, 32.0, true, &mons),
            r(0.0, 432.0, 800.0, 600.0)
        );
        // Bottom bar behind the taskbar: lifted onto the work area.
        let under = r(100.0, 460.0, 800.0, 600.0);
        assert_eq!(
            clamp_to_monitors(under, 32.0, true, &mons),
            r(100.0, 432.0, 800.0, 600.0)
        );
        // Saved on a third monitor that is gone: lands on the nearest one, inside it.
        let lost = r(5000.0, 200.0, 800.0, 600.0);
        assert_eq!(
            clamp_to_monitors(lost, 32.0, true, &mons),
            r(3680.0, 200.0, 800.0, 600.0)
        );
        // A top bar above the screen: pulled down.
        let sliver = r(300.0, -580.0, 800.0, 600.0);
        assert_eq!(
            clamp_to_monitors(sliver, 32.0, false, &mons),
            r(300.0, 0.0, 800.0, 600.0)
        );
        // Bigger than the work area it lands on: shrunk to fit.
        let huge = r(-9000.0, 0.0, 3000.0, 2000.0);
        assert_eq!(
            clamp_to_monitors(huge, 32.0, true, &mons),
            r(0.0, 0.0, 1920.0, 1032.0)
        );
        // Review 07 N8: a monitor left of the primary, at a negative origin.
        let left = [r(-1920.0, 0.0, 1920.0, 1032.0), r(0.0, 0.0, 1920.0, 1032.0)];
        let gone = r(-2700.0, 100.0, 800.0, 600.0);
        assert_eq!(
            clamp_to_monitors(gone, 32.0, true, &left),
            r(-1920.0, 100.0, 800.0, 600.0)
        );
    }

    /// Review 07 S4: resize zones are not Tab stops.
    #[test]
    fn resize_zones_take_no_focus() {
        let ctx = egui::Context::default();
        let pal = crate::theme::ThemeKind::Light.palette();
        for frame in 0..4 {
            let events = if frame % 2 == 1 {
                vec![egui::Event::Key {
                    key: egui::Key::Tab,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }]
            } else {
                vec![]
            };
            let input = egui::RawInput {
                screen_rect: Some(r(0.0, 0.0, 800.0, 600.0)),
                events,
                ..Default::default()
            };
            let corner = r(768.0, 568.0, 32.0, 32.0);
            let mut full = ctx.run_ui(input, |ui| {
                edges(ui.ctx(), &pal, &Default::default(), false, corner, true)
            });
            full.textures_delta.clear();
        }
        assert_eq!(ctx.memory(|m| m.focused()), None);
    }
}
