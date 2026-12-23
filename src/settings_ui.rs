//! The settings popup (TRACK D owns): the one place for what a menu bar would
//! hold, plus every setting. Changes to `Settings` apply and save on their own;
//! file and window actions go out as `Action`s.
//!
//! It is drawn as a page that unfolds from the corner: the corner nearest the
//! mode tab is square, the other three rounded, and it scales and fades in from
//! the window's corner point (R-F34). Every control is a focus stop with a
//! visible ring once the keyboard is in use.

use crate::app::Action;
use crate::config::groups::CornerClick;
use crate::doc::Mode;
use crate::fonts::{Available, Found};
use crate::settings::{self, Animations, BarPosition, CopyButton, Settings, UndoButtons};
use crate::style;
use crate::theme::Palette;
use eframe::egui::{
    self, Align2, Area, Color32, ComboBox, Event, FontId, Id, Key, LayerId, Margin, Order, Rect,
    Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, emath, pos2, vec2,
};

/// How long the unfold takes by default, in seconds (`timing.popup_unfold_seconds`).
#[cfg(test)]
const UNFOLD: f64 = 0.12;
// 312 + 2 x 4 keeps the popup 320 wide outside (R-T2).
pub(crate) const WIDTH: f32 = 312.0;
const ROW_H: f32 = 24.0;
const TEXT: f32 = 13.0;
/// About how tall the full footer is, with its rule: the Advanced heading,
/// All settings, the two-line Ask your agent and Run setup again.
const FULL_FOOTER: f32 = 150.0;

/// What the popup remembers while it is open.
pub struct Popup {
    /// The corner it opened from and which edge the bar was on: it stays there
    /// if the bar moves while it is open (R-F14).
    anchor: Rect,
    at_bottom: bool,
    opened: f64,
    /// Focus rings show once the keyboard is in use (always when opened by key).
    keyboard: bool,
    first_frames: u8,
    /// The first and last focus stops drawn last frame, for wrapping Tab.
    stops: (Option<Id>, Option<Id>),
    /// The main page or "All settings" (`settings_more`).
    pub page: crate::settings_more::Page,
    /// The page drawn last frame: a new page opens at its top, with the
    /// keyboard on its first stop (drive S2, S23).
    shown: Option<crate::settings_more::Page>,
    /// Where the pinned footer (All settings, Ask your agent) was drawn last
    /// frame; its height is kept clear of the scroll area (R-J5).
    pub(crate) footer: Rect,
    /// Where the whole popup was drawn last frame, for keeping toasts off it.
    rect: Rect,
    /// The scroll area's viewport last frame.
    pub(crate) view: Rect,
    /// The fade bands drawn last frame, top and bottom (review 08 M2).
    fades: [Option<Rect>; 2],
    /// The active tab's mode, for the "This tab" row (R-C9); set by the app.
    pub mode: Option<Mode>,
}

impl Popup {
    /// Opened this frame: the click that opened it (the toast's link, review
    /// 6 A8) is not a click outside it.
    pub fn is_new(&self, ctx: &egui::Context) -> bool {
        self.opened >= ctx.input(|i| i.time)
    }

    pub fn open(ctx: &egui::Context, anchor: Rect, at_bottom: bool) -> Popup {
        let by_pointer = ctx
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| anchor.contains(p));
        Popup {
            anchor,
            at_bottom,
            opened: ctx.input(|i| i.time),
            keyboard: !by_pointer,
            first_frames: 3,
            stops: (None, None),
            page: crate::settings_more::Page::first(),
            shown: None,
            footer: Rect::NOTHING,
            rect: Rect::NOTHING,
            fades: [None; 2],
            view: Rect::NOTHING,
            mode: None,
        }
    }

    /// Follows the live corner when the zoom or the window size moves it, but keeps
    /// its place when the bar changed sides since it opened (R-D9, R-F14).
    /// The popup's rect last frame.
    pub fn rect(&self) -> Rect {
        self.rect
    }

    pub fn follow(&mut self, corner: Rect, at_bottom: bool) {
        if at_bottom == self.at_bottom {
            self.anchor = corner;
        }
    }
}

/// One step of `dir` (-1, 0 or 1) from `v` on a grid of `unit`, landing on the
/// grid: 16.5 pt steps to 17 or 16, a line width of 72 to 75 or 70 (review 05 N4).
pub fn step_value(v: f32, unit: f32, dir: i32) -> f32 {
    // Grid position, with a little slack for float noise (1.1 / 0.1 is 10.999).
    let g = v / unit;
    let n = match dir.signum() {
        1 => (g + 1e-3).floor() + 1.0,
        -1 => (g - 1e-3).ceil() - 1.0,
        _ => return v,
    };
    n * unit
}

/// The popup's Text spacing steps (R-Q4c): 0.06 apart, 0 to 0.36, so they
/// land on WCAG's 0.12 and Zorzi's reported 0.18.
pub fn spacing_step(v: f32, dir: i32) -> f32 {
    step_value(v, 0.06, dir).clamp(0.0, 0.36)
}
/// Whether an action chosen in the popup closes it: file and window actions do,
/// settings do not (R-D8).
pub fn closes_popup(a: Action) -> bool {
    matches!(
        a,
        Action::New
            | Action::Open
            | Action::Save
            | Action::SaveAs
            | Action::CloseActive
            | Action::Find
            | Action::RunSetup
            | Action::Minimize
            | Action::ToggleMaximize
            | Action::Quit
    )
}

/// Eased unfold progress, 0 to 1, from seconds since opening.
#[cfg(test)]
pub fn unfold(elapsed: f64, animate: bool) -> f32 {
    unfold_for(elapsed, UNFOLD, animate)
}

/// `unfold` over `secs` (`timing.popup_unfold_seconds`).
pub fn unfold_for(elapsed: f64, secs: f64, animate: bool) -> f32 {
    if !animate || secs <= 0.0 {
        return 1.0;
    }
    let t = (elapsed / secs).clamp(0.0, 1.0) as f32;
    1.0 - (1.0 - t).powi(3)
}

/// Draws the popup. Returns true when the pointer clicked outside it, which
/// closes it unless the click was on the corner.
pub fn show(
    ctx: &egui::Context,
    settings: &mut Settings,
    fonts: &Available,
    popup: &mut Popup,
    pal: &Palette,
    actions: &mut Vec<Action>,
) -> bool {
    // A font list closes itself on the frame a family is picked, before this
    // function returns, so ask whether one was open as the frame began (review 05 B2).
    let list_was_open = egui::Popup::is_any_open(ctx);
    let (anchor, at_bottom) = (popup.anchor, popup.at_bottom);
    let gap = crate::ui_bar::POPOVER_GAP;
    let (pivot, pos, corner_pt) = if at_bottom {
        (
            Align2::RIGHT_BOTTOM,
            pos2(anchor.right() - gap, anchor.top() - gap),
            anchor.right_bottom(),
        )
    } else {
        (
            Align2::RIGHT_TOP,
            pos2(anchor.right() - gap, anchor.bottom() + gap),
            anchor.right_top(),
        )
    };

    // The first key press after a pointer open only reveals the focus ring.
    if !popup.keyboard {
        let nav = [
            Key::Tab,
            Key::Enter,
            Key::Space,
            Key::ArrowDown,
            Key::ArrowUp,
        ];
        let pressed = ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, Event::Key { key, pressed: true, .. } if nav.contains(key)))
        });
        if pressed {
            popup.keyboard = true;
            ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, Key::Enter);
                i.consume_key(egui::Modifiers::NONE, Key::Space);
            });
        }
    }

    let now = ctx.input(|i| i.time);
    let k = unfold_for(
        now - popup.opened,
        settings.timing.popup_unfold_seconds,
        settings.animations.motion(),
    );
    if k < 1.0 {
        ctx.request_repaint();
    }
    let id = Id::unique("settings-popup");
    // A layer under the Foreground its dropdowns open on: egui keeps two
    // Foreground areas that both ask to be on top in their old order, so a
    // list opened by a one-frame click drew behind a reopened popup (S1).
    let order = Order::Middle;
    let s = 0.7 + 0.3 * k;
    ctx.set_transform_layer(
        LayerId::new(order, id),
        emath::TSTransform::new(corner_pt.to_vec2() * (1.0 - s), s),
    );

    // From the popup's edge at the corner to 8 px short of the window's far
    // edge, less the frame's 12 px margins and 1 px outline (drive S20).
    let screen = ctx.content_rect();
    let room = if at_bottom {
        pos.y - screen.top()
    } else {
        screen.bottom() - pos.y
    };
    let max_h = (room - 8.0 - 2.0 * (style::PAD_PANEL + 1.0)).max(120.0);
    // A short window keeps only the footer rows R-J5 pins (drive S8, S16).
    let compact = max_h - FULL_FOOTER < 10.0 * ROW_H;
    // Square at the fold it unfolds from (R-D4), round elsewhere (R-T2).
    let fold = if at_bottom {
        style::Touch::FoldSE
    } else {
        style::Touch::FoldNE
    };
    if popup.shown != Some(popup.page) {
        popup.shown = Some(popup.page);
        popup.first_frames = popup.first_frames.max(2);
    }
    // Asked for a few frames: the Area's first frame is an invisible sizing pass.
    let first = popup.first_frames > 0;
    popup.first_frames = popup.first_frames.saturating_sub(1);
    if first {
        // The layout settles over these frames; never rest on one of them.
        ctx.request_repaint();
    }
    let ring = popup.keyboard;
    // Tab and Shift+Tab wrap inside the popup instead of leaving for the editor
    // behind it, which keeps the keyboard (review 05 S3). The popup is drawn after
    // everything else, so its stops have not yet taken the Tab this frame.
    let (first_stop, last_stop) = popup.stops;
    let focused = ctx.memory(|m| m.focused());
    let wrap = ctx.input(|i| {
        let tab = i.key_pressed(Key::Tab);
        match (tab, i.modifiers.shift) {
            (true, false) if focused.is_some() && focused == last_stop => first_stop,
            (true, true) if focused.is_some() && focused == first_stop => last_stop,
            _ => None,
        }
    });
    if let Some(to) = wrap {
        ctx.memory_mut(|m| {
            m.move_focus(egui::FocusDirection::None);
            m.request_focus(to);
        });
    }
    let mut stops = (None, None);
    let resp = Area::new(id)
        .order(order)
        .pivot(pivot)
        .fixed_pos(pos)
        .fade_in(false)
        // The sizing pass otherwise lays out at egui's small default area height.
        .default_height(max_h)
        .show(ctx, |ui| {
            ui.multiply_opacity(k);
            popup_frame(ui.style(), fold).show(ui, |ui| {
                ui.set_width(WIDTH);
                let main = popup.page != crate::settings_more::Page::All;
                // The pinned footer's room, measured last frame (first frame: a guess).
                let footer_h = if !main {
                    0.0
                } else if popup.footer.is_positive() && popup.view.is_positive() {
                    // From the bottom of the rows: the rule and its spacing too.
                    popup.footer.bottom() - popup.view.bottom()
                } else {
                    96.0
                };
                // All settings' header and search stay put above the rows
                // (drive R3-6); the page keeps one height (R-Q14).
                let top = ui.cursor().top();
                let mut query = String::new();
                if !main {
                    let mut c = Ctx {
                        pal,
                        ring,
                        first,
                        stops: Default::default(),
                    };
                    query = crate::settings_more::header(ui, &mut c, &mut popup.page);
                    stops = c.stops.get();
                }
                let header_h = ui.cursor().top() - top;
                let scroll_h = (max_h - footer_h - header_h).max(60.0);
                ui.spacing_mut().scroll = popup_scroll(pal);
                // Full width always, so the frame never narrows when the bar
                // hides; All settings holds its height too, whatever the
                // search shows (R-Q14).
                let mut scroll = ScrollArea::vertical()
                    .id_salt(popup.page)
                    .auto_shrink([false, main]);
                if first {
                    scroll = scroll.vertical_scroll_offset(0.0);
                }
                // Rows give the bar room only while it shows (review 13 N2).
                let over = Id::unique("popup-overflow").with(popup.page);
                let beside = ui.ctx().data(|d| d.get_temp::<bool>(over)).unwrap_or(false);
                ui.ctx()
                    .data_mut(|d| d.insert_temp(beside_bar_id(), beside));
                let out = scroll
                    .max_height(scroll_h)
                    // The area's own height trails last frame's; this lets it grow.
                    .min_scrolled_height(scroll_h)
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .show(ui, |ui| {
                        let mut c = Ctx {
                            pal,
                            ring,
                            first: first && main,
                            stops: std::cell::Cell::new(stops),
                        };
                        if main {
                            contents(ui, &mut c, settings, fonts, popup.mode, actions);
                            if compact && crate::settings_more::setup_row(ui, &mut c) {
                                actions.push(Action::RunSetup);
                            }
                        } else {
                            crate::settings_more::rows(ui, &mut c, settings, &query);
                        }
                        stops = c.stops.get();
                    });
                let overflows = out.content_size.y > out.inner_rect.height() + 0.5;
                ui.ctx().data_mut(|d| {
                    d.insert_temp(over, overflows);
                    d.insert_temp(beside_bar_id(), false);
                });
                // R-J5: All settings and Ask your agent sit under a rule, outside
                // the scroll area, visible at every window height.
                if main {
                    ui.add_space(4.0);
                    let y = ui.cursor().top();
                    let x = ui.max_rect().x_range();
                    ui.painter()
                        .hline(x, y, Stroke::new(1.0, lift(pal.bar.0, pal, 0.10)));
                    ui.add_space(4.0);
                    let top = ui.cursor().top();
                    let mut c = Ctx {
                        pal,
                        ring,
                        first: false,
                        stops: std::cell::Cell::new(stops),
                    };
                    if crate::settings_more::footer(ui, &mut c, &mut popup.page, compact) {
                        actions.push(Action::RunSetup);
                    }
                    stops = c.stops.get();
                    popup.footer = Rect::from_x_y_ranges(x, top..=ui.min_rect().bottom());
                }
                // When rows are hidden above or below, they fade into the popup
                // so it reads as scrollable, not cut off (review 08 M2).
                let y = out.state.clamped_offset().y;
                let hidden_below = out.content_size.y - out.inner_rect.height() - y > 0.5;
                let r = out.inner_rect;
                popup.view = r;
                popup.fades = [
                    (y > 0.5).then(|| fade(ui.painter(), r, pal.bar.0, true)),
                    hidden_below.then(|| fade(ui.painter(), r, pal.bar.0, false)),
                ];
            });
        })
        .response;
    popup.stops = stops;
    popup.rect = resp.rect;
    resp.clicked_elsewhere() && !list_was_open && !egui::Popup::is_any_open(ctx)
}

/// The popup's scroll bar floats in the panel's 4 px side margin, off the
/// rows, so it never takes the controls' edge (drive S9) and the trailing
/// edge stays put whether the page scrolls or not (review 6 A7). What the
/// rows draw, a focused row's fill and ring too, ends 4 px or more clear
/// of it (review 11 M1, review 12 N1).
fn popup_scroll(pal: &Palette) -> egui::style::ScrollStyle {
    egui::style::ScrollStyle {
        floating: true,
        bar_width: 4.0,
        floating_width: 4.0,
        floating_allocated_width: 0.0,
        bar_inner_margin: 0.0,
        bar_outer_margin: -4.0,
        // Shown at rest while rows lie past the fold: a fold between two rows
        // leaves the fade nothing to dim (review 10 K2). The text colour,
        // quieted, reads on the popup where the widget fill did not.
        foreground_color: true,
        dormant_handle_opacity: rest_opacity(pal),
        active_handle_opacity: 0.45,
        interact_handle_opacity: 0.7,
        ..egui::style::ScrollStyle::solid()
    }
}

/// The bar's opacity at rest: quiet, a taste call, except in High contrast,
/// where it rises until the bar holds 3:1 on the popup, the floor for a
/// non-text indicator (review 11 M2).
fn rest_opacity(pal: &Palette) -> f32 {
    let quiet = 0.3;
    if *pal != crate::theme::HIGH_CONTRAST {
        return quiet;
    }
    let bar = |a: f32| pal.bar.0.lerp_to_gamma(pal.ink.0, a);
    (0..=14)
        .map(|i| quiet + i as f32 * 0.05)
        .find(|&a| crate::theme::contrast(bar(a), pal.bar.0) >= 3.0)
        .unwrap_or(1.0)
}

/// The popup's panel: 4 px at the sides, so a row's hover fill sits 4 px
/// in and its text, 8 px inside the fill, 12 px in (R-T2, R-O1 rule 5).
fn popup_frame(st: &egui::Style, fold: style::Touch) -> egui::Frame {
    let m = Margin::symmetric(style::S1 as i8, style::PAD_PANEL as i8);
    style::panel_frame(st, fold).inner_margin(m)
}

/// How tall the scroll fades are.
const FADE: f32 = 24.0;

/// A band at the top or bottom of `r` that fades from clear into `color`;
/// returns the band.
pub(crate) fn fade(p: &egui::Painter, r: Rect, color: Color32, top: bool) -> Rect {
    let (edge, inner) = if top {
        (r.top(), r.top() + FADE)
    } else {
        (r.bottom(), r.bottom() - FADE)
    };
    let clear = Color32::TRANSPARENT;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(pos2(r.left(), edge), color);
    mesh.colored_vertex(pos2(r.right(), edge), color);
    mesh.colored_vertex(pos2(r.right(), inner), clear);
    mesh.colored_vertex(pos2(r.left(), inner), clear);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(mesh);
    Rect::from_x_y_ranges(r.x_range(), edge.min(inner)..=edge.max(inner))
}

/// Drawing context shared by the rows.
pub(crate) struct Ctx<'a> {
    pub pal: &'a Palette,
    pub ring: bool,
    /// Focus goes to the first control on the frame the popup opens, out of
    /// the editor, so Tab moves through the popup.
    pub first: bool,
    /// The first and last focus stops drawn this frame.
    pub(crate) stops: std::cell::Cell<(Option<Id>, Option<Id>)>,
}

impl Ctx<'_> {
    /// Records a focus stop, in drawing order; a stop that gains focus scrolls
    /// into view (review 05 S2, R-D10).
    pub(crate) fn stop(&self, resp: &Response) {
        let (first, _) = self.stops.get();
        self.stops.set((first.or(Some(resp.id)), Some(resp.id)));
        if resp.gained_focus() {
            // Clear of the fades too, so it is never dimmed (drive S10).
            let mut room = resp.clone();
            room.rect = resp.rect.expand2(vec2(0.0, FADE));
            room.scroll_to_me(None);
        }
    }
}

/// `c` moved `t` of the way toward ink: one tone off, for hover and edges.
pub(crate) fn lift(c: Color32, pal: &Palette, t: f32) -> Color32 {
    c.lerp_to_gamma(pal.ink.0, t)
}

/// The keyboard ring, 1 px out from `rect` at the control radius plus 1, so it
/// stays concentric (R-T2).
pub(crate) fn focus_ring(ui: &Ui, resp: &Response, c: &Ctx, rect: Rect) {
    let radius = style::control(ui.visuals()).saturating_add(1);
    ring(ui, resp, c, rect, radius.into());
}

/// A full-width row's hover and focus fill, with the keyboard ring on its
/// edge. It stops 4 px short of the row's right edge, 4 px clear of the
/// scroll bar in the panel's margin (review 12 N1), while the trailing text
/// keeps its line 4 px inside it (review 6 A7).
/// Set while the popup draws the rows of a page whose scroll bar shows.
fn beside_bar_id() -> Id {
    Id::unique("popup-rows-beside-bar")
}

pub(crate) fn row_highlight(ui: &Ui, resp: &Response, c: &Ctx, rect: Rect) {
    // Clear of the scroll bar where it shows; full width elsewhere, so a
    // footer row's highlight sits evenly in the panel (review 13 N2).
    let beside = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(beside_bar_id()))
        .unwrap_or(false);
    let r = rect.with_max_x(rect.right() - if beside { style::S1 } else { 0.0 });
    let cr = style::control(ui.visuals());
    if resp.hovered() || (c.ring && resp.has_focus()) {
        ui.painter()
            .rect_filled(r, cr, lift(c.pal.bar.0, c.pal, 0.07));
    }
    c.stop(resp);
    if c.ring && resp.has_focus() {
        let s = style::focus_stroke(c.pal);
        ui.painter().rect_stroke(r, cr, s, StrokeKind::Inside);
    }
}

/// The ring around a pill (the toggle).
fn focus_ring_pill(ui: &Ui, resp: &Response, c: &Ctx, rect: Rect) {
    ring(ui, resp, c, rect, style::pill(rect.expand(1.0)));
}

fn ring(ui: &Ui, resp: &Response, c: &Ctx, rect: Rect, radius: f32) {
    c.stop(resp);
    if c.ring && resp.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(1.0),
            radius,
            style::focus_stroke(c.pal),
            StrokeKind::Outside,
        );
    }
}

pub(crate) fn section(ui: &mut Ui, c: &Ctx, title: &str) {
    ui.add_space(style::S2);
    ui.horizontal(|ui| {
        ui.add_space(style::S2);
        ui.label(RichText::new(title).size(12.0).color(c.pal.tab_inactive.0));
    });
    ui.add_space(2.0);
}

/// A full-width action: label left, shortcut right in the secondary text role (R-D12).
pub(crate) fn action(
    ui: &mut Ui,
    c: &mut Ctx,
    label: &str,
    keys: &str,
    act: Action,
    out: &mut Vec<Action>,
) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if std::mem::take(&mut c.first) {
        resp.request_focus();
    }
    row_highlight(ui, &resp, c, rect);
    let p = ui.painter();
    let y = rect.center().y;
    p.text(
        pos2(rect.left() + 8.0, y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(TEXT),
        c.pal.ink.0,
    );
    p.text(
        pos2(rect.right() - 8.0, y),
        Align2::RIGHT_CENTER,
        keys,
        FontId::proportional(12.0),
        c.pal.tab_inactive.0,
    );
    if resp.clicked() {
        out.push(act);
    }
}

/// A setting row: the name on the left, the control on the right.
pub(crate) fn row(ui: &mut Ui, c: &Ctx, label: &str, control: impl FnOnce(&mut Ui)) -> Response {
    ui.horizontal(|ui| {
        ui.set_min_height(ROW_H);
        ui.add_space(8.0);
        // The label wraps in the room the control left last frame, 8 pt
        // clear of it, so a wide control never covers it (drive N5).
        let key = ui.scope_id().with(("row-control", label));
        let taken: f32 = ui.data(|d| d.get_temp(key)).unwrap_or(0.0);
        let room = (ui.available_width() - taken - 8.0).max(48.0);
        ui.allocate_ui_with_layout(
            vec2(room, ROW_H),
            egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true),
            |ui| {
                ui.set_max_width(room);
                ui.add(egui::Label::new(RichText::new(label).size(TEXT).color(c.pal.ink.0)).wrap());
            },
        );
        let right = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // 8 px in, as the label on the left and the shortcuts (review 6 A7).
            ui.add_space(8.0);
            control(ui);
        });
        let w = right.response.rect.width();
        ui.data_mut(|d| d.insert_temp(key, w));
    })
    .response
}

/// Choices side by side on one track; the chosen one carries the accent.
pub(crate) fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    c: &Ctx,
    value: &mut T,
    choices: &[(T, &str)],
) {
    let font = FontId::proportional(TEXT);
    let widths: Vec<f32> = choices
        .iter()
        .map(|(_, l)| {
            ui.fonts_mut(|f| {
                f.layout_no_wrap((*l).into(), font.clone(), Color32::WHITE)
                    .size()
                    .x
            }) + 18.0
        })
        .collect();
    // Per control, so two rows with the same words do not share ids.
    let base = ui.next_auto_id();
    let total = vec2(widths.iter().sum::<f32>() + 4.0, 24.0);
    let (track, _) = ui.allocate_exact_size(total, Sense::hover());
    let cr = style::control(ui.visuals());
    ui.painter().rect_filled(track, cr, c.pal.page.0);
    let mut x = track.left() + 2.0;
    for ((v, label), w) in choices.iter().zip(widths) {
        let r = Rect::from_min_size(pos2(x, track.top() + 2.0), vec2(w, 20.0));
        x += w;
        let resp = ui.interact(r, base.with(("seg", label)), Sense::click());
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::RadioButton, true, *value == *v, *label)
        });
        let on = *value == *v;
        if on {
            ui.painter()
                .rect_filled(r, cr, c.pal.accent.0.gamma_multiply(0.22));
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(r, cr, lift(c.pal.page.0, c.pal, 0.06));
        }
        focus_ring(ui, &resp, c, r);
        let color = if on {
            c.pal.ink.0
        } else {
            c.pal.tab_inactive.0
        };
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            *label,
            font.clone(),
            color,
        );
        if resp.clicked() {
            *value = *v;
        }
    }
}

/// A painted minus or plus, so it never depends on what the fonts cover.
/// Dimmed, inert and no Tab stop at the end of its range (drive S17, N12).
/// Returns whether it was clicked, and its response.
pub(crate) fn step_button(
    ui: &mut Ui,
    c: &Ctx,
    plus: bool,
    tip: &str,
    enabled: bool,
) -> (bool, Response) {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (r, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), sense);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
    let hot = enabled && resp.hovered();
    if hot {
        ui.painter().rect_filled(
            r,
            style::control(ui.visuals()),
            lift(c.pal.bar.0, c.pal, 0.08),
        );
    }
    focus_ring(ui, &resp, c, r);
    let color = match (enabled, hot) {
        (false, _) => c.pal.tab_inactive.0.gamma_multiply(0.4),
        (true, true) => c.pal.ink.0,
        (true, false) => c.pal.tab_inactive.0,
    };
    let s = Stroke::new(1.4, color);
    let m = r.center();
    ui.painter()
        .line_segment([m - vec2(4.5, 0.0), m + vec2(4.5, 0.0)], s);
    if plus {
        ui.painter()
            .line_segment([m - vec2(0.0, 4.5), m + vec2(0.0, 4.5)], s);
    }
    (enabled && resp.clicked(), resp)
}

/// Minus, the value, plus. Steps instead of a slider: a zoom slider rescales
/// itself under the pointer while dragged (review 02, S3).
/// `ends` says whether the value is at its minimum and its maximum.
/// Returns the step taken: -1, 0 or 1.
pub(crate) fn stepper(ui: &mut Ui, c: &Ctx, what: &str, text: String, ends: (bool, bool)) -> i32 {
    // Laid out left to right inside the row's right-to-left layout, so Tab
    // meets minus before plus (drive S18).
    let gap = ui.spacing().item_spacing.x;
    let size = vec2(22.0 + 96.0 + 22.0 + 2.0 * gap, 22.0);
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(size, layout, |ui| {
        let (down, minus) = step_button(ui, c, false, &format!("Smaller {what}"), !ends.0);
        ui.add_sized(
            [96.0, 22.0],
            egui::Label::new(RichText::new(text).size(TEXT).color(c.pal.ink.0)),
        );
        let (up, plus) = step_button(ui, c, true, &format!("Larger {what}"), !ends.1);
        // A step to the end dims the button the keyboard is on: the focus
        // moves to its pair instead of vanishing.
        if ends.0 && minus.has_focus() {
            plus.request_focus();
        } else if ends.1 && plus.has_focus() {
            minus.request_focus();
        }
        up as i32 - down as i32
    })
    .inner
}

/// An on/off switch.
pub(crate) fn toggle(ui: &mut Ui, c: &Ctx, on: &mut bool, label: &str) {
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 18.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, *on, label));
    if resp.clicked() {
        *on = !*on;
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.08);
    // Off is an outline with a knob in the secondary text role, on is an accent
    // pill; both clear 3:1 against the popup (review 05 S5).
    let off = c.pal.tab_inactive.0;
    if *on {
        ui.painter().rect_filled(r, style::pill(r), c.pal.accent.0);
    } else {
        ui.painter()
            .rect_stroke(r, style::pill(r), Stroke::new(1.5, off), StrokeKind::Inside);
    }
    // The ring sits 2 pt out so it never reads as a larger accent pill.
    focus_ring_pill(ui, &resp, c, r.expand(1.0));
    let x = egui::lerp((r.left() + 9.0)..=(r.right() - 9.0), t);
    let knob = if *on { c.pal.page.0 } else { off };
    let radius = if *on { 6.5 } else { 5.0 };
    ui.painter()
        .circle_filled(pos2(x, r.center().y), radius, knob);
}

/// The theme whose card is checked: `theme`, or Light, which the app
/// falls back to while no card has that name (drive V8).
fn checked_theme<'a>(themes: &[(String, Palette)], theme: &'a str) -> &'a str {
    match themes.iter().any(|(n, _)| n.eq_ignore_ascii_case(theme)) {
        true => theme,
        false => "Light",
    }
}

/// A theme as a tiny page in its own colors: text lines, the bar, and the
/// dog-eared mode tab in its accent.
fn swatch(ui: &mut Ui, c: &Ctx, name: &str, p: &Palette, shown: &str, chosen: &mut String, w: f32) {
    let on = shown.eq_ignore_ascii_case(name);
    let (r, resp) = ui.allocate_exact_size(vec2(w, 60.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, name));
    if resp.clicked() {
        *chosen = name.to_owned();
    }
    let page = Rect::from_min_size(r.min, vec2(r.width(), 40.0));
    let cr = style::control(ui.visuals());
    let painter = ui.painter();
    painter.rect_filled(page, cr, p.page.0);
    let bar = Rect::from_min_max(pos2(page.left(), page.bottom() - 10.0), page.max);
    painter.rect_filled(bar, style::panel_radius(cr, style::Touch::Top), p.bar.0);
    // The mode tab in the theme's accent, its top-left corner folded (R-T3).
    let (w, f) = (18.0, 3.0);
    let (x, t, b) = (bar.right(), bar.top(), bar.bottom() - 1.0);
    painter.add(egui::Shape::convex_polygon(
        vec![
            pos2(x - w + f, t),
            pos2(x, t),
            pos2(x, b),
            pos2(x - w, b),
            pos2(x - w, t + f),
        ],
        crate::corner::fill(p),
        Stroke::NONE,
    ));
    let x0 = page.left() + 9.0;
    let line = |y: f32, w: f32, h: f32, col: Color32| {
        painter.rect_filled(
            Rect::from_min_size(pos2(x0, page.top() + y), vec2(w, h)),
            style::THUMB_LINE,
            col,
        );
    };
    line(8.0, 40.0, 4.0, p.syntax.heading.0);
    line(17.0, 64.0, 2.0, p.ink.0.gamma_multiply(0.7));
    line(22.0, 58.0, 2.0, p.ink.0.gamma_multiply(0.7));
    line(27.0, 24.0, 2.0, p.accent.0);
    line(32.0, 50.0, 2.0, p.ink.0.gamma_multiply(0.7));
    let edge = if on {
        Stroke::new(2.0, c.pal.accent.0)
    } else if resp.hovered() {
        Stroke::new(1.0, c.pal.tab_inactive.0)
    } else {
        Stroke::new(1.0, lift(c.pal.bar.0, c.pal, 0.12))
    };
    painter.rect_stroke(page, cr, edge, StrokeKind::Outside);
    // The chosen one also wears a check, so it never reads as the focus
    // ring, an accent outline too (drive S6).
    if on {
        let m = pos2(page.right() - 9.0, page.top() + 9.0);
        painter.circle_filled(m, 6.5, c.pal.accent.0);
        painter.line(
            vec![
                m + vec2(-3.0, 0.0),
                m + vec2(-0.8, 2.2),
                m + vec2(3.0, -2.2),
            ],
            Stroke::new(1.5, c.pal.page.0),
        );
    }
    c.stop(&resp);
    if c.ring && resp.has_focus() {
        painter.rect_stroke(
            page.expand(3.0),
            cr.saturating_add(3),
            style::focus_stroke(c.pal),
            StrokeKind::Outside,
        );
    }
    let color = if on {
        c.pal.ink.0
    } else {
        c.pal.tab_inactive.0
    };
    painter.text(
        pos2(r.center().x, r.bottom() - 7.0),
        Align2::CENTER_CENTER,
        name,
        FontId::proportional(12.0),
        color,
    );
}

/// Combo buttons drawn like the steppers: a page-tone field, no egui grey slab
/// (review 08 P10, 05 N1).
pub(crate) fn combo_style(ui: &mut Ui, c: &Ctx) {
    // A white field on a light panel needs an edge to be seen (drive S22).
    let edge = if c.pal.dark {
        Stroke::NONE
    } else {
        Stroke::new(1.0, c.pal.tab_inactive.0.gamma_multiply(0.35))
    };
    let v = &mut ui.visuals_mut().widgets;
    for (w, fill) in [
        (&mut v.inactive, c.pal.page.0),
        (&mut v.hovered, lift(c.pal.page.0, c.pal, 0.06)),
        (&mut v.active, lift(c.pal.page.0, c.pal, 0.10)),
        (&mut v.open, lift(c.pal.page.0, c.pal, 0.06)),
    ] {
        w.weak_bg_fill = fill;
        w.bg_stroke = edge;
        w.expansion = 0.0;
    }
}

/// A thin chevron for a combo button, in place of egui's solid triangle.
pub(crate) fn chevron(
    c: &Ctx,
) -> impl FnOnce(&Ui, Rect, &egui::style::WidgetVisuals, bool) + 'static {
    let color = c.pal.tab_inactive.0;
    move |ui, r, _, _| {
        let m = r.center();
        ui.painter().line(
            vec![
                m + vec2(-4.0, -2.0),
                m + vec2(0.0, 2.0),
                m + vec2(4.0, -2.0),
            ],
            Stroke::new(1.4, color),
        );
    }
}

/// Keeps the Zoom row where it was on screen while the zoom it set rescales
/// the popup, so the pointer stays on its stepper (drive S4): a step pins
/// the row's height in pixels; once the popup has settled at the new zoom
/// (the row stays put for a frame), the rows scroll it back there, once.
fn keep_on_screen(ui: &mut Ui, row: Rect, stepped: bool) {
    // The pixel height, the zoom it was taken at, the row's last height in
    // points, frames left.
    type Pin = (f32, f32, f32, u8);
    let id = Id::unique("zoom-row-pin");
    let z = ui.ctx().zoom_factor();
    let y = row.center().y;
    if stepped {
        ui.data_mut(|d| d.insert_temp::<Pin>(id, (y * z, z, f32::NAN, 12)));
        return;
    }
    let Some((px, was, last, left)) = ui.data(|d| d.get_temp::<Pin>(id)) else {
        return;
    };
    let settled = (z - was).abs() > 1e-4 && (y - last).abs() < 0.25;
    if settled {
        let none = egui::style::ScrollAnimation::none();
        ui.scroll_with_delta_animation(vec2(0.0, px / z - y), none);
    }
    if settled || left == 0 {
        ui.data_mut(|d| d.remove::<Pin>(id));
    } else {
        ui.data_mut(|d| d.insert_temp::<Pin>(id, (px, was, y, left - 1)));
        ui.ctx().request_repaint();
    }
}

/// What the Reading font field shows (R-Q4b): the face, or the named family.
pub fn reading_label(s: &Settings) -> String {
    match (&s.body_font, s.reading_face) {
        (Some(n), _) => n.clone(),
        (None, settings::ReadingFace::Serif) => "Serif".to_owned(),
        (None, settings::ReadingFace::Sans) => "Sans".to_owned(),
    }
}

/// A font list's height: up to 320, ending inside the popup's room (the
/// popup's own area, which stops POPOVER_GAP above the bar), under the field
/// (drive V9).
fn list_height(ui: &Ui) -> f32 {
    let top = ui.available_rect_before_wrap().top();
    let room = ui.ctx().memory(|m| m.area_rect(ui.layer_id().id));
    let bottom = room.map_or(ui.clip_rect().bottom(), |r| r.bottom());
    let below = bottom - top - ui.spacing().interact_size.y;
    // The list's frame and the gap under the field take the rest.
    (below - 2.0 * style::S2 - style::S1).clamp(120.0, 320.0)
}

/// The Reading font combo (R-Q4b): Serif and Sans set the face and clear a
/// named family; below a rule, every family names one.
fn reading_combo(ui: &mut Ui, c: &Ctx, s: &mut Settings, fonts: &Available, scanning: bool) {
    combo_style(ui, c);
    let resp = ComboBox::from_id_salt("body-font")
        .icon(chevron(c))
        .selected_text(RichText::new(reading_label(s)).size(TEXT))
        .width(150.0)
        .height(list_height(ui))
        .show_ui(ui, |ui| {
            for (face, label) in [
                (settings::ReadingFace::Serif, "Serif"),
                (settings::ReadingFace::Sans, "Sans"),
            ] {
                let on = s.body_font.is_none() && s.reading_face == face;
                if ui.selectable_label(on, label).clicked() {
                    s.reading_face = face;
                    s.body_font = None;
                }
            }
            ui.separator();
            let mut names: Vec<&str> = (fonts.body.iter().chain(&fonts.sans))
                .map(|f| f.name.as_str())
                .collect();
            names.sort_unstable_by_key(|n| n.to_lowercase());
            names.dedup();
            let mut typed = TypeSelect::read(ui);
            for n in names {
                let on = s.body_font.as_deref() == Some(n);
                let r = ui.selectable_label(on, n);
                if r.clicked() {
                    s.body_font = Some(n.to_owned());
                }
                typed.row(&r, n);
            }
            if scanning {
                ui.label(
                    RichText::new("Finding fonts")
                        .size(12.0)
                        .color(c.pal.tab_inactive.0),
                );
            }
        });
    let r = resp.response.rect;
    focus_ring(ui, &resp.response, c, r);
}

/// Type-select in an open list (drive S19, R3-7): letters typed within a
/// second of each other make a prefix; the first row it begins scrolls into
/// view and takes the keyboard, so Enter picks it.
struct TypeSelect {
    prefix: String,
    fresh: bool,
}

impl TypeSelect {
    fn read(ui: &Ui) -> Self {
        let id = Id::unique("list-type-select");
        let (typed, now) = ui.input(|i| {
            let t: String = (i.events.iter())
                .filter_map(|e| match e {
                    Event::Text(t) => Some(t.as_str()),
                    _ => None,
                })
                .collect();
            (t.to_lowercase(), i.time)
        });
        let (mut prefix, last) = ui
            .data(|d| d.get_temp::<(String, f64)>(id))
            .unwrap_or_default();
        let fresh = !typed.is_empty();
        if fresh {
            if now - last > 1.0 {
                prefix.clear();
            }
            prefix.push_str(&typed);
            ui.data_mut(|d| d.insert_temp(id, (prefix.clone(), now)));
        }
        Self { prefix, fresh }
    }

    /// Offers the row `r` named `label`; the first that matches takes it.
    fn row(&mut self, r: &Response, label: &str) {
        if self.fresh && label.to_lowercase().starts_with(&self.prefix) {
            r.scroll_to_me(Some(egui::Align::Center));
            r.request_focus();
            self.fresh = false;
        }
    }
}

fn font_combo(
    ui: &mut Ui,
    c: &Ctx,
    salt: &str,
    choice: &mut Option<String>,
    found: &[Found],
    scanning: bool,
) {
    let current = choice.clone().unwrap_or_else(|| "Automatic".to_owned());
    combo_style(ui, c);
    let resp = ComboBox::from_id_salt(salt)
        .icon(chevron(c))
        .selected_text(RichText::new(current).size(TEXT))
        .width(150.0)
        .height(list_height(ui))
        .show_ui(ui, |ui| {
            ui.selectable_value(choice, None, "Automatic");
            let mut names: Vec<&str> = found.iter().map(|f| f.name.as_str()).collect();
            names.sort_unstable_by_key(|n| n.to_lowercase());
            let mut typed = TypeSelect::read(ui);
            for n in names {
                let r = ui.selectable_value(choice, Some(n.to_owned()), n);
                typed.row(&r, n);
            }
            if scanning {
                ui.label(
                    RichText::new("Finding fonts")
                        .size(12.0)
                        .color(c.pal.tab_inactive.0),
                );
            }
        });
    let r = resp.response.rect;
    focus_ring(ui, &resp.response, c, r);
}

fn contents(
    ui: &mut Ui,
    c: &mut Ctx,
    s: &mut Settings,
    fonts: &Available,
    mode: Option<Mode>,
    out: &mut Vec<Action>,
) {
    // Rows touch: a 24 px row with no gap keeps the old 24 px pitch (R-T2).
    ui.spacing_mut().item_spacing.y = 0.0;
    crate::settings_more::broken_note(ui, c);

    section(ui, c, "File");
    action(
        ui,
        c,
        "New",
        &s.shortcuts.label(Action::New),
        Action::New,
        out,
    );
    action(
        ui,
        c,
        "Open",
        &s.shortcuts.label(Action::Open),
        Action::Open,
        out,
    );
    action(
        ui,
        c,
        "Save",
        &s.shortcuts.label(Action::Save),
        Action::Save,
        out,
    );
    action(
        ui,
        c,
        "Save as",
        &s.shortcuts.label(Action::SaveAs),
        Action::SaveAs,
        out,
    );
    action(
        ui,
        c,
        "Close tab",
        &s.shortcuts.label(Action::CloseActive),
        Action::CloseActive,
        out,
    );
    // R-J5: Quit is an action row; minimize and maximize live in the bar (R-F2).
    action(
        ui,
        c,
        "Quit",
        &s.shortcuts.label(Action::Quit),
        Action::Quit,
        out,
    );
    action(
        ui,
        c,
        "Find",
        &s.shortcuts.label(Action::Find),
        Action::Find,
        out,
    );

    section(ui, c, "Appearance");
    crate::settings_more::profile_row(ui, c, s, false);
    // The caption belongs to Profile: a group step (S2) more below it than
    // under the field, so it never reads as the cards' label (final review G6).
    ui.add_space(4.0 + style::S2);
    let info = crate::config::runtime::info(ui.ctx());
    // Every row starts at the same 8 px indent (R-Q4d puts six in two rows).
    egui::Frame::NONE
        .inner_margin(Margin {
            left: 8,
            ..Margin::ZERO
        })
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                // Three to a row, ending on the controls' 8 px inset (drive
                // S21, review 6 A7).
                let w = (ui.available_width() - 8.0 - 16.0) / 3.0;
                let shown = checked_theme(&info.themes, &s.theme).to_owned();
                for (name, p) in &info.themes {
                    swatch(ui, c, name, p, &shown, &mut s.theme, w);
                }
            });
        });
    ui.add_space(4.0);
    let scanning = fonts.scanning();
    row(ui, c, "Reading font", |ui| {
        reading_combo(ui, c, s, fonts, scanning)
    });
    row(ui, c, "Code font", |ui| {
        font_combo(ui, c, "mono-font", &mut s.mono_font, &fonts.mono, scanning)
    });
    row(ui, c, "Text size", |ui| {
        let v = s.base_size;
        let (lo, hi) = (*settings::BASE_SIZE.start(), *settings::BASE_SIZE.end());
        let dir = stepper(ui, c, "text", format!("{v:.0} pt"), (v <= lo, v >= hi));
        s.base_size = step_value(v, 1.0, dir).clamp(lo, hi);
    });
    // R-Q4c: letters and words widen together; word spacing follows.
    row(ui, c, "Text spacing", |ui| {
        let v = s.typography.letter_spacing;
        let shown = match v {
            0.0 => "Normal".to_owned(),
            _ => format!("{:.0}%", v * 100.0),
        };
        let ends = (v <= 0.0, spacing_step(v, 1) <= v);
        let dir = stepper(ui, c, "spacing", shown, ends);
        s.typography.letter_spacing = spacing_step(v, dir);
    })
    .on_hover_text("Space between letters and words");
    let mut stepped = false;
    let zoom_row = row(ui, c, "Zoom", |ui| {
        let z = s.zoom;
        let (lo, hi) = (*settings::ZOOM.start(), *settings::ZOOM.end());
        let ends = (z <= lo + 1e-4, z >= hi - 1e-4);
        let dir = stepper(ui, c, "zoom", format!("{:.0}%", z * 100.0), ends);
        s.zoom = step_value(z, 0.1, dir).clamp(lo, hi);
        stepped = dir != 0;
    });
    keep_on_screen(ui, zoom_row.rect, stepped);

    section(ui, c, "Editing");
    // R-C9: the mode tab's second route, at full row size.
    if let Some(mut m) = mode {
        row(ui, c, "This tab", |ui| {
            let modes: Vec<(Mode, &str)> = Mode::ALL.iter().map(|m| (*m, m.label())).collect();
            segmented(ui, c, &mut m, &modes);
        });
        if Some(m) != mode {
            out.push(Action::SetMode(m));
        }
    }
    row(ui, c, "New tabs open in", |ui| {
        let modes: Vec<(Mode, &str)> = Mode::ALL.iter().map(|m| (*m, m.label())).collect();
        segmented(ui, c, &mut s.default_mode, &modes);
    });
    row(ui, c, "Line width", |ui| {
        let w = s.line_width;
        let (lo, hi) = (*settings::LINE_WIDTH.start(), *settings::LINE_WIDTH.end());
        let ends = (w <= lo, w >= hi);
        let dir = stepper(ui, c, "line width", format!("{w} characters"), ends);
        s.line_width = (step_value(w as f32, 5.0, dir) as u32).clamp(lo, hi);
    });
    row(ui, c, "Wrap long lines", |ui| {
        toggle(ui, c, &mut s.word_wrap, "Wrap long lines")
    });
    row(ui, c, "Line numbers", |ui| {
        toggle(ui, c, &mut s.line_numbers, "Line numbers")
    });

    section(ui, c, "Bar and startup");
    row(ui, c, "Bar position", |ui| {
        segmented(
            ui,
            c,
            &mut s.bar_position,
            &[(BarPosition::Bottom, "Bottom"), (BarPosition::Top, "Top")],
        );
    });
    row(ui, c, "Copy button", |ui| {
        segmented(
            ui,
            c,
            &mut s.copy_button,
            &[
                (CopyButton::Bar, "Bar"),
                (CopyButton::Page, "Page"),
                (CopyButton::Hidden, "Hidden"),
            ],
        );
    });
    row(ui, c, "Undo buttons", |ui| {
        segmented(
            ui,
            c,
            &mut s.undo_buttons,
            &[(UndoButtons::Bar, "Bar"), (UndoButtons::Hidden, "Hidden")],
        );
    });
    // R-M7: what a click on the mode tab does.
    row(ui, c, "Mode button", |ui| {
        segmented(
            ui,
            c,
            &mut s.corner.click,
            &[
                (CornerClick::Menu, "Menu"),
                (CornerClick::Cycle, "Cycle"),
                (CornerClick::Icons, "Icons"),
            ],
        );
    });
    row(ui, c, "Reopen last tabs", |ui| {
        toggle(ui, c, &mut s.reopen_session, "Reopen last tabs")
    });
    row(ui, c, "Animations", |ui| {
        segmented(
            ui,
            c,
            &mut s.animations,
            &[
                (Animations::System, "System"),
                (Animations::On, "On"),
                (Animations::Off, "Off"),
            ],
        );
    })
    .on_hover_text(
        "Popup unfold, the fades by the corner and the caret blink. System follows Windows.",
    );
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Drive V8: with the chosen theme's file gone the app shows Light, and
    /// the Light card is the one checked.
    #[test]
    fn the_card_in_effect_is_checked_when_the_theme_is_missing() {
        let themes: Vec<(String, Palette)> = ["Light", "Dark", "System", "Sepia"]
            .iter()
            .map(|n| (n.to_string(), crate::theme::LIGHT))
            .collect();
        assert_eq!(checked_theme(&themes, "sepia"), "sepia");
        assert_eq!(checked_theme(&themes, "forest"), "Light");
    }

    /// R-Q4b: the Reading font field shows the face, or the named family.
    #[test]
    fn the_reading_font_field_shows_face_or_family() {
        let mut s = Settings::default();
        assert_eq!(reading_label(&s), "Serif");
        s.reading_face = crate::settings::ReadingFace::Sans;
        assert_eq!(reading_label(&s), "Sans");
        s.body_font = Some("Georgia".into());
        assert_eq!(reading_label(&s), "Georgia");
    }

    #[test]
    fn text_spacing_steps_land_on_the_evidence_values() {
        let mut v = 0.0;
        let mut seen = Vec::new();
        for _ in 0..8 {
            v = spacing_step(v, 1);
            seen.push((v * 100.0).round() as i32);
        }
        assert_eq!(seen, [6, 12, 18, 24, 30, 36, 36, 36]);
        assert_eq!(spacing_step(0.0, -1), 0.0);
        assert!((spacing_step(0.18, -1) - 0.12).abs() < 1e-6);
    }

    /// R-Q4d: every built-in name fits its 88 px swatch at 12 px, untruncated.
    #[test]
    fn built_in_theme_names_fit_their_swatches() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let mut out = ctx.run_ui(Default::default(), |ui| {
            for k in crate::theme::ThemeKind::ALL {
                let w = ui.fonts_mut(|f| {
                    f.layout_no_wrap(k.label().into(), FontId::proportional(12.0), Color32::WHITE)
                        .size()
                        .x
                });
                assert!(w <= 88.0 - 8.0, "{} is {w:.0} px", k.label());
            }
        });
        out.textures_delta.clear();
    }

    #[test]
    fn unfold_eases_to_one_and_is_instant_without_animations() {
        assert_eq!(unfold(0.0, true), 0.0);
        assert!(unfold(UNFOLD / 2.0, true) > 0.5);
        assert_eq!(unfold(UNFOLD, true), 1.0);
        assert_eq!(unfold(5.0, true), 1.0);
        assert_eq!(unfold(0.0, false), 1.0);
    }

    /// Review 02 S2 and review 05 B2: picking a font in its list is not a click
    /// outside the popup. Driven with in-process pointer events.
    #[test]
    fn picking_a_font_keeps_the_popup_open() {
        let ctx = egui::Context::default();
        let mut s = Settings::default();
        let pal = crate::theme::builtin(&s.theme);
        let mut fonts = Available::default();
        fonts.body.push(Found {
            name: "Zed Test".into(),
            files: [None, None, None, None],
        });
        let anchor = Rect::from_min_size(pos2(1068.0, 868.0), vec2(32.0, 32.0));
        let mut popup: Option<Popup> = None;
        // Returns (the popup reports a click outside, a list is open).
        let mut frame = |events: Vec<Event>, s: &mut Settings| -> (bool, bool) {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, 900.0))),
                events,
                focused: true,
                ..Default::default()
            };
            let mut r = (false, false);
            let mut full = ctx.run_ui(input, |ui| {
                let ctx = ui.ctx().clone();
                let p = popup.get_or_insert_with(|| Popup::open(&ctx, anchor, true));
                let mut actions = Vec::new();
                let outside = show(&ctx, s, &fonts, p, &pal, &mut actions);
                r = (outside, egui::Popup::is_any_open(&ctx));
            });
            full.textures_delta.clear();
            r
        };
        let mut click = |at: egui::Pos2, s: &mut Settings| -> (bool, bool) {
            let button = |pressed| Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            frame(vec![Event::PointerMoved(at)], s);
            frame(vec![], s);
            frame(vec![button(true)], s);
            let r = frame(vec![button(false)], s);
            let after = frame(vec![], s);
            (r.0 || after.0, after.1)
        };
        // Find the reading font button: the second place a click opens a list,
        // after the Profile row's (always shown, R-Q4f).
        let x = 1010.0;
        let mut lists = Vec::new();
        let mut y = 60.0;
        while y < 860.0 && lists.len() < 2 {
            if click(pos2(x, y), &mut s).1 {
                lists.push(y);
                assert!(!click(pos2(x, y), &mut s).1, "the list did not close");
                y += 30.0;
            }
            y += 5.0;
        }
        let by = *lists.get(1).expect("no font list opened");
        // Click below (then above) the button until the family is chosen.
        let mut picked = None;
        let offsets = (2..40)
            .map(|n| n as f32 * 4.0)
            .chain((2..40).map(|n| n as f32 * -4.0));
        for dy in offsets {
            if !click(pos2(x, by), &mut s).1 {
                assert!(click(pos2(x, by), &mut s).1, "the list did not reopen");
            }
            let (outside, _) = click(pos2(x, by + dy), &mut s);
            if s.body_font.as_deref() == Some("Zed Test") {
                picked = Some(outside);
                break;
            }
        }
        let outside = picked.expect("the family was never picked");
        assert!(!outside, "picking a font closed the settings popup");
    }

    /// The drive report's S1: a dropdown opened by a click whose press and
    /// release land in one frame draws above the popup, also after the popup
    /// closed and opened again (it once opened behind it, so every list
    /// looked dead after "Run setup again").
    #[test]
    fn a_list_opens_above_the_popup_after_a_reopen() {
        let ctx = egui::Context::default();
        let mut s = Settings {
            animations: Animations::Off,
            ..Settings::default()
        };
        let pal = crate::theme::builtin(&s.theme);
        let fonts = Available::default();
        let anchor = Rect::from_min_size(pos2(1068.0, 868.0), vec2(32.0, 32.0));
        let mut popup = Popup::open(&ctx, anchor, true);
        let mut frame = |events: Vec<Event>, mut popup: Option<&mut Popup>| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, 900.0))),
                events,
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                if let Some(p) = popup.as_deref_mut() {
                    show(ui.ctx(), &mut s, &fonts, p, &pal, &mut Vec::new());
                }
            });
            full.textures_delta.clear();
            full.shapes
        };
        fn find(shapes: &[egui::epaint::ClippedShape], want: &str) -> Option<egui::Pos2> {
            fn walk(s: &egui::Shape, want: &str) -> Option<egui::Pos2> {
                match s {
                    egui::Shape::Text(t) if t.galley.text() == want => {
                        Some(t.visual_bounding_rect().center())
                    }
                    egui::Shape::Vec(v) => v.iter().find_map(|s| walk(s, want)),
                    _ => None,
                }
            }
            shapes.iter().find_map(|c| walk(&c.shape, want))
        }
        // Press and release in one frame, as a quick click often arrives.
        let click = |at: egui::Pos2| {
            let b = |pressed| Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            vec![Event::PointerMoved(at), b(true), b(false)]
        };
        let mut shapes = Vec::new();
        for _ in 0..4 {
            shapes = frame(vec![], Some(&mut popup));
        }
        let field = find(&shapes, "None").expect("no Profile field");
        frame(click(field), Some(&mut popup));
        frame(vec![], Some(&mut popup));
        assert!(egui::Popup::is_any_open(&ctx), "the list did not open");
        frame(click(field), Some(&mut popup));
        frame(vec![], None);
        frame(vec![], None);
        let mut popup = Popup::open(&ctx, anchor, true);
        for _ in 0..4 {
            frame(vec![], Some(&mut popup));
        }
        frame(click(field), Some(&mut popup));
        frame(vec![], Some(&mut popup));
        let shapes = frame(vec![], Some(&mut popup));
        assert!(egui::Popup::is_any_open(&ctx), "the list did not reopen");
        let item = find(&shapes, crate::config::profiles::WIDE).expect("no list item");
        let top = ctx.layer_id_at(item).map(|l| l.id);
        assert_ne!(
            top,
            Some(Id::unique("settings-popup")),
            "the list is behind the popup"
        );
    }

    /// Drive S2 and S23: All settings opens at its top with the keyboard in
    /// its search field, however far it was scrolled before.
    #[test]
    fn all_settings_opens_at_its_top_on_the_search_field() {
        let ctx = egui::Context::default();
        let mut s = Settings {
            animations: Animations::Off,
            ..Settings::default()
        };
        let pal = crate::theme::builtin(&s.theme);
        let fonts = Available::default();
        let anchor = Rect::from_min_size(pos2(1068.0, 868.0), vec2(32.0, 32.0));
        let mut popup = Popup::open(&ctx, anchor, true);
        popup.page = crate::settings_more::Page::Main;
        let mut frame = |events: Vec<Event>, p: &mut Popup| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, 900.0))),
                events,
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                show(ui.ctx(), &mut s, &fonts, p, &pal, &mut Vec::new());
            });
            full.textures_delta.clear();
            // Whether the first group's title shows: the rows' top in view.
            full.shapes.iter().any(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.text() == "Look" => {
                    let r = t.visual_bounding_rect();
                    c.clip_rect.contains_rect(r) && p.rect().contains_rect(r)
                }
                _ => false,
            })
        };
        for _ in 0..4 {
            frame(vec![], &mut popup);
        }
        popup.page = crate::settings_more::Page::All;
        for _ in 0..3 {
            frame(vec![], &mut popup);
        }
        let field = crate::settings_more::filter_field();
        let at_top = ctx.read_response(field).expect("no search field").rect;
        let inside = popup.rect().center();
        frame(vec![Event::PointerMoved(inside)], &mut popup);
        frame(
            vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, -2000.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            }],
            &mut popup,
        );
        let mut look = true;
        for _ in 0..30 {
            look = frame(vec![], &mut popup);
        }
        assert!(!look, "the wheel did not scroll the page");
        // Drive R3-6: the search field stays pinned above the rows.
        let scrolled = ctx.read_response(field).expect("no search field").rect;
        assert_eq!(scrolled, at_top, "the search field scrolled away");
        // Closed, then opened straight on All settings (setup's way in).
        let mut popup = Popup::open(&ctx, anchor, true);
        popup.page = crate::settings_more::Page::All;
        for _ in 0..4 {
            look = frame(vec![], &mut popup);
        }
        assert!(look, "All settings reopened scrolled");
        popup.page = crate::settings_more::Page::Main;
        for _ in 0..3 {
            frame(vec![], &mut popup);
        }
        popup.page = crate::settings_more::Page::All;
        for _ in 0..4 {
            frame(vec![], &mut popup);
        }
        assert_eq!(
            ctx.memory(|m| m.focused()),
            Some(field),
            "not on the search field"
        );
    }

    /// R-Q14 (drive S11c): All settings holds still: the search field and the
    /// popup's frame keep one rect with no query, a query and a query that
    /// matches nothing, with the bar at the bottom and at the top.
    #[test]
    fn all_settings_holds_still_while_filtering() {
        for at_bottom in [true, false] {
            let ctx = egui::Context::default();
            crate::fonts::install(&ctx, None, None);
            let mut s = Settings {
                animations: Animations::Off,
                ..Settings::default()
            };
            let pal = crate::theme::builtin(&s.theme);
            let fonts = Available::default();
            let y = if at_bottom { 568.0 } else { 0.0 };
            let anchor = Rect::from_min_size(pos2(668.0, y), vec2(32.0, 32.0));
            let mut popup = Popup::open(&ctx, anchor, at_bottom);
            popup.page = crate::settings_more::Page::All;
            let mut seen = Vec::new();
            for query in ["", "save", "zzzz", ""] {
                // Enough frames for the scroll bar's fade to settle.
                for _ in 0..20 {
                    ctx.data_mut(|d| d.insert_temp(Id::unique("more-filter"), query.to_owned()));
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(700.0, 600.0),
                        )),
                        ..Default::default()
                    };
                    let mut full = ctx.run_ui(input, |ui| {
                        show(ui.ctx(), &mut s, &fonts, &mut popup, &pal, &mut Vec::new());
                    });
                    full.textures_delta.clear();
                }
                let field = ctx
                    .read_response(crate::settings_more::filter_field())
                    .expect("no search field")
                    .rect;
                seen.push((query, field, popup.rect()));
            }
            for (q, field, frame) in &seen[1..] {
                assert_eq!(
                    (*field, *frame),
                    (seen[0].1, seen[0].2),
                    "bar at bottom {at_bottom}: {q:?} moved the field or the frame"
                );
            }
        }
    }

    /// Drive S23: All settings reopened on an old search has it selected,
    /// so typing replaces it instead of adding to it.
    #[test]
    fn reopened_all_settings_selects_the_old_search() {
        let ctx = egui::Context::default();
        let mut s = Settings {
            animations: Animations::Off,
            ..Settings::default()
        };
        let pal = crate::theme::builtin(&s.theme);
        let fonts = Available::default();
        let anchor = Rect::from_min_size(pos2(1068.0, 868.0), vec2(32.0, 32.0));
        let mut frame = |events: Vec<Event>, p: &mut Popup| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, 900.0))),
                events,
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                show(ui.ctx(), &mut s, &fonts, p, &pal, &mut Vec::new());
            });
            full.textures_delta.clear();
        };
        let mut popup = Popup::open(&ctx, anchor, true);
        popup.page = crate::settings_more::Page::All;
        for _ in 0..4 {
            frame(vec![], &mut popup);
        }
        frame(vec![Event::Text("save".into())], &mut popup);
        frame(vec![], &mut popup);
        let query = || ctx.data(|d| d.get_temp::<String>(Id::unique("more-filter")));
        assert_eq!(
            query().as_deref(),
            Some("save"),
            "the search took no typing"
        );
        let mut popup = Popup::open(&ctx, anchor, true);
        popup.page = crate::settings_more::Page::All;
        for _ in 0..4 {
            frame(vec![], &mut popup);
        }
        frame(vec![Event::Text("zoom".into())], &mut popup);
        frame(vec![], &mut popup);
        assert_eq!(
            query().as_deref(),
            Some("zoom"),
            "typing added to the old search"
        );
    }

    /// Drive S10: Tab never leaves the focused control under a fade; it
    /// scrolls fully clear of it.
    #[test]
    fn a_focused_control_scrolls_clear_of_the_fades() {
        let ctx = egui::Context::default();
        let mut s = Settings {
            animations: Animations::Off,
            ..Settings::default()
        };
        let pal = crate::theme::builtin(&s.theme);
        let fonts = Available::default();
        let anchor = Rect::from_min_size(pos2(1068.0, 568.0), vec2(32.0, 32.0));
        let mut popup = Popup::open(&ctx, anchor, true);
        popup.page = crate::settings_more::Page::Main;
        let mut frame = |tab: bool, p: &mut Popup| {
            let events = match tab {
                true => vec![Event::Key {
                    key: Key::Tab,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                false => vec![],
            };
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, 600.0))),
                events,
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                show(ui.ctx(), &mut s, &fonts, p, &pal, &mut Vec::new());
            });
            full.textures_delta.clear();
        };
        for _ in 0..4 {
            frame(false, &mut popup);
        }
        for n in 0..40 {
            frame(true, &mut popup);
            for _ in 0..20 {
                frame(false, &mut popup);
            }
            let Some(r) = ctx
                .memory(|m| m.focused())
                .and_then(|id| ctx.read_response(id))
            else {
                continue;
            };
            for f in popup.fades.iter().flatten() {
                let overlap = r.rect.intersect(*f);
                assert!(
                    overlap.height() < 1.0,
                    "stop {n} at {:?} sits under the fade {f:?}",
                    r.rect
                );
            }
        }
    }

    /// Drive N5: a control too wide for the row never covers its label: the
    /// label wraps in the room left of it, 8 pt clear, every word drawn.
    #[test]
    fn a_wide_control_never_covers_its_label() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let pal = crate::theme::builtin("Light");
        let label = "Space above other headings";
        // A narrow control leaves the label on one line; a wide one wraps it.
        for (wide, lines) in [(60.0, 1), (230.0, 4)] {
            let mut control = Rect::NOTHING;
            let mut shapes = Vec::new();
            for _ in 0..2 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(WIDTH, 400.0))),
                    ..Default::default()
                };
                let mut full = ctx.run_ui(input, |ui| {
                    let c = Ctx {
                        pal: &pal,
                        ring: false,
                        first: false,
                        stops: Default::default(),
                    };
                    row(ui, &c, label, |ui| {
                        control = ui.allocate_exact_size(vec2(wide, 24.0), Sense::hover()).0;
                    });
                });
                full.textures_delta.clear();
                shapes = full.shapes;
            }
            let words: Vec<(String, Rect)> = (shapes.iter())
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) => Some((
                        t.galley.text().to_owned(),
                        t.visual_bounding_rect().intersect(c.clip_rect),
                    )),
                    _ => None,
                })
                .collect();
            let text: String = words.iter().map(|(t, _)| t.as_str()).collect();
            assert_eq!(text.replace('\n', " "), label, "{words:?}");
            let rows: usize = (shapes.iter())
                .map(|c| match &c.shape {
                    egui::Shape::Text(t) => t.galley.rows.len(),
                    _ => 0,
                })
                .sum();
            assert_eq!(rows, lines, "{wide}: {words:?}");
            for (t, r) in &words {
                assert!(
                    r.right() <= control.left() - 8.0 + 0.5,
                    "{t:?} at {r:?} runs under the control at {control:?}"
                );
            }
        }
    }

    /// Drive S9: when the page scrolls, the rows never run under the scroll
    /// bar. Since review 6 A7 the bar floats beside the rows (in the panel's
    /// margin since review 12 N1), so the check is that the bar starts clear
    /// of the shortcuts, at least 2 px, rather than that the rows narrow.
    #[test]
    fn rows_make_room_for_the_scroll_bar() {
        let right_edge = |h: f32| {
            let ctx = egui::Context::default();
            let mut s = Settings {
                animations: Animations::Off,
                ..Settings::default()
            };
            let pal = crate::theme::builtin(&s.theme);
            let fonts = Available::default();
            let anchor = Rect::from_min_size(pos2(1068.0, h - 32.0), vec2(32.0, 32.0));
            let mut popup = Popup::open(&ctx, anchor, true);
            popup.page = crate::settings_more::Page::Main;
            let mut shapes = Vec::new();
            for _ in 0..5 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, h))),
                    ..Default::default()
                };
                let mut full = ctx.run_ui(input, |ui| {
                    show(ui.ctx(), &mut s, &fonts, &mut popup, &pal, &mut Vec::new());
                });
                full.textures_delta.clear();
                shapes = full.shapes;
            }
            fn walk(s: &egui::Shape, out: &mut f32) {
                match s {
                    egui::Shape::Text(t) if t.galley.text() == "Ctrl+N" => {
                        *out = out.max(t.visual_bounding_rect().right());
                    }
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                    _ => {}
                }
            }
            let mut x = 0.0;
            shapes.iter().for_each(|c| walk(&c.shape, &mut x));
            let bar = popup_scroll(&pal);
            // Rows hidden below: the page scrolls.
            let scrolls = popup.fades[1].is_some();
            (
                x,
                popup.view.right() - bar.bar_outer_margin - bar.bar_width,
                scrolls,
            )
        };
        let (short, bar, scrolls) = right_edge(500.0);
        assert!(scrolls, "the 500 px window did not scroll");
        assert!(
            short <= bar - 2.0,
            "rows end at {short}, the bar starts at {bar}"
        );
    }

    /// Round-10 review K2: a page with rows below the fold shows its scroll
    /// bar at rest, so the fold reads as more to come even when it falls
    /// between two rows and the fade has nothing to dim.
    #[test]
    fn an_overflowing_popup_shows_its_scroll_bar_at_rest() {
        let ctx = egui::Context::default();
        let mut s = Settings {
            animations: Animations::Off,
            ..Settings::default()
        };
        let pal = crate::theme::builtin(&s.theme);
        let fonts = Available::default();
        let h = 500.0;
        let anchor = Rect::from_min_size(pos2(1068.0, h - 32.0), vec2(32.0, 32.0));
        let mut popup = Popup::open(&ctx, anchor, true);
        popup.page = crate::settings_more::Page::Main;
        let mut shapes = Vec::new();
        for _ in 0..5 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, h))),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                show(ui.ctx(), &mut s, &fonts, &mut popup, &pal, &mut Vec::new());
            });
            full.textures_delta.clear();
            shapes = full.shapes;
        }
        assert!(popup.fades[1].is_some(), "the 500 px window did not scroll");
        let v = popup.view;
        let bar = shapes.iter().any(|c| match &c.shape {
            egui::Shape::Rect(r) => {
                r.fill.a() > 0
                    && r.rect.width() <= popup_scroll(&pal).bar_width + 0.5
                    && (r.rect.right() - bar_right(v)).abs() <= 2.0
                    && r.rect.top() >= v.top() - 0.5
                    && r.rect.bottom() <= v.bottom() + 0.5
            }
            _ => false,
        });
        assert!(bar, "no scroll bar shows in {v:?}");
    }

    /// Round-11 review M2: in High contrast the bar at rest holds 3:1 on the
    /// popup, the floor for a non-text indicator; the other themes keep the
    /// quiet bar (a recorded taste call).
    #[test]
    fn the_scroll_bar_at_rest_holds_3_to_1_in_high_contrast() {
        use crate::theme::ThemeKind;
        for kind in [ThemeKind::HighContrast, ThemeKind::Dark] {
            let pal = kind.palette();
            let ctx = crate::style::tests::still_ctx(&pal);
            let mut s = Settings {
                animations: Animations::Off,
                ..Settings::default()
            };
            let fonts = Available::default();
            let h = 500.0;
            let anchor = Rect::from_min_size(pos2(1068.0, h - 32.0), vec2(32.0, 32.0));
            let mut popup = Popup::open(&ctx, anchor, true);
            popup.page = crate::settings_more::Page::Main;
            let mut shapes = Vec::new();
            for _ in 0..5 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, h))),
                    ..Default::default()
                };
                let mut full = ctx.run_ui(input, |ui| {
                    show(ui.ctx(), &mut s, &fonts, &mut popup, &pal, &mut Vec::new());
                });
                full.textures_delta.clear();
                shapes = full.shapes;
            }
            let v = popup.view;
            let fill = (shapes.iter())
                .find_map(|c| match &c.shape {
                    egui::Shape::Rect(r)
                        if r.fill.a() > 0
                            && r.rect.width() <= 4.5
                            && (r.rect.right() - bar_right(v)).abs() <= 2.0 =>
                    {
                        Some(r.fill)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{kind:?}: no scroll bar in {v:?}"));
            // Premultiplied fill over the popup's own colour.
            let bg = pal.bar.0;
            let keep = 1.0 - fill.a() as f32 / 255.0;
            let over = |f: u8, b: u8| (f as f32 + b as f32 * keep).round() as u8;
            let seen = Color32::from_rgb(
                over(fill.r(), bg.r()),
                over(fill.g(), bg.g()),
                over(fill.b(), bg.b()),
            );
            let ratio = crate::theme::contrast(seen, bg);
            if kind == ThemeKind::HighContrast {
                assert!(
                    ratio >= 3.0,
                    "High contrast: bar {seen:?} on {bg:?} is {ratio:.2}:1"
                );
            } else {
                assert!(
                    ratio < 3.0,
                    "{kind:?}: the quiet bar changed ({ratio:.2}:1)"
                );
            }
        }
    }

    /// Round-11 review M1: while the page overflows, nothing the rows draw
    /// (text, a card's outline) comes within 4 px of the scroll bar, on the
    /// main page and in All settings, with Wide spacing's longer caption.
    #[test]
    fn rows_keep_clear_of_the_scroll_bar_at_rest() {
        for page in [
            crate::settings_more::Page::Main,
            crate::settings_more::Page::All,
        ] {
            let ctx = egui::Context::default();
            let base = Settings {
                animations: Animations::Off,
                profile: Some(crate::config::profiles::WIDE.to_owned()),
                ..Settings::default()
            };
            let mut s = crate::config::profiles::effective(&base, &mut Vec::new());
            let pal = crate::theme::builtin(&s.theme);
            let fonts = Available::default();
            let h = 500.0;
            let anchor = Rect::from_min_size(pos2(1068.0, h - 32.0), vec2(32.0, 32.0));
            let mut popup = Popup::open(&ctx, anchor, true);
            popup.page = page;
            let mut shapes = Vec::new();
            for _ in 0..5 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, h))),
                    ..Default::default()
                };
                let mut full = ctx.run_ui(input, |ui| {
                    show(ui.ctx(), &mut s, &fonts, &mut popup, &pal, &mut Vec::new());
                });
                full.textures_delta.clear();
                shapes = full.shapes;
            }
            assert!(
                popup.fades[1].is_some(),
                "{page:?}: the page did not scroll"
            );
            let v = popup.view;
            let width = popup_scroll(&pal).bar_width + 0.5;
            let is_bar = |r: &Rect| r.width() <= width && (r.right() - bar_right(v)).abs() <= 2.0;
            let mut bar = None;
            let mut rows: Vec<(String, f32)> = Vec::new();
            let mut all: Vec<egui::Shape> = shapes.into_iter().map(|c| c.shape).collect();
            while let Some(sh) = all.pop() {
                match sh {
                    egui::Shape::Vec(more) => all.extend(more),
                    egui::Shape::Rect(r) if is_bar(&r.rect) && r.fill.a() > 0 => bar = Some(r.rect),
                    egui::Shape::Rect(r) if v.intersects(r.rect) && !is_bar(&r.rect) => {
                        let seen = r.fill.a() > 0 || r.stroke.width > 0.0;
                        if seen && r.rect.width() < v.width() {
                            // Where the stroke lies decides where its ink ends.
                            let out = match r.stroke_kind {
                                StrokeKind::Outside => r.stroke.width,
                                StrokeKind::Middle => r.stroke.width / 2.0,
                                StrokeKind::Inside => 0.0,
                            };
                            let edge = r.rect.right() + out;
                            rows.push((format!("rect {:?}", r.rect), edge));
                        }
                    }
                    egui::Shape::Text(t) => {
                        let b = t.visual_bounding_rect();
                        if v.intersects(b) {
                            rows.push((t.galley.text().to_owned(), b.right()));
                        }
                    }
                    _ => {}
                }
            }
            let bar = bar.unwrap_or_else(|| panic!("{page:?}: no scroll bar in {v:?}"));
            for (what, right) in rows {
                assert!(
                    right <= bar.left() - 4.0,
                    "{page:?}: {what:?} ends at {right}, the bar starts at {}",
                    bar.left()
                );
            }
        }
    }
    /// Review 13 N2: a footer row, with no scroll bar beside it, keeps its
    /// highlight even in the panel: as far from the right edge as the left.
    #[cfg(debug_assertions)] // reads widget info, which egui keeps only with debug assertions
    #[test]
    fn a_footer_row_highlight_sits_evenly() {
        let ctx = egui::Context::default();
        #[cfg(debug_assertions)] // the field exists only with debug assertions
        ctx.global_style_mut(|st| st.debug.show_interactive_widgets = true);
        let mut s = Settings {
            animations: Animations::Off,
            ..Settings::default()
        };
        let pal = crate::theme::builtin(&s.theme);
        let fonts = Available::default();
        let h = 500.0;
        let anchor = Rect::from_min_size(pos2(1068.0, h - 32.0), vec2(32.0, 32.0));
        let mut popup = Popup::open(&ctx, anchor, true);
        popup.page = crate::settings_more::Page::Main;
        let ring = style::focus_stroke(&pal);
        for step in 0..60 {
            let mut shapes = Vec::new();
            for f in 0..3 {
                let events = if f == 0 && step > 0 {
                    vec![Event::Key {
                        key: Key::Tab,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }]
                } else {
                    vec![]
                };
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, h))),
                    events,
                    focused: true,
                    ..Default::default()
                };
                let mut full = ctx.run_ui(input, |ui| {
                    show(ui.ctx(), &mut s, &fonts, &mut popup, &pal, &mut Vec::new());
                });
                full.textures_delta.clear();
                shapes = full.shapes;
            }
            let Some(id) = ctx.memory(|m| m.focused()) else {
                continue;
            };
            let Some((info, at)) = ctx.viewport(|v| {
                let w = &v.prev_pass.widgets;
                Some((w.info(id)?.clone(), w.get(id)?.rect))
            }) else {
                continue;
            };
            if info.label.as_deref() != Some("All settings") {
                continue;
            }
            let mut all: Vec<egui::Shape> = shapes.into_iter().map(|c| c.shape).collect();
            let mut found = None;
            while let Some(sh) = all.pop() {
                match sh {
                    egui::Shape::Vec(more) => all.extend(more),
                    egui::Shape::Rect(r) if r.stroke == ring && r.rect.intersects(at) => {
                        found = Some(r.rect)
                    }
                    _ => {}
                }
            }
            let r = found.expect("no ring on All settings");
            let (left, right) = (r.left() - popup.view.left(), popup.view.right() - r.right());
            assert!(
                (left - right).abs() <= 0.5,
                "All settings ring is {left} from the left, {right} from the right"
            );
            return;
        }
        panic!("Tab never reached All settings");
    }

    /// Round-12 review N1: on an overflowing page, the keyboard-focused
    /// row's fill and focus ring end 4 px or more left of the scroll bar, as
    /// its content does (M1), for every kind of row Tab meets: actions, the
    /// dropdown, the theme cards, steppers and switches.
    #[cfg(debug_assertions)] // reads widget info, which egui keeps only with debug assertions
    #[test]
    fn the_focused_row_keeps_clear_of_the_scroll_bar() {
        let ctx = egui::Context::default();
        #[cfg(debug_assertions)] // the field exists only with debug assertions
        ctx.global_style_mut(|st| st.debug.show_interactive_widgets = true);
        let mut s = Settings {
            animations: Animations::Off,
            ..Settings::default()
        };
        let pal = crate::theme::builtin(&s.theme);
        let fonts = Available::default();
        let h = 500.0;
        let anchor = Rect::from_min_size(pos2(1068.0, h - 32.0), vec2(32.0, 32.0));
        let mut popup = Popup::open(&ctx, anchor, true);
        popup.page = crate::settings_more::Page::Main;
        let ring = style::focus_stroke(&pal);
        let mut kinds = std::collections::BTreeSet::new();
        for step in 0..40 {
            let mut shapes = Vec::new();
            for f in 0..3 {
                let events = if f == 0 && step > 0 {
                    vec![Event::Key {
                        key: Key::Tab,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }]
                } else {
                    vec![]
                };
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, h))),
                    events,
                    focused: true,
                    ..Default::default()
                };
                let mut full = ctx.run_ui(input, |ui| {
                    show(ui.ctx(), &mut s, &fonts, &mut popup, &pal, &mut Vec::new());
                });
                full.textures_delta.clear();
                shapes = full.shapes;
            }
            assert!(
                popup.fades.iter().any(Option::is_some),
                "the page did not scroll"
            );
            let Some(id) = ctx.memory(|m| m.focused()) else {
                continue;
            };
            let Some((info, at)) = ctx.viewport(|v| {
                let w = &v.prev_pass.widgets;
                Some((w.info(id)?.clone(), w.get(id)?.rect))
            }) else {
                continue;
            };
            let v = popup.view;
            if !v.contains_rect(at) {
                continue;
            }
            let width = popup_scroll(&pal).bar_width + 0.5;
            let is_bar = |r: &Rect| r.width() <= width && (r.right() - bar_right(v)).abs() <= 2.0;
            let mut bar = None;
            let mut edges: Vec<(String, f32)> = Vec::new();
            let mut all: Vec<egui::Shape> = shapes.into_iter().map(|c| c.shape).collect();
            while let Some(sh) = all.pop() {
                match sh {
                    egui::Shape::Vec(more) => all.extend(more),
                    egui::Shape::Rect(r) if is_bar(&r.rect) && r.fill.a() > 0 => bar = Some(r.rect),
                    egui::Shape::Rect(r) if r.stroke == ring && v.intersects(r.rect) => {
                        let out = match r.stroke_kind {
                            StrokeKind::Outside => r.stroke.width,
                            StrokeKind::Middle => r.stroke.width / 2.0,
                            StrokeKind::Inside => 0.0,
                        };
                        edges.push((format!("ring {:?}", r.rect), r.rect.right() + out));
                    }
                    egui::Shape::Rect(r)
                        if r.fill.a() > 0
                            && !is_bar(&r.rect)
                            && r.rect.intersects(at)
                            && r.rect.width() <= v.width() =>
                    {
                        edges.push((format!("fill {:?}", r.rect), r.rect.right()));
                    }
                    _ => {}
                }
            }
            let bar = bar.unwrap_or_else(|| panic!("no scroll bar in {v:?}"));
            assert!(
                edges.iter().any(|(w, _)| w.starts_with("ring")),
                "no ring on the focused {:?} {:?}",
                info.role,
                info.label
            );
            kinds.insert(format!("{:?}", info.role));
            for (what, right) in edges {
                assert!(
                    right <= bar.left() - 4.0,
                    "focused {:?} {:?}: {what} ends at {right}, the bar starts at {} ({bar:?})",
                    info.role,
                    info.label,
                    bar.left()
                );
            }
        }
        for want in ["Button", "ComboBox", "RadioButton", "Switch"] {
            assert!(kinds.contains(want), "Tab never met a {want}: {kinds:?}");
        }
    }

    /// Every widget the popup drew last frame: its role, label and rect.
    fn widgets(ctx: &egui::Context) -> Vec<(egui::Role, String, Rect)> {
        widget_infos(ctx)
            .into_iter()
            .map(|(i, r)| (i.role, i.label.unwrap_or_default(), r))
            .collect()
    }

    /// Where the popup's scroll bar ends: past the rows' view by its negative
    /// outer margin (review 12 N1).
    fn bar_right(view: Rect) -> f32 {
        let pal = crate::theme::builtin("Light");
        view.right() - popup_scroll(&pal).bar_outer_margin
    }

    fn widget_infos(ctx: &egui::Context) -> Vec<(egui::WidgetInfo, Rect)> {
        ctx.viewport(|v| {
            let w = &v.prev_pass.widgets;
            (w.layers())
                .filter(|(l, _)| l.id == Id::unique("settings-popup"))
                .flat_map(|(_, rs)| rs.iter())
                .filter_map(|r| Some((w.info(r.id)?.clone(), r.rect)))
                .collect()
        })
    }

    /// Draws the main page in a window `h` tall for five frames; returns the
    /// context and the popup.
    fn main_page(h: f32, s: &mut Settings) -> (egui::Context, Popup) {
        let ctx = egui::Context::default();
        crate::config::runtime::Runtime::load_from(None)
            .0
            .publish(&ctx);
        // Keeps each widget's role and label for `widgets`.
        #[cfg(debug_assertions)] // the field exists only with debug assertions
        ctx.global_style_mut(|st| st.debug.show_interactive_widgets = true);
        s.animations = Animations::Off;
        let pal = crate::theme::builtin(&s.theme);
        let fonts = Available::default();
        let anchor = Rect::from_min_size(pos2(1068.0, h - 32.0), vec2(32.0, 32.0));
        let mut popup = Popup::open(&ctx, anchor, true);
        popup.page = crate::settings_more::Page::Main;
        for _ in 0..5 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, h))),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                show(ui.ctx(), s, &fonts, &mut popup, &pal, &mut Vec::new());
            });
            full.textures_delta.clear();
        }
        (ctx, popup)
    }

    /// Drive S8, S16, S20 (and a11y AE-10): in a short window (600 by 400,
    /// or the 400% zoom's 200 points) the pinned footer gives up room to the
    /// rows, and the popup's far edge keeps 6 to 8 px from the window's.
    #[test]
    fn a_short_window_keeps_rows_in_view() {
        for (h, rows) in [(400.0, 10.0), (200.0, 2.6), (720.0, 18.0)] {
            let (_, popup) = main_page(h, &mut Settings::default());
            let view = popup.view.height();
            assert!(view >= rows * ROW_H, "{h}: {view} pt of rows");
            assert!(
                popup.footer.top() >= popup.view.bottom(),
                "{h}: footer over rows"
            );
            let gap = popup.rect().top();
            assert!((6.0..=8.5).contains(&gap), "{h}: {gap} px from the top");
        }
    }

    /// Drive S4: Zoom + stays under the pointer as the zoom it sets rescales
    /// the popup, so a second click steps again.
    #[cfg(debug_assertions)] // reads widget info, which egui keeps only with debug assertions
    #[test]
    fn zoom_plus_stays_under_the_pointer() {
        let ctx = egui::Context::default();
        #[cfg(debug_assertions)] // the field exists only with debug assertions
        ctx.global_style_mut(|st| st.debug.show_interactive_widgets = true);
        let mut s = Settings {
            animations: Animations::Off,
            ..Settings::default()
        };
        let pal = crate::theme::builtin(&s.theme);
        let fonts = Available::default();
        let (w, h) = (1100.0, 800.0);
        let mut popup: Option<Popup> = None;
        // Pixels to points at the zoom of the frame; the corner moves with it,
        // as the app's does.
        let mut frame = |events: Vec<Event>, s: &mut Settings| {
            let z = s.zoom;
            if (ctx.zoom_factor() - z).abs() > 1e-4 {
                ctx.set_zoom_factor(z);
            }
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(w, h) / z)),
                events,
                ..Default::default()
            };
            let anchor = Rect::from_min_size(pos2(w / z - 32.0, h / z - 32.0), vec2(32.0, 32.0));
            let mut full = ctx.run_ui(input, |ui| {
                let p = popup.get_or_insert_with(|| Popup::open(ui.ctx(), anchor, true));
                p.page = crate::settings_more::Page::Main;
                p.follow(anchor, true);
                show(ui.ctx(), s, &fonts, p, &pal, &mut Vec::new());
            });
            full.textures_delta.clear();
        };
        for _ in 0..5 {
            frame(vec![], &mut s);
        }
        let plus_px = |ctx: &egui::Context| {
            let r = (widget_infos(ctx).into_iter())
                .find(|(i, _)| i.label.as_deref() == Some("Larger zoom"))
                .expect("no Zoom +")
                .1;
            r.center() * ctx.zoom_factor()
        };
        let at = plus_px(&ctx);
        let click = |px: egui::Pos2, z: f32| {
            let p = px / z;
            let b = |pressed| Event::PointerButton {
                pos: p,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            vec![Event::PointerMoved(p), b(true), b(false)]
        };
        let z = s.zoom;
        frame(click(at, z), &mut s);
        assert!(s.zoom > z, "Zoom + did not step");
        for _ in 0..6 {
            frame(vec![], &mut s);
        }
        // Across, the button keeps its 6 pt from the corner, which grows
        // with the zoom: within half its width.
        let now = plus_px(&ctx);
        assert!(
            (now.y - at.y).abs() < 3.0 && (now.x - at.x).abs() < 11.0,
            "Zoom + moved from {at:?} to {now:?} px"
        );
    }

    /// Review 6 A7: the popup's trailing elements (shortcuts, dropdowns,
    /// thumbnails, steppers, row chevrons, "Copy prompt") end on one line,
    /// as far in from the panel's right edge as the labels start from its
    /// left (12 px inside the 1 px outline), scrolling or not.
    #[cfg(debug_assertions)] // reads widget info, which egui keeps only with debug assertions
    #[test]
    fn trailing_elements_share_one_right_inset() {
        for h in [1400.0, 500.0] {
            let ctx = egui::Context::default();
            crate::config::runtime::Runtime::load_from(None)
                .0
                .publish(&ctx);
            #[cfg(debug_assertions)] // the field exists only with debug assertions
            ctx.global_style_mut(|st| st.debug.show_interactive_widgets = true);
            let mut s = Settings {
                animations: Animations::Off,
                ..Settings::default()
            };
            let pal = crate::theme::builtin(&s.theme);
            let fonts = Available::default();
            let anchor = Rect::from_min_size(pos2(1068.0, h - 32.0), vec2(32.0, 32.0));
            let mut popup = Popup::open(&ctx, anchor, true);
            popup.page = crate::settings_more::Page::Main;
            let mut shapes = Vec::new();
            for _ in 0..5 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, h))),
                    ..Default::default()
                };
                let mut full = ctx.run_ui(input, |ui| {
                    show(ui.ctx(), &mut s, &fonts, &mut popup, &pal, &mut Vec::new());
                });
                full.textures_delta.clear();
                shapes = full.shapes;
            }
            let left = (shapes.iter())
                .find_map(|c| match &c.shape {
                    egui::Shape::Text(t) if t.galley.text() == "New" => Some(t.pos.x),
                    _ => None,
                })
                .expect("no New row");
            let line = popup.rect.right() - (left - popup.rect.left());
            let mut ends: Vec<(String, f32)> = Vec::new();
            for c in &shapes {
                match &c.shape {
                    egui::Shape::Text(t)
                        if ["Ctrl+N", "Copy prompt"].contains(&t.galley.text()) =>
                    {
                        // The text's own box: ink stops short of it by a side bearing.
                        let right = t.pos.x + t.galley.rect.right();
                        ends.push((t.galley.text().into(), right));
                    }
                    // The forward chevrons of "All settings" and "Run setup again".
                    egui::Shape::LineSegment { points, .. } if points[0].x > line - 20.0 => {
                        let x = points[0].x.max(points[1].x);
                        let d = points[1] - points[0];
                        if d.x.abs() > 1.0 && d.y.abs() > 1.0 {
                            ends.push(("chevron".into(), x));
                        }
                    }
                    _ => {}
                }
            }
            for (i, r) in widget_infos(&ctx) {
                let tall = r.height() > 40.0;
                let name = match (i.role, i.label.as_deref()) {
                    (egui::Role::ComboBox, _) => "dropdown",
                    // The last of each row of three.
                    (egui::Role::RadioButton, _) if tall && r.right() > line - 40.0 => "thumbnail",
                    (_, Some("Larger text")) => "stepper",
                    _ => continue,
                };
                ends.push((name.into(), r.right()));
            }
            for want in [
                "Ctrl+N",
                "Copy prompt",
                "chevron",
                "dropdown",
                "thumbnail",
                "stepper",
            ] {
                assert!(
                    ends.iter().any(|(n, _)| n == want),
                    "no {want} at {h}: {ends:?}"
                );
            }
            let off: Vec<_> = (ends.iter())
                .filter(|(_, x)| (x - line).abs() > 0.75)
                .collect();
            assert!(off.is_empty(), "off the {line} line at {h}: {off:?}");
        }
    }

    /// Review 6 A7 on All settings: the search field ends on the rows' line,
    /// where a changed row's Reset ends (Profile's dropdown stops before the
    /// Reset column since final review F3).
    #[cfg(debug_assertions)] // reads widget info, which egui keeps only with debug assertions
    #[test]
    fn all_settings_search_ends_on_the_rows_line() {
        let ctx = egui::Context::default();
        crate::config::runtime::Runtime::load_from(None)
            .0
            .publish(&ctx);
        #[cfg(debug_assertions)] // the field exists only with debug assertions
        ctx.global_style_mut(|st| st.debug.show_interactive_widgets = true);
        let mut s = Settings {
            animations: Animations::Off,
            ..Settings::default()
        };
        let pal = crate::theme::builtin(&s.theme);
        let fonts = Available::default();
        let anchor = Rect::from_min_size(pos2(1068.0, 868.0), vec2(32.0, 32.0));
        let mut popup = Popup::open(&ctx, anchor, true);
        popup.page = crate::settings_more::Page::All;
        for _ in 0..5 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, 900.0))),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                show(ui.ctx(), &mut s, &fonts, &mut popup, &pal, &mut Vec::new());
            });
            full.textures_delta.clear();
        }
        let field = ctx
            .read_response(crate::settings_more::filter_field())
            .expect("no search field")
            .rect;
        // Animations Off is a change: its row shows Reset.
        let reset = (widget_infos(&ctx).into_iter())
            .find(|(i, _)| i.label.as_deref() == Some("Reset"))
            .expect("no Reset")
            .1;
        assert!(
            (field.right() - reset.right()).abs() < 0.75,
            "field ends at {}, Reset at {}",
            field.right(),
            reset.right()
        );
    }

    /// Drive S21: the theme thumbnails end on the dropdowns' right edge.
    #[test]
    fn the_thumbnails_end_on_the_dropdowns_edge() {
        for h in [1400.0, 500.0] {
            let (ctx, _) = main_page(h, &mut Settings::default());
            let w = widgets(&ctx);
            // Thumbnails are the radio buttons taller than a row.
            let right = |role: egui::Role| {
                (w.iter())
                    .filter(|(r, _, rect)| {
                        *r == role && (role != egui::Role::RadioButton || rect.height() > 40.0)
                    })
                    .map(|(_, _, rect)| rect.right())
                    .fold(f32::MIN, f32::max)
            };
            let (grid, combo) = (right(egui::Role::RadioButton), right(egui::Role::ComboBox));
            assert!(
                (grid - combo).abs() < 1.0,
                "grid ends at {grid}, dropdowns at {combo} ({h})"
            );
        }
    }

    /// Final review G6: in the popup the Profile caption groups with its
    /// field: the theme cards start a group step further below it than the
    /// caption sits under the field (it was 5 px under, 6 px above them).
    #[test]
    fn the_profile_caption_groups_with_its_field() {
        let mut s = Settings::default();
        let (ctx, mut popup) = main_page(1400.0, &mut s);
        let pal = crate::theme::builtin(&s.theme);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, 1400.0))),
            ..Default::default()
        };
        let mut full = ctx.run_ui(input, |ui| {
            show(
                ui.ctx(),
                &mut s,
                &Available::default(),
                &mut popup,
                &pal,
                &mut Vec::new(),
            );
        });
        full.textures_delta.clear();
        fn walk(shape: &egui::Shape, out: &mut Option<Rect>) {
            match shape {
                egui::Shape::Text(t) if t.galley.text() == crate::settings_more::NO_PROFILE => {
                    *out = Some(t.visual_bounding_rect())
                }
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                _ => {}
            }
        }
        let mut caption = None;
        full.shapes
            .iter()
            .for_each(|c| walk(&c.shape, &mut caption));
        let caption = caption.expect("no Profile caption");
        let w = widgets(&ctx);
        let field = (w.iter())
            .filter(|(r, _, rect)| *r == egui::Role::ComboBox && rect.bottom() <= caption.top())
            .map(|(_, _, rect)| rect.bottom())
            .fold(f32::MIN, f32::max);
        let cards = (w.iter())
            .filter(|(r, _, rect)| *r == egui::Role::RadioButton && rect.height() > 40.0)
            .map(|(_, _, rect)| rect.top())
            .fold(f32::MAX, f32::min);
        let (above, below) = (caption.top() - field, cards - caption.bottom());
        assert!(
            below >= above + crate::style::S2,
            "caption {above} under the field, {below} above the cards"
        );
    }

    /// Drive S6: the chosen theme carries a check badge, so it never reads
    /// as the focus ring, which is an accent outline too.
    #[test]
    fn the_chosen_theme_wears_a_check_badge() {
        let mut s = Settings {
            theme: "Dark".into(),
            ..Settings::default()
        };
        let ctx = egui::Context::default();
        crate::config::runtime::Runtime::load_from(None)
            .0
            .publish(&ctx);
        let pal = crate::theme::builtin("Dark");
        let fonts = Available::default();
        let anchor = Rect::from_min_size(pos2(1068.0, 1368.0), vec2(32.0, 32.0));
        let mut popup = Popup::open(&ctx, anchor, true);
        popup.page = crate::settings_more::Page::Main;
        s.animations = Animations::Off;
        let mut shapes = Vec::new();
        for _ in 0..5 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, 1400.0))),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                show(ui.ctx(), &mut s, &fonts, &mut popup, &pal, &mut Vec::new());
            });
            full.textures_delta.clear();
            shapes = full.shapes;
        }
        fn walk(s: &egui::Shape, accent: Color32, out: &mut Vec<egui::Pos2>) {
            match s {
                egui::Shape::Circle(c) if c.fill == accent => out.push(c.center),
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, accent, out)),
                _ => {}
            }
        }
        let mut badges = Vec::new();
        shapes
            .iter()
            .for_each(|c| walk(&c.shape, pal.accent.0, &mut badges));
        assert_eq!(badges.len(), 1, "badges at {badges:?}");
    }

    /// Drive S17 and S18: a stepper's minus comes before its plus in Tab
    /// order, and the button that would step past the range is dimmed.
    #[cfg(debug_assertions)] // reads widget info, which egui keeps only with debug assertions
    #[test]
    fn steppers_read_left_to_right_and_dim_at_their_ends() {
        let mut s = Settings {
            zoom: *settings::ZOOM.end(),
            ..Settings::default()
        };
        let (ctx, _) = main_page(1400.0, &mut s);
        let w = widget_infos(&ctx);
        let find = |label: &str| {
            (w.iter())
                .find(|(i, _)| i.label.as_deref() == Some(label))
                .unwrap_or_else(|| panic!("no {label}"))
        };
        let (larger, smaller) = (find("Larger zoom"), find("Smaller zoom"));
        assert!(!larger.0.enabled, "Larger zoom is enabled at the maximum");
        assert!(smaller.0.enabled, "Smaller zoom is dimmed");
        // In Tab order (the order drawn), minus then plus.
        let order: Vec<&str> = (w.iter())
            .filter_map(|(i, _)| i.label.as_deref())
            .filter(|l| l.ends_with(" text"))
            .collect();
        assert_eq!(order, ["Smaller text", "Larger text"]);
    }

    /// Drive N12: at the end of its range the dimmed button is no Tab stop:
    /// Tab from Smaller zoom goes past Larger zoom.
    #[cfg(debug_assertions)] // reads widget info, which egui keeps only with debug assertions
    #[test]
    fn a_dimmed_step_takes_no_keyboard_focus() {
        let mut s = Settings {
            zoom: *settings::ZOOM.end(),
            ..Settings::default()
        };
        let (ctx, mut popup) = main_page(1400.0, &mut s);
        let pal = crate::theme::builtin(&s.theme);
        let fonts = Available::default();
        let frame = |ctx: &egui::Context, s: &mut Settings, popup: &mut Popup, events| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, 1400.0))),
                events,
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                show(ui.ctx(), s, &fonts, popup, &pal, &mut Vec::new());
            });
            full.textures_delta.clear();
        };
        // The ids of the two zoom steps, from the widgets drawn.
        let ids: Vec<Id> = ctx.viewport(|v| {
            let w = &v.prev_pass.widgets;
            (w.layers())
                .flat_map(|(_, rs)| rs.iter())
                .filter(|r| {
                    w.info(r.id).is_some_and(|i| {
                        matches!(i.label.as_deref(), Some("Smaller zoom" | "Larger zoom"))
                    })
                })
                .map(|r| r.id)
                .collect()
        });
        assert_eq!(ids.len(), 2, "{ids:?}");
        ctx.memory_mut(|m| m.request_focus(ids[0]));
        popup.keyboard = true;
        frame(&ctx, &mut s, &mut popup, vec![]);
        let tab = egui::Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&ctx, &mut s, &mut popup, vec![tab]);
        frame(&ctx, &mut s, &mut popup, vec![]);
        let now = ctx.memory(|m| m.focused());
        assert!(now.is_some(), "Tab dropped the focus");
        assert_ne!(now, Some(ids[1]), "Tab stopped on the dimmed Larger zoom");
    }

    /// R-M7: the popup's "Mode button" row (Menu, Cycle, Icons) sets
    /// `corner.click`, and checks the one in effect.
    #[cfg(debug_assertions)] // reads widget info, which egui keeps only with debug assertions
    #[test]
    fn the_mode_button_row_sets_corner_click() {
        use crate::config::groups::CornerClick;
        for (word, want) in [("Icons", CornerClick::Icons), ("Cycle", CornerClick::Cycle)] {
            let mut s = Settings::default();
            let (ctx, mut popup) = main_page(1400.0, &mut s);
            let w = widget_infos(&ctx);
            let seg = |label: &str| {
                (w.iter())
                    .find(|(i, _)| {
                        i.role == egui::Role::RadioButton && i.label.as_deref() == Some(label)
                    })
                    .unwrap_or_else(|| panic!("no {label} segment"))
                    .clone()
            };
            assert_eq!(seg("Menu").0.selected, Some(true), "Menu is not checked");
            let at = seg(word).1.center();
            let pal = crate::theme::builtin(&s.theme);
            let fonts = Available::default();
            for events in [
                vec![egui::Event::PointerMoved(at)],
                vec![egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                }],
                vec![egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            ] {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, 1400.0))),
                    events,
                    ..Default::default()
                };
                let mut full = ctx.run_ui(input, |ui| {
                    show(ui.ctx(), &mut s, &fonts, &mut popup, &pal, &mut Vec::new());
                });
                full.textures_delta.clear();
            }
            assert_eq!(s.corner.click, want, "a click on {word}");
        }
    }

    #[test]
    fn steps_land_on_the_grid() {
        assert_eq!(step_value(16.5, 1.0, 1), 17.0);
        assert_eq!(step_value(16.5, 1.0, -1), 16.0);
        assert_eq!(step_value(16.0, 1.0, 1), 17.0);
        assert_eq!(step_value(72.0, 5.0, 1), 75.0);
        assert_eq!(step_value(72.0, 5.0, -1), 70.0);
        assert_eq!(step_value(70.0, 5.0, -1), 65.0);
        assert_eq!(step_value(70.0, 5.0, 0), 70.0);
        // Zoom in tenths, even after a Ctrl+wheel left it between steps.
        assert!((step_value(1.0, 0.1, 1) - 1.1).abs() < 1e-5);
        assert!((step_value(1.13, 0.1, 1) - 1.2).abs() < 1e-5);
        assert!((step_value(1.13, 0.1, -1) - 1.1).abs() < 1e-5);
    }

    #[test]
    fn file_and_window_actions_close_the_popup() {
        for a in [
            Action::New,
            Action::Open,
            Action::Save,
            Action::SaveAs,
            Action::CloseActive,
            Action::Find,
            Action::Minimize,
            Action::ToggleMaximize,
            Action::Quit,
        ] {
            assert!(closes_popup(a), "{a:?}");
        }
        assert!(!closes_popup(Action::ZoomIn));
        assert!(!closes_popup(Action::SetMode(Mode::Read)));
    }

    #[test]
    fn the_popup_follows_the_corner_unless_the_bar_moved() {
        let ctx = egui::Context::default();
        let at = |x: f32| Rect::from_min_size(pos2(x, 600.0), vec2(32.0, 32.0));
        let mut p = Popup::open(&ctx, at(900.0), true);
        // Zoom in: the corner moves in points; the popup goes with it.
        p.follow(at(800.0), true);
        assert_eq!(p.anchor, at(800.0));
        // The bar moved to the top: the popup stays put until it closes.
        p.follow(
            Rect::from_min_size(pos2(800.0, 0.0), vec2(32.0, 32.0)),
            false,
        );
        assert_eq!(p.anchor, at(800.0));
        assert!(p.at_bottom);
    }

    /// Review 05 S3: Tab and Shift+Tab stay inside the popup.
    #[test]
    fn tab_wraps_inside_the_popup() {
        let ctx = egui::Context::default();
        let mut s = Settings::default();
        let pal = crate::theme::builtin(&s.theme);
        let fonts = Available::default();
        let anchor = Rect::from_min_size(pos2(1068.0, 868.0), vec2(32.0, 32.0));
        let mut popup = Popup::open(&ctx, anchor, true);
        let frame = |shift: bool, tab: bool, s: &mut Settings, p: &mut Popup| {
            let modifiers = if shift {
                egui::Modifiers::SHIFT
            } else {
                egui::Modifiers::NONE
            };
            let events = if tab {
                vec![Event::Key {
                    key: Key::Tab,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }]
            } else {
                vec![]
            };
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1100.0, 900.0))),
                events,
                focused: true,
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                let ctx = ui.ctx().clone();
                show(&ctx, s, &fonts, p, &pal, &mut Vec::new());
            });
            full.textures_delta.clear();
        };
        for _ in 0..4 {
            frame(false, false, &mut s, &mut popup);
        }
        let (first, last) = popup.stops;
        assert!(first.is_some() && last.is_some() && first != last);
        assert_eq!(
            ctx.memory(|m| m.focused()),
            first,
            "opens on the first stop"
        );
        frame(true, true, &mut s, &mut popup);
        frame(false, false, &mut s, &mut popup);
        assert_eq!(
            ctx.memory(|m| m.focused()),
            last,
            "Shift+Tab wraps to the last"
        );
        frame(false, true, &mut s, &mut popup);
        frame(false, false, &mut s, &mut popup);
        assert_eq!(ctx.memory(|m| m.focused()), first, "Tab wraps to the first");
    }

    /// R-T2, R-O1 rule 5: the popup's text sits 12 px in from its inner
    /// edge: a 4 px side margin, then each row's own 8 px inset, so a row's
    /// hover fill sits 4 px in and its text 8 px inside the fill.
    #[test]
    fn popup_text_sits_12_from_its_edge() {
        let mut s = Settings {
            animations: Animations::Off,
            ..Settings::default()
        };
        let pal = crate::theme::builtin(&s.theme);
        let ctx = crate::style::tests::still_ctx(&pal);
        let fonts = Available::default();
        let anchor = Rect::from_min_size(pos2(948.0, 688.0), vec2(32.0, 32.0));
        let mut popup = Popup::open(&ctx, anchor, true);
        popup.page = crate::settings_more::Page::Main;
        let mut shapes = Vec::new();
        for _ in 0..5 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(980.0, 720.0))),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                let ctx = ui.ctx().clone();
                show(&ctx, &mut s, &fonts, &mut popup, &pal, &mut Vec::new());
            });
            full.textures_delta.clear();
            shapes = full.shapes;
        }
        let panel = crate::style::tests::rects(&shapes)
            .into_iter()
            .find(|r| r.fill == pal.bar.0 && r.corner_radius.se == 0)
            .expect("no popup");
        fn walk(s: &egui::Shape, out: &mut Vec<f32>) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                egui::Shape::Text(t) => out.push(t.pos.x + t.galley.rect.left()),
                _ => {}
            }
        }
        let mut xs = Vec::new();
        shapes.iter().for_each(|c| walk(&c.shape, &mut xs));
        let first = xs.into_iter().fold(f32::INFINITY, f32::min);
        // The painted rect takes in the 1 px outline: 1 + 4 + the row's 8.
        let inset = first - panel.rect.left();
        assert!((inset - 13.0).abs() < 0.5, "text {inset} px in");
        let m = popup_frame(&ctx.global_style(), style::Touch::FoldSE).inner_margin;
        assert_eq!(m, Margin::symmetric(4, 12));
    }

    /// R-J5: All settings and Ask your agent show without scrolling, however
    /// short the window.
    #[test]
    fn the_footer_stays_in_view_in_a_short_window() {
        for h in [720.0, 400.0, 260.0] {
            let ctx = egui::Context::default();
            let mut s = Settings::default();
            let pal = crate::theme::builtin(&s.theme);
            let fonts = Available::default();
            let anchor = Rect::from_min_size(pos2(948.0, h - 32.0), vec2(32.0, 32.0));
            let mut popup = Popup::open(&ctx, anchor, true);
            popup.page = crate::settings_more::Page::Main;
            for _ in 0..5 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(980.0, h))),
                    ..Default::default()
                };
                let mut full = ctx.run_ui(input, |ui| {
                    let ctx = ui.ctx().clone();
                    show(&ctx, &mut s, &fonts, &mut popup, &pal, &mut Vec::new());
                });
                full.textures_delta.clear();
            }
            let f = popup.footer;
            assert!(f.height() > 40.0, "no footer at {h}: {f:?}");
            assert!(
                f.top() >= 0.0 && f.bottom() <= anchor.top(),
                "footer {f:?} at {h}"
            );
        }
    }

    /// Two segmented rows with the same words (Copy button, Undo buttons)
    /// keep their own ids: a click on one leaves the other alone.
    #[test]
    fn same_word_segments_do_not_share_ids() {
        let ctx = egui::Context::default();
        let pal = crate::theme::builtin("Light");
        let (mut a, mut b) = (0, 0);
        let frame = |events: Vec<egui::Event>, a: &mut i32, b: &mut i32| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 200.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                segmented(ui, &c, a, &[(0, "Bar"), (1, "Hidden")]);
                segmented(ui, &c, b, &[(0, "Bar"), (1, "Hidden")]);
            });
            out.textures_delta.clear();
        };
        frame(vec![], &mut a, &mut b);
        // The second row's "Hidden": tracks are 24 tall with 3 between.
        let p = pos2(60.0, 39.0);
        let btn = |pressed| egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(p)], &mut a, &mut b);
        frame(vec![btn(true)], &mut a, &mut b);
        frame(vec![btn(false)], &mut a, &mut b);
        assert_eq!((a, b), (0, 1));
    }

    /// The popup's pages draw no egui id-clash warning ("First use", "Second
    /// use"), which once sat over the footer rows.
    #[test]
    fn the_popup_has_no_id_clash() {
        for page in [
            crate::settings_more::Page::Main,
            crate::settings_more::Page::All,
        ] {
            let drawn = drawn_popup(page, Some(Mode::Live));
            assert!(!drawn.contains("First use"), "{page:?}: id clash drawn");
        }
    }

    /// R-C9: the mode tab's second route, a "This tab" row, shows
    /// when a tab is open.
    #[test]
    fn the_popup_offers_the_tab_mode() {
        let main = crate::settings_more::Page::Main;
        assert!(drawn_popup(main, Some(Mode::Live)).contains("This tab"));
        assert!(!drawn_popup(main, None).contains("This tab"));
    }

    /// Drive S19, R3-7: letters typed in an open font list jump to the first
    /// family they begin, scrolled into view with the keyboard on it.
    #[test]
    fn typing_in_an_open_font_list_jumps_to_the_first_match() {
        for reading in [false, true] {
            let ctx = egui::Context::default();
            crate::fonts::install(&ctx, None, None);
            ctx.all_styles_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
            let pal = crate::theme::builtin("Light");
            let found: Vec<Found> = ["Arial", "Bahnschrift", "Calibri", "Cambria", "Candara"]
                .into_iter()
                .chain((0..30).map(|_| "Consolas"))
                .chain(["Courier New", "Georgia", "Gill Sans", "Verdana"])
                .enumerate()
                .map(|(i, n)| Found {
                    name: if n == "Consolas" {
                        format!("Consolas {i:02}")
                    } else {
                        n.into()
                    },
                    files: [None, None, None, None],
                })
                .collect();
            let mut choice = None;
            let mut fonts = crate::fonts::Available::default();
            fonts.body = found.clone();
            let mut st = Settings::default();
            let mut run = |events: Vec<Event>| {
                let c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 500.0))),
                    events,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    if reading {
                        reading_combo(ui, &c, &mut st, &fonts, false);
                    } else {
                        font_combo(ui, &c, "test-font", &mut choice, &found, false);
                    }
                });
                out.textures_delta.clear();
                out.shapes
            };
            run(vec![]);
            let at = pos2(60.0, 14.0);
            let press = |pressed| Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            run(vec![Event::PointerMoved(at)]);
            run(vec![press(true)]);
            run(vec![press(false)]);
            let open = run(vec![]);
            let drawn = |s: &[egui::epaint::ClippedShape], w: &str| {
                (s.iter()).any(|c| matches!(&c.shape, egui::Shape::Text(t) if t.galley.text() == w))
            };
            assert!(drawn(&open, "Arial"), "the list did not open");
            run(vec![Event::Text("G".into())]);
            run(vec![Event::Text("e".into())]);
            let mut shapes = Vec::new();
            for _ in 0..3 {
                shapes = run(vec![]);
            }
            let georgia = shapes
                .iter()
                .find_map(|c| match &c.shape {
                    egui::Shape::Text(t) if t.galley.text() == "Georgia" => {
                        let r = t.visual_bounding_rect();
                        c.clip_rect.contains_rect(r).then_some(r)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("reading {reading}: Georgia is not in view"));
            let focused = ctx
                .memory(|m| m.focused())
                .and_then(|f| ctx.read_response(f))
                .map(|r| r.rect);
            assert!(
                focused.is_some_and(|r| r.contains(georgia.center())),
                "the keyboard is not on Georgia: {:?}",
                focused
            );
        }
    }

    /// Drive V9: an open font list stays inside the popup's room, clear of
    /// the bar, where the popup is scrolled to show its field low down.
    #[test]
    fn a_font_list_stays_inside_the_popup() {
        for reading in [false, true] {
            let ctx = egui::Context::default();
            crate::fonts::install(&ctx, None, None);
            let pal = crate::theme::builtin("Light");
            let found: Vec<Found> = (0..60)
                .map(|i| Found {
                    name: format!("Family {i:02}"),
                    files: [None, None, None, None],
                })
                .collect();
            let mut choice = None;
            let mut fonts = crate::fonts::Available::default();
            fonts.body = found.clone();
            let mut st = Settings::default();
            let room = Rect::from_min_max(pos2(0.0, 380.0), pos2(600.0, 700.0));
            let mut run = |events: Vec<Event>| {
                let c = Ctx {
                    pal: &pal,
                    ring: false,
                    first: false,
                    stops: Default::default(),
                };
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 800.0))),
                    events,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    // The popup: an area from 380 to 700 with the field at its top.
                    egui::Area::new(Id::unique("test-popup"))
                        .fixed_pos(room.min)
                        .show(ui.ctx(), |ui| {
                            ui.set_width(room.width());
                            if reading {
                                reading_combo(ui, &c, &mut st, &fonts, false);
                            } else {
                                font_combo(ui, &c, "test-font", &mut choice, &found, false);
                            }
                            let left = room.bottom() - ui.min_rect().bottom();
                            ui.add_space(left);
                        });
                });
                out.textures_delta.clear();
            };
            run(vec![]);
            let at = pos2(60.0, 392.0);
            let press = |pressed| Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            run(vec![Event::PointerMoved(at)]);
            run(vec![press(true)]);
            run(vec![press(false)]);
            run(vec![]);
            run(vec![]);
            let r = ctx
                .memory(|m| {
                    (m.areas().visible_layer_ids().into_iter())
                        .filter(|l| l.order == egui::Order::Foreground)
                        .find_map(|l| m.area_rect(l.id))
                })
                .unwrap_or_else(|| {
                    panic!("the list did not open: {}", egui::Popup::is_any_open(&ctx))
                });
            assert!(
                r.bottom() <= room.bottom() && r.top() >= room.top(),
                "reading {reading}: the list {r:?} runs out of {room:?}"
            );
        }
    }

    /// Drive S22: on a light page a white field needs an edge to be seen;
    /// a dark page keeps the fill alone.
    #[test]
    fn light_fields_keep_a_hairline_edge() {
        let ctx = egui::Context::default();
        for (theme, edge) in [("Light", true), ("Sepia", true), ("Dark", false)] {
            let pal = crate::theme::builtin(theme);
            let c = Ctx {
                pal: &pal,
                ring: false,
                first: false,
                stops: Default::default(),
            };
            let mut out = ctx.run_ui(Default::default(), |ui| {
                combo_style(ui, &c);
                let w = &ui.visuals().widgets;
                for v in [&w.inactive, &w.hovered, &w.open] {
                    assert_eq!(v.bg_stroke.width > 0.0, edge, "{theme}");
                }
            });
            out.textures_delta.clear();
        }
    }

    /// Drive S3: while settings.json is broken, both pages say so and say
    /// that changes are not saved.
    #[test]
    fn both_pages_say_when_the_settings_file_is_broken() {
        let broken = crate::config::runtime::BROKEN;
        for page in [
            crate::settings_more::Page::Main,
            crate::settings_more::Page::All,
        ] {
            assert!(
                drawn_popup_with(page, None, true, None).contains(broken),
                "{page:?}"
            );
            assert!(
                !drawn_popup_with(page, None, false, None).contains(broken),
                "{page:?}"
            );
        }
    }

    /// Round-8 review G3: while settings.json is broken nothing is saved,
    /// so no page says changes are saved, with or without a profile (R-Q26).
    #[test]
    fn a_broken_file_never_says_changes_are_saved() {
        for page in [
            crate::settings_more::Page::Main,
            crate::settings_more::Page::All,
        ] {
            for profile in [None, Some("Writing")] {
                let drawn = drawn_popup_with(page, None, true, profile);
                assert!(
                    !drawn.contains("Changes here are saved"),
                    "{page:?}, {profile:?}"
                );
            }
        }
    }

    /// All text the popup draws over four frames of `page`.
    fn drawn_popup(page: crate::settings_more::Page, mode: Option<Mode>) -> String {
        drawn_popup_with(page, mode, false, None)
    }

    /// `drawn_popup`, with settings.json broken or not.
    fn drawn_popup_with(
        page: crate::settings_more::Page,
        mode: Option<Mode>,
        broken: bool,
        profile: Option<&str>,
    ) -> String {
        {
            let ctx = egui::Context::default();
            let info = crate::config::runtime::Info {
                broken,
                ..Default::default()
            };
            let id = crate::config::runtime::info_id();
            ctx.data_mut(|d| d.insert_temp(id, std::sync::Arc::new(info)));
            ctx.options_mut(|o| o.warn_on_id_clash = true);
            let mut s = Settings {
                profile: profile.map(str::to_owned),
                ..Default::default()
            };
            let pal = crate::theme::builtin(&s.theme);
            let fonts = Available::default();
            let anchor = Rect::from_min_size(pos2(948.0, 688.0), vec2(32.0, 32.0));
            let mut popup = Popup::open(&ctx, anchor, true);
            popup.page = page;
            popup.mode = mode;
            let mut drawn = String::new();
            for _ in 0..4 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(980.0, 720.0))),
                    ..Default::default()
                };
                let mut full = ctx.run_ui(input, |ui| {
                    let ctx = ui.ctx().clone();
                    show(&ctx, &mut s, &fonts, &mut popup, &pal, &mut Vec::new());
                });
                full.textures_delta.clear();
                fn texts(shape: &egui::Shape, out: &mut String) {
                    match shape {
                        egui::Shape::Text(t) => out.push_str(t.galley.text()),
                        egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                        _ => {}
                    }
                }
                for c in &full.shapes {
                    texts(&c.shape, &mut drawn);
                }
            }
            drawn
        }
    }

    /// R-O1 rule 9: at 200% (980 by 720 pixels, so 490 by 360 points) the
    /// popup stays on screen and no text in it is cut at the side; rows
    /// that do not fit scroll.
    #[test]
    fn the_popup_fits_at_200_percent() {
        for page in [
            crate::settings_more::Page::Main,
            crate::settings_more::Page::All,
        ] {
            let ctx = egui::Context::default();
            crate::fonts::install(&ctx, None, None);
            let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(490.0, 360.0));
            let mut s = Settings::default();
            let pal = crate::theme::builtin(&s.theme);
            let fonts = Available::default();
            let anchor = Rect::from_min_size(pos2(458.0, 328.0), vec2(32.0, 32.0));
            let mut popup = Popup::open(&ctx, anchor, true);
            popup.page = page;
            let mut cut = Vec::new();
            for _ in 0..4 {
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                let mut full = ctx.run_ui(input, |ui| {
                    let ctx = ui.ctx().clone();
                    show(&ctx, &mut s, &fonts, &mut popup, &pal, &mut Vec::new());
                });
                full.textures_delta.clear();
                cut.clear();
                fn walk(shape: &egui::Shape, clip: Rect, cut: &mut Vec<String>) {
                    match shape {
                        egui::Shape::Text(t) => {
                            let r = t.visual_bounding_rect();
                            if r.left() < clip.left() - 0.5 || r.right() > clip.right() + 0.5 {
                                cut.push(t.galley.text().to_owned());
                            }
                        }
                        egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, clip, cut)),
                        _ => {}
                    }
                }
                for c in &full.shapes {
                    walk(&c.shape, c.clip_rect, &mut cut);
                }
            }
            let r = popup.rect();
            assert!(
                screen.expand(0.5).contains_rect(r),
                "{page:?}: {r:?} off screen"
            );
            assert!(cut.is_empty(), "{page:?}: cut at the side: {cut:?}");
        }
    }
}
