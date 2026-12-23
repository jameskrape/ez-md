//! The bar (TRACK C owns): tabs, window controls and the corner, on the bottom
//! or top edge. The whole bar drags the window (R-F1); a press that does not
//! move is a click.

use crate::app::Action;
use crate::corner;
use crate::settings::{BarPosition, CopyButton, FormatButton, Settings, UndoButtons};
use crate::tabs::Tabs;
use crate::theme::Palette;
use eframe::egui::{
    self, Color32, FontId, Id, Panel, Rect, ScrollArea, Sense, Stroke, UiBuilder, ViewportCommand,
    pos2, vec2,
};
use std::path::Path;

/// The corner's text size; the tab label size is `bar.text_size` (R-F13).
pub const TEXT: f32 = 13.0;

pub struct BarOut {
    /// The settings cell and the mode tab together, to anchor the settings
    /// popup (R-T3).
    pub corner: Rect,
    /// The mode tab alone: the window outline stops at it (R-C7).
    pub mode_tab: Rect,
    /// The visible tab row and where the active tab was drawn in it.
    /// Read by the headless bar tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub row: Rect,
    #[cfg_attr(not(test), allow(dead_code))]
    pub active_tab: Option<Rect>,
    /// The Copy button's slot, when it is in the bar (R-K4).
    #[cfg_attr(not(test), allow(dead_code))]
    pub copy: Option<Rect>,
    /// Undo and Redo, when they show (R-M3).
    #[cfg_attr(not(test), allow(dead_code))]
    pub undo: Option<Rect>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub redo: Option<Rect>,
    /// The Format word, when it shows (R-K1g).
    #[cfg_attr(not(test), allow(dead_code))]
    pub format: Option<Rect>,
    /// The overflow chevron, when a tab is hidden (R-Q13).
    #[cfg_attr(not(test), allow(dead_code))]
    pub more: Option<Rect>,
}

/// Tab labels: the file name, or `parent/name` when another tab shares the name.
pub fn labels(paths: &[Option<&Path>]) -> Vec<String> {
    let name = |p: Option<&Path>| {
        p.and_then(Path::file_name)
            .map_or("Untitled".into(), |n| n.to_string_lossy().into_owned())
    };
    let names: Vec<String> = paths.iter().map(|p| name(*p)).collect();
    paths
        .iter()
        .zip(&names)
        .map(|(p, n)| {
            let parent = p.and_then(Path::parent).and_then(Path::file_name);
            match parent {
                Some(dir) if names.iter().filter(|m| *m == n).count() > 1 => {
                    format!("{}/{n}", dir.to_string_lossy())
                }
                _ => n.clone(),
            }
        })
        .collect()
}

/// Starts a window drag when a press on the bar moves past the threshold.
fn drag_window(ui: &egui::Ui, resp: &egui::Response) {
    if resp.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

/// The visible keyboard focus ring for custom-painted controls (requirement 12).
pub fn focus_ring(painter: &egui::Painter, rect: Rect, pal: &Palette) {
    painter.rect_stroke(
        rect.shrink(2.0),
        crate::style::MARK,
        crate::style::focus_stroke(pal),
        egui::StrokeKind::Inside,
    );
}

/// Keeps the arrow keys from moving the keyboard off a focused bar control:
/// egui would carry it to whatever lies that way, ring or not (drive N3).
/// Tab and Shift+Tab still walk the bar.
pub fn hold_arrows(ui: &egui::Ui, resp: &egui::Response) {
    if resp.has_focus() {
        let filter = egui::EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            ..Default::default()
        };
        ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
    }
}

pub fn show(
    ui: &mut egui::Ui,
    tabs: &Tabs,
    settings: &Settings,
    pal: &Palette,
    maximized: bool,
    actions: &mut Vec<Action>,
) -> BarOut {
    let at_bottom = settings.bar_position == BarPosition::Bottom;
    let panel = if at_bottom {
        Panel::bottom("bar")
    } else {
        Panel::top("bar")
    };
    let window = (!maximized).then(|| ui.ctx().content_rect());
    let bar = settings.bar;
    panel
        .exact_size(bar.height)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::new().fill(pal.bar.0))
        .show(ui, |ui| {
            let full = ui.max_rect();
            // R-T3: the mode tab flush in the window's corner, sized for the
            // widest mode name, and the settings cell just left of it.
            let names = crate::doc::Mode::ALL.map(crate::doc::Mode::label);
            // R-M7: three icon segments may be wider; the bar gives way by R-M3.
            let tab_w = match settings.corner.click {
                crate::config::groups::CornerClick::Icons => corner::icons_width(bar.height),
                _ => corner::tab_width(word_width(ui, &names)),
            };
            let (cell, mode_tab) = corner::layout(full, tab_w);
            let controls = Rect::from_min_max(
                pos2(
                    cell.left() - CONTROL_GAP - 3.0 * bar.control_width,
                    full.top(),
                ),
                pos2(cell.left() - CONTROL_GAP, full.bottom()),
            );
            // R-K4, R-M4: Copy document sits left of minimize in a slot sized for
            // its longer word; the tabs give way to it.
            let slot = |right: f32, w: f32| {
                Rect::from_min_max(
                    pos2((right - w).max(full.left()), full.top()),
                    pos2(right, full.bottom()),
                )
            };
            // Review 6 A4: no document, no document words (as the mode tab, R-T3).
            let has_doc = tabs.active().is_some();
            let copy = (has_doc && settings.copy_button == CopyButton::Bar)
                .then(|| slot(controls.left(), word_width(ui, COPY_WORDS) + 20.0));
            let copy_left = copy.map_or(controls.left(), |c| c.left());
            // R-M3: Undo and Redo left of Copy, while the tab row keeps 160 pt.
            let redo = slot(copy_left, word_width(ui, &["Redo"]) + 16.0);
            let undo = slot(redo.left(), word_width(ui, &["Undo"]) + 16.0);
            // R-K1g: Format just left of Undo; Undo and Redo hide first, then Format.
            let fits = |r: Rect| r.left() - full.left() >= MIN_TAB_ROW;
            let format_w = word_width(ui, &["Format"]) + 16.0;
            let has_format = has_doc && settings.format_button == FormatButton::Bar;
            let words = has_doc
                && settings.undo_buttons == UndoButtons::Bar
                && fits(if has_format {
                    slot(undo.left(), format_w)
                } else {
                    undo
                });
            let (undo, redo) = if words {
                (Some(undo), Some(redo))
            } else {
                (None, None)
            };
            let format = Some(slot(undo.map_or(copy_left, |u| u.left()), format_w))
                .filter(|f| has_format && fits(*f));
            let row_end = format.or(undo).map_or(copy_left, |u| u.left());
            let tabs_rect = Rect::from_min_max(full.min, pos2(row_end, full.bottom()));
            // R-Q13: tabs shrink to a floor (the dot slot and about 8
            // characters) before the row scrolls; then the chevron takes a
            // slot at the row's end.
            let paths: Vec<Option<&Path>> = tabs.docs.iter().map(|d| d.path.as_deref()).collect();
            let names = labels(&paths);
            let font = FontId::proportional(bar.text_size);
            let text_w = |t: &str| -> f32 {
                ui.fonts_mut(|f| t.chars().map(|c| f.glyph_width(&font, c)).sum())
            };
            let natural: Vec<f32> = names
                .iter()
                .map(|n| TAB_PAD + text_w(n).min(MAX_LABEL))
                .collect();
            let fit = fit_tabs(
                &natural,
                TAB_PAD + text_w(FLOOR_SAMPLE),
                tabs_rect.width(),
                MORE_W,
            );
            let more = fit.chevron.then(|| slot(row_end, MORE_W));
            let row_rect = Rect::from_min_max(
                full.min,
                pos2(full.left() + fit.row.max(0.0), full.bottom()),
            );

            // Empty bar space first, so tabs added later sit on top of it.
            // Not `click_and_drag`, which is a focus stop with no ring (review 07 S4).
            let bg = ui.interact(tabs_rect, Id::unique("bar-bg"), Sense::CLICK | Sense::DRAG);
            drag_window(ui, &bg);
            if bar.double_click_maximizes && bg.double_clicked() {
                actions.push(Action::ToggleMaximize);
            }
            // The gap before the dots is bar too: it takes the press, so egui's
            // near-miss reach cannot hand it to Close (drive C12).
            let gap = Rect::from_x_y_ranges(controls.right()..=cell.left(), full.y_range());
            drag_window(
                ui,
                &ui.interact(gap, Id::unique("bar-gap"), Sense::CLICK | Sense::DRAG),
            );

            // After the active tab changes, or the row's width does (a zoom or
            // resize, drive C5), scroll until it is fully in view (S4); then
            // the wheel is free to scroll away from it.
            let active_id = (tabs.active().map(|d| d.id), row_rect.width().round() as i32);
            let seen = Id::unique("bar-active-tab");
            let shown = ui.data(|d| d.get_temp::<(Option<u64>, i32)>(seen)) == Some(active_id);

            let mut tabs_ui = ui.new_child(UiBuilder::new().max_rect(row_rect));
            // A plain wheel scrolls the tab row; dragging a tab moves the window instead.
            tabs_ui.style_mut().always_scroll_the_only_direction = true;
            let mut active_tab = None;
            let mut rects = Vec::with_capacity(tabs.docs.len());
            let row = ScrollArea::horizontal()
                .id_salt("tabs")
                // At the smallest window the row is under egui's 64 pt floor (R-T3).
                .min_scrolled_width(0.0)
                .scroll_source(egui::scroll_area::ScrollSource::MOUSE_WHEEL)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(&mut tabs_ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for (i, (doc, name)) in tabs.docs.iter().zip(&names).enumerate() {
                            let active = i == tabs.active;
                            let resp = tab(
                                ui,
                                doc.id,
                                name,
                                doc.is_dirty(),
                                active,
                                fit.widths[i],
                                settings,
                                pal,
                                actions,
                            );
                            rects.push(resp.rect);
                            if active {
                                active_tab = Some(resp.rect);
                            }
                            // One request per change: scroll_to_me lands a frame late,
                            // so asking again from the stale rect doubles the jump (review 07 S1).
                            if active && !shown {
                                ui.data_mut(|d| d.insert_temp(seen, active_id));
                                if !ui.clip_rect().contains_rect(resp.rect) {
                                    resp.scroll_to_me_animation(
                                        None,
                                        egui::style::ScrollAnimation::none(),
                                    );
                                }
                            }
                        }
                    });
                });

            // Overflowing tabs fade out at both ends of the row instead of being cut
            // off mid-letter against the window controls.
            let x = row.state.clamped_offset().x;
            let hidden_right = row.content_size.x - row.inner_rect.width() - x > 0.5;
            let (fade_l, fade_r) = fade_widths(
                row_rect.x_range(),
                active_tab.map(|r: Rect| r.x_range()),
                x > 0.5,
                hidden_right,
            );
            edge_fade(ui.painter(), row_rect, fade_l, fade_r, pal.bar.0);
            if let Some(m) = more {
                let gone = if row_rect.width() > 0.0 {
                    hidden(&rects, row.inner_rect)
                } else {
                    (0..rects.len()).collect()
                };
                more_button(ui, m, tabs, &names, &gone, settings, pal, actions);
            }
            // With no row, the active tab is in the chevron's menu only.
            let active_tab = active_tab.filter(|_| row_rect.width() > 0.0);
            // Left to right, so Tab follows the bar (drive N8).
            if let Some(f) = format {
                format_button(ui, f, tabs, settings, pal, actions);
            }
            // A click on Undo or Redo, even dimmed, keeps an open cell (round 22 N3).
            let both = undo.zip(redo).map(|(u, r)| u.union(r));
            crate::views::format::keep_focus_over(ui.ctx(), "history", both);
            if let (Some(u), Some(r)) = (undo, redo) {
                let doc = tabs.active().filter(|d| !d.read_only);
                let (back, fwd) =
                    doc.map_or((false, false), |d| crate::views::history(ui.ctx(), d));
                let tip = |a| crate::text_menu::tip(a);
                if word_button(ui, u, "bar-undo", ["Undo"; 2], back, &tip("Undo"), pal).clicked() {
                    actions.push(Action::Undo);
                }
                if word_button(ui, r, "bar-redo", ["Redo"; 2], fwd, &tip("Redo"), pal).clicked() {
                    actions.push(Action::Redo);
                }
            }
            if let Some(r) = copy {
                copy_button(ui, r, tabs.active().is_some(), settings, pal, actions);
            }
            window_controls(ui, controls, bar.control_width, pal, maximized, actions);
            corner::show(
                ui,
                cell,
                mode_tab,
                row_end,
                tabs.active().map(|d| d.mode),
                tabs.active()
                    .is_some_and(|d| !crate::views::read::editable(d)),
                at_bottom,
                window,
                settings.animations.motion(),
                &settings.corner,
                &settings.shortcuts,
                corner::words_seconds(&settings.timing),
                pal,
                actions,
            );
            BarOut {
                corner: cell.union(mode_tab),
                // No document, no tab drawn (R-T3).
                mode_tab: if tabs.active().is_some() {
                    mode_tab
                } else {
                    Rect::NOTHING
                },
                row: if row_rect.width() > 0.0 {
                    row.inner_rect
                } else {
                    row_rect
                },
                active_tab,
                copy,
                undo,
                redo,
                format,
                more,
            }
        })
        .inner
}

#[allow(clippy::too_many_arguments)]
fn tab(
    ui: &mut egui::Ui,
    doc: u64,
    title: &str,
    dirty: bool,
    active: bool,
    width: f32,
    settings: &Settings,
    pal: &Palette,
    actions: &mut Vec<Action>,
) -> egui::Response {
    let at_bottom = settings.bar_position == BarPosition::Bottom;
    let closes = settings.tabs.close_button;
    let middle = settings.tabs.middle_click_closes;
    let font = FontId::proportional(settings.bar.text_size);
    let color = if active {
        pal.ink.0
    } else {
        pal.tab_inactive.0
    };
    let slot = 14.0;
    // The name gives way to `width`, the dot and close mark never (drive C6,
    // E16, R-Q13).
    let max = MAX_LABEL.min(width - TAB_PAD);
    let width = |s: &str| ui.fonts_mut(|f| s.chars().map(|c| f.glyph_width(&font, c)).sum());
    let shown = elide(title, max, &width);
    let galley = ui.painter().layout_no_wrap(shown, font.clone(), color);
    let size = vec2(
        12.0 + galley.size().x + 6.0 + slot + 8.0,
        settings.bar.height,
    );
    // A tab the row hides, even in part, takes clicks but is no Tab stop:
    // no ring could show; the chevron reaches it (drive R3-4).
    let (x, clip) = (ui.cursor().left(), ui.clip_rect());
    let sense = match x >= clip.left() - 0.5 && x + size.x <= clip.right() + 0.5 {
        true => Sense::click_and_drag(),
        false => Sense::CLICK | Sense::DRAG,
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    drag_window(ui, &resp);
    hold_arrows(ui, &resp);
    let slot_rect = Rect::from_center_size(
        pos2(rect.right() - 8.0 - slot / 2.0, rect.center().y),
        vec2(slot, slot),
    );
    let hovered = resp.hovered();
    let on_close = closes
        && resp
            .hover_pos()
            // A 20 pt target round the 14 pt mark (drive C7).
            .is_some_and(|p| slot_rect.expand(3.0).contains(p));

    let painter = ui.painter();
    if hovered {
        painter.rect_filled(rect, 0.0, pal.bar.0.lerp_to_gamma(pal.ink.0, 0.05));
    }
    if resp.has_focus() {
        focus_ring(painter, rect, pal);
    }
    painter.galley(
        pos2(
            rect.left() + TAB_INSET,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        color,
    );
    if active {
        // A 2 px accent stroke on the edge facing the document.
        let y = if at_bottom {
            rect.top() + 1.0
        } else {
            rect.bottom() - 1.0
        };
        painter.line_segment(
            [pos2(rect.left(), y), pos2(rect.right(), y)],
            Stroke::new(2.0, pal.accent.0),
        );
    }
    if on_close {
        painter.rect_filled(
            slot_rect,
            crate::style::control(ui.visuals()),
            pal.bar.0.lerp_to_gamma(pal.ink.0, 0.12),
        );
    }
    if hovered && closes {
        let c = if on_close {
            pal.ink.0
        } else {
            pal.tab_inactive.0
        };
        cross(painter, slot_rect.shrink(3.5), c);
    } else if dirty {
        painter.circle_filled(slot_rect.center(), 3.0, color);
    }

    let hint = if middle {
        ". Middle-click to close"
    } else {
        ""
    };
    let resp = resp.on_hover_text(if dirty {
        format!("{title}, unsaved{hint}")
    } else {
        format!("{title}{hint}")
    });
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, active, title));
    // `clicked` is also Enter and Space on a focused tab: only a real press on
    // the slot closes it (review 07 S8).
    let by_pointer = ui.input(|i| i.pointer.primary_released());
    if resp.clicked() {
        actions.push(if on_close && by_pointer {
            Action::Close(doc)
        } else {
            Action::Switch(doc)
        });
    }
    if middle && resp.middle_clicked() {
        actions.push(Action::Close(doc));
    }
    resp
}

/// Fades `left` and `right` points at the ends of `r`, from clear into `color`.
fn edge_fade(p: &egui::Painter, r: Rect, left: f32, right: f32, color: Color32) {
    let clear = Color32::TRANSPARENT;
    let mut mesh = egui::Mesh::default();
    let mut band = |x0: f32, x1: f32, c0: Color32, c1: Color32| {
        let i = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(x0, r.top()), c0);
        mesh.colored_vertex(pos2(x1, r.top()), c1);
        mesh.colored_vertex(pos2(x1, r.bottom()), c1);
        mesh.colored_vertex(pos2(x0, r.bottom()), c0);
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    };
    // The outer 6 pt are solid, so no cut glyph shows through (review 08 P6).
    if left > 0.0 {
        let solid = 6.0f32.min(left / 2.0);
        band(r.left(), r.left() + solid, color, color);
        band(r.left() + solid, r.left() + left, color, clear);
    }
    if right > 0.0 {
        let solid = 6.0f32.min(right / 2.0);
        band(r.right() - right, r.right() - solid, clear, color);
        band(r.right() - solid, r.right(), color, color);
    }
    p.add(mesh);
}

fn cross(p: &egui::Painter, r: Rect, c: Color32) {
    let s = Stroke::new(1.2, c);
    p.line_segment([r.left_top(), r.right_bottom()], s);
    p.line_segment([r.right_top(), r.left_bottom()], s);
}

/// Minimize, maximize or restore, and close (R-F2): thin glyphs in muted ink.
fn window_controls(
    ui: &mut egui::Ui,
    area: Rect,
    width: f32,
    pal: &Palette,
    maximized: bool,
    actions: &mut Vec<Action>,
) {
    let items = [
        ("Minimize", Action::Minimize),
        (
            if maximized { "Restore" } else { "Maximize" },
            Action::ToggleMaximize,
        ),
        ("Close (Ctrl+Q)", Action::Quit),
    ];
    for (i, (label, action)) in items.into_iter().enumerate() {
        let rect = Rect::from_min_size(
            pos2(area.left() + i as f32 * width, area.top()),
            vec2(width, area.height()),
        );
        let resp = ui.interact(rect, Id::unique(("win-ctl", i)), Sense::click());
        hold_arrows(ui, &resp);
        let hot = resp.hovered() || resp.has_focus();
        let color = match (hot, i) {
            (true, 2) => pal.danger.0,
            (true, _) => pal.ink.0,
            _ => pal.muted.0,
        };
        let (g, line) = glyph_box(rect.center(), ui.ctx().pixels_per_point());
        let p = ui.painter();
        if resp.has_focus() {
            focus_ring(p, rect, pal);
        }
        let s = Stroke::new(line, color);
        match i {
            0 => {
                p.line_segment([g.left_center(), g.right_center()], s);
            }
            1 if maximized => {
                // Offsets in whole strokes keep the snap (review 07 N4).
                let one = line;
                p.rect_stroke(
                    g.shrink(one).translate(vec2(one, one)),
                    0.0,
                    s,
                    egui::StrokeKind::Middle,
                );
                p.line_segment([g.left_top() + vec2(2.0 * one, 0.0), g.right_top()], s);
                p.line_segment([g.right_top(), g.right_bottom() - vec2(0.0, 2.0 * one)], s);
            }
            1 => {
                p.rect_stroke(g, 0.0, s, egui::StrokeKind::Middle);
            }
            _ => cross(p, g, color),
        }
        let resp = resp.on_hover_text(label);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        if resp.clicked() {
            actions.push(action);
        }
    }
}

/// A window control glyph's 9 pt box and 1 pt stroke, snapped to whole
/// device pixels so the lines stay crisp at 125% and 150% (review 07 N4).
fn glyph_box(center: egui::Pos2, ppp: f32) -> (Rect, f32) {
    let stroke = ppp.round().max(1.0);
    let half = (4.5 * ppp).round();
    // An odd stroke is centred on a pixel's centre, an even one on its edge.
    let snap = |v: f32| {
        let v = v * ppp;
        if stroke % 2.0 == 1.0 {
            v.floor() + 0.5
        } else {
            v.round()
        }
    };
    let c = pos2(snap(center.x), snap(center.y));
    let r = Rect::from_center_size(c, vec2(2.0 * half, 2.0 * half));
    (
        Rect::from_min_max(
            (r.min.to_vec2() / ppp).to_pos2(),
            (r.max.to_vec2() / ppp).to_pos2(),
        ),
        stroke / ppp,
    )
}

/// Empty bar between the window Close and the settings dots, so a near miss
/// on settings cannot quit (drive C12).
pub const CONTROL_GAP: f32 = 8.0;

/// The bar words' text size (R-K4).
const COPY_SIZE: f32 = 13.0;
/// The bar Copy's label and confirmation (R-M4).
const COPY_WORDS: &[&str] = &["Copy document", "Copied"];
/// Below this much tab row, Undo and Redo hide (R-M3).
const MIN_TAB_ROW: f32 = 160.0;
/// The widest a tab's name is drawn; a longer one is shortened in the
/// middle (drive C6).
const MAX_LABEL: f32 = 220.0;

/// `title` as it fits in `max` by `width`: whole, or its start and end
/// around an ellipsis, so the extension stays (drive C6).
fn elide(title: &str, max: f32, width: &dyn Fn(&str) -> f32) -> String {
    if width(title) <= max {
        return title.to_owned();
    }
    let all: Vec<char> = title.chars().collect();
    // The extension's length, when the name has one after a stem.
    let ext = title
        .rfind('.')
        .filter(|&i| i > 0)
        .map_or(0, |i| title[i..].chars().count());
    for keep in (1..all.len()).rev() {
        let tail = keep / 2;
        // A tail that would hold the extension and under two characters of
        // the name drops the extension: the name's end tells tabs apart.
        let chars = if ext > 0 && tail < ext + 2 {
            &all[..all.len() - ext]
        } else {
            &all[..]
        };
        if keep >= chars.len() {
            continue;
        }
        let s: String = chars[..keep - tail]
            .iter()
            .chain(['\u{2026}'].iter())
            .chain(&chars[chars.len() - tail..])
            .collect();
        if width(&s) <= max {
            return s;
        }
    }
    "\u{2026}".to_owned()
}

/// How the tab row fits (R-Q13): each tab's width, the width the tabs get,
/// and whether the overflow chevron shows.
#[derive(Debug, PartialEq)]
struct Fit {
    widths: Vec<f32>,
    row: f32,
    chevron: bool,
}

fn fit_tabs(natural: &[f32], floor: f32, row: f32, chevron: f32) -> Fit {
    let at_floor: f32 = natural.iter().map(|w| w.min(floor)).sum();
    let more = at_floor > row + 0.5;
    let mut room = if more { row - chevron } else { row };
    // Not even one floor tab beside the chevron: the chevron alone.
    if more && room < floor {
        room = 0.0;
    }
    let mut sorted = natural.to_vec();
    sorted.sort_by(f32::total_cmp);
    // The widest a tab may be so the row holds them all: short names keep
    // their width and the rest share what is left, never under the floor.
    let mut rest = room;
    let mut cap = f32::INFINITY;
    for (i, w) in sorted.iter().enumerate() {
        let left = (sorted.len() - i) as f32;
        if w * left > rest {
            cap = (rest / left).max(floor);
            break;
        }
        rest -= w;
    }
    Fit {
        widths: natural.iter().map(|w| w.min(cap)).collect(),
        row: room,
        chevron: more,
    }
}

/// The tabs not wholly inside the row (R-Q13).
fn hidden(tabs: &[Rect], row: Rect) -> Vec<usize> {
    (0..tabs.len())
        .filter(|&i| !row.is_positive() || !row.expand(0.5).contains_rect(tabs[i]))
        .collect()
}

/// How wide the left and right fades are: R-C4's width, a third of a narrow
/// row, and never over the active tab (R-Q13).
fn fade_widths(
    row: egui::Rangef,
    active: Option<egui::Rangef>,
    left: bool,
    right: bool,
) -> (f32, f32) {
    let base = FADE.min(row.span() / 3.0);
    let (l, r) = active.map_or((base, base), |a| (a.min - row.min, row.max - a.max));
    (
        if left { base.min(l.max(0.0)) } else { 0.0 },
        if right { base.min(r.max(0.0)) } else { 0.0 },
    )
}

/// The tab fade (R-C4, review 08 P6).
const FADE: f32 = 24.0;
/// A tab's width beyond its name: 12 in, 6 gap, the 14 pt dot slot, 8 out.
/// Where a tab's name starts; Source text starts there too (R-Q19).
pub const TAB_INSET: f32 = 12.0;
const TAB_PAD: f32 = TAB_INSET + 6.0 + 14.0 + 8.0;
/// About 8 characters with the middle ellipsis: a tab's narrowest name (R-Q13).
const FLOOR_SAMPLE: &str = "abcd\u{2026}.md";
/// The overflow chevron's slot (R-Q13).
const MORE_W: f32 = 28.0;
/// Menus from the bar's words stand this far off the bar and off the
/// window's edge, as the settings popup does.
pub const POPOVER_GAP: f32 = 6.0;

/// A menu that floats off the bar: all four corners round (R-O1 rule 4).
pub fn menu_frame(style: &egui::Style) -> egui::Frame {
    crate::style::panel_frame(style, crate::style::Touch::None).inner_margin(crate::style::S1)
}

/// The overflow chevron (R-Q13): shown while a tab is hidden; a dot when a
/// hidden tab is unsaved; opens a menu of every tab.
#[allow(clippy::too_many_arguments)]
fn more_button(
    ui: &egui::Ui,
    rect: Rect,
    tabs: &Tabs,
    names: &[String],
    gone: &[usize],
    settings: &Settings,
    pal: &Palette,
    actions: &mut Vec<Action>,
) {
    let at_bottom = settings.bar_position == BarPosition::Bottom;
    let resp = ui.interact(rect, Id::unique("bar-more"), Sense::click());
    hold_arrows(ui, &resp);
    let color = if resp.hovered() || resp.has_focus() {
        pal.ink.0
    } else {
        pal.muted.0
    };
    let p = ui.painter();
    if resp.has_focus() {
        focus_ring(p, rect, pal);
    }
    // A chevron pointing the way the menu opens.
    let c = rect.center();
    let dy = if at_bottom { -2.0 } else { 2.0 };
    let s = Stroke::new(1.2, color);
    p.line_segment([c + vec2(-4.0, -dy), c + vec2(0.0, dy)], s);
    p.line_segment([c + vec2(0.0, dy), c + vec2(4.0, -dy)], s);
    // The tabs' own dot, on the side the chevron points.
    if let Some(&i) = gone.iter().find(|&&i| tabs.docs[i].is_dirty()) {
        let ink = if i == tabs.active {
            pal.ink.0
        } else {
            pal.tab_inactive.0
        };
        p.circle_filled(c + vec2(8.0, 2.5 * dy), 3.0, ink);
    }
    // With no tab in the row, the tooltip names the current one.
    let tip = match names.get(tabs.active) {
        Some(n) if gone.len() == tabs.docs.len() => format!("All tabs. Current: {n}"),
        _ => "All tabs".to_owned(),
    };
    let resp = resp.on_hover_text(&tip);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip));

    let by_key = resp.has_focus()
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::ArrowDown));
    let by_pointer = ui.input(|i| i.pointer.any_released());
    let kb_open = by_key || (resp.clicked() && resp.has_focus() && !by_pointer);
    let menu_id = egui::Popup::default_response_id(&resp);
    let was_open = egui::Popup::is_id_open(ui.ctx(), menu_id);
    if !was_open {
        ui.data_mut(|d| d.insert_temp(Id::unique("bar-more-scrolled"), false));
    }
    let screen = ui.ctx().content_rect();
    let room = if at_bottom {
        rect.top() - screen.top()
    } else {
        screen.bottom() - rect.bottom()
    } - 2.0 * crate::style::S1
        - 16.0
        - POPOVER_GAP;
    let font = FontId::proportional(13.0);
    let width =
        |t: &str| -> f32 { ui.fonts_mut(|f| t.chars().map(|c| f.glyph_width(&font, c)).sum()) };
    // 28 in for the tick, then the name, then 30 for the dot's slot.
    let widest = names.iter().map(|n| width(n)).fold(0.0, f32::max);
    let menu_w = (28.0 + widest + 30.0).clamp(160.0, 320.0);
    let align = if at_bottom {
        egui::RectAlign::TOP_END
    } else {
        egui::RectAlign::BOTTOM_END
    };
    egui::Popup::menu(&resp)
        .open_memory(if by_key {
            Some(egui::SetOpenCommand::Bool(true))
        } else {
            resp.clicked().then_some(egui::SetOpenCommand::Toggle)
        })
        .frame(menu_frame(ui.style()))
        .gap(POPOVER_GAP)
        .align(align)
        .align_alternatives(&[])
        .show(|ui| {
            // The area's height trails last frame's; this lets it grow.
            let rows_h = tabs.docs.len() as f32 * (24.0 + ui.spacing().item_spacing.y);
            let max_h = room.max(48.0);
            // The settings popup's solid bar, shown while the list overflows:
            // it says rows lie above or below.
            // The menu widens by its room, so no name is cut for it.
            let sc = crate::style::panel_scroll();
            let bar = sc.bar_width + sc.bar_inner_margin;
            ui.spacing_mut().scroll = sc;
            ui.set_width(menu_w + if rows_h > max_h { bar } else { 0.0 });
            egui::ScrollArea::vertical()
                .max_height(max_h)
                .min_scrolled_height(rows_h.min(max_h))
                .show(ui, |ui| {
                    let rows: Vec<egui::Response> = tabs
                        .docs
                        .iter()
                        .zip(names)
                        .enumerate()
                        .map(|(i, (d, n))| {
                            let on = i == tabs.active;
                            let shown = elide(n, menu_w - 58.0, &width);
                            let r = crate::views::format::row(ui, &shown, "", on, true);
                            if d.is_dirty() {
                                let at = pos2(r.rect.right() - 15.0, r.rect.center().y);
                                ui.painter()
                                    .circle_filled(at, 3.0, ui.visuals().text_color());
                                let name = format!("{n}, unsaved");
                                r.widget_info(|| {
                                    egui::WidgetInfo::selected(
                                        egui::Role::MenuItemCheckBox,
                                        true,
                                        on,
                                        &name,
                                    )
                                });
                            }
                            r
                        })
                        .collect();
                    // Once per opening, after the sizing pass: the active
                    // row into view; then the wheel is free.
                    let done = Id::unique("bar-more-scrolled");
                    if !ui.is_sizing_pass() && !ui.data(|d| d.get_temp(done).unwrap_or(false)) {
                        ui.data_mut(|d| d.insert_temp(done, true));
                        if let Some(r) = rows.get(tabs.active)
                            && !ui.clip_rect().contains_rect(r.rect)
                        {
                            r.scroll_to_me(Some(egui::Align::Center));
                        }
                    }
                    menu_keys(ui, &rows, Some(tabs.active), kb_open && !was_open);
                    for (d, r) in tabs.docs.iter().zip(&rows) {
                        if r.clicked() {
                            actions.push(Action::Switch(d.id));
                            ui.close();
                        }
                    }
                });
        });
    if was_open
        && !egui::Popup::is_id_open(ui.ctx(), menu_id)
        && ui.input(|i| i.key_pressed(egui::Key::Escape))
    {
        resp.request_focus();
    }
}

/// The keyboard in a bar menu: opened by key, the focus lands on `current`;
/// then the arrows move between `rows` only, never out to the bar (drive N3).
pub fn menu_keys(ui: &egui::Ui, rows: &[egui::Response], current: Option<usize>, first: bool) {
    if first {
        if let Some(r) = current.and_then(|i| rows.get(i)) {
            r.request_focus();
        }
        return;
    }
    let Some(i) = rows.iter().position(egui::Response::has_focus) else {
        // Opened by a click, no row has the focus: Up enters at the last row,
        // Down at the first, wherever the focus was (final review F2).
        let (up, down) = ui.input_mut(|inp| {
            (
                inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
            )
        });
        let to = if up { rows.last() } else { rows.first() };
        if let Some(r) = to.filter(|_| up || down) {
            r.request_focus();
            // egui's own move from the old focus would land elsewhere.
            ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
        return;
    };
    ui.memory_mut(|mem| {
        mem.set_focus_lock_filter(
            rows[i].id,
            egui::EventFilter {
                vertical_arrows: true,
                horizontal_arrows: true,
                ..Default::default()
            },
        );
    });
    let (up, down) = ui.input_mut(|inp| {
        (
            inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
            inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
        )
    });
    let to = if down && i + 1 < rows.len() {
        Some(i + 1)
    } else if up && i > 0 {
        Some(i - 1)
    } else {
        None
    };
    if let Some(j) = to {
        rows[j].request_focus();
        rows[j].scroll_to_me(None);
    }
}

/// The widest of `words` in the bar size, so a word can change without a shift.
fn word_width(ui: &egui::Ui, words: &[&str]) -> f32 {
    words
        .iter()
        .map(|w| {
            ui.painter()
                .layout_no_wrap((*w).into(), FontId::proportional(COPY_SIZE), Color32::WHITE)
                .size()
                .x
        })
        .fold(0.0, f32::max)
}

/// A word in the bar: muted, ink on hover or focus, a focus ring; `word[1]`
/// in the accent replaces `word[0]` when they differ. Disabled, it stays in
/// its slot dimmed, with no hover and no tab stop. Never a drag region.
fn word_button(
    ui: &egui::Ui,
    rect: Rect,
    id: &str,
    word: [&str; 2],
    enabled: bool,
    tip: &str,
    pal: &Palette,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(rect, Id::unique(id), sense);
    hold_arrows(ui, &resp);
    let (text, color) = if word[1] != word[0] {
        (word[1], pal.accent.0)
    } else if !enabled {
        (word[0], disabled_word(pal))
    } else if resp.hovered() || resp.has_focus() {
        (word[0], pal.ink.0)
    } else {
        (word[0], pal.muted.0)
    };
    let p = ui.painter();
    if resp.has_focus() {
        focus_ring(p, rect, pal);
    }
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        FontId::proportional(COPY_SIZE),
        color,
    );
    let resp = if enabled {
        resp.on_hover_text(tip)
    } else {
        resp
    };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
    resp
}

/// The Format word (R-K1g (1)(a)): opens a popover of every formatting
/// command for the active tab; dimmed in its slot when the tab is read-only.
fn format_button(
    ui: &egui::Ui,
    rect: Rect,
    tabs: &Tabs,
    settings: &Settings,
    pal: &Palette,
    actions: &mut Vec<Action>,
) {
    let doc = tabs.active().filter(|d| !d.read_only);
    let resp = word_button(
        ui,
        rect,
        "bar-format",
        ["Format"; 2],
        doc.is_some(),
        "Format the text",
        pal,
    );
    let Some(doc) = doc else { return };
    let keep = crate::views::format::keep_focus_over;
    keep(ui.ctx(), "bar", Some(rect));
    let at_bottom = settings.bar_position == BarPosition::Bottom;
    let frame = popover_frame(ui.style(), at_bottom);
    // Between the bar and the window's far edge.
    let screen = ui.ctx().content_rect();
    let room = if at_bottom {
        resp.rect.top() - screen.top()
    } else {
        screen.bottom() - resp.rect.bottom()
    } - 2.0 * crate::style::S1
        - 16.0;
    // Not stopped at egui's 400 px default area (drive a11y R3-5).
    let shown = crate::views::format::with_room(ui.ctx(), room, || {
        egui::Popup::menu(&resp).gap(0.0).frame(frame).show(|ui| {
            if let Some(cmd) = crate::views::format::menu(ui, doc, &settings.shortcuts, room) {
                actions.push(Action::Format(cmd));
            }
        })
    });
    keep(ui.ctx(), "popover", shown.map(|s| s.response.rect));
}

/// The Format popover's panel: it sits on the bar, so both bar-side corners
/// are square (R-O1 rule 4, R-T2).
pub fn popover_frame(style: &egui::Style, at_bottom: bool) -> egui::Frame {
    let touch = if at_bottom {
        crate::style::Touch::Bottom
    } else {
        crate::style::Touch::Top
    };
    // Its rows carry their own 12 px inset, so the frame adds one step only.
    crate::style::panel_frame(style, touch).inner_margin(crate::style::S1)
}

/// The whole-document Copy in the bar: "Copy document", muted; "Copied" in
/// the accent for as long as a message would show (R-K4, R-M4).
fn copy_button(
    ui: &egui::Ui,
    rect: Rect,
    enabled: bool,
    settings: &Settings,
    pal: &Palette,
    actions: &mut Vec<Action>,
) {
    let now = ui.input(|i| i.time);
    let since = crate::views::copy::copied_at(ui.ctx()).map(|t| now - t);
    let copied = since.is_some_and(|s| (0.0..settings.timing.message_seconds).contains(&s));
    if let Some(s) = since.filter(|_| copied) {
        ui.ctx()
            .request_repaint_after_secs((settings.timing.message_seconds - s) as f32);
    }
    let chord = settings.shortcuts.label(Action::CopyAll);
    let label = if chord.is_empty() {
        "Copy the whole document".to_owned()
    } else {
        format!("Copy the whole document, {chord}")
    };
    let shown = if copied { COPY_WORDS[1] } else { COPY_WORDS[0] };
    if word_button(
        ui,
        rect,
        "bar-copy",
        [COPY_WORDS[0], shown],
        // Nothing to copy with no document (drive C8).
        enabled,
        &label,
        pal,
    )
    .clicked()
    {
        actions.push(Action::CopyAll);
    }
}

/// A dimmed bar word: Undo or Redo with nothing to do, or a word in a
/// read-only view.
/// The muted word moved toward the bar as far as 3:1 allows (drive AE-20;
/// R-O1 rule 3's 4.5:1 is for text that can be used, WCAG's 3:1 for a
/// control's state), so it reads as dimmed in every theme.
fn disabled_word(pal: &Palette) -> egui::Color32 {
    dimmed(pal.muted.0, pal.bar.0)
}

/// `muted` moved toward `bg` as far as 3:1 allows: the one dimmed look for
/// a control that cannot run, in the bar and in every menu (R-O1 rule 12).
pub fn dimmed(muted: Color32, bg: Color32) -> Color32 {
    (1..=20)
        .map(|i| muted.lerp_to_gamma(bg, i as f32 * 0.05))
        .take_while(|&c| crate::theme::contrast(c, bg) >= 3.0)
        .last()
        .unwrap_or(muted)
}

#[cfg(test)]
mod tests {
    /// R-Q19: Source text starts on the bar's tab inset by default.
    #[test]
    fn source_starts_on_the_tab_inset() {
        let s = crate::settings::Settings::default();
        assert_eq!(s.layout.edge_inset, TAB_INSET);
    }

    /// Review 07 N4: at 100%, 125%, 150% and 200% the glyph's stroke is a
    /// whole number of device pixels and its edges sit where such a stroke
    /// covers whole pixels (centres for an odd width, boundaries for even).
    #[test]
    fn window_glyphs_snap_to_device_pixels() {
        for ppp in [1.0f32, 1.25, 1.5, 2.0] {
            let (g, w) = glyph_box(pos2(813.37, 15.9), ppp);
            let px = w * ppp;
            assert!(
                (px - px.round()).abs() < 1e-3 && px >= 1.0,
                "{ppp}: stroke {px} px"
            );
            let want = if px.round() as i32 % 2 == 1 { 0.5 } else { 0.0 };
            for v in [g.left(), g.right(), g.top(), g.bottom()] {
                let f = (v * ppp).rem_euclid(1.0);
                assert!((f - want).abs() < 1e-3, "{ppp}: edge {v} at {f} of a pixel");
            }
        }
    }

    use super::*;

    /// Runs the bar alone for `frames` frames in a `width` by 400 window.
    fn run_bar(ctx: &egui::Context, tabs: &Tabs, width: f32, frames: usize) -> BarOut {
        run_bar_with(ctx, tabs, width, frames, Vec::new())
    }

    /// As `run_bar`, with `events` delivered on the first frame.
    fn run_bar_with(
        ctx: &egui::Context,
        tabs: &Tabs,
        width: f32,
        frames: usize,
        events: Vec<egui::Event>,
    ) -> BarOut {
        run_bar_acting(ctx, tabs, width, frames, events, &mut Vec::new())
    }

    /// As `run_bar_with`, collecting the bar's actions.
    fn run_bar_acting(
        ctx: &egui::Context,
        tabs: &Tabs,
        width: f32,
        frames: usize,
        mut events: Vec<egui::Event>,
        actions: &mut Vec<Action>,
    ) -> BarOut {
        let s = Settings::default();
        let pal = crate::theme::builtin(&s.theme);
        let mut out = None;
        for _ in 0..frames {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(width, 400.0))),
                events: std::mem::take(&mut events),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                out = Some(show(ui, tabs, &s, &pal, false, actions));
            });
            full.textures_delta.clear();
        }
        out.unwrap()
    }

    /// Review 07 S1: a far jump must not scroll the active tab past the row.
    #[test]
    // 690 wide: the row must hold one long tab beside Undo, Redo, Copy document
    // and the corner (R-T3).
    fn a_middle_tab_of_fourteen_ends_inside_the_row() {
        let mut tabs = Tabs::default();
        for i in 0..14 {
            tabs.new_untitled(crate::doc::Mode::Source);
            tabs.docs[i].path = Some(format!("a-rather-long-file-name-{i:02}.md").into());
        }
        let ctx = egui::Context::default();
        tabs.active = 0;
        run_bar(&ctx, &tabs, 690.0, 3);
        tabs.active = 7;
        let out = run_bar(&ctx, &tabs, 690.0, 6);
        let tab = out.active_tab.unwrap();
        assert!(
            out.row.expand(0.5).contains_rect(tab),
            "tab {tab:?} outside row {:?}",
            out.row
        );
    }

    /// Drive C5: after a zoom or resize narrows the row, the active tab is
    /// scrolled back into view.
    #[test]
    fn the_active_tab_stays_in_view_when_the_row_narrows() {
        let mut tabs = Tabs::default();
        for i in 0..6 {
            tabs.new_untitled(crate::doc::Mode::Source);
            tabs.docs[i].path = Some(format!("a-rather-long-file-name-{i:02}.md").into());
        }
        tabs.active = 5;
        let ctx = egui::Context::default();
        run_bar(&ctx, &tabs, 1800.0, 3);
        let out = run_bar(&ctx, &tabs, 690.0, 6);
        let tab = out.active_tab.unwrap();
        assert!(
            out.row.expand(0.5).contains_rect(tab),
            "tab {tab:?} outside row {:?}",
            out.row
        );
    }

    /// Drive C6, E16: a long name is shortened in the middle, keeping its
    /// end, so the tab stays narrow and its unsaved dot and close mark stay
    /// in the row, even when the row is narrower than one tab.
    /// Gate on R-Q13: at the tab floor, names that differ only near their
    /// end stay apart; the extension gives way before the name's end does.
    #[test]
    fn names_that_share_a_start_stay_apart_at_the_floor() {
        let w = |s: &str| s.chars().count() as f32;
        let names: Vec<String> = (1..=15)
            .map(|i| elide(&format!("project-notes-{i:02}.md"), 8.0, &w))
            .collect();
        let mut seen = names.clone();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 15, "{names:?}");
        assert!(names.iter().all(|n| w(n) <= 8.0), "{names:?}");
    }

    #[test]
    fn a_long_name_is_shortened_in_the_middle() {
        let w = |s: &str| s.chars().count() as f32;
        assert_eq!(elide("short.md", 20.0, &w), "short.md");
        let got = elide("a-very-long-file-name-FINAL.md", 12.0, &w);
        assert_eq!(got.chars().count(), 12, "{got}");
        assert!(got.starts_with("a-ve") && got.ends_with("L.md"), "{got}");
        assert!(got.contains('\u{2026}'), "{got}");
        let mut tabs = Tabs::default();
        tabs.new_untitled(crate::doc::Mode::Source);
        let name = "this-is-an-extremely-long-file-name-that-goes-on-and-on-FINAL.md";
        tabs.docs[0].path = Some(name.into());
        for width in [1100.0, 400.0] {
            let ctx = egui::Context::default();
            let out = run_bar(&ctx, &tabs, width, 3);
            // R-Q13: a row too narrow for one floor tab keeps the chevron alone.
            let Some(tab) = out.active_tab else {
                assert!(out.more.is_some(), "no tab and no chevron at {width}");
                continue;
            };
            assert!(tab.width() <= MAX_LABEL + 60.0, "{tab:?} at {width}");
            assert!(
                tab.right() <= out.row.right() + 0.5,
                "the dot is past the row at {width}: {tab:?} {:?}",
                out.row
            );
        }
    }

    /// Drive C7: the close target is at least 20 by 20 pt.
    #[test]
    fn the_close_target_is_20_points() {
        let mut tabs = Tabs::default();
        tabs.new_untitled(crate::doc::Mode::Source);
        tabs.new_untitled(crate::doc::Mode::Source);
        tabs.active = 0;
        let ctx = egui::Context::default();
        let tab = run_bar(&ctx, &tabs, 900.0, 2).active_tab.unwrap();
        // The slot's centre is 15 pt in from the right; 9.5 pt off it is
        // still inside a 20 pt target.
        let at = pos2(tab.right() - 15.0 + 9.5, tab.center().y + 9.5);
        let b = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut actions = Vec::new();
        for e in [egui::Event::PointerMoved(at), b(true), b(false)] {
            run_bar_acting(&ctx, &tabs, 900.0, 1, vec![e], &mut actions);
        }
        assert!(
            actions.contains(&Action::Close(tabs.docs[0].id)),
            "{actions:?}"
        );
    }

    /// Review 6 A4 (was drive C8, E17, AE-7): with no document the bar hides
    /// Format, Undo, Redo and Copy document, as it hides the mode tab
    /// (R-T3); a click where Copy stood does nothing.
    #[test]
    fn document_words_hide_with_no_document() {
        let ctx = egui::Context::default();
        let mut tabs = Tabs::default();
        let out = run_bar(&ctx, &tabs, 900.0, 2);
        let shown = [out.format, out.undo, out.redo, out.copy];
        assert!(shown.iter().all(Option::is_none), "{shown:?}");
        tabs.new_untitled(crate::doc::Mode::Source);
        let copy = run_bar(&ctx, &tabs, 900.0, 2).copy.unwrap().center();
        tabs = Tabs::default();
        let b = |pressed| egui::Event::PointerButton {
            pos: copy,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut actions = Vec::new();
        for e in [egui::Event::PointerMoved(copy), b(true), b(false)] {
            run_bar_acting(&ctx, &tabs, 900.0, 1, vec![e], &mut actions);
        }
        assert!(!actions.contains(&Action::CopyAll), "{actions:?}");
    }

    #[test]
    fn duplicate_names_show_the_parent_folder() {
        let a = Path::new("/w/ez-md/README.md");
        let b = Path::new("/w/notes/README.md");
        let c = Path::new("/w/notes/plan.md");
        let got = labels(&[Some(a), None, Some(b), Some(c), None]);
        assert_eq!(
            got,
            [
                "ez-md/README.md",
                "Untitled",
                "notes/README.md",
                "plan.md",
                "Untitled"
            ]
        );
    }

    /// Review 07 S4: the empty bar takes no Tab stop; three tabs, three window
    /// controls, the dots and the mode tab do.
    #[test]
    fn tab_stops_are_the_visible_controls_only() {
        let mut tabs = Tabs::default();
        for _ in 0..3 {
            tabs.new_untitled(crate::doc::Mode::Source);
        }
        let ctx = egui::Context::default();
        run_bar(&ctx, &tabs, 900.0, 2);
        let tab = || egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let mut seen = Vec::new();
        for _ in 0..20 {
            run_bar_with(&ctx, &tabs, 900.0, 2, vec![tab()]);
            if let Some(f) = ctx.memory(|m| m.focused())
                && !seen.contains(&f)
            {
                seen.push(f);
            }
        }
        assert!(!seen.contains(&Id::unique("bar-bg")), "empty bar is a stop");
        // Three tabs, Format (R-K1g), Copy (R-K4), three window controls, the
        // dots and the mode tab (R-T3); Undo and Redo with nothing to undo are dimmed and not
        // stops (R-M3).
        assert_eq!(seen.len(), 10, "{seen:?}");
        assert_eq!(
            seen[3],
            Id::unique("bar-format"),
            "Format comes before Copy"
        );
        assert!(
            !seen.contains(&Id::unique("bar-undo")),
            "dim Undo is a stop"
        );
        assert_eq!(
            seen[4],
            Id::unique("bar-copy"),
            "Copy comes before minimize"
        );
    }

    /// Drive C12: the window Close never touches the settings dots: a press
    /// in the 8 pt between them quits nothing, and Close still sits left of
    /// it.
    #[test]
    fn a_near_miss_on_the_dots_never_quits() {
        let mut tabs = Tabs::default();
        tabs.new_untitled(crate::doc::Mode::Live);
        let ctx = egui::Context::default();
        let out = run_bar(&ctx, &tabs, 900.0, 2);
        let y = out.corner.center().y;
        let click = |x: f32| {
            let at = pos2(x, y);
            let mut actions = Vec::new();
            let pressed = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            run_bar_acting(
                &ctx,
                &tabs,
                900.0,
                1,
                vec![egui::Event::PointerMoved(at)],
                &mut actions,
            );
            run_bar_acting(&ctx, &tabs, 900.0, 1, vec![pressed(true)], &mut actions);
            run_bar_acting(&ctx, &tabs, 900.0, 2, vec![pressed(false)], &mut actions);
            actions
        };
        for dx in [0.5, 4.0, 7.5] {
            let got = click(out.corner.left() - dx);
            assert!(
                !got.contains(&Action::Quit),
                "{dx} pt left of the dots quits"
            );
        }
        let got = click(out.corner.left() - CONTROL_GAP - 10.0);
        assert!(got.contains(&Action::Quit), "Close moved: {got:?}");
    }

    /// Tab stops through a 900 pt bar holding one Source tab with something
    /// to undo, from nothing focused: each control's id, in order.
    fn stops_with_undo(ctx: &egui::Context, tabs: &mut Tabs) -> Vec<Id> {
        use egui::text::{CCursor, CCursorRange};
        tabs.new_untitled(crate::doc::Mode::Source);
        let d = &mut tabs.docs[0];
        let mut st = egui::text_edit::TextEditState::default();
        let mut u = st.undoer();
        u.add_undo(&(CCursorRange::one(CCursor::new(0)), String::new()));
        d.text = "typed".into();
        u.add_undo(&(CCursorRange::one(CCursor::new(5)), d.text.clone()));
        st.set_undoer(u);
        st.store(ctx, crate::views::editor_id(d));
        run_bar(ctx, tabs, 900.0, 2);
        let mut seen = Vec::new();
        for _ in 0..12 {
            run_bar_with(ctx, tabs, 900.0, 2, vec![key(egui::Key::Tab)]);
            if let Some(f) = ctx.memory(|m| m.focused())
                && !seen.contains(&f)
            {
                seen.push(f);
            }
        }
        seen
    }

    fn key(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// Drive R3-4: with tabs overflowing, Tab never stops on a tab the row
    /// hides (no ring could show); the chevron is the way to them (R-Q13).
    #[test]
    fn hidden_tabs_are_not_tab_stops() {
        let ctx = egui::Context::default();
        let mut tabs = fifteen_tabs();
        tabs.active = 14;
        let o = run_bar(&ctx, &tabs, 600.0, 3);
        let more = o.more.expect("no chevron");
        let mut seen = Vec::new();
        for _ in 0..30 {
            run_bar_with(&ctx, &tabs, 600.0, 2, vec![key(egui::Key::Tab)]);
            if let Some(f) = ctx.memory(|m| m.focused())
                && !seen.contains(&f)
            {
                seen.push(f);
            }
        }
        let rects: Vec<Rect> = (seen.iter())
            .filter_map(|f| ctx.read_response(*f).map(|r| r.rect))
            .collect();
        for r in &rects {
            assert!(
                r.left() >= o.row.left() - 0.5,
                "a hidden tab is a stop: {r:?}"
            );
        }
        assert!(
            rects.iter().any(|r| r.center() == more.center()),
            "the chevron is no stop"
        );
    }

    /// Drive N8: the keyboard follows the bar left to right: Format, then
    /// Undo and Redo, then Copy document.
    #[test]
    fn tab_order_follows_the_bar_left_to_right() {
        let ctx = egui::Context::default();
        let seen = stops_with_undo(&ctx, &mut Tabs::default());
        let at = |id: &str| seen.iter().position(|f| *f == Id::unique(id));
        let (f, u, c) = (at("bar-format"), at("bar-undo"), at("bar-copy"));
        assert!(f.is_some() && u.is_some() && c.is_some(), "{seen:?}");
        assert!(f < u && u < c, "Format {f:?}, Undo {u:?}, Copy {c:?}");
    }

    /// Drive N3: the arrows never move the keyboard off a bar control, where
    /// it could land with no ring showing; only Tab walks the bar.
    #[test]
    fn arrows_never_move_focus_in_the_bar() {
        let ctx = egui::Context::default();
        let mut tabs = Tabs::default();
        let seen = stops_with_undo(&ctx, &mut tabs);
        for (i, &stop) in seen.iter().enumerate() {
            ctx.memory_mut(|m| m.request_focus(stop));
            run_bar(&ctx, &tabs, 900.0, 2);
            for k in [
                egui::Key::ArrowLeft,
                egui::Key::ArrowRight,
                egui::Key::ArrowUp,
                egui::Key::ArrowDown,
            ] {
                run_bar_with(&ctx, &tabs, 900.0, 2, vec![key(k)]);
                assert_eq!(
                    ctx.memory(|m| m.focused()),
                    Some(stop),
                    "{k:?} moved the focus off stop {i}"
                );
            }
        }
    }

    /// R-T3: with no document no tab is drawn, so the bar reports none and
    /// the window outline runs to the corner (R-C7).
    #[test]
    fn no_document_reports_no_mode_tab() {
        let ctx = egui::Context::default();
        let out = run_bar(&ctx, &Tabs::default(), 600.0, 2);
        assert!(!out.mode_tab.is_positive(), "{:?}", out.mode_tab);
        let mut tabs = Tabs::default();
        tabs.new_untitled(crate::doc::Mode::Live);
        let out = run_bar(&ctx, &tabs, 600.0, 2);
        assert_eq!(out.mode_tab.right(), 600.0);
    }

    /// Review 07 S8: Enter on a focused tab switches to it, even with the
    /// pointer resting on its close slot.
    #[test]
    fn enter_on_a_focused_tab_never_closes_it() {
        let mut tabs = Tabs::default();
        tabs.new_untitled(crate::doc::Mode::Source);
        tabs.new_untitled(crate::doc::Mode::Source);
        tabs.active = 0;
        let ctx = egui::Context::default();
        let out = run_bar(&ctx, &tabs, 900.0, 2);
        let tab = out.active_tab.unwrap();
        let slot = pos2(tab.right() - 15.0, tab.center().y);
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let mut actions = Vec::new();
        run_bar_acting(
            &ctx,
            &tabs,
            900.0,
            2,
            vec![egui::Event::PointerMoved(slot), key(egui::Key::Tab)],
            &mut actions,
        );
        // Pointer still parked on the close slot; the keyboard presses Enter.
        actions.clear();
        run_bar_acting(
            &ctx,
            &tabs,
            900.0,
            1,
            vec![egui::Event::PointerMoved(slot), key(egui::Key::Enter)],
            &mut actions,
        );
        assert!(
            !actions.iter().any(|a| matches!(a, Action::Close(_))),
            "{actions:?}"
        );
        assert!(
            actions.contains(&Action::Switch(tabs.docs[0].id)),
            "{actions:?}"
        );
    }

    /// R-K4: the bar's Copy keeps its whole slot, left of the window
    /// controls, down to the smallest window; the tabs give way first.
    #[test]
    fn copy_keeps_its_slot_in_a_narrow_bar() {
        let mut tabs = Tabs::default();
        for i in 0..14 {
            tabs.new_untitled(crate::doc::Mode::Source);
            tabs.docs[i].path = Some(format!("a-rather-long-file-name-{i:02}.md").into());
        }
        for (width, place) in [
            (360.0, CopyButton::Bar),
            (980.0, CopyButton::Bar),
            (980.0, CopyButton::Page),
        ] {
            let ctx = egui::Context::default();
            let s = Settings {
                copy_button: place,
                undo_buttons: UndoButtons::Bar,
                ..Settings::default()
            };
            let pal = crate::theme::builtin(&s.theme);
            let mut out = None;
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(width, 400.0))),
                    ..Default::default()
                };
                let mut full = ctx.run_ui(input, |ui| {
                    out = Some(show(ui, &tabs, &s, &pal, false, &mut Vec::new()));
                });
                full.textures_delta.clear();
            }
            let out = out.unwrap();
            if place != CopyButton::Bar {
                assert_eq!(out.copy, None);
                assert!(out.undo.is_some(), "Undo needs no Copy");
                continue;
            }
            let copy = out.copy.expect("no Copy in the bar");
            let controls_left = out.corner.left() - CONTROL_GAP - 3.0 * s.bar.control_width;
            assert!(
                (copy.right() - controls_left).abs() < 0.5,
                "{copy:?} at {width}"
            );
            // R-M4: the slot holds "Copy document", the longer word.
            let label = ctx.fonts_mut(|f| {
                f.layout_no_wrap(
                    "Copy document".into(),
                    FontId::proportional(13.0),
                    Color32::WHITE,
                )
                .size()
                .x
            });
            assert!(
                copy.width() >= label + 8.0,
                "{copy:?} narrower than Copy document"
            );
            // R-M3: Undo and Redo sit just left of Copy while the tab row keeps
            // 160 pt; below that they hide and Copy stays.
            let first = match (out.undo, out.redo) {
                (Some(u), Some(r)) => {
                    assert!(width > 900.0, "Undo and Redo crowd the tabs at {width}");
                    assert!((r.right() - copy.left()).abs() < 0.5, "Redo not by Copy");
                    assert!((u.right() - r.left()).abs() < 0.5, "Undo not by Redo");
                    assert!(u.left() - out.row.left() >= 160.0, "tab row under 160");
                    u.left()
                }
                (None, None) => {
                    assert!(width < 400.0, "no Undo and Redo at {width}");
                    copy.left()
                }
                _ => panic!("Undo without Redo"),
            };
            assert!(
                out.row.right() <= first + 0.5,
                "tabs run under the buttons at {width}: row {:?}, first {first}",
                out.row
            );
        }
    }

    /// R-O1 rule 9: at 200% (980 pixels, 490 points) with the real interface
    /// font, every bar control is whole: Copy document keeps its slot by the
    /// window controls, Undo and Redo give way before Copy does, and the tabs
    /// end before the first control.
    #[test]
    fn the_bar_is_whole_at_200_percent() {
        let mut tabs = Tabs::default();
        for i in 0..6 {
            tabs.new_untitled(crate::doc::Mode::Source);
            tabs.docs[i].path = Some(format!("notes-{i:02}.md").into());
        }
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let s = Settings::default();
        let pal = crate::theme::builtin(&s.theme);
        let width = 490.0;
        let mut out = None;
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(width, 360.0))),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                out = Some(show(ui, &tabs, &s, &pal, false, &mut Vec::new()));
            });
            full.textures_delta.clear();
        }
        let out = out.unwrap();
        let copy = out.copy.expect("Copy document gave way");
        let label = ctx.fonts_mut(|f| {
            f.layout_no_wrap(
                "Copy document".into(),
                FontId::proportional(13.0),
                Color32::WHITE,
            )
            .size()
            .x
        });
        assert!(copy.width() >= label + 8.0, "{copy:?} cuts Copy document");
        let controls_left = out.corner.left() - CONTROL_GAP - 3.0 * s.bar.control_width;
        assert!((copy.right() - controls_left).abs() < 0.5, "{copy:?}");
        let first = match (out.undo, out.redo) {
            (Some(u), Some(r)) => {
                assert!(u.left() - out.row.left() >= 160.0, "tab row under 160");
                assert!(r.right() <= copy.left() + 0.5);
                u.left()
            }
            (None, None) => copy.left(),
            _ => panic!("Undo without Redo"),
        };
        assert!(
            out.row.right() <= first + 0.5,
            "tabs run under the controls"
        );
        assert!(
            out.row.left() >= 0.0 && out.row.width() > 0.0,
            "no room for tabs"
        );
    }

    fn icon_settings(at_bottom: bool) -> Settings {
        let mut s = Settings::default();
        s.corner.click = crate::config::groups::CornerClick::Icons;
        if !at_bottom {
            s.bar_position = BarPosition::Top;
        }
        s
    }

    /// R-M7: with the icons on, a 640 pt bar gives way by R-M3's order: the
    /// tab grows to its three segments, and Copy document and the window
    /// controls stay whole beside it.
    #[test]
    fn icons_keep_copy_and_window_controls_whole_at_640() {
        let mut tabs = Tabs::default();
        for i in 0..6 {
            tabs.new_untitled(crate::doc::Mode::Live);
            tabs.docs[i].path = Some(format!("notes-{i:02}.md").into());
        }
        let s = icon_settings(true);
        let (ctx, out) = bar_at(640.0, &s, &tabs, vec![]);
        let tab_w = corner::icons_width(s.bar.height);
        assert!(tab_w > 68.0, "the tab did not grow: {tab_w}");
        assert!(
            (out.mode_tab.width() - tab_w).abs() < 0.5,
            "{:?}",
            out.mode_tab
        );
        assert!((out.mode_tab.right() - 640.0).abs() < 0.5);
        let controls_left = out.corner.left() - CONTROL_GAP - 3.0 * s.bar.control_width;
        assert!(controls_left >= 0.0);
        let copy = out.copy.expect("Copy document gave way");
        assert!((copy.right() - controls_left).abs() < 0.5, "{copy:?}");
        let label = ctx.fonts_mut(|f| {
            f.layout_no_wrap(
                "Copy document".into(),
                FontId::proportional(13.0),
                Color32::WHITE,
            )
            .size()
            .x
        });
        assert!(copy.width() >= label + 8.0, "{copy:?} cuts Copy document");
        let first = out.format.or(out.undo).map_or(copy.left(), |r| r.left());
        assert!(
            out.row.right() <= first + 0.5,
            "tabs run under the controls"
        );
        if let Some(u) = out.undo {
            assert!(u.left() - out.row.left() >= 160.0, "tab row under 160");
        }
    }

    /// R-M7, R-O1 rule 9: at 200% (490 points wide, real fonts) a click on
    /// each icon segment of the bar's tab sets its mode, bar at the bottom
    /// and the top.
    #[test]
    fn icon_segments_pick_at_200_percent() {
        let mut tabs = Tabs::default();
        tabs.new_untitled(crate::doc::Mode::Live);
        for at_bottom in [true, false] {
            let s = icon_settings(at_bottom);
            let pal = crate::theme::builtin(&s.theme);
            let (_, out) = bar_sized(vec2(490.0, 360.0), &s, &tabs, vec![]);
            for (r, m) in corner::segments(out.mode_tab)
                .into_iter()
                .zip(crate::doc::Mode::ALL)
            {
                let ctx = egui::Context::default();
                crate::fonts::install(&ctx, None, None);
                let at = r.center();
                let btn = |pressed| egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                };
                let mut actions = Vec::new();
                for events in [
                    vec![],
                    vec![egui::Event::PointerMoved(at)],
                    vec![btn(true)],
                    vec![btn(false)],
                ] {
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(490.0, 360.0))),
                        events,
                        ..Default::default()
                    };
                    let mut full = ctx.run_ui(input, |ui| {
                        show(ui, &tabs, &s, &pal, false, &mut actions);
                    });
                    full.textures_delta.clear();
                }
                assert_eq!(actions, [Action::SetMode(m)], "bottom {at_bottom}");
            }
        }
    }

    fn bar_at(
        width: f32,
        s: &Settings,
        tabs: &Tabs,
        events: Vec<egui::Event>,
    ) -> (egui::Context, BarOut) {
        bar_sized(vec2(width, 400.0), s, tabs, events)
    }

    fn bar_sized(
        size: egui::Vec2,
        s: &Settings,
        tabs: &Tabs,
        events: Vec<egui::Event>,
    ) -> (egui::Context, BarOut) {
        let ctx = egui::Context::default();
        let pal = crate::theme::builtin(&s.theme);
        let mut out = None;
        let mut events = events;
        for i in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                events: if i == 1 {
                    std::mem::take(&mut events)
                } else {
                    Vec::new()
                },
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                out = Some(show(ui, tabs, s, &pal, false, &mut Vec::new()));
            });
            full.textures_delta.clear();
        }
        (ctx, out.unwrap())
    }

    /// R-K1g (1)(a): Format sits just left of Undo; narrow windows drop Undo
    /// and Redo first, then Format, never Copy; `format_button` hides it.
    #[test]
    fn format_sits_left_of_undo_and_hides_after_it() {
        let mut tabs = Tabs::default();
        tabs.new_untitled(crate::doc::Mode::Read);
        let s = Settings::default();
        let (_, wide) = bar_at(980.0, &s, &tabs, vec![]);
        let f = wide.format.expect("no Format at 980");
        let u = wide.undo.expect("no Undo at 980");
        assert!((f.right() - u.left()).abs() < 0.5, "Format not by Undo");
        assert!(wide.row.right() <= f.left() + 0.5, "tabs under Format");
        let mut seen_format_alone = false;
        for w in (300..980).step_by(10) {
            let (_, o) = bar_at(w as f32, &s, &tabs, vec![]);
            assert!(o.copy.is_some(), "Copy gone at {w}");
            if o.undo.is_some() {
                assert!(o.format.is_some(), "Format hid before Undo at {w}");
            }
            if let Some(f) = o.format {
                assert!(
                    f.left() - o.row.left() >= 160.0 - 0.5,
                    "tab row under 160 at {w}"
                );
                seen_format_alone |= o.undo.is_none();
            }
        }
        assert!(seen_format_alone, "Format never outlasts Undo");
        let hidden = Settings {
            format_button: crate::settings::FormatButton::Hidden,
            ..Settings::default()
        };
        assert_eq!(bar_at(980.0, &hidden, &tabs, vec![]).1.format, None);
    }

    /// A click on Format opens the popover; it is a button for screen readers.
    #[test]
    fn a_click_on_format_opens_the_popover() {
        let mut tabs = Tabs::default();
        tabs.new_untitled(crate::doc::Mode::Read);
        let s = Settings::default();
        let (_, o) = bar_at(980.0, &s, &tabs, vec![]);
        let at = o.format.expect("no Format").center();
        let click = vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        let (ctx, _) = bar_at(980.0, &s, &tabs, click);
        assert!(egui::Popup::is_any_open(&ctx), "no popover after the click");
    }

    /// R-T2: the Format popover sits on the bar, so both bar-side corners
    /// are square and the far ones take the panel radius.
    #[test]
    fn the_format_popover_is_square_on_the_bar() {
        let style = egui::Style {
            visuals: crate::theme::visuals(&crate::theme::LIGHT, &Default::default()),
            ..Default::default()
        };
        let p = crate::style::PANEL;
        let r = popover_frame(&style, true).corner_radius;
        assert_eq!([r.nw, r.ne, r.sw, r.se], [p, p, 0, 0]);
        let r = popover_frame(&style, false).corner_radius;
        assert_eq!([r.nw, r.ne, r.sw, r.se], [0, 0, p, p]);
    }

    /// In a short window the Format popover fits between the
    /// window's edge and the bar (it scrolls), so every row can be reached.
    #[test]
    fn the_format_popover_fits_a_short_window() {
        let mut tabs = Tabs::default();
        tabs.new_untitled(crate::doc::Mode::Live);
        let s = Settings::default();
        let size = vec2(600.0, 260.0);
        let (_, o) = bar_sized(size, &s, &tabs, vec![]);
        let at = o.format.expect("no Format").center();
        let click = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let events = vec![egui::Event::PointerMoved(at), click(true), click(false)];
        let (ctx, o) = bar_sized(size, &s, &tabs, events);
        let r = ctx
            .data(|d| d.get_temp::<Option<Rect>>(egui::Id::unique(("format-keep", "popover"))))
            .flatten()
            .expect("no popover");
        let bar = o.format.unwrap();
        assert!(
            r.top() >= 0.0 && r.bottom() <= size.y && !r.shrink(1.0).intersects(bar),
            "popover {r:?} in a {size:?} window, Format at {bar:?}"
        );
    }

    /// Drive AE-20: a dimmed bar word (Undo with nothing to undo) stays at
    /// least 3:1 on the bar in every built-in theme, and still reads as
    /// dimmer than an enabled one.
    #[test]
    fn dimmed_bar_words_hold_3_to_1() {
        use crate::theme::{ThemeKind, contrast};
        for k in ThemeKind::ALL {
            let p = k.palette();
            // Drawn over the bar: a premultiplied colour plus what shows through.
            let (c, bg) = (super::disabled_word(&p), p.bar.0);
            let through = 1.0 - c.a() as f32 / 255.0;
            let mix = |a: u8, b: u8| (a as f32 + b as f32 * through).round().min(255.0) as u8;
            let shown =
                egui::Color32::from_rgb(mix(c.r(), bg.r()), mix(c.g(), bg.g()), mix(c.b(), bg.b()));
            let dim = contrast(shown, bg);
            assert!(dim >= 3.0, "{k:?}: {dim:.2}:1");
            assert!(dim < contrast(p.muted.0, p.bar.0), "{k:?}: not dimmer");
        }
    }

    /// R-Q13: tabs shrink to a floor before the row overflows; the floor
    /// keeps the dot slot and about 8 characters; a short name keeps its
    /// own width; past the floor the chevron shows and takes its slot.
    #[test]
    fn tabs_shrink_to_the_floor_before_the_chevron() {
        let fit = fit_tabs(&[200.0; 3], 90.0, 600.0, 28.0);
        assert_eq!(
            fit,
            Fit {
                widths: vec![200.0; 3],
                row: 600.0,
                chevron: false
            }
        );
        let fit = fit_tabs(&[200.0, 200.0, 60.0, 200.0], 90.0, 600.0, 28.0);
        assert!(!fit.chevron, "{fit:?}");
        assert_eq!(fit.widths[2], 60.0, "a short tab grew or shrank");
        assert!(fit.widths.iter().sum::<f32>() <= 600.5, "{fit:?}");
        assert!(fit.widths.iter().all(|w| *w >= 60.0), "{fit:?}");
        let fit = fit_tabs(&[200.0; 15], 90.0, 600.0, 28.0);
        assert!(fit.chevron, "15 floor tabs fit 600: {fit:?}");
        assert_eq!(fit.row, 572.0, "the chevron's slot is not reserved");
        assert!(fit.widths.iter().all(|w| *w == 90.0), "{fit:?}");
        // One floor tab and the chevron do not fit: the chevron alone.
        let fit = fit_tabs(&[200.0; 2], 90.0, 100.0, 28.0);
        assert!(fit.chevron && fit.row == 0.0, "{fit:?}");
    }

    /// R-Q13: a tab is hidden when any part of it lies outside the row.
    #[test]
    fn hidden_tabs_are_the_ones_not_wholly_in_the_row() {
        let row = Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 32.0));
        let tab = |x: f32| Rect::from_min_size(pos2(x, 0.0), vec2(90.0, 32.0));
        let tabs = [tab(-50.0), tab(40.0), tab(130.0), tab(220.0)];
        assert_eq!(hidden(&tabs, row), vec![0, 2, 3]);
        assert_eq!(hidden(&tabs, Rect::NOTHING), vec![0, 1, 2, 3]);
    }

    /// R-Q13: a fade never covers the active tab, and shrinks in a row
    /// narrower than three fade widths.
    #[test]
    fn fades_never_cover_the_active_tab() {
        let r = |a: f32, b: f32| egui::Rangef::new(a, b);
        assert_eq!(fade_widths(r(0.0, 600.0), None, true, true), (FADE, FADE));
        assert_eq!(fade_widths(r(0.0, 600.0), None, false, true), (0.0, FADE));
        let (l, rt) = fade_widths(r(0.0, 600.0), Some(r(10.0, 590.0)), true, true);
        assert_eq!((l, rt), (10.0, 10.0));
        let (l, rt) = fade_widths(r(0.0, 60.0), None, true, true);
        assert_eq!((l, rt), (20.0, 20.0));
    }

    fn fifteen_tabs() -> Tabs {
        let mut tabs = Tabs::default();
        for i in 0..15 {
            tabs.new_untitled(crate::doc::Mode::Source);
            tabs.docs[i].path = Some(format!("a-rather-long-file-name-{i:02}.md").into());
        }
        tabs
    }

    /// R-Q13: the chevron shows only while a tab is hidden, at the end of the
    /// tab row before Format; when one floor tab and the chevron cannot fit,
    /// the chevron stays alone; Copy document never hides.
    #[test]
    fn the_chevron_shows_only_when_a_tab_is_hidden() {
        let s = Settings::default();
        let mut two = Tabs::default();
        two.new_untitled(crate::doc::Mode::Source);
        two.new_untitled(crate::doc::Mode::Source);
        assert_eq!(bar_at(980.0, &s, &two, vec![]).1.more, None);
        let tabs = fifteen_tabs();
        let (_, o) = bar_at(980.0, &s, &tabs, vec![]);
        let more = o.more.expect("no chevron with 15 tabs at 980");
        let f = o.format.expect("no Format");
        assert!(
            (more.right() - f.left()).abs() < 0.5,
            "{more:?} not by {f:?}"
        );
        assert!(o.row.right() <= more.left() + 0.5, "tabs under the chevron");
        let tab = o.active_tab.expect("no active tab");
        assert!(o.row.expand(0.5).contains_rect(tab), "{tab:?} cut");
        let (_, o) = bar_at(330.0, &s, &tabs, vec![]);
        assert!(o.more.is_some() && o.copy.is_some(), "{:?}", o.more);
        if let Some(t) = o.active_tab {
            assert!(
                o.row.expand(0.5).contains_rect(t),
                "a cut tab at 330: {t:?}"
            );
        }
    }

    /// R-Q13: the chevron's menu lists every tab in bar order, checks the
    /// active one and marks the unsaved ones; picking one switches to it.
    #[cfg(debug_assertions)] // reads widget info, which egui keeps only with debug assertions
    #[test]
    fn the_tab_menu_checks_the_active_tab_and_marks_unsaved() {
        let s = Settings::default();
        let mut tabs = fifteen_tabs();
        tabs.active = 7;
        tabs.docs[3].text.push('x');
        let (_, o) = bar_at(980.0, &s, &tabs, vec![]);
        let at = o.more.expect("no chevron").center();
        let b = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let ctx = egui::Context::default();
        // Keeps each widget's role and label.
        #[cfg(debug_assertions)] // the field exists only with debug assertions
        ctx.global_style_mut(|st| st.debug.show_interactive_widgets = true);
        let events = vec![egui::Event::PointerMoved(at), b(true), b(false)];
        let mut actions = Vec::new();
        run_bar_acting(&ctx, &tabs, 980.0, 1, vec![], &mut actions);
        run_bar_acting(&ctx, &tabs, 980.0, 3, events, &mut actions);
        let found: Vec<(egui::WidgetInfo, Rect)> = ctx.viewport(|v| {
            let w = &v.prev_pass.widgets;
            w.layers()
                .flat_map(|(_, rs)| rs.iter())
                .filter_map(|r| Some((w.info(r.id)?.clone(), r.rect)))
                .filter(|(i, _)| i.role == egui::Role::MenuItemCheckBox)
                .collect()
        });
        let rows: Vec<&egui::WidgetInfo> = found.iter().map(|(i, _)| i).collect();
        assert_eq!(rows.len(), 15, "{rows:?}");
        // The active row is scrolled into the menu's view; a click on it
        // switches to that tab.
        let at = found[7].1.center();
        let b = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let events = vec![egui::Event::PointerMoved(at), b(true), b(false)];
        run_bar_acting(&ctx, &tabs, 980.0, 2, events, &mut actions);
        assert!(
            actions.contains(&Action::Switch(tabs.docs[7].id)),
            "{actions:?}"
        );
        for (i, r) in rows.iter().enumerate() {
            let label = r.label.clone().unwrap_or_default();
            assert!(
                label.starts_with(&format!("a-rather-long-file-name-{i:02}.md")),
                "{label}"
            );
            assert_eq!(r.selected, Some(i == 7), "{label}");
            assert_eq!(label.ends_with(", unsaved"), i == 3, "{label}");
        }
    }

    /// Gate on R-Q13: a tab list taller than its room shows its scroll bar,
    /// as the settings popup and the Format menu do, so rows hidden above
    /// or below the active one are announced.
    #[cfg(debug_assertions)] // reads widget info, which egui keeps only with debug assertions
    #[test]
    fn an_overflowing_tab_list_shows_its_scroll_bar() {
        let s = Settings::default();
        let mut tabs = fifteen_tabs();
        tabs.active = 14;
        let (_, o) = bar_at(980.0, &s, &tabs, vec![]);
        let at = o.more.expect("no chevron").center();
        let b = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let ctx = egui::Context::default();
        #[cfg(debug_assertions)] // the field exists only with debug assertions
        ctx.global_style_mut(|st| st.debug.show_interactive_widgets = true);
        let events = vec![egui::Event::PointerMoved(at), b(true), b(false)];
        run_bar(&ctx, &tabs, 980.0, 1);
        run_bar_with(&ctx, &tabs, 980.0, 3, events);
        let (layer, row) = ctx
            .viewport(|v| {
                let w = &v.prev_pass.widgets;
                w.layers().find_map(|(l, rs)| {
                    rs.iter()
                        .find(|r| {
                            w.info(r.id)
                                .is_some_and(|i| i.role == egui::Role::MenuItemCheckBox)
                        })
                        .map(|r| (*l, r.rect))
                })
            })
            .expect("no tab menu");
        let area = ctx.memory(|m| m.area_rect(layer.id)).expect("no menu area");
        // A floating bar takes no room: the row runs to the frame's margin;
        // a solid one takes its 6 pt and more.
        assert!(
            area.right() - row.right() > crate::style::S1 + 4.0,
            "no scroll bar beside {row:?} in {area:?}"
        );
    }

    /// Gate on R-Q13: the chevron's unsaved dot is the tabs' own dot (3 pt,
    /// the inactive tab colour) and sits on the side the chevron points,
    /// mirrored with the bar on top.
    #[test]
    fn the_chevron_dot_is_the_tabs_dot() {
        let mut tabs = fifteen_tabs();
        tabs.active = 14;
        tabs.docs[0].text.push('x');
        for pos in [BarPosition::Bottom, BarPosition::Top] {
            let s = Settings {
                bar_position: pos,
                ..Settings::default()
            };
            let pal = crate::theme::builtin(&s.theme);
            let ctx = egui::Context::default();
            let mut out = None;
            let mut shapes = Vec::new();
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(980.0, 400.0))),
                    ..Default::default()
                };
                let mut full = ctx.run_ui(input, |ui| {
                    out = Some(show(ui, &tabs, &s, &pal, false, &mut Vec::new()));
                });
                full.textures_delta.clear();
                shapes = full.shapes;
            }
            let more = out.unwrap().more.expect("no chevron");
            let dots: Vec<egui::epaint::CircleShape> = shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Circle(d) if more.expand(8.0).contains(d.center) => Some(*d),
                    _ => None,
                })
                .collect();
            assert_eq!(dots.len(), 1, "{pos:?}: {dots:?}");
            let d = dots[0];
            assert_eq!((d.radius, d.fill), (3.0, pal.tab_inactive.0), "{pos:?}");
            let up = d.center.y < more.center().y;
            assert_eq!(up, pos == BarPosition::Bottom, "{pos:?}: {d:?} by {more:?}");
        }
    }

    /// Gate on R-Q15: a disabled menu row (Undo with no history) is drawn
    /// in the bar's dimmed-word colour, chord too, in every theme: one
    /// meaning, one look (R-O1 rule 12), at least 3:1 (AE-20).
    #[test]
    fn a_disabled_menu_row_is_the_bars_dimmed_word() {
        for k in crate::theme::ThemeKind::ALL {
            let pal = k.palette();
            let ctx = egui::Context::default();
            ctx.set_visuals(crate::theme::visuals(&pal, &Default::default()));
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 100.0))),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                crate::views::format::row(ui, "Undo", "Ctrl+Z", false, false);
            });
            full.textures_delta.clear();
            let colours: Vec<(String, Color32)> = full
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) => Some((
                        t.galley.text().to_owned(),
                        t.galley.job.sections[0].format.color,
                    )),
                    _ => None,
                })
                .collect();
            assert_eq!(colours.len(), 2, "{k:?}: {colours:?}");
            for (w, c) in colours {
                assert_eq!(c, disabled_word(&pal), "{k:?}: {w}");
                assert!(crate::theme::contrast(c, pal.bar.0) >= 3.0, "{k:?}: {w}");
            }
        }
    }
}
