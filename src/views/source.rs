//! Source mode: the plain Markdown in the monospace font.

use super::{Env, editor_id};
use crate::doc::Document;
use crate::fonts;
use eframe::egui::text::{ByteIndex, CCursor, CharIndex};
use eframe::egui::{self, Galley, TextBuffer, TextEdit};
use std::sync::Arc;

pub fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    env: &mut Env,
) -> egui::text_edit::TextEditOutput {
    // The same spans as Live, flat: one face, markers dimmed (requirement 7).
    let base = env.settings.base_size;
    // Above the Live cap the parse per keystroke costs too much: plain text.
    let t = env.settings.typography;
    let font = fonts::mono(base * t.code_size);
    if doc.text.len() > super::live_max() {
        return editor(ui, doc, env, font, None);
    }
    let mut layouter = super::live::layouter(*env.pal, base, t, super::live::Flavor::Source);
    editor(ui, doc, env, font, Some(&mut layouter))
}

/// A custom layouter for the editor (Live mode passes one).
pub type Layouter<'a> = &'a mut dyn FnMut(&egui::Ui, &dyn TextBuffer, f32) -> Arc<Galley>;

/// The shared editor widget, one id per tab for Source and Live (R-F26).
pub fn editor(
    ui: &mut egui::Ui,
    doc: &mut Document,
    env: &Env,
    font: egui::FontId,
    layouter: Option<Layouter>,
) -> egui::text_edit::TextEditOutput {
    let width = if env.settings.word_wrap || doc.mode == crate::doc::Mode::Read {
        ui.available_width()
    } else {
        f32::INFINITY
    };
    let id = editor_id(doc);
    let line = ui.fonts_mut(|f| f.row_height(&font));
    let rows = (ui.available_height() / font.size).max(4.0) as usize;
    if ui.memory(|m| m.has_focus(id)) {
        let hidden = super::format::hides_markers(doc, env.settings.read_markers);
        if hidden {
            copy_whole_runs(ui, doc, id);
        }
        if !doc.read_only {
            if hidden {
                type_on_drawn(ui, doc, id);
            }
            // Tab never moves focus out (R-K1d). A `request_focus` (a format
            // command) resets egui's Tab lock until the editor draws again,
            // so egui may already have planned the move (drive test E3).
            let tab = ui.input(|i| {
                i.events.iter().any(|e| {
                matches!(e, egui::Event::Key { key: egui::Key::Tab, pressed: true, modifiers, .. }
                    if modifiers.is_none() || modifiers.shift_only())
            })
            });
            if tab {
                ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            }
            // Undo and Redo step over caret moves (drive tests E9, R10).
            let redo = ui.input_mut(|i| {
                use egui::{Key, Modifiers};
                if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                    || i.consume_key(Modifiers::COMMAND, Key::Y)
                {
                    Some(true)
                } else {
                    i.consume_key(Modifiers::COMMAND, Key::Z).then_some(false)
                }
            });
            if let Some(redo) = redo {
                crate::text_menu::step(ui.ctx(), id, &mut doc.text, redo);
            }
            block_keys(ui, doc, id, env.settings.tab_width, hidden);
        }
    }
    let mut view = doc.text.as_str();
    let mut buf = Clusters(if doc.read_only {
        &mut view
    } else {
        &mut doc.text
    });
    let buf: &mut dyn TextBuffer = &mut buf;
    let wrap = env.settings.word_wrap || doc.mode == crate::doc::Mode::Read;
    let mut plain = {
        let font = font.clone();
        move |ui: &egui::Ui, buf: &dyn TextBuffer, w: f32| {
            let v = ui.visuals();
            let color = v
                .override_text_color
                .unwrap_or(v.widgets.inactive.text_color());
            ui.fonts_mut(|f| f.layout(buf.as_str().to_owned(), font.clone(), color, w))
        }
    };
    let row = ui.fonts_mut(|f| f.row_height(&font));
    let mut endless;
    let mut edit = TextEdit::multiline(buf)
        .id(id)
        .font(font)
        .frame(egui::Frame::NONE)
        .lock_focus(true)
        .desired_width(width)
        .desired_rows(rows);
    match layouter {
        Some(l) if wrap => edit = edit.layouter(l),
        None if wrap => {}
        // egui caps the wrap width at the column: with wrap off a line runs
        // on and the view scrolls sideways (R10, drive test E7).
        l => {
            let inner = l.unwrap_or(&mut plain);
            endless =
                move |ui: &egui::Ui, buf: &dyn TextBuffer, _: f32| inner(ui, buf, f32::INFINITY);
            edit = edit.layouter(&mut endless);
        }
    }
    // egui draws a caret as tall as the row; ours spans the text (R-M6).
    let stroke = ui.visuals().text_cursor.stroke;
    ui.visuals_mut().text_cursor.stroke = egui::Stroke::NONE;
    let kept =
        egui::text_edit::TextEditState::load(ui.ctx(), id).and_then(|s| s.cursor.char_range());
    let had = ui.memory(|m| m.has_focus(id));
    let mut out = edit.show(ui);
    if out.response.changed() {
        crate::text_menu::forget_redo(ui.ctx(), id);
    }
    snap_to_clusters(ui.ctx(), id, &mut out, &doc.text, kept);
    // egui scrolls only when the caret moves: Ctrl+Home and Ctrl+End show
    // it even when it is already there (NEW-8).
    let jump = had
        && ui.input(|i| {
            i.events.iter().any(|e| {
                matches!(e, egui::Event::Key { key: egui::Key::Home | egui::Key::End,
                    pressed: true, modifiers, .. } if modifiers.command)
            })
        });
    if let Some(r) = out.cursor_range.filter(|_| jump) {
        let mut at = out.galley.pos_from_cursor(r.primary);
        // A row with no height (Read's empty last line) still has a caret a
        // row tall, as egui draws it (drive a11y R3-4).
        at.max.y = at.max.y.max(at.min.y + row);
        ui.scroll_to_rect(at.translate(out.galley_pos.to_vec2()), None);
    }
    ui.visuals_mut().text_cursor.stroke = stroke;
    // A click on the Format word, popover or bubble must not cost the
    // selection: egui collapses it the moment the editor loses focus.
    let over = ui.input(|i| i.pointer.interact_pos());
    if had
        && !ui.memory(|m| m.has_focus(id))
        && over.is_some_and(|p| super::format::keeps_focus(ui.ctx(), p))
    {
        out.state.cursor.set_char_range(kept);
        out.state.clone().store(ui.ctx(), id);
        ui.memory_mut(|m| m.request_focus(id));
    }
    // Like egui's, only in the focused window.
    // A drawn table or image at the caret shows its ring instead (drive N4).
    let ringed = super::format::hides_markers(doc, env.settings.read_markers)
        && (out.cursor_range)
            .is_some_and(|r| super::read::edit::ringed(ui.ctx(), doc, r.primary.index.0));
    if ui.memory(|m| m.has_focus(id)) && ui.input(|i| i.focused) && !ringed {
        caret(ui, &out, id, stroke.color, env.settings, line);
    }
    super::format::link_ui(ui, doc, &out, env);
    crate::find::mark_editor(ui, &out, id, &doc.text, env);
    out
}

/// The editor's text, where Backspace and Delete take a whole grapheme
/// cluster; egui's take one char and split emoji sequences (NEW-2).
struct Clusters<'a>(&'a mut dyn TextBuffer);

impl Clusters<'_> {
    /// The char index one cluster from char `at`, back or forward.
    fn step(&self, at: CharIndex, back: bool) -> CCursor {
        let s = self.0.as_str();
        let b = self.0.byte_index_from_char_index(at);
        let to = crate::markdown::format::cluster_step(s, b.0, back);
        CCursor::new(self.0.char_index_from_byte_index(ByteIndex(to)))
    }
}

impl TextBuffer for Clusters<'_> {
    fn is_mutable(&self) -> bool {
        self.0.is_mutable()
    }
    fn as_str(&self) -> &str {
        self.0.as_str()
    }
    fn insert_text(&mut self, text: &str, at: CharIndex) -> usize {
        self.0.insert_text(text, at)
    }
    fn delete_char_range(&mut self, range: std::ops::Range<CharIndex>) {
        self.0.delete_char_range(range);
    }
    fn type_id(&self) -> std::any::TypeId {
        std::any::TypeId::of::<Clusters<'static>>()
    }
    fn delete_previous_char(&mut self, c: CCursor) -> CCursor {
        let from = self.step(c.index, true);
        self.delete_selected_ccursor_range([from, c])
    }
    fn delete_next_char(&mut self, c: CCursor) -> CCursor {
        let to = self.step(c.index, false);
        self.delete_selected_ccursor_range([c, to])
    }
}

/// egui moves the caret a char at a time: each end of the selection that
/// landed inside a grapheme cluster moves on to the cluster's edge, back
/// when it moved back, so a key steps over a whole cluster and typing never
/// lands inside one (NEW-2).
fn snap_to_clusters(
    ctx: &egui::Context,
    id: egui::Id,
    out: &mut egui::text_edit::TextEditOutput,
    text: &str,
    kept: Option<egui::text::CCursorRange>,
) {
    use crate::markdown::format::cluster_edge;
    let Some(r) = out.state.cursor.char_range().filter(|r| Some(*r) != kept) else {
        return;
    };
    let snap = |c: CCursor, was: Option<CCursor>| {
        let back = was.is_none_or(|w| c.index < w.index);
        let b = text.byte_index_from_char_index(c.index).0;
        let e = cluster_edge(text, b, back);
        CCursor {
            index: text.char_index_from_byte_index(ByteIndex(e)),
            ..c
        }
    };
    let mut s = r;
    s.primary = snap(r.primary, kept.map(|k| k.primary));
    s.secondary = snap(r.secondary, kept.map(|k| k.secondary));
    if s != r {
        out.state.cursor.set_char_range(Some(s));
        out.state.clone().store(ctx, id);
        out.cursor_range = Some(s);
    }
}

/// The caret, from the top to the bottom of the font of the text beside it
/// (a heading's caret is a heading's height), `caret_width` wide, blinking
/// unless `caret_blink` or animations are off (R-M6).
fn caret(
    ui: &egui::Ui,
    out: &egui::text_edit::TextEditOutput,
    id: egui::Id,
    color: egui::Color32,
    settings: &crate::settings::Settings,
    line: f32,
) {
    let Some(range) = out.cursor_range else {
        return;
    };
    let at = range.primary.index.0;
    let Some((x, y)) = caret_span(&out.galley, at, line) else {
        return;
    };
    let o = out.galley_pos.to_vec2();
    let now = ui.input(|i| i.time);
    let moved_id = egui::Id::unique(("caret-moved", id));
    let (last_at, since) = ui
        .data(|d| d.get_temp::<(usize, f64)>(moved_id))
        .unwrap_or((usize::MAX, now));
    let since = if last_at != at || out.response.changed() {
        now
    } else {
        since
    };
    ui.data_mut(|d| d.insert_temp(moved_id, (at, since)));
    if settings.caret_blink && settings.animations.motion() {
        let t = (now - since) % 1.0;
        ui.ctx()
            .request_repaint_after_secs((if t < 0.5 { 0.5 - t } else { 1.0 - t }) as f32);
        if t >= 0.5 {
            return;
        }
    }
    let px = 1.0 / ui.ctx().pixels_per_point();
    let w = settings.caret_width.max(px);
    ui.painter().line_segment(
        [egui::pos2(x, y.min) + o, egui::pos2(x, y.max) + o],
        egui::Stroke::new(w, color),
    );
}

/// Where the caret at char `at` stands in `galley`: its x, and the font's
/// top and bottom from the visible glyph before it (or after it, at a row
/// start), centred in the row when the row has none, and `line` tall from
/// the row's top when the row is shorter (an empty document, drive N3).
pub fn caret_span(galley: &egui::Galley, at: usize, line: f32) -> Option<(f32, egui::Rangef)> {
    let mut start = 0;
    for (k, r) in galley.rows.iter().enumerate() {
        let n = r.char_count_including_newline().0;
        let last = k + 1 == galley.rows.len();
        if at < start + n || (last && at <= start + n) {
            let i = at - start;
            let x = galley.pos_from_cursor(egui::text::CCursor::new(at)).left();
            let g = &r.row.glyphs;
            let visible = |g: &&egui::epaint::text::Glyph| g.font_height > 1.0;
            let near = g[..i.min(g.len())]
                .iter()
                .rev()
                .find(visible)
                .or_else(|| g[i.min(g.len())..].iter().find(visible));
            let y = match near {
                Some(gl) => {
                    let f = gl.font_rect();
                    egui::Rangef::new(r.pos.y + f.top(), r.pos.y + f.bottom())
                }
                None => {
                    let rect = r.rect();
                    // No glyph to measure: about a font in a body line.
                    let h = rect.height() / 1.4;
                    if h < line * 0.8 {
                        egui::Rangef::new(rect.top(), rect.top() + line)
                    } else {
                        egui::Rangef::new(rect.center().y - h / 2.0, rect.center().y + h / 2.0)
                    }
                }
            };
            return Some((x, y));
        }
        start += n;
    }
    None
}

/// Before Copy or Cut where markers are hidden: a selection over a run's
/// whole visible text widens to take its markers (R-K1g (3)(g)).
fn copy_whole_runs(ui: &egui::Ui, doc: &Document, id: egui::Id) {
    use egui::text::{CCursor, CCursorRange};
    let copying =
        ui.input(|i| (i.events.iter()).any(|e| matches!(e, egui::Event::Copy | egui::Event::Cut)));
    let Some(mut st) = copying
        .then(|| egui::text_edit::TextEditState::load(ui.ctx(), id))
        .flatten()
    else {
        return;
    };
    let Some(r) = st.cursor.char_range().filter(|r| !r.is_empty()) else {
        return;
    };
    let text = &doc.text;
    let byte = |c: usize| text.char_indices().nth(c).map_or(text.len(), |(b, _)| b);
    let (a, b) = (byte(r.secondary.index.0), byte(r.primary.index.0));
    let (lo, hi) = crate::markdown::format::copy_range(text, a, b);
    if (lo, hi) == (a.min(b), a.max(b)) {
        return;
    }
    let ch = |b: usize| CCursor::new(text[..b].chars().count());
    let range = if a <= b {
        CCursorRange::two(ch(lo), ch(hi))
    } else {
        CCursorRange::two(ch(hi), ch(lo))
    };
    st.cursor.set_char_range(Some(range));
    st.store(ui.ctx(), id);
}

/// Typing with the caret on an image or rule starts a paragraph below it
/// (R-K1g (5)), instead of writing into its hidden source.
fn type_on_drawn(ui: &mut egui::Ui, doc: &mut Document, id: egui::Id) {
    let typed = ui.input(|i| {
        i.events.iter().find_map(|e| match e {
            egui::Event::Text(t) => Some(t.clone()),
            _ => None,
        })
    });
    let Some(typed) = typed else { return };
    let st = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
    let Some(r) = st.cursor.char_range().filter(|r| r.is_empty()) else {
        return;
    };
    let text = &doc.text;
    let at = text
        .char_indices()
        .nth(r.primary.index.0)
        .map_or(text.len(), |(b, _)| b);
    if super::read::edit::as_text(ui.ctx(), id).is_some_and(|t| t.start <= at && at <= t.end) {
        return;
    }
    let kind = crate::markdown::enter::DrawnKey::Type(&typed);
    let Some(e) = crate::markdown::enter::drawn_key(text, at, kind) else {
        return;
    };
    let mut t = text.clone();
    t.replace_range(e.range, &e.with);
    ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_))));
    commit(ui.ctx(), id, doc, t, e.caret, e.caret);
}

/// Keys that know their block. Enter and Backspace (R-K1c): in Read, Enter
/// parts a paragraph with a blank line and Backspace at a block's start joins
/// it to the one above; in every mode, Enter continues a list. Tab and
/// Shift+Tab (R-K1d), in every mode: a list item nests or lifts; elsewhere
/// Tab writes `tab` spaces in Source and Live (over a selection it indents
/// the lines, Shift+Tab outdents them) and only indents code in Read.
/// Each is one undo step; anything else is left to the editor.
fn block_keys(ui: &mut egui::Ui, doc: &mut Document, id: egui::Id, tab: u32, hidden: bool) {
    use crate::doc::Mode;
    use crate::markdown::{enter, indent, page};
    use egui::{Key, Modifiers};
    let key = ui.input(|i| {
        i.events.iter().find_map(|e| match e {
            egui::Event::Key {
                key:
                    k @ (Key::Enter
                    | Key::Backspace
                    | Key::Delete
                    | Key::Tab
                    | Key::ArrowDown
                    | Key::ArrowUp),
                pressed: true,
                modifiers,
                ..
            } => Some((*k, *modifiers)),
            _ => None,
        })
    });
    let Some((key, mods)) = key else { return };
    let mode = super::shown_mode(doc);
    // Source continues a list on Enter as Live does (drive test E11).
    if mode == Mode::Source && !matches!(key, Key::Tab | Key::Enter) {
        return;
    }
    let ctx = ui.ctx().clone();
    let st = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    let Some(range) = st.cursor.char_range() else {
        return;
    };
    let text = &doc.text;
    let byte = |c: egui::text::CCursor| {
        text.char_indices()
            .nth(c.index.0)
            .map_or(text.len(), |(b, _)| b)
    };
    let (a, b) = (byte(range.secondary), byte(range.primary));
    let read = mode == Mode::Read;
    let one = |e: enter::Edit| {
        let mut t = text.clone();
        t.replace_range(e.range, &e.with);
        (t, e.caret, e.caret)
    };
    let caret = a == b;
    // (new text, selection anchor, caret), in bytes
    let edit = match (key, mods) {
        (Key::Tab, Modifiers::NONE | Modifiers::SHIFT) => {
            let out = mods.shift;
            indent::indent(text, a, b, out).or_else(|| {
                let p = page::parse(text);
                let ls = text[..a.min(b)].rfind('\n').map_or(0, |i| i + 1);
                let lead = text[ls..a.min(b)].bytes().all(|c| c == b' ');
                let in_item = p
                    .containers
                    .iter()
                    .any(|(r, c)| matches!(c, page::Container::Item { .. }) && r.contains(&a));
                let code = p.code.iter().any(|r| r.contains(&a));
                // Over a selection the lines move; it is never replaced (E1).
                if a != b && !read && !in_item {
                    let moved = indent::lines(text, a, b, tab as usize, out);
                    return Some(moved.unwrap_or_else(|| (text.clone(), a, b)));
                }
                if out {
                    // Lifting text outside a list is the editor's (Source, Live).
                    return (in_item || read).then(|| (text.clone(), a, b));
                }
                if in_item || (read && !(code && lead)) {
                    // Nothing to nest under, or plain text in Read: keep the
                    // key from the editor and the focus where it is.
                    return Some((text.clone(), a, b));
                }
                let spaces = " ".repeat(tab as usize);
                let (lo, hi) = (a.min(b), a.max(b));
                let mut t = text.clone();
                t.replace_range(lo..hi, &spaces);
                Some((t, lo + spaces.len(), lo + spaces.len()))
            })
        }
        // R-K1g (3)(f): no block that ends or starts the document is a trap.
        (Key::ArrowDown | Key::ArrowUp, Modifiers::NONE) if caret && read => {
            let down = key == Key::ArrowDown;
            let g = super::read::edit::last_galley(&ctx, doc.id);
            let edge = g.is_some_and(|g| {
                let ch = |b: usize| egui::text::CCursor::new(text[..b].chars().count());
                let ls = text[..b].rfind('\n').map_or(0, |i| i + 1);
                let le = text[b..].find('\n').map_or(text.len(), |i| b + i);
                let y = |b: usize| g.pos_from_cursor(ch(b)).center().y;
                (y(b) - y(if down { le } else { ls })).abs() < 1.0
            });
            edge.then(|| {
                let p = super::read::edit::page_for(&ctx, doc.id, text);
                enter::past_end(text, &p, b, down).map(one)
            })
            .flatten()
        }
        // R-K1g (5): Enter on a table's stop edits its first cell.
        (Key::Enter, Modifiers::NONE)
            if caret
                && hidden
                && super::read::edit::as_text(&ctx, id).is_none()
                && page::parse(text)
                    .drawn
                    .iter()
                    .any(|(r, d)| *d == page::Drawn::Table && r.start == b) =>
        {
            // Its first cell, in place; a malformed or wide table shows as
            // text instead (R-K1g (5), second landing).
            super::read::edit::open_cell(&ctx, id, b, 0, 0);
            Some((text.clone(), a, b))
        }
        // R-K1g (5): an image or rule is one stop; keys act on it whole.
        (Key::Enter | Key::Backspace | Key::Delete, Modifiers::NONE | Modifiers::SHIFT)
            if caret
                && hidden
                && super::read::edit::as_text(&ctx, id)
                    .is_none_or(|t| !(t.start <= b && b <= t.end))
                && let Some(e) = enter::drawn_key(
                    text,
                    b,
                    match (key, mods.shift) {
                        (Key::Enter, false) => enter::DrawnKey::Below,
                        (Key::Enter, true) => enter::DrawnKey::Above,
                        _ => enter::DrawnKey::Remove,
                    },
                ) =>
        {
            Some(one(e))
        }
        (Key::Enter, Modifiers::NONE) if caret => enter::enter(text, b, false, read).map(one),
        (Key::Enter, Modifiers::SHIFT) if caret => enter::enter(text, b, true, read).map(one),
        // R-K1g (3)(e): with markers hidden, a deletion never takes one.
        (Key::Delete, Modifiers::NONE) if caret && hidden => {
            crate::markdown::format::erase(text, b, true).map(|(t, c)| (t, c, c))
        }
        (Key::Backspace, Modifiers::NONE) if caret => indent::backspace_outdent(text, b)
            .or_else(|| {
                // Read: a top-level item's hidden marker goes first (R-K1e).
                let m = indent::top_marker(text, b).filter(|_| read)?;
                let mut t = text.clone();
                t.replace_range(m.clone(), "");
                Some((t, m.start, m.start))
            })
            .or_else(|| read.then(|| enter::unformat(text, b).map(one)).flatten())
            .or_else(|| read.then(|| enter::backspace(text, b).map(one)).flatten())
            .or_else(|| {
                hidden
                    .then(|| crate::markdown::format::erase(text, b, false))
                    .flatten()
                    .map(|(t, c)| (t, c, c))
            }),
        _ => None,
    };
    let Some((t, a, b)) = edit else { return };
    ui.input_mut(|i| i.consume_key(mods, key));
    if t == doc.text && (a, b) == (byte(range.secondary), byte(range.primary)) {
        return;
    }
    commit(&ctx, id, doc, t, a, b);
}

/// Writes `t` as one undo step that keeps the selection with the text, and
/// selects `a..b` (bytes of `t`; `b` is the caret).
pub fn commit(
    ctx: &egui::Context,
    id: egui::Id,
    doc: &mut Document,
    t: String,
    a: usize,
    b: usize,
) {
    let mut st = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let range = st
        .cursor
        .char_range()
        .unwrap_or(egui::text::CCursorRange::one(egui::text::CCursor::new(0)));
    crate::text_menu::forget_redo(ctx, id);
    let mut undo = st.undoer();
    undo.add_undo(&(range, doc.text.clone()));
    doc.text = t;
    let c = |p: usize| egui::text::CCursor::new(doc.text[..p.min(doc.text.len())].chars().count());
    let sel = egui::text::CCursorRange::two(c(a), c(b));
    st.cursor.set_char_range(Some(sel));
    undo.add_undo(&(sel, doc.text.clone()));
    st.set_undoer(undo);
    st.store(ctx, id);
}
