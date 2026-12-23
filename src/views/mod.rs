//! The document area: one view per mode, a shared column, the copy control.

pub mod autoscroll;
pub mod copy;
pub mod format;
#[cfg(test)]
mod headless;
pub mod live;
pub mod read;
pub mod source;

use crate::doc::{Document, Mode};
use crate::fonts;
use crate::settings::Settings;
use crate::theme::Palette;
use crate::toast::Toast;
use eframe::egui::{self, Id, Rect, RichText, ScrollArea, text::CCursor};

/// What every view gets besides the document.
pub struct Env<'a> {
    pub pal: &'a Palette,
    pub settings: &'a Settings,
    pub toast: &'a mut Toast,
    /// The current find match, a byte range in the text (R-F28). Source and Live
    /// mark it in the editor; Read tints the block that contains it.
    pub find_highlight: Option<std::ops::Range<usize>>,
    /// Scroll to `find_highlight` this frame (the user moved to it).
    pub find_scroll: bool,
}

/// The editor's widget id: one per tab, shared by Source and Live so undo
/// survives a mode switch and never crosses tabs (R-F26).
/// The char index of the glyph under `rel` (galley-relative), or `None` off
/// the rows. `cursor_from_pos` gives the nearest boundary, which names the
/// next glyph over the right half of each one (review 03 N1).
pub fn char_at(galley: &egui::Galley, rel: egui::Vec2) -> Option<usize> {
    if !galley.rows.iter().any(|r| r.rect().contains(rel.to_pos2())) {
        return None;
    }
    let c = galley.cursor_from_pos(rel);
    let left = galley.pos_from_cursor(c).min.x;
    Some(match c.index.0 {
        i if left > rel.x && i > 0 => i - 1,
        i => i,
    })
}

pub fn editor_id(doc: &Document) -> Id {
    Id::unique(("editor", doc.id))
}

/// Whether the bar's Undo and Redo can act on `doc` (R-M3): as Ctrl+Z and
/// Ctrl+Y would, in an open table cell too (round 22 N3).
pub fn history(ctx: &egui::Context, doc: &Document) -> (bool, bool) {
    let id = editor_id(doc);
    read::edit::cell_history(ctx, id)
        .unwrap_or_else(|| crate::text_menu::history(ctx, id, &doc.text))
}

/// The bar's Undo (or Redo) on `doc` (R-M3); an open cell takes it as its
/// Ctrl+Z (Ctrl+Y) next frame.
pub fn history_step(ctx: &egui::Context, doc: &mut Document, redo: bool) {
    let id = editor_id(doc);
    if !read::edit::request_history(ctx, id, redo) {
        crate::text_menu::step(ctx, id, &mut doc.text, redo);
    }
}

/// Width of the text column: `line_width` average characters of the body font
/// at body size (R-J2), never wider than `avail`. One unit is the mean advance
/// of a lowercase English reference sentence, spaces included.
pub fn column_width(ui: &egui::Ui, settings: &Settings, avail: f32) -> f32 {
    (char_unit(ui, settings) * settings.line_width as f32).min(avail)
}

/// One R-J2 unit: the mean advance of a lowercase English reference sentence,
/// spaces included, in the body font at body size.
const REFERENCE: &str = "the quick brown fox jumps over the lazy dog while \
        a small river runs quietly past the old mill and into town";

fn char_unit(ui: &egui::Ui, settings: &Settings) -> f32 {
    let font = fonts::body(settings.base_size);
    let total: f32 = ui
        .ctx()
        .fonts_mut(|f| REFERENCE.chars().map(|c| f.glyph_width(&font, c)).sum());
    total / REFERENCE.chars().count() as f32
}

/// What Live's column was measured from (R-J3).
#[derive(Clone, Copy, Default)]
struct LiveWidth {
    /// The tab was in Live last frame.
    live: bool,
    hash: u64,
    base: f32,
    /// The typography it was measured with.
    typo: u64,
    /// The widest hard-wrapped prose line as Live lays it out, if hard-wrapped.
    widest: Option<f32>,
    /// The text as last typed in this tab, so a save is told from a reload.
    typed: u64,
}

/// Live's column: a hard-wrapped document widens it to its widest prose line,
/// between the line width column and 100 units or the window (R-J3). Measured
/// on entering Live and whenever the clean text changes (open, reload, save),
/// never while typing. A font change measures again too: the key holds the
/// body font's average character width. Also whether the column is clamped:
/// the widest prose line does not fit it (ruling A1).
fn live_width(ui: &egui::Ui, doc: &Document, env: &Env, room: f32) -> (f32, bool) {
    let key = Id::unique(("live-width", doc.id));
    let unit = char_unit(ui, env.settings).to_bits();
    // The palette too: a theme can set quotes in italic (round-20 S1).
    let typo = egui::util::hash((format!("{:?}{:?}", env.settings.typography, env.pal), unit));
    let mut w = ui
        .data(|d| d.get_temp::<LiveWidth>(key))
        .unwrap_or_default();
    let base = env.settings.base_size;
    let h = egui::util::hash(&doc.text);
    let dirty = doc.is_dirty();
    if dirty && w.typed != h {
        w.typed = h;
        ui.data_mut(|d| d.insert_temp(key, w));
    }
    let clean_changed = !dirty && h != w.hash;
    // Read measures on open, reload and mode switch, not on saving its own
    // edits, so a save never moves the page sideways (R-K1b, a11y NEW-10).
    if clean_changed && h == w.typed && shown_mode(doc) == Mode::Read && w.live {
        w.hash = h;
        ui.data_mut(|d| d.insert_temp(key, w));
    }
    let clean_changed = clean_changed && h != w.hash;
    // Spacing changes the widest line too, so it measures again.
    if !w.live || w.base != base || w.typo != typo || clean_changed {
        w = LiveWidth {
            live: true,
            hash: h,
            base,
            typo,
            widest: widest_line(ui, &doc.text, env),
            typed: w.typed,
        };
        ui.data_mut(|d| d.insert_temp(key, w));
    }
    let lo = column_width(ui, env.settings, room);
    // The cap counts characters as spaced (R-Q4k follow-up): every glyph
    // gains the letter amount and each space the word amount too.
    let t = &env.settings.typography;
    let spaces = REFERENCE.matches(' ').count() as f32 / REFERENCE.chars().count() as f32;
    let spaced = (t.letter_spacing + t.word_space() * spaces) * base;
    let hi = ((char_unit(ui, env.settings) + spaced) * 100.0).min(room);
    let width = w.widest.map_or(lo, |x| x.min(hi).max(lo));
    (width, w.widest.is_some_and(|x| x > width))
}

/// Notes that the tab left Live, so coming back measures again.
fn left_live(ui: &egui::Ui, doc: &Document) {
    let key = Id::unique(("live-width", doc.id));
    ui.data_mut(|d| {
        if let Some(mut w) = d.get_temp::<LiveWidth>(key) {
            w.live = false;
            d.insert_temp(key, w);
        }
    });
}

/// The width of the widest hard-wrapped prose line laid out as Live or Read
/// draws it.
fn widest_line(ui: &egui::Ui, text: &str, env: &Env) -> Option<f32> {
    let mut lines = crate::markdown::wrap::hard_wrapped(text)?;
    // Lay out only the longest few exactly; character count ranks them.
    lines.sort_by_key(|l| std::cmp::Reverse(l.chars().count()));
    lines.truncate(12);
    let base = env.settings.base_size;
    ui.ctx().fonts_mut(|f| {
        let mut widest: f32 = 0.0;
        for line in lines {
            let b = live::job(
                line,
                env.pal,
                base,
                &env.settings.typography,
                live::Flavor::Live,
                &mut |s, font| s.chars().map(|c| f.glyph_width(font, c)).sum(),
            );
            widest = widest.max(f.layout_job(b.job).size().x);
            // Read indents lists and quotes more than Live: fit both (R-K1b).
            let r = read::edit::plain_job(
                line,
                env.pal,
                base,
                &env.settings.typography,
                &mut |s, font| s.chars().map(|c| f.glyph_width(font, c)).sum(),
            );
            widest = widest.max(f.layout_job(r).size().x);
        }
        Some(widest.ceil() + 1.0)
    })
}

/// Inset from the window edges so the resize zones never cover text or the scrollbar.
const EDGE: f32 = 6.0;

/// Width Live and Read may use in a window `avail` wide: a side margin of a
/// sixteenth of the width, at least 20 points, so narrow windows never put
/// text against the edge (review 08 M5).
pub fn reading_room(avail: f32) -> f32 {
    avail - 2.0 * (avail / 16.0).max(20.0)
}

/// Draws the active document: notice, view for its mode, copy control.
pub fn show(ui: &mut egui::Ui, doc: &mut Document, env: &mut Env) {
    // Over the spacing cap the tab draws unspaced; the setting is kept (R-Q4i).
    let Some(line) = spacing_line(doc, &env.settings.typography) else {
        return show_doc(ui, doc, env, None);
    };
    let mut s = env.settings.clone();
    s.typography = spaced(doc, &s.typography);
    let mut env = Env {
        pal: env.pal,
        settings: &s,
        toast: &mut *env.toast,
        find_highlight: env.find_highlight.clone(),
        find_scroll: env.find_scroll,
    };
    show_doc(ui, doc, &mut env, Some(line))
}

fn show_doc(ui: &mut egui::Ui, doc: &mut Document, env: &mut Env, cut: Option<&str>) {
    let area = ui.max_rect();
    // The right-click menus stay inside the page, off the bar.
    crate::text_menu::set_page(ui.ctx(), area);
    let mode = shown_mode(doc);
    let note = match (notice(doc, &env.settings.shortcuts), cut) {
        (Some(a), Some(b)) => Some(format!(
            "{a}
{b}"
        )),
        (a, b) => a.or(b.map(str::to_owned)),
    };
    if let Some(n) = note {
        ui.add_space(6.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(n)
                    .size(env.settings.layout.ui_text_size)
                    .color(env.pal.muted.0),
            );
        });
    }
    let wrap = env.settings.word_wrap || mode == Mode::Read;
    // A thumb long enough to find and drag on a very long line or file
    // (drive N8); egui's default is 12 px.
    ui.spacing_mut().scroll.handle_min_length = 48.0;
    let mut scroll = if wrap {
        ScrollArea::vertical()
    } else {
        ScrollArea::both()
    };
    // R-M5: middle-click autoscroll moves the page, never the caret.
    if let Some(dy) = autoscroll::delta(ui.ctx(), doc.id)
        && dy != 0.0
    {
        scroll = scroll.vertical_scroll_offset(doc.scroll + dy);
    }
    let jump = Id::unique(("scroll-jump", doc.id));
    if let Some(y) = ui.data_mut(|d| d.remove_temp::<f32>(jump)) {
        scroll = scroll.vertical_scroll_offset(y);
    }
    // Ctrl+Home shows the page's top with its padding, as on open, not the
    // first line at the window's edge (a11y-edge NEW-15).
    let home = ui.input(|i| {
        i.events.iter().any(|e| {
            matches!(e, egui::Event::Key { key: egui::Key::Home, pressed: true, modifiers, .. }
                if modifiers.command && !modifiers.shift)
        })
    });
    if home && ui.memory(|m| m.has_focus(editor_id(doc))) {
        scroll = scroll.vertical_scroll_offset(0.0);
    }
    let mut editor = None;
    let mut origin = 0.0;
    let mut column = egui::Rangef::NOTHING;
    let mut on_link = false;
    let out = scroll
        .id_salt(("doc-scroll", doc.id))
        .auto_shrink(false)
        .show(ui, |ui| {
            origin = ui.cursor().top();
            let edge = env.settings.layout.edge_inset;
            // Line numbers take a gutter on the left, so text never moves under them.
            let gutter = match mode {
                Mode::Source | Mode::Live if env.settings.line_numbers => {
                    gutter_width(ui, &doc.text, env.settings.base_size)
                }
                _ => 0.0,
            };
            let full = ui.available_width() - 2.0 * edge - gutter;
            // Editable Read shares Live's width for hard-wrapped files (R-K1b).
            let editing_read = mode == Mode::Read && read::editable(doc);
            if mode != Mode::Live && !editing_read {
                left_live(ui, doc);
            }
            let (width, clamped) = match mode {
                Mode::Source => (full, false),
                Mode::Live => live_width(ui, doc, env, reading_room(ui.available_width())),
                Mode::Read if editing_read => {
                    live_width(ui, doc, env, reading_room(ui.available_width()))
                }
                Mode::Read => (
                    column_width(ui, env.settings, reading_room(ui.available_width())),
                    false,
                ),
            };
            let left = ui.max_rect().left() + edge + gutter + (full - width) / 2.0;
            column = egui::Rangef::new(left, left + width);
            // Center the column; the remainder is margin.
            ui.horizontal(|ui| {
                ui.add_space(edge + gutter + (full - width) / 2.0);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    let right = area.left() + edge + gutter + (full - width) / 2.0 + width;
                    ui.add_space(top_space(right, area, env.settings.layout.top_padding));
                    // Read's own room above the first line, so a switch does
                    // not move it (design review P1).
                    if mode != Mode::Read || read::editable(doc) {
                        ui.add_space(env.settings.base_size * env.settings.typography.top_space);
                    }
                    match mode {
                        Mode::Source => editor = Some(source::show(ui, doc, env)),
                        Mode::Live => editor = Some(live::show(ui, doc, env)),
                        Mode::Read if read::editable(doc) => {
                            editor = Some(read::edit::show(ui, doc, env, clamped))
                        }
                        Mode::Read => read::show(ui, doc, env),
                    }
                    if gutter > 0.0
                        && let Some(out) = &editor
                    {
                        line_numbers(ui, out, env);
                    }
                    // R-Q30: the same marks in Source, Live and editable Read.
                    if let Some(out) = &editor {
                        crate::spell::mark_editor(ui, out, &doc.text, env);
                    }
                    // R-M2: one right-click menu for every editor.
                    if let Some(out) = &editor {
                        let keys = (!doc.read_only).then_some(&env.settings.shortcuts);
                        if let Some(cmd) = crate::text_menu::attach(
                            ui,
                            out,
                            &mut doc.text,
                            doc.read_only,
                            true,
                            keys,
                            doc.mode == Mode::Read,
                        ) {
                            let said = format::run(ui.ctx(), doc, cmd, env.settings.read_markers);
                            format::say(ui.ctx(), env.toast, said);
                        }
                        on_link = crate::text_menu::on_link(ui, out, &doc.text);
                    }
                    let text_end = ui.cursor().top();
                    ui.add_space(env.settings.layout.bottom_padding);
                    // The find bar's scroll room, or the room that keeps the
                    // page still once it goes: that shrinks as the reader
                    // scrolls up, never in one jump (final review N2).
                    let view = ui.clip_rect();
                    let inset = crate::find::bottom_inset(ui.ctx());
                    let page_end = ui.cursor().top();
                    ui.add_space(inset.max(view.bottom() - page_end));
                    // A page now ending above the view shows nothing: scroll
                    // back so its end is in view (round 11 M3).
                    if text_end <= view.top() {
                        let y = (page_end + inset - origin - view.height()).max(0.0);
                        ui.data_mut(|d| d.insert_temp(Id::unique(("scroll-jump", doc.id)), y));
                        ui.ctx().request_repaint();
                    }
                });
            });
        });
    doc.scroll = out.state.clamped_offset().y;
    autoscroll::update(ui.ctx(), doc.id, area, env.settings.autoscroll, on_link);
    autoscroll::paint(ui.ctx(), doc.id, env.pal.muted.0);
    keep_place(ui.ctx(), doc, mode, &out, editor.as_ref(), origin);
    if let Some(te) = &editor {
        click_below(ui, doc, te.response.rect.bottom(), column, out.inner_rect);
    }
    let page_copy = env.settings.copy_button == crate::settings::CopyButton::Page;
    margin_drag(ui, area, out.inner_rect.top(), column, !wrap, page_copy);
    if page_copy {
        copy::button(ui, area, doc, env);
    }
}

/// A click on the empty page under the text, in the column, puts the caret
/// at the end of the document, as in any editor (drive C2, E6).
fn click_below(ui: &egui::Ui, doc: &Document, text_bottom: f32, column: egui::Rangef, view: Rect) {
    let below = Rect::from_x_y_ranges(column, text_bottom..=view.bottom());
    if below.height() <= 0.0 || below.width() <= 0.0 {
        return;
    }
    let resp = ui.interact(
        below,
        Id::unique(("page-below", doc.id)),
        egui::Sense::click(),
    );
    if resp.clicked() {
        let id = editor_id(doc);
        let mut st = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
        let end = CCursor::new(doc.text.chars().count());
        st.cursor
            .set_char_range(Some(egui::text::CCursorRange::one(end)));
        st.store(ui.ctx(), id);
        ui.ctx().memory_mut(|m| m.request_focus(id));
    }
}

/// The numbers' size: a little under the body text, in the code face.
fn number_font(base: f32) -> egui::FontId {
    crate::fonts::mono(base * 0.75)
}

/// Room for the widest line number and a 12 pt gap before the text.
fn gutter_width(ui: &egui::Ui, text: &str, base: f32) -> f32 {
    let lines = text.bytes().filter(|&b| b == b'\n').count() + 1;
    let digits = lines.to_string().len().max(2);
    let w = ui.fonts_mut(|f| f.glyph_width(&number_font(base), '0'));
    digits as f32 * w + 12.0
}

/// Numbers each source line in the gutter, right-aligned 12 pt left of the
/// text and level with the line's first row; a wrapped line gets one number.
/// Only rows in view are drawn.
fn line_numbers(ui: &egui::Ui, out: &egui::text_edit::TextEditOutput, env: &Env) {
    let font = number_font(env.settings.base_size);
    let color = env.pal.muted.0;
    let right = out.galley_pos.x - 12.0;
    let view = ui.clip_rect().y_range();
    let painter = ui.painter();
    let mut line = 1;
    let mut starts = true;
    for row in &out.galley.rows {
        let top = out.galley_pos.y + row.pos.y;
        let h = row.height();
        if starts && top + h >= view.min && top <= view.max {
            let g = painter.layout_no_wrap(line.to_string(), font.clone(), color);
            let pos = egui::pos2(right - g.size().x, top + (h - g.size().y) / 2.0);
            painter.galley(pos, g, color);
        }
        if top > view.max {
            break;
        }
        starts = row.ends_with_newline;
        if starts {
            line += 1;
        }
    }
}

/// The empty page left and right of the text column, less the scroll bar strip
/// on the right (and at the bottom when lines do not wrap).
pub fn margins(area: Rect, column: egui::Rangef, bar: f32, bottom_bar: bool) -> [Rect; 2] {
    let bottom = if bottom_bar {
        area.bottom() - bar
    } else {
        area.bottom()
    };
    let y = egui::Rangef::new(area.top(), bottom);
    [
        Rect::from_x_y_ranges(area.left()..=column.min.max(area.left()), y),
        Rect::from_x_y_ranges(column.max.min(area.right() - bar)..=area.right() - bar, y),
    ]
}

/// R-K2: a press on the page margins moves the window, as the bar does; a
/// double-click there does nothing. Drawn after the document and before the
/// copy control, so the column, the copy control, resize edges and popups
/// (both on higher layers) keep their own presses. Only from `top` down: the
/// disk strip and notice above the page keep their clicks (drive AE-3).
fn margin_drag(
    ui: &egui::Ui,
    area: Rect,
    top: f32,
    column: egui::Rangef,
    bottom_bar: bool,
    page_copy: bool,
) {
    let s = &ui.spacing().scroll;
    let bar = s.bar_width + s.bar_inner_margin + s.bar_outer_margin;
    for (i, r) in margins(area.with_min_y(top), column, bar, bottom_bar)
        .into_iter()
        .enumerate()
    {
        if r.width() <= 0.0 {
            continue;
        }
        let resp = ui.interact(r, ui.scope_id().with(("page-margin", i)), egui::Sense::DRAG);
        // egui gives a drag to a drag widget under a click-only one, so the copy
        // control is left out by hand.
        let on_copy = ui
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| page_copy && copy_rect(area).contains(p));
        let pressed = ui.input(|i| i.pointer.primary_pressed()) && !on_copy;
        if pressed && resp.is_pointer_button_down_on() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
    }
}

/// A tab's place: its top visible character (a char index into the text), the
/// mode that was read in, and the scroll offset it was read at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub mode: Mode,
    pub at: usize,
    pub offset: f32,
}

/// Records the tab's top visible character, and after a mode switch scrolls the
/// new view so that character is on top again (brief requirement 7).
fn keep_place<R>(
    ctx: &egui::Context,
    doc: &Document,
    mode: Mode,
    out: &egui::scroll_area::ScrollAreaOutput<R>,
    editor: Option<&egui::text_edit::TextEditOutput>,
    origin: f32,
) {
    let key = anchor_id(doc);
    let prev = ctx.data(|d| d.get_temp::<Anchor>(key));
    let offset = out.state.clamped_offset().y;
    let jump_to = |y: f32| {
        ctx.data_mut(|d| d.insert_temp(Id::unique(("scroll-jump", doc.id)), y));
        ctx.request_repaint();
    };
    let Some(te) = editor else {
        // Read: map the place by proportion of the content height.
        let h = out.content_size.y.max(1.0);
        let chars = doc.text.chars().count().max(1) as f32;
        let anchor = match prev {
            Some(a) if a.mode != mode => {
                let y = a.at as f32 / chars * h;
                jump_to(y);
                Anchor {
                    mode,
                    at: a.at,
                    offset: y,
                }
            }
            Some(a) if (a.offset - offset).abs() < 1.0 => a,
            _ => Anchor {
                mode,
                at: (offset / h * chars) as usize,
                offset,
            },
        };
        ctx.data_mut(|d| d.insert_temp(key, anchor));
        return;
    };
    // The galley's top in content coordinates. `origin` is the content top on
    // screen as laid out this frame: the offset can be clamped after layout.
    let galley_top = te.galley_pos.y - origin;
    let anchor = match prev {
        Some(a) if a.mode != mode => {
            // At the top, the top: the padding above the first line stays
            // in view (drive E15, AE-6).
            let y = match a.at {
                0 => 0.0,
                at => galley_top + te.galley.pos_from_cursor(CCursor::new(at)).top(),
            };
            jump_to(y);
            Anchor {
                mode,
                at: a.at,
                offset: y,
            }
        }
        // Not scrolled since: keep the exact character, so switching back and
        // forth does not creep up a row at a time.
        Some(a) if (a.offset - offset).abs() < 1.0 => a,
        _ => {
            let y = (offset - galley_top).max(0.0);
            let at = te.galley.cursor_from_pos(egui::vec2(0.0, y)).index.0;
            Anchor { mode, at, offset }
        }
    };
    ctx.data_mut(|d| d.insert_temp(key, anchor));
}

/// What the page shows with no tab open (R-F18).
pub fn empty(ui: &mut egui::Ui, pal: &Palette, keys: &crate::config::shortcuts::Shortcuts) {
    use crate::app::Action;
    // The drop prompt, then the three ways in by key, all quiet (review 08 P9).
    let lines = [
        ("Open a file", Action::Open),
        ("New document", Action::New),
        ("Settings", Action::ToggleSettings),
    ];
    let h = ui.available_height();
    ui.vertical_centered(|ui| {
        ui.add_space((h / 2.0 - 56.0).max(0.0));
        ui.label(
            RichText::new("Drop a Markdown file here")
                .size(15.0)
                .color(pal.muted.0),
        );
        ui.add_space(10.0);
        for (what, a) in lines {
            ui.label(
                RichText::new(format!("{what}   {}", keys.label(a)))
                    .size(13.0)
                    .color(pal.muted.0),
            );
        }
    });
}

/// Room above the first line: `pad` (`layout.top_padding`), or enough to start below the copy control
/// when the column's right edge runs under it (review 07 S5).
pub fn top_space(column_right: f32, area: Rect, pad: f32) -> f32 {
    let copy = copy_rect(area);
    if column_right > copy.left() {
        (copy.bottom() - area.top() + 4.0).max(pad)
    } else {
        pad
    }
}

/// The rectangle of the copy control, top right of the document area.
pub fn copy_rect(area: Rect) -> Rect {
    Rect::from_min_size(
        egui::pos2(area.right() - EDGE - 18.0 - 104.0, area.top() + 10.0),
        // Room for "Copy document" (R-M4). shortcut: sized for the default
        // 13 pt notice text; measure the word if larger sizes clip it.
        egui::vec2(104.0, 22.0),
    )
}

/// Where the tab's top visible character (a char index into the text) and the
/// mode it was read in are kept, so a mode switch lands near the same place.
pub fn anchor_id(doc: &Document) -> Id {
    Id::unique(("scroll-anchor", doc.id))
}

/// Live styling holds under 8 ms a keystroke up to this size (R-F3, R-A1).
pub const LIVE_MAX_BYTES: usize = 300 * 1024;

static LIVE_MAX: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(LIVE_MAX_BYTES);

/// Sets the Live styling cap (`files.live_max_kb`).
pub fn set_live_max(bytes: usize) {
    LIVE_MAX.store(bytes, std::sync::atomic::Ordering::Relaxed);
}

/// The Live styling cap in bytes.
pub fn live_max() -> usize {
    LIVE_MAX.load(std::sync::atomic::Ordering::Relaxed)
}

/// Editable Read's own cap: below Live's, as Read parses twice per keystroke
/// and typed at 16 ms near 300 KB (R-K1a, R-A6).
pub const READ_EDIT_MAX: usize = 256 * 1024;

/// The editable Read cap in bytes.
pub fn read_max() -> usize {
    live_max().min(READ_EDIT_MAX)
}

/// The mode the tab is drawn in: Live above the cap is shown as Source.
pub fn shown_mode(doc: &Document) -> Mode {
    match doc.mode {
        Mode::Live if doc.text.len() > live_max() => Mode::Source,
        m => m,
    }
}

/// The quiet line above the document, if any: the tab's own notice and the
/// Live size limit, both when both apply (review 06 N6, N7).
/// Above the Read cap it also says the way to edit, with the mode chord the
/// person has bound (drive N3).
pub fn notice(doc: &Document, keys: &crate::config::shortcuts::Shortcuts) -> Option<String> {
    let kb = live_max() / 1024;
    let limit = if shown_mode(doc) != doc.mode {
        Some(format!("Live styling stops at {kb} KB. Showing Source."))
    } else if doc.mode == Mode::Read && !doc.read_only && !read::editable(doc) {
        // Read cycles to Source, which edits any size.
        let chord = keys
            .cycle_mode
            .first()
            .map_or(String::new(), |c| format!(" ({})", c.label()));
        Some(format!(
            "Editing in Read stops at {} KB. Switch to Source to edit{chord}.",
            read_max() / 1024
        ))
    } else {
        None
    };
    match (doc.notice.clone(), limit) {
        (Some(a), Some(b)) => Some(format!("{a}\n{b}")),
        (a, b) => a.or(b),
    }
}

/// Text spacing holds the R-A1 frame budget up to this size a tab (R-Q4i):
/// splitting every space into its own section costs frames as text grows.
pub const SPACING_MAX_BYTES: usize = 64 * 1024;

/// How far a code card hangs left of the text column, the same in Live and
/// Read, so a mode switch never moves it (drive V11). Live's code text sits
/// on the column; Read's keeps its inset inside the card.
pub const CODE_HANG: f32 = 8.0;

fn spacing_on(t: &crate::config::groups::Typography) -> bool {
    t.letter_spacing > 0.0 || t.word_space() > 0.0
}

/// The typography the tab is drawn with: no letter or word spacing above
/// the cap, as letters never widen alone (R-Q4i, Galliussi 2020).
pub fn spaced(
    doc: &Document,
    t: &crate::config::groups::Typography,
) -> crate::config::groups::Typography {
    let mut t = *t;
    if doc.text.len() > SPACING_MAX_BYTES {
        t.letter_spacing = 0.0;
        t.word_spacing = Some(0.0);
    }
    t
}

/// Seats inline code on the body's baseline. epaint centres each glyph in
/// its line height, so a mono face beside a taller body face (a sans like
/// Verdana) rides high. The code's line height shrinks by twice the gap and
/// it aligns to the side that moves it back, so the row keeps its height.
pub fn seat_code(job: &mut egui::text::LayoutJob, f: &mut egui::epaint::text::FontsView<'_>) {
    let prose = |t: &egui::TextFormat| matches!(&t.font_id.family, egui::FontFamily::Name(n) if n.starts_with(fonts::BODY));
    let mono = |t: &egui::TextFormat| matches!(&t.font_id.family, egui::FontFamily::Name(n) if n.starts_with(fonts::MONO));
    let mut centre = |font: &egui::FontId| {
        let g = f.layout_no_wrap("x".into(), font.clone(), egui::Color32::WHITE);
        g.rows[0]
            .glyphs
            .first()
            .map_or(0.0, |c| c.font_ascent - c.font_height / 2.0)
    };
    for i in 0..job.sections.len() {
        let s = &job.sections[i];
        let Some(lh) = s.format.line_height else {
            continue;
        };
        let r = s.byte_range.start.0..s.byte_range.end.0;
        if !mono(&s.format) || job.text[r].contains('\n') {
            continue;
        }
        // The nearest shown prose on either side, past hidden markers and
        // Live's shown backticks, mono runs on the same line (review 10 J2).
        let shown = |n: &&egui::text::LayoutSection| {
            let r = n.byte_range.start.0..n.byte_range.end.0;
            n.format.font_id.size >= 0.01 && !(mono(&n.format) && !job.text[r].contains('\n'))
        };
        let left = job.sections[..i].iter().rev().find(shown);
        let right = job.sections[i + 1..].iter().find(shown);
        let Some(body) = [left, right]
            .into_iter()
            .flatten()
            .find(|n| prose(&n.format) && n.format.line_height == Some(lh))
            .map(|n| n.format.font_id.clone())
        else {
            continue;
        };
        let delta = centre(&body) - centre(&job.sections[i].format.font_id);
        if delta.abs() < 0.25 || 2.0 * delta.abs() >= lh {
            continue;
        }
        let fmt = &mut job.sections[i].format;
        fmt.line_height = Some(lh - 2.0 * delta.abs());
        fmt.valign = if delta > 0.0 {
            egui::Align::BOTTOM
        } else {
            egui::Align::TOP
        };
    }
}

/// The quiet line when spacing is set but the tab is over its cap, in Read
/// and Live only (R-Q4i).
pub fn spacing_line(doc: &Document, t: &crate::config::groups::Typography) -> Option<&'static str> {
    (doc.mode != Mode::Source && doc.text.len() > SPACING_MAX_BYTES && spacing_on(t))
        .then_some("Text spacing stops at 64 KB.")
}
/// Text spacing (R-Q4c): extra space after every letter of prose, and more
/// after each space, so words never crowd as letters widen (Galliussi 2020).
/// Only the reading font is spaced: code, Source and Live tables are mono.
/// egui puts a glyph's spacing before it, except at a paragraph's start; the
/// first letter after markers hidden at a line's start is kept unspaced too,
/// so a heading or list item lines up with its paragraph.
/// At zero, nothing changes and nothing is copied.
pub fn space_out(
    job: &mut egui::text::LayoutJob,
    t: &crate::config::groups::Typography,
    body: f32,
) {
    use egui::epaint::text::ByteIndex;
    use egui::text::LayoutSection;
    let (letter, word) = (t.letter_spacing, t.word_space());
    if letter <= 0.0 && word <= 0.0 {
        return;
    }
    // Read hides markers in sections that take no room.
    let hidden = |f: &egui::TextFormat| f.font_id.size < 0.01;
    let prose = |f: &egui::TextFormat| matches!(&f.font_id.family, egui::FontFamily::Name(n) if n.starts_with(fonts::BODY));
    let mut line_start = true;
    let mut out = Vec::with_capacity(job.sections.len());
    for s in std::mem::take(&mut job.sections) {
        let (start, end) = (s.byte_range.start.0, s.byte_range.end.0);
        let text = &job.text[start..end];
        let shown = !hidden(&s.format);
        // An empty section stays: an empty cell's line is one (round 22 N1).
        if start == end || !prose(&s.format) || !shown {
            if shown || text.contains('\n') {
                line_start = text.ends_with('\n') || (!shown && line_start);
            }
            out.push(s);
            continue;
        }
        // Headings take the body's amount, not their own (R-Q4j).
        let size = s.format.font_id.size.min(body);
        let mut f = s.format.clone();
        f.extra_letter_spacing += letter * size;
        let mut gap = f.clone();
        gap.extra_letter_spacing += word * size;
        let mut at = start;
        let mut lead = s.leading_space;
        let mut push = |a: usize, b: usize, format: &egui::TextFormat, lead: &mut f32| {
            out.push(LayoutSection {
                leading_space: std::mem::take(lead),
                wrap_indent: s.wrap_indent,
                byte_range: ByteIndex(a)..ByteIndex(b),
                format: format.clone(),
            });
        };
        if line_start && let Some(c) = text.chars().next() {
            at = start + c.len_utf8();
            push(start, at, &s.format, &mut lead);
        }
        line_start = text.ends_with('\n');
        let from = at;
        for (i, _) in job.text[from..end].match_indices(' ') {
            let sp = from + i;
            if sp > at {
                push(at, sp, &f, &mut lead);
            }
            push(sp, sp + 1, &gap, &mut lead);
            at = sp + 1;
        }
        if at < end {
            push(at, end, &f, &mut lead);
        }
    }
    job.sections = out;
}
#[cfg(test)]
mod margin_tests {
    use super::{Rect, copy_rect, egui, reading_room, top_space};

    #[test]
    fn narrow_windows_keep_a_side_margin() {
        assert_eq!(reading_room(480.0), 420.0);
        assert_eq!(reading_room(320.0), 280.0);
        assert_eq!(reading_room(1600.0), 1400.0);
    }

    #[test]
    fn text_starts_below_the_copy_control_when_it_runs_under_it() {
        let area = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let c = copy_rect(area);
        // A narrow centered column stays clear: the usual room.
        assert_eq!(top_space(c.left() - 40.0, area, 16.0), 16.0);
        // Source, or a column wider than the gap: starts below the control.
        assert!(top_space(c.left() + 1.0, area, 16.0) >= c.bottom() - area.top() + 4.0);
    }
}

#[cfg(test)]
mod seat_tests {
    use super::seat_code;
    use crate::fonts;
    use crate::settings::ReadingFace;
    use eframe::egui::{self, text::LayoutJob, text::TextFormat};

    /// Design review: inline code sits on the body's baseline in either
    /// face, without making the row taller.
    #[test]
    fn inline_code_shares_the_body_baseline() {
        let avail = fonts::Available::scan();
        for face in [ReadingFace::Serif, ReadingFace::Sans] {
            let Some(body) = fonts::reading(&avail.body, &avail.sans, face, None) else {
                continue;
            };
            let ctx = egui::Context::default();
            fonts::install(&ctx, Some(body), fonts::pick(&avail.mono, None));
            for shown in [false, true] {
                let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    let lh = Some(18.0 * 1.6);
                    let mut job = LayoutJob::default();
                    let mut b = TextFormat::simple(fonts::body(18.0), Default::default());
                    b.line_height = lh;
                    let mut c = TextFormat::simple(fonts::mono(18.0 * 0.85), Default::default());
                    c.line_height = lh;
                    // The backticks round the code: hidden in Read, shown in
                    // the code's face and the marker colour in Live (review
                    // 10 J2).
                    let mut tick = TextFormat::simple(fonts::mono(0.001), Default::default());
                    tick.line_height = lh;
                    if shown {
                        tick = c.clone();
                        tick.color = egui::Color32::GRAY;
                    }
                    job.append("Hx ", 0.0, b.clone());
                    job.append("`", 0.0, tick.clone());
                    job.append("code", 0.0, c);
                    job.append("`", 0.0, tick);
                    job.append(" end", 0.0, b);
                    let plain = ui.fonts_mut(|f| f.layout_job(job.clone()));
                    ui.fonts_mut(|f| seat_code(&mut job, f));
                    let g = ui.fonts_mut(|f| f.layout_job(job));
                    let y = |i: usize| g.rows[0].glyphs[i].pos.y;
                    let at = format!("{face:?}, backticks shown {shown}");
                    assert!((y(0) - y(4)).abs() <= 0.5, "{at}: {} vs {}", y(0), y(4));
                    if shown {
                        assert!((y(0) - y(3)).abs() <= 0.5, "{at}: backtick {}", y(3));
                    }
                    assert_eq!(g.rows[0].size.y, plain.rows[0].size.y, "{at}");
                });
                out.textures_delta.clear();
            }
        }
    }
}

#[cfg(test)]
mod spacing_tests {
    use super::space_out;
    use crate::config::groups::Typography;
    use crate::fonts;
    use eframe::egui::text::{LayoutJob, TextFormat};

    /// R-Q4c: letters widen in prose only, and spaces widen more, following at
    /// 1.33 times (Galliussi 2020; WCAG 1.4.12's 0.12 and 0.16).
    #[test]
    fn text_spacing_widens_words_with_letters_and_leaves_code_alone() {
        let mut job = LayoutJob::default();
        let body = TextFormat::simple(fonts::body(20.0), Default::default());
        let code = TextFormat::simple(fonts::mono(20.0), Default::default());
        job.append("a b", 0.0, body.clone());
        job.append("x y", 0.0, code);
        let mut t = Typography::default();
        assert_eq!((t.letter_spacing, t.word_spacing), (0.0, None));
        let untouched = job.clone();
        space_out(&mut job, &t, 20.0);
        assert_eq!(job, untouched, "nothing to do at 0");
        t.letter_spacing = 0.12;
        space_out(&mut job, &t, 20.0);
        let got: Vec<(&str, f32)> = job
            .sections
            .iter()
            .map(|s| {
                let r = s.byte_range.start.0..s.byte_range.end.0;
                (&job.text[r], s.format.extra_letter_spacing)
            })
            .collect();
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert_eq!(got.len(), 4, "{got:?}");
        // The first letter of a line has nothing before it to space.
        assert!(got[0].0 == "a" && got[0].1 == 0.0, "{got:?}");
        assert!(
            got[1].0 == " " && near(got[1].1, 2.4 + 0.16 * 20.0),
            "{got:?}"
        );
        assert!(got[2].0 == "b" && near(got[2].1, 2.4), "{got:?}");
        assert!(
            got[3].0 == "x y" && got[3].1 == 0.0,
            "code untouched: {got:?}"
        );
    }

    /// R-Q4c as amended (R-Q4j): a heading's spacing is capped at the body's
    /// absolute amount; text below body size keeps its own proportion.
    #[test]
    fn heading_spacing_is_capped_at_the_body_amount() {
        let mut job = LayoutJob::default();
        job.append(
            "x a",
            0.0,
            TextFormat::simple(fonts::body(40.0), Default::default()),
        );
        job.append(
            "\n",
            0.0,
            TextFormat::simple(fonts::body(20.0), Default::default()),
        );
        job.append(
            "x b",
            0.0,
            TextFormat::simple(fonts::body(18.0), Default::default()),
        );
        let t = Typography {
            letter_spacing: 0.12,
            ..Typography::default()
        };
        space_out(&mut job, &t, 20.0);
        let got = |s: &str| {
            let at = job.text.find(s).unwrap();
            (job.sections.iter())
                .find(|x| x.byte_range.start.0 == at)
                .map(|x| x.format.extra_letter_spacing)
                .unwrap()
        };
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(near(got("a"), 0.12 * 20.0), "H1 capped: {}", got("a"));
        assert!(
            near(got("b"), 0.12 * 18.0),
            "small keeps its own: {}",
            got("b")
        );
    }

    /// Read hides a heading's `# ` in a section that takes no room; the first
    /// letter after it starts the line and gets no space before it.
    #[test]
    fn hidden_markers_leave_the_line_start_unspaced() {
        let mut job = LayoutJob::default();
        let hidden = TextFormat::simple(
            eframe::egui::FontId::new(0.001, fonts::family(fonts::BODY)),
            Default::default(),
        );
        job.append(
            "text\n",
            0.0,
            TextFormat::simple(fonts::body(20.0), Default::default()),
        );
        job.append("# ", 0.0, hidden);
        job.append(
            "Hi to all",
            0.0,
            TextFormat::simple(fonts::body(20.0), Default::default()),
        );
        let t = Typography {
            letter_spacing: 0.12,
            ..Typography::default()
        };
        space_out(&mut job, &t, 20.0);
        let got: Vec<(&str, f32)> = job
            .sections
            .iter()
            .map(|s| {
                let r = s.byte_range.start.0..s.byte_range.end.0;
                (&job.text[r], s.format.extra_letter_spacing)
            })
            .collect();
        let h = got.iter().find(|g| g.0 == "H").expect("H on its own");
        assert_eq!(h.1, 0.0, "{got:?}");
        let words: Vec<&str> = got.iter().map(|g| g.0).collect();
        assert!(
            words.ends_with(&["H", "i", " ", "to", " ", "all"]),
            "{got:?}"
        );
        let i = got.iter().find(|g| g.0 == "i").expect("i spaced");
        assert!((i.1 - 2.4).abs() < 1e-3, "{got:?}");
        assert!(
            got.iter().all(|g| !g.0.contains('#') || g.1 == 0.0),
            "{got:?}"
        );
    }
}

#[cfg(test)]
mod char_at_tests {
    use super::*;

    /// Review 03 N1: the glyph under the pointer, not the nearest boundary,
    /// so a link's hot zone lines up with its letters.
    #[test]
    fn the_pointer_names_the_glyph_it_is_over() {
        let ctx = egui::Context::default();
        ctx.run_ui(Default::default(), |_| {})
            .textures_delta
            .clear();
        let g = ctx.fonts_mut(|f| {
            f.layout_no_wrap(
                "abcd".into(),
                egui::FontId::monospace(20.0),
                egui::Color32::WHITE,
            )
        });
        let w = g.size().x / 4.0;
        let y = g.size().y / 2.0;
        assert_eq!(char_at(&g, egui::vec2(w * 1.9, y)), Some(1), "90% across b");
        assert_eq!(char_at(&g, egui::vec2(w * 2.1, y)), Some(2), "10% across c");
        assert_eq!(
            char_at(&g, egui::vec2(w * 0.5, y * 5.0)),
            None,
            "below the row"
        );
    }
}
