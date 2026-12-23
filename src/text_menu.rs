//! The right-click menu on text (R-M2) and the undo history it shares with
//! the bar's Undo and Redo (R-M3). Every editor (Source, Live, Read) and the
//! find and settings fields call `attach` after their `TextEdit`.

use crate::views::format::row as menu_row;
use eframe::egui::{
    self, Id, ViewportCommand,
    text::{CCursor, CCursorRange},
    text_edit::{TextEditOutput, TextEditState},
};

/// The fixed editing keys (egui's own text keys; not in the shortcuts table).
const KEYS: [(Item, &str, &str); 6] = [
    (Item::Undo, "Undo", "Ctrl+Z"),
    (Item::Redo, "Redo", "Ctrl+Y"),
    (Item::Cut, "Cut", "Ctrl+X"),
    (Item::Copy, "Copy", "Ctrl+C"),
    (Item::Paste, "Paste", "Ctrl+V"),
    (Item::SelectAll, "Select all", "Ctrl+A"),
];

/// The bar's tooltips (R-M3).
pub fn tip(word: &str) -> String {
    let keys = KEYS.iter().find(|(_, l, _)| *l == word).map_or("", |k| k.2);
    crate::style::tip(word, keys)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    OpenLink,
    CopyLink,
    /// Opens the link card with focus in the address (R-K1g (1)(c)).
    EditLink,
    RemoveLink,
}

/// Which entries a menu shows and which of those are enabled.
#[derive(Debug, PartialEq)]
pub struct Entries {
    pub shown: Vec<(Item, bool)>,
}

/// The entries for a field: read-only shows Copy and Select all only; Cut and
/// Copy need a selection, Paste a clipboard with text, Undo and Redo history.
pub fn entries(
    read_only: bool,
    selection: bool,
    clipboard: bool,
    history: (bool, bool),
    link: bool,
) -> Entries {
    let mut shown = if read_only {
        vec![(Item::Copy, selection), (Item::SelectAll, true)]
    } else {
        vec![
            (Item::Undo, history.0),
            (Item::Redo, history.1),
            (Item::Cut, selection),
            (Item::Copy, selection),
            (Item::Paste, clipboard),
            (Item::SelectAll, true),
        ]
    };
    if link {
        shown.push((Item::OpenLink, true));
        shown.push((Item::CopyLink, true));
        if !read_only {
            shown.push((Item::EditLink, true));
            shown.push((Item::RemoveLink, true));
        }
    }
    Entries { shown }
}

/// Whether `id`'s history can go back and forward from `text`.
pub fn history(ctx: &egui::Context, id: Id, text: &str) -> (bool, bool) {
    let Some(st) = TextEditState::load(ctx, id) else {
        return (false, false);
    };
    let now = (st.cursor.char_range().unwrap_or_default(), text.to_owned());
    let redo = kept(ctx, id).last().is_some_and(|(t, _)| t == text);
    (walk(&mut st.undoer(), now).is_some(), redo)
}

/// The Redo points of `id`, newest last: for each Undo, the text it left and
/// the state it undid. egui drops its own the moment the caret moves; these
/// last until the text changes.
fn kept(ctx: &egui::Context, id: Id) -> Vec<(String, State)> {
    ctx.data(|d| d.get_temp(id.with("redo-kept")))
        .unwrap_or_default()
}

/// A Redo point for `id` from `from` to `to`, under the ones a later Undo
/// pushes: an open cell's undone typing, kept when the document then steps
/// back past the cell (round 22 N3).
pub fn keep_redo(ctx: &egui::Context, id: Id, from: &str, to: String) {
    let mut stack = kept(ctx, id);
    if stack.last().is_some_and(|(t, _)| t != from) {
        stack.clear();
    }
    stack.push((from.to_owned(), (CCursorRange::default(), to)));
    ctx.data_mut(|d| d.insert_temp(id.with("redo-kept"), stack));
}

/// The text of `id` changed by an edit: Redo has nothing left to do.
pub fn forget_redo(ctx: &egui::Context, id: Id) {
    ctx.data_mut(|d| d.remove::<Vec<(String, State)>>(id.with("redo-kept")));
}

/// One step back (or forward) in `id`'s history, as Ctrl+Z (Ctrl+Y) would;
/// focus is left where it is. Returns whether the text changed.
pub fn step(ctx: &egui::Context, id: Id, text: &mut String, redo: bool) -> bool {
    let Some(mut st) = TextEditState::load(ctx, id) else {
        return false;
    };
    let now = (st.cursor.char_range().unwrap_or_default(), text.clone());
    let mut u = st.undoer();
    let mut stack = kept(ctx, id);
    if stack.last().is_some_and(|(t, _)| t != text) {
        stack.clear();
    }
    let next = if redo {
        // Only our own points: egui's may be stale after a caret move.
        stack.pop().map(|(_, s)| {
            u.add_undo(&now);
            u.add_undo(&s);
            s
        })
    } else {
        let back = walk(&mut u, now.clone());
        if let Some(b) = &back {
            stack.push((b.1.clone(), now));
        }
        back
    };
    ctx.data_mut(|d| d.insert_temp(id.with("redo-kept"), stack));
    let Some((range, t)) = next else {
        return false;
    };
    // The stored caret is where it sat when the point was recorded, which
    // may be lines away: keep it only when it touches the change (a format
    // command's selection), else show the change.
    let (from, to) = changed(text, &t);
    let [a, b] = range.sorted_cursors();
    let range = if a.index.0 <= to && b.index.0 >= from {
        range
    } else {
        CCursorRange::one(CCursor::new(to))
    };
    *text = t;
    st.set_undoer(u);
    st.cursor.set_char_range(Some(range));
    st.store(ctx, id);
    true
}

type State = (CCursorRange, String);

/// The char span of `new` that differs from `old`; its end is where an
/// undone insertion was, or just after restored or redone text.
fn changed(old: &str, new: &str) -> (usize, usize) {
    let (o, n): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
    let pre = o.iter().zip(&n).take_while(|(a, b)| a == b).count();
    let max = o.len().min(n.len()) - pre;
    let suf = o
        .iter()
        .rev()
        .zip(n.iter().rev())
        .take(max)
        .take_while(|(a, b)| a == b)
        .count();
    (pre, n.len() - suf)
}

/// Steps back until the text changes: egui also keeps points where only the
/// caret moved, and a step that changes nothing reads as a broken Undo.
fn walk(u: &mut egui::util::undoer::Undoer<State>, mut now: State) -> Option<State> {
    loop {
        let next = u.undo(&now).cloned()?;
        if next.1 != now.1 {
            return Some(next);
        }
        if next == now {
            return None;
        }
        now = next;
    }
}

/// Runs one entry on the field `id` holding `text`; `link` is the address
/// under the pointer when the menu opened.
pub fn run(ctx: &egui::Context, id: Id, text: &mut String, item: Item, link: Option<&str>) {
    let mut st = TextEditState::load(ctx, id).unwrap_or_default();
    let range = st.cursor.char_range().unwrap_or_default();
    let [a, b] = range.sorted_cursors();
    let bytes = byte(text, a.index.0)..byte(text, b.index.0);
    match item {
        Item::Undo | Item::Redo => {
            step(ctx, id, text, item == Item::Redo);
        }
        Item::Copy => ctx.copy_text(text[bytes].to_owned()),
        Item::Cut => {
            ctx.copy_text(text[bytes.clone()].to_owned());
            let mut u = st.undoer();
            u.add_undo(&(range, text.clone()));
            text.replace_range(bytes, "");
            let caret = CCursorRange::one(a);
            u.add_undo(&(caret, text.clone()));
            st.set_undoer(u);
            st.cursor.set_char_range(Some(caret));
            st.store(ctx, id);
        }
        // The platform reads the clipboard and hands it to the focused field.
        Item::Paste => ctx.send_viewport_cmd(ViewportCommand::RequestPaste),
        Item::SelectAll => {
            let end = CCursor::new(text.chars().count());
            st.cursor
                .set_char_range(Some(CCursorRange::two(CCursor::new(0), end)));
            st.store(ctx, id);
        }
        Item::OpenLink => {
            if let Some(url) = link.filter(|u| is_web(u)) {
                ctx.open_url(egui::OpenUrl::new_tab(url));
            }
        }
        Item::CopyLink => {
            if let Some(url) = link {
                ctx.copy_text(url.to_owned());
            }
        }
        // `attach` runs these: they need the byte under the pointer.
        Item::EditLink | Item::RemoveLink => {}
    }
    // Back to the field, so typing goes on where it was.
    if item != Item::OpenLink {
        ctx.memory_mut(|m| m.request_focus(id));
    }
}

/// Takes away the link covering byte `at`, keeping its text selected, as one
/// undo step.
/// A row or column action on the table starting at byte `start`, as one
/// undo step that keeps the caret on the table's stop (R-K1g (5)) and opens
/// the cell the action leads to, as the card's does (drive F5).
fn table_action(
    ctx: &egui::Context,
    id: egui::Id,
    text: &mut String,
    start: usize,
    row: usize,
    col: usize,
    a: crate::markdown::table::Action,
) {
    let p = crate::markdown::page::parse(text);
    let Some((r, _)) = p.drawn.iter().find(|(r, _)| r.start == start) else {
        return;
    };
    let len = text[r.clone()].trim_end_matches(['\n', '\r']).len();
    let Some(mut t) = crate::markdown::table::parse(&text[start..start + len]) else {
        return;
    };
    let (row, col) = t.apply(a, row, col);
    let mut st = TextEditState::load(ctx, id).unwrap_or_default();
    let mut u = st.undoer();
    u.add_undo(&(st.cursor.char_range().unwrap_or_default(), text.clone()));
    let written = t.write_over(&text[start..start + len]);
    text.replace_range(start..start + len, &written);
    let c = CCursorRange::one(CCursor::new(text[..start].chars().count()));
    u.add_undo(&(c, text.clone()));
    st.set_undoer(u);
    st.cursor.set_char_range(Some(c));
    st.store(ctx, id);
    crate::views::read::edit::open_cell(ctx, id, start, row, col);
}

fn remove_link(ctx: &egui::Context, id: Id, text: &mut String, at: usize) {
    let Some((t, a, b)) = crate::markdown::link::set(text, at, at, "") else {
        return;
    };
    let mut st = TextEditState::load(ctx, id).unwrap_or_default();
    let before = st.cursor.char_range().unwrap_or_default();
    let mut u = st.undoer();
    u.add_undo(&(before, text.clone()));
    *text = t;
    let ch = |b: usize| CCursor::new(text[..b].chars().count());
    let range = CCursorRange::two(ch(a), ch(b));
    u.add_undo(&(range, text.clone()));
    st.set_undoer(u);
    st.cursor.set_char_range(Some(range));
    st.store(ctx, id);
}

/// The right-click menu for the `TextEdit` in `out`. `links` looks for link
/// addresses in `text` (the document views); `read_only` drops the editing
/// entries.
pub fn attach(
    ui: &egui::Ui,
    out: &TextEditOutput,
    text: &mut String,
    read_only: bool,
    links: bool,
    format: Option<&crate::config::shortcuts::Shortcuts>,
    code_language: bool,
) -> Option<crate::markdown::format::Command> {
    let mut picked = None;
    let ctx = ui.ctx().clone();
    let id = out.response.id;
    let keep = id.with("menu-selection");
    let link_key = id.with("menu-link");
    let middle = ui.input(|i| {
        i.pointer.button_pressed(egui::PointerButton::Middle) || i.pointer.middle_down()
    });
    let right_press = ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Secondary));
    if middle {
        // The middle button scrolls (R-M5); egui would move the caret on its
        // press and drag the selection while it is held.
        if let Some(p) = ctx.data(|d| d.get_temp::<Option<CCursorRange>>(keep)) {
            let mut st = out.state.clone();
            st.cursor.set_char_range(p);
            st.store(&ctx, id);
            // No caret before: the press must not give it one through focus.
            if p.is_none() {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
        }
    } else if right_press && out.response.hovered() {
        // egui moves the caret on any press; a right-click inside the
        // selection keeps it, as in every other editor.
        let at = pointer_char(ui, out);
        // The table cell under the pointer, for row and column actions.
        let cell = (ui.input(|i| i.pointer.interact_pos()))
            .and_then(|p| crate::views::read::edit::cell_under(&ctx, id, p));
        // The nearest caret position, as a left click finds it: past a
        // line's end or on an empty line too (final review G1). A drawn
        // table has no visible source to land in.
        let near = (ui.input(|i| i.pointer.interact_pos()))
            .filter(|_| cell.is_none())
            .map(|p| out.galley.cursor_from_pos(p - out.galley_pos).index.0);
        let prev: Option<CCursorRange> = ctx.data(|d| d.get_temp(keep)).flatten();
        let inside = prev.zip(near).filter(|(p, at)| {
            let [a, b] = p.sorted_cursors();
            !p.is_empty() && (a.index.0..=b.index.0).contains(at)
        });
        if let Some((p, _)) = inside {
            let mut st = out.state.clone();
            st.cursor.set_char_range(Some(p));
            st.store(&ctx, id);
        } else if let Some(c) = near {
            // Outside it the caret moves to the click, and the menu keeps
            // that caret even when the release opens it in this frame
            // (final review F1).
            let here = Some(CCursorRange::one(CCursor::new(c)));
            let mut st = out.state.clone();
            st.cursor.set_char_range(here);
            st.store(&ctx, id);
            ctx.data_mut(|d| d.insert_temp(keep, here));
        }
        remember(&ctx, link_key, text, at, links);
        let cell = cell.filter(|_| links);
        ctx.data_mut(|d| {
            d.insert_temp(link_key.with("cell"), cell);
            // Over a drawn table the pointer finds no character; its cell
            // names the table.
            if let Some((t, _, _)) = cell {
                d.insert_temp(link_key.with("table"), Some(t));
            }
        });
    } else if !egui::Popup::is_id_open(&ctx, egui::Popup::default_response_id(&out.response))
        // The menu just closed with the editor's focus: its keep stands.
        && !ctx.data(|d| d.get_temp::<bool>(id.with("menu-took-focus"))).unwrap_or(false)
    {
        let now = out.state.cursor.char_range();
        ctx.data_mut(|d| d.insert_temp(keep, now));
    }
    let popup_id = egui::Popup::default_response_id(&out.response);
    let sub_key = id.with("menu-sub");
    let sub_row_key = id.with("menu-sub-row");
    // While the menu is open it holds the keys (R-Q15: Up, Down, Right,
    // Left, Enter); the editor gives up its focus and its selection is kept
    // and marked, then handed back when the menu goes.
    let took = id.with("menu-took-focus");
    let was_open = egui::Popup::is_id_open(&ctx, popup_id);
    if was_open {
        if ctx.memory(|m| m.has_focus(id)) {
            ctx.memory_mut(|m| m.surrender_focus(id));
            ctx.data_mut(|d| d.insert_temp(took, true));
        }
        let kept: Option<CCursorRange> = ctx.data(|d| d.get_temp(keep)).flatten();
        // egui collapses an editor's selection when it loses the focus.
        let mut st = TextEditState::load(&ctx, id).unwrap_or_default();
        if kept.is_some() && st.cursor.char_range() != kept {
            st.cursor.set_char_range(kept);
            st.store(&ctx, id);
        }
        if let Some(r) = kept.filter(|r| !r.is_empty()) {
            let [a, b] = r.sorted_cursors();
            let tint = ui.visuals().selection.bg_fill.gamma_multiply(0.35);
            crate::views::format::mark(ui, out, a, b, tint);
        }
    } else if ctx
        .data_mut(|d| d.remove_temp::<bool>(took))
        .unwrap_or(false)
        && ctx.memory(|m| m.focused().is_none())
    {
        // Closed with nothing run (Escape, a click outside): as it was.
        let kept: Option<CCursorRange> = ctx.data(|d| d.get_temp(keep)).flatten();
        let mut st = TextEditState::load(&ctx, id).unwrap_or_default();
        st.cursor.set_char_range(kept);
        st.store(&ctx, id);
        ctx.memory_mut(|m| m.request_focus(id));
    }
    // Left and Escape close an open submenu back to its row, not the menu.
    if was_open && sub_open(&ctx, sub_key).is_some() {
        let back = ui.input_mut(|i| {
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft)
                || i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
        });
        if back {
            set_sub(&ctx, sub_key, None);
            let row: Option<Id> = ctx.data(|d| d.get_temp(sub_row_key)).flatten();
            ctx.memory_mut(|m| {
                m.move_focus(egui::FocusDirection::None);
                if let Some(r) = row {
                    m.request_focus(r);
                }
            });
        }
    }
    // R-K1g (1)(c): the Menu key and Shift+F10 open the menu at the caret.
    let kbd_key = id.with("menu-at-caret");
    let key = ctx.memory(|m| m.has_focus(id))
        && ui.input_mut(|i| {
            i.consume_key(egui::Modifiers::NONE, egui::Key::Menu)
                || i.consume_key(egui::Modifiers::SHIFT, egui::Key::F10)
        });
    if key && let Some(r) = out.state.cursor.char_range() {
        remember(&ctx, link_key, text, Some(r.primary.index.0), links);
        let at = out.galley_pos
            + out
                .galley
                .pos_from_cursor(r.primary)
                .left_bottom()
                .to_vec2();
        egui::Popup::open_id(&ctx, popup_id);
        ctx.data_mut(|d| d.insert_temp(kbd_key, Some(at)));
    }
    // Inside the page and 8 px in from its edges, never over the bar: a
    // menu that would run past the bottom opens upward (gate review, R-Q15).
    let page = page_rect(&ctx).shrink(8.0);
    let room = page.height();
    let mut menu = egui::Popup::context_menu(&out.response);
    if !menu.is_open() {
        ctx.data_mut(|d| d.insert_temp::<Option<egui::Pos2>>(kbd_key, None));
        set_sub(&ctx, sub_key, None);
    } else {
        let at = ctx
            .data(|d| d.get_temp::<Option<egui::Pos2>>(kbd_key))
            .flatten()
            .or_else(|| egui::Popup::position_of_id(&ctx, popup_id));
        // The frame a right-click opens it, egui notes the pointer first.
        if let Some(at) = at.filter(|_| !out.response.secondary_clicked()) {
            let size = egui::AreaState::load(&ctx, popup_id)
                .and_then(|s| s.size)
                .unwrap_or_default();
            menu = menu
                .anchor(egui::PopupAnchor::Position(place(at, size, page)))
                .align(egui::RectAlign::BOTTOM_START)
                .align_alternatives(&[]);
        }
    }
    let mut done = false;
    let mut open_row: Option<egui::Rect> = None;
    let shown = crate::views::format::with_room(&ctx, room, || {
        menu.show(|ui| {
            let st = TextEditState::load(&ctx, id).unwrap_or_default();
            let r = st.cursor.char_range().unwrap_or_default();
            let (a, b) = (
                byte(text, r.secondary.index.0),
                byte(text, r.primary.index.0),
            );
            let doc = !read_only && format.is_some();
            let near =
                |k: &str| -> Option<usize> { ctx.data(|d| d.get_temp(link_key.with(k))).flatten() };
            let table: Option<usize> = near("table").filter(|_| code_language && doc);
            // A table cell's own editor: its Table rows go to the cell (drive F6).
            let in_cell = ctx
                .data(|d| d.get_temp::<bool>(cell_menu_id(id)))
                .unwrap_or(false);
            let subs = crate::views::format::fit(ui, room, |ui| {
                let selection = !r.is_empty();
                let link: Option<String> = ctx.data(|d| d.get_temp(link_key)).flatten();
                // A cell's Undo and Redo do what its Ctrl+Z and Ctrl+Y do
                // (round 22 N3).
                let history = if read_only {
                    (false, false)
                } else if in_cell {
                    ctx.data(|d| d.get_temp(cell_menu_id(id).with("history")))
                        .unwrap_or_default()
                } else {
                    history(&ctx, id, text)
                };
                let e = entries(
                    read_only,
                    selection,
                    clipboard_has_text(),
                    history,
                    link.is_some(),
                );
                // One width and one text edge for every group (drive N5, AE-14).
                ui.set_width(menu_width(page));
                // R-Q30: a misspelt word's suggestions come first, as in
                // Notepad and Word, then Add to dictionary and Ignore.
                let spell: Option<std::ops::Range<usize>> = ctx
                    .data(|d| d.get_temp(link_key.with("spell")))
                    .flatten()
                    .filter(|_| doc);
                if let Some(word) = spell.clone().and_then(|r| text.get(r)).map(str::to_owned) {
                    let r = spell.clone().unwrap_or_default();
                    for s in crate::spell::suggestions(&ctx, &word) {
                        if menu_row(ui, &s, "", false, true).clicked() {
                            crate::spell::replace(&ctx, id, text, r.clone(), &s);
                            ctx.memory_mut(|m| m.request_focus(id));
                            done = true;
                        }
                    }
                    for (label, add) in [("Add to dictionary", true), ("Ignore", false)] {
                        if menu_row(ui, label, "", false, true).clicked() {
                            crate::spell::accept(&ctx, &word, add);
                            ctx.memory_mut(|m| m.request_focus(id));
                            done = true;
                        }
                    }
                    ui.separator();
                }
                let mut subs = Vec::new();
                // The rule above the rows for the thing under the pointer.
                let mut near_rule = false;
                for (i, (item, enabled)) in e.shown.into_iter().enumerate() {
                    if i > 0 && matches!(item, Item::Cut | Item::OpenLink) {
                        ui.separator();
                        near_rule |= item == Item::OpenLink;
                    }
                    let (label, keys) = KEYS.iter().find(|(k, _, _)| *k == item).map_or_else(
                        || match item {
                            Item::OpenLink => ("Open link", ""),
                            Item::EditLink => ("Edit link", ""),
                            Item::RemoveLink => ("Remove link", ""),
                            _ => ("Copy link address", ""),
                        },
                        |(_, l, k)| (*l, *k),
                    );
                    if menu_row(ui, label, keys, false, enabled).clicked() {
                        let at: Option<usize> =
                            ctx.data(|d| d.get_temp(link_key.with("at"))).flatten();
                        match (item, at) {
                            (Item::EditLink, Some(at)) => {
                                // Ctrl+K on an existing link opens its card.
                                let mut st = TextEditState::load(&ctx, id).unwrap_or_default();
                                let c = CCursor::new(text[..at].chars().count());
                                st.cursor.set_char_range(Some(CCursorRange::one(c)));
                                st.store(&ctx, id);
                                picked = Some(crate::markdown::format::Command::Link);
                            }
                            (Item::RemoveLink, Some(at)) => remove_link(&ctx, id, text, at),
                            (Item::Undo | Item::Redo, _) if in_cell => {
                                request_cell_history(&ctx, id, item == Item::Redo)
                            }
                            _ => run(&ctx, id, text, item, link.as_deref()),
                        }
                        done = true;
                    }
                }
                let mut rule = |ui: &mut egui::Ui| {
                    if !near_rule {
                        ui.separator();
                        near_rule = true;
                    }
                };
                // R-K1g (1)(c): the image under the pointer, in Read.
                let image: Option<usize> = near("image").filter(|_| code_language && doc);
                if let Some(line) = image {
                    rule(ui);
                    let item = |ui: &mut egui::Ui, label| menu_row(ui, label, "", false, true);
                    if item(ui, "Image details").clicked() {
                        crate::views::read::edit::open_image_card(&ctx, id, line);
                        done = true;
                    }
                    if item(ui, "Remove image").clicked() {
                        remove_image(&ctx, id, text, line);
                        done = true;
                    }
                }
                // R-K1g (1)(c): the code block's language, for an editable document.
                let fence: Option<std::ops::Range<usize>> = ctx
                    .data(|d| d.get_temp(link_key.with("fence")))
                    .flatten()
                    .filter(|_| code_language && doc);
                if let Some(f) = fence {
                    rule(ui);
                    if menu_row(ui, "Code language", "", false, true).clicked() {
                        crate::views::read::edit::edit_language(&ctx, id, text, f);
                        done = true;
                    }
                }
                // R-K1g (5), R-Q15: the table under the pointer, in Read.
                if table.is_some() || in_cell {
                    rule(ui);
                    subs.push(("Table", sub_row(ui, sub_key, "Table")));
                }
                // R-K1g (1)(c), R-Q15: Bold, Italic and Link, then the rest of
                // the Format commands in their submenu, for a document.
                if let Some(keys) = format {
                    ui.separator();
                    let top = |c| PROMOTED.contains(&c);
                    if let Some(c) = crate::views::format::section(ui, text, a, b, keys, true, top)
                    {
                        picked = Some(c);
                    }
                    subs.push(("Format", sub_row(ui, sub_key, "Format")));
                }
                subs
            });
            // The open submenu, beside its row.
            let open = sub_open(&ctx, sub_key);
            let Some((name, row)) = subs.into_iter().find(|(n, _)| Some(*n) == open) else {
                crate::views::format::keep_focus_over(&ctx, "submenu", None);
                return;
            };
            open_row = Some(row.rect);
            ctx.data_mut(|d| d.insert_temp(sub_row_key, Some(row.id)));
            let sub_id = egui::containers::menu::SubMenu::id_from_widget_id(row.id);
            // Opened by the keyboard: its first row takes the focus (egui's
            // menu moves Down from no focus to the first entry).
            let first = sub_key.with("first");
            if ctx.data(|d| d.get_temp::<bool>(first)).unwrap_or(false) {
                let f = ctx.memory(|m| m.focused());
                if f.is_none() || f == Some(row.id) {
                    ctx.memory_mut(|m| {
                        m.surrender_focus(row.id);
                        m.move_focus(egui::FocusDirection::Down);
                    });
                } else {
                    ctx.data_mut(|d| d.insert_temp(first, false));
                }
            }
            let size = egui::AreaState::load(&ctx, sub_id)
                .and_then(|s| s.size)
                .unwrap_or(egui::vec2(menu_width(page), 0.0));
            let at = place_beside(row.rect, size, page);
            let cell: Option<(usize, usize, usize)> =
                ctx.data(|d| d.get_temp(link_key.with("cell"))).flatten();
            let sub = egui::Popup::new(sub_id, ctx.clone(), at, ui.layer_id())
                .kind(egui::PopupKind::Menu)
                .layout(egui::Layout::top_down_justified(egui::Align::Min))
                .style(egui::containers::menu::menu_style)
                .open(true)
                .align(egui::RectAlign::BOTTOM_START)
                .align_alternatives(&[])
                .anchor_widget(row.id)
                .show(|ui| {
                    ui.set_width(menu_width(page));
                    crate::views::format::fit(ui, room, |ui| {
                        if name == "Format" {
                            let rest = |c| !PROMOTED.contains(&c);
                            let keys = format.expect("a Format row needs the shortcuts");
                            if let Some(c) =
                                crate::views::format::section(ui, text, a, b, keys, true, rest)
                            {
                                picked = Some(c);
                            }
                            return;
                        }
                        let cell = cell.filter(|c| Some(c.0) == table);
                        // Some(None) is Edit table as text.
                        let mut pick: Option<Option<crate::markdown::table::Action>> = None;
                        if cell.is_some() || in_cell {
                            // The card's groups: rows, columns, then as text (drive F11).
                            for (i, (act, label)) in
                                crate::markdown::table::Action::ALL.into_iter().enumerate()
                            {
                                if i == 3 {
                                    ui.separator();
                                }
                                if menu_row(ui, label, "", false, true).clicked() {
                                    pick = Some(Some(act));
                                }
                            }
                            ui.separator();
                        }
                        if menu_row(ui, "Edit table as text", "", false, true).clicked() {
                            pick = Some(None);
                        }
                        let Some(pick) = pick else { return };
                        done = true;
                        if in_cell {
                            ctx.data_mut(|d| d.insert_temp(cell_pick_id(id), Some(pick)));
                        } else if let Some(act) = pick {
                            if let Some((start, row, col)) = cell {
                                table_action(&ctx, id, text, start, row, col, act);
                            }
                        } else if let Some(at) = table {
                            crate::views::read::edit::edit_table_as_text(&ctx, id, text, at);
                            let mut st = TextEditState::load(&ctx, id).unwrap_or_default();
                            let c = CCursor::new(text[..at].chars().count());
                            st.cursor.set_char_range(Some(CCursorRange::one(c)));
                            st.store(&ctx, id);
                        }
                    })
                });
            // The open submenu keeps its parent open through its clicks.
            egui::containers::menu::MenuState::from_id(&ctx, popup_id, |s| {
                s.open_item = Some(sub_id);
            });
            crate::views::format::keep_focus_over(&ctx, "submenu", sub.map(|s| s.response.rect));
        })
    });
    let root = shown.as_ref().map(|s| s.response.rect);
    if let Some(root) = root.filter(|_| sub_open(&ctx, sub_key).is_some()) {
        // Over another row the submenu goes, unless the pointer is on its way
        // into it; a click outside both closes everything.
        let sub = submenu_rect(&ctx);
        let (pos, moved, click, towards) = ui.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.delta() != egui::Vec2::ZERO,
                i.pointer.any_click(),
                sub.is_some_and(|r| i.pointer.is_moving_towards_rect(&r)),
            )
        });
        let in_sub = pos.zip(sub).is_some_and(|(p, r)| r.contains(p));
        let in_root = pos.is_some_and(|p| root.contains(p));
        let on_row = pos.zip(open_row).is_some_and(|(p, r)| r.contains(p));
        if moved && in_root && !in_sub && !on_row && !towards {
            set_sub(&ctx, sub_key, None);
        }
        if click && !in_root && !in_sub {
            egui::Popup::close_id(&ctx, popup_id);
            set_sub(&ctx, sub_key, None);
        }
    }
    if done || picked.is_some() {
        // A row ran: the menu goes and the editor takes the keys back, as
        // when it kept them; a card the row opened takes them next.
        egui::Popup::close_id(&ctx, popup_id);
        set_sub(&ctx, sub_key, None);
        ctx.data_mut(|d| d.remove_temp::<bool>(took));
        ctx.memory_mut(|m| m.request_focus(id));
    }
    crate::views::format::keep_focus_over(&ctx, "menu", root);
    picked
}

/// Marks the editor `field` as a table cell's: its menu gets the Table
/// submenu, whose pick waits for [`take_cell_pick`] (drive F6), and Undo and
/// Redo enabled as `history` says, their pick waiting for
/// [`take_cell_history`].
pub fn set_cell_menu(ctx: &egui::Context, field: Id, history: (bool, bool)) {
    ctx.data_mut(|d| {
        d.insert_temp(cell_menu_id(field), true);
        d.insert_temp(cell_menu_id(field).with("history"), history);
    });
}

/// Asks the cell `field` for an Undo (or a Redo), from its menu or the bar.
pub fn request_cell_history(ctx: &egui::Context, field: Id, redo: bool) {
    ctx.data_mut(|d| d.insert_temp(cell_menu_id(field).with("ask"), Some(redo)));
}

/// The Undo (false) or Redo (true) asked of the cell `field`, once.
pub fn take_cell_history(ctx: &egui::Context, field: Id) -> Option<bool> {
    ctx.data_mut(|d| d.remove_temp(cell_menu_id(field).with("ask")))
        .flatten()
}

/// The Table row picked in a cell's menu: an action, or None for Edit table
/// as text.
pub fn take_cell_pick(
    ctx: &egui::Context,
    field: Id,
) -> Option<Option<crate::markdown::table::Action>> {
    ctx.data_mut(|d| d.remove_temp(cell_pick_id(field)))
        .flatten()
}

fn cell_menu_id(field: Id) -> Id {
    field.with("menu-cell")
}

fn cell_pick_id(field: Id) -> Id {
    field.with("menu-cell-pick")
}

/// The Format commands the menu keeps at its top level (R-Q15).
const PROMOTED: [crate::markdown::format::Command; 3] = [
    crate::markdown::format::Command::Inline(crate::markdown::format::Inline::Bold),
    crate::markdown::format::Command::Inline(crate::markdown::format::Inline::Italic),
    crate::markdown::format::Command::Link,
];

fn sub_open(ctx: &egui::Context, key: Id) -> Option<&'static str> {
    ctx.data(|d| d.get_temp::<Option<&'static str>>(key))
        .flatten()
}

fn set_sub(ctx: &egui::Context, key: Id, to: Option<&'static str>) {
    ctx.data_mut(|d| {
        d.insert_temp(key, to);
        if to.is_none() {
            d.insert_temp(key.with("first"), false);
        }
    });
}

/// A row that opens the submenu `name` (R-Q15): the pointer resting on it,
/// a click, Enter or Right opens it; the keyboard also gives its first row
/// the focus. A chevron on the trailing edge says it leads on.
fn sub_row(ui: &mut egui::Ui, key: Id, name: &'static str) -> egui::Response {
    use egui::{Stroke, pos2, vec2};
    let behind = ui.painter().add(egui::Shape::Noop);
    let r = menu_row(ui, name, "", false, true);
    // Its submenu open, the row keeps the fill a hover gives it (drive F9).
    if sub_open(ui.ctx(), key) == Some(name) && !(r.hovered() || r.has_focus()) {
        let v = ui.visuals();
        let fill = egui::Shape::rect_filled(
            r.rect,
            crate::style::control(v),
            v.widgets.hovered.weak_bg_fill,
        );
        ui.painter().set(behind, fill);
    }
    let c = pos2(r.rect.right() - 16.0, r.rect.center().y);
    let s = Stroke::new(1.5, ui.visuals().weak_text_color());
    let p = ui.painter();
    p.line_segment([c + vec2(-2.0, -4.0), c + vec2(2.0, 0.0)], s);
    p.line_segment([c + vec2(2.0, 0.0), c + vec2(-2.0, 4.0)], s);
    r.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::MenuItem, true, format!("{name}, submenu"))
    });
    let ctx = ui.ctx().clone();
    let open = sub_open(&ctx, key) == Some(name);
    let right = r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::ArrowRight));
    let keyboard = right || (r.clicked() && !r.clicked_by(egui::PointerButton::Primary));
    // Only a pointer that moved onto the row opens it: one resting there must
    // not undo Left or Escape.
    let pos = ui.input(|i| i.pointer.hover_pos());
    let last = key.with(name).with("pointer");
    let moved = ctx.data_mut(|d| {
        let was: Option<Option<egui::Pos2>> = d.get_temp(last);
        d.insert_temp(last, pos);
        was != Some(pos)
    });
    if keyboard || (!open && (r.clicked() || (r.hovered() && moved))) {
        ctx.data_mut(|d| d.insert_temp(key, Some(name)));
        ctx.data_mut(|d| d.insert_temp(key.with("first"), keyboard));
        if right {
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
    }
    r
}

/// Where a menu of `size` goes for a press at `at`, inside `page`: below
/// and after the point, else above it, else as low as it fits.
fn place(at: egui::Pos2, size: egui::Vec2, page: egui::Rect) -> egui::Pos2 {
    let x = at.x.min(page.right() - size.x).max(page.left());
    let y = if at.y + size.y <= page.bottom() {
        at.y
    } else if at.y - size.y >= page.top() {
        at.y - size.y
    } else {
        (page.bottom() - size.y).max(page.top())
    };
    egui::pos2(x, y)
}

/// Where a submenu of `size` goes beside its `row`, inside `page`: after
/// the row, else before it, overlapping the parent's edge by 4 pt as
/// macOS does (no seam), its first row level with the opening row, or its
/// last row level with it when it must rise. With no room either side it
/// lies over the parent, below or above the opening row so that stays in
/// view.
fn place_beside(row: egui::Rect, size: egui::Vec2, page: egui::Rect) -> egui::Pos2 {
    // egui's menu margin: the parent's frame ends this far past its rows.
    const M: f32 = 6.0;
    let fit = |y: f32| y.min(page.bottom() - size.y).max(page.top());
    let after = row.right() + M - crate::style::S1;
    let before = row.left() - M + crate::style::S1 - size.x;
    let x = if after + size.x <= page.right() {
        after
    } else if before >= page.left() {
        before
    } else {
        let x = (page.right() - size.x).max(page.left());
        let y = if row.bottom() + size.y <= page.bottom() {
            row.bottom()
        } else {
            fit(row.top() - size.y)
        };
        return egui::pos2(x, y);
    };
    let y = if row.top() - M + size.y <= page.bottom() {
        row.top() - M
    } else {
        fit(row.bottom() + M - size.y)
    };
    egui::pos2(x, y)
}

/// A menu's row width in `page`: narrower in a page too narrow for it, less
/// the frame's 6 pt margins and 1 pt outline.
fn menu_width(page: egui::Rect) -> f32 {
    crate::views::format::MENU_WIDTH.min(page.width() - 14.0)
}

/// The page the menus stay inside: the window less the bar, as the
/// document view last drew it.
fn page_rect(ctx: &egui::Context) -> egui::Rect {
    ctx.data(|d| d.get_temp::<egui::Rect>(page_id()))
        .unwrap_or_else(|| ctx.content_rect())
}

fn page_id() -> Id {
    Id::unique("text-menu-page")
}

/// Notes the page's rect for the menus (the document view, every frame).
pub fn set_page(ctx: &egui::Context, page: egui::Rect) {
    ctx.data_mut(|d| d.insert_temp(page_id(), page));
}

/// Where the open submenu was drawn, if one is.
pub fn submenu_rect(ctx: &egui::Context) -> Option<egui::Rect> {
    crate::views::format::kept_rect(ctx, "submenu")
}

/// Takes the image on the line at byte `line` out as one undo step.
fn remove_image(ctx: &egui::Context, id: Id, text: &mut String, line: usize) {
    let kind = crate::markdown::enter::DrawnKey::Remove;
    let Some(e) = crate::markdown::enter::drawn_key(text, line, kind) else {
        return;
    };
    let mut st = TextEditState::load(ctx, id).unwrap_or_default();
    let mut u = st.undoer();
    u.add_undo(&(st.cursor.char_range().unwrap_or_default(), text.clone()));
    text.replace_range(e.range, &e.with);
    let c = CCursorRange::one(CCursor::new(text[..e.caret].chars().count()));
    u.add_undo(&(c, text.clone()));
    st.set_undoer(u);
    st.cursor.set_char_range(Some(c));
    st.store(ctx, id);
}

/// Whether the pointer is over a Markdown link in the editor `out` shows.
pub fn on_link(ui: &egui::Ui, out: &TextEditOutput, text: &str) -> bool {
    pointer_char(ui, out).is_some_and(|c| link_at(text, byte(text, c)).is_some())
}

/// Notes what the menu acts on at char `at` (a link, fence, image, table),
/// for a right-click or the Menu key alike (review 03 S12).
fn remember(ctx: &egui::Context, link_key: egui::Id, text: &str, at: Option<usize>, links: bool) {
    let url = at
        .filter(|_| links)
        .and_then(|c| link_at(text, byte(text, c)));
    let at = at.map(|c| byte(text, c));
    // The misspelt word under the pointer or caret (R-Q30).
    let spell = at
        .filter(|_| links)
        .and_then(|b| crate::spell::target(ctx, text, b));
    ctx.data_mut(|d| d.insert_temp(link_key.with("spell"), spell));
    // The opening fence of a fenced code block under the pointer.
    let p = crate::markdown::page::parse(text);
    let fence = at.filter(|_| links).and_then(|at| {
        let block = p.code.iter().find(|r| r.start <= at && at < r.end)?;
        p.fences.iter().find(|f| f.start == block.start).cloned()
    });
    // The image line under the pointer (R-K1g (5)).
    let image = at.filter(|_| links).and_then(|at| {
        p.drawn
            .iter()
            .find(|(r, d)| {
                matches!(d, crate::markdown::page::Drawn::Image { .. })
                    && r.start <= at
                    && at < r.end
            })
            .map(|(r, _)| r.start)
    });
    ctx.data_mut(|d| {
        d.insert_temp(link_key, url);
        d.insert_temp(link_key.with("at"), at);
        d.insert_temp(link_key.with("fence"), fence);
        d.insert_temp(link_key.with("image"), image);
        let table = at.filter(|_| links).and_then(|at| {
            p.drawn
                .iter()
                .find(|(r, d)| {
                    *d == crate::markdown::page::Drawn::Table && r.start <= at && at < r.end
                })
                .map(|(r, _)| r.start)
        });
        d.insert_temp(link_key.with("table"), table);
    });
}

/// The character under the pointer in `out`'s galley, if over a row.
fn pointer_char(ui: &egui::Ui, out: &TextEditOutput) -> Option<usize> {
    let pos = ui.input(|i| i.pointer.interact_pos())?;
    crate::views::char_at(&out.galley, pos - out.galley_pos)
}

/// The address of the Markdown link covering byte `at`.
fn link_at(text: &str, at: usize) -> Option<String> {
    crate::markdown::page::parse(text)
        .links
        .into_iter()
        .find(|(r, _)| r.contains(&at))
        .map(|(_, u)| u)
}

/// The byte offset of char `ch` in `text`.
fn byte(text: &str, ch: usize) -> usize {
    text.char_indices().nth(ch).map_or(text.len(), |(b, _)| b)
}

fn is_web(url: &str) -> bool {
    let u = url.to_ascii_lowercase();
    u.starts_with("http://") || u.starts_with("https://") || u.starts_with("mailto:")
}

/// Whether the clipboard holds text, so Paste can be greyed when it does not.
#[cfg(windows)]
fn clipboard_has_text() -> bool {
    use windows_sys::Win32::System::{
        DataExchange::IsClipboardFormatAvailable, Ole::CF_UNICODETEXT,
    };
    // SAFETY: a read-only query with no pointers.
    unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT as u32) != 0 }
}

/// shortcut: other platforms always offer Paste; probe their clipboard when a
/// non-Windows build ships.
#[cfg(not(windows))]
fn clipboard_has_text() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame of a lone editor over `text`, with `events`; returns what
    /// the app asked of the platform (copied text, viewport commands).
    fn frame(
        ctx: &egui::Context,
        text: &mut String,
        events: Vec<egui::Event>,
    ) -> (Vec<String>, Vec<ViewportCommand>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 400.0),
            )),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            let o = egui::TextEdit::multiline(text).id(id()).show(ui);
            attach(ui, &o, text, false, true, None, false);
        });
        out.textures_delta.clear();
        let copied = out
            .platform_output
            .commands
            .iter()
            .filter_map(|c| match c {
                egui::OutputCommand::CopyText(t) => Some(t.clone()),
                _ => None,
            })
            .collect();
        let cmds = out
            .viewport_output
            .into_values()
            .flat_map(|v| v.commands)
            .collect();
        (copied, cmds)
    }

    fn id() -> Id {
        Id::unique("field")
    }

    fn select(ctx: &egui::Context, a: usize, b: usize) {
        let mut st = TextEditState::load(ctx, id()).unwrap_or_default();
        st.cursor
            .set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(b))));
        st.store(ctx, id());
    }

    fn key(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }
    }

    /// R-M2: Cut takes the selection out and onto the clipboard, as one undo
    /// step; Paste asks the platform and lands in the field.
    #[test]
    fn cut_and_paste_work_on_the_field() {
        let ctx = egui::Context::default();
        let mut text = "alpha beta gamma".to_owned();
        frame(&ctx, &mut text, vec![]);
        select(&ctx, 6, 11);
        run(&ctx, id(), &mut text, Item::Cut, None);
        assert_eq!(text, "alpha gamma");
        frame(&ctx, &mut text, vec![]);
        assert!(step(&ctx, id(), &mut text, false), "Cut undoes");
        assert_eq!(text, "alpha beta gamma");
        step(&ctx, id(), &mut text, true);
        assert_eq!(text, "alpha gamma");

        run(&ctx, id(), &mut text, Item::Paste, None);
        let (_, cmds) = frame(&ctx, &mut text, vec![]);
        assert!(cmds.contains(&ViewportCommand::RequestPaste));
        // The platform answers with the clipboard, into the focused field.
        frame(&ctx, &mut text, vec![egui::Event::Paste("beta ".into())]);
        assert_eq!(text, "alpha beta gamma");
    }

    /// R-Q30: picking a spelling suggestion is one undo step.
    #[test]
    fn a_spelling_replacement_is_one_undo_step() {
        let ctx = egui::Context::default();
        let mut text = "the cat sat on teh mat".to_owned();
        frame(&ctx, &mut text, vec![]);
        crate::spell::replace(&ctx, id(), &mut text, 15..18, "the");
        assert_eq!(text, "the cat sat on the mat");
        frame(&ctx, &mut text, vec![]);
        assert!(step(&ctx, id(), &mut text, false));
        assert_eq!(text, "the cat sat on teh mat");
        step(&ctx, id(), &mut text, true);
        assert_eq!(text, "the cat sat on the mat");
    }

    /// An undo puts the caret where the undone change was,
    /// not where it sat when the older point was recorded; a redo puts it
    /// after the redone change.
    #[test]
    fn undo_and_redo_put_the_caret_at_the_change() {
        let ctx = egui::Context::default();
        let mut text = "one\ntwoQQ\nthree".to_owned();
        frame(&ctx, &mut text, vec![]);
        let mut st = TextEditState::load(&ctx, id()).unwrap_or_default();
        let mut u = st.undoer();
        // The older point remembers a caret at the very start.
        u.add_undo(&(CCursorRange::one(CCursor::new(0)), "one\ntwo\nthree".into()));
        u.add_undo(&(CCursorRange::one(CCursor::new(9)), text.clone()));
        st.set_undoer(u);
        st.store(&ctx, id());
        select(&ctx, 9, 9);
        assert!(step(&ctx, id(), &mut text, false));
        assert_eq!(text, "one\ntwo\nthree");
        let caret = |ctx: &egui::Context| {
            TextEditState::load(ctx, id())
                .and_then(|s| s.cursor.char_range())
                .map(|r| (r.primary.index.0, r.secondary.index.0))
        };
        assert_eq!(caret(&ctx), Some((7, 7)), "undo left the caret elsewhere");
        assert!(step(&ctx, id(), &mut text, true));
        assert_eq!(text, "one\ntwoQQ\nthree");
        assert_eq!(caret(&ctx), Some((9, 9)), "redo left the caret elsewhere");
    }

    /// R-M2: Cut's copy really goes to the clipboard.
    #[test]
    fn cut_fills_the_clipboard() {
        let ctx = egui::Context::default();
        let mut text = "one two".to_owned();
        frame(&ctx, &mut text, vec![]);
        select(&ctx, 0, 3);
        let mut copied = Vec::new();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            run(ui.ctx(), id(), &mut text, Item::Cut, None);
        });
        out.textures_delta.clear();
        for c in out.platform_output.commands {
            if let egui::OutputCommand::CopyText(t) = c {
                copied.push(t);
            }
        }
        assert_eq!(copied, ["one"]);
        assert_eq!(text, " two");
    }

    /// R-M2: greyed entries and the read-only menu.
    #[test]
    fn entries_grey_what_cannot_run() {
        let e = entries(false, false, false, (false, false), false);
        assert!(e.shown.iter().all(|(i, on)| *on == (*i == Item::SelectAll)));
        let e = entries(false, true, true, (true, false), true);
        let on = |x| e.shown.iter().find(|(i, _)| *i == x).unwrap().1;
        assert!(on(Item::Cut) && on(Item::Copy) && on(Item::Paste) && on(Item::Undo));
        assert!(!on(Item::Redo));
        assert!(on(Item::OpenLink) && on(Item::CopyLink));
        let ro: Vec<Item> = entries(true, true, true, (true, true), false)
            .shown
            .into_iter()
            .map(|(i, _)| i)
            .collect();
        assert_eq!(ro, [Item::Copy, Item::SelectAll]);
    }

    /// R-K1g (1)(c): over a link in an editable document the menu adds Edit
    /// link and Remove link; read-only keeps Open and Copy address only.
    #[test]
    fn a_link_offers_edit_and_remove_where_editable() {
        let items = |ro| -> Vec<Item> {
            entries(ro, false, false, (false, false), true)
                .shown
                .into_iter()
                .map(|(i, _)| i)
                .collect()
        };
        assert!(items(false).ends_with(&[
            Item::OpenLink,
            Item::CopyLink,
            Item::EditLink,
            Item::RemoveLink
        ]));
        assert!(!items(true).contains(&Item::EditLink));
        let ctx = egui::Context::default();
        let mut text = "see [docs](https://x.y) now".to_owned();
        let at = text.find("docs").unwrap() + 1;
        remove_link(&ctx, id(), &mut text, at);
        assert_eq!(text, "see docs now");
    }

    /// R-M3: a step through the history leaves focus where it was.
    #[test]
    fn a_step_keeps_focus_and_follows_ctrl_z() {
        let ctx = egui::Context::default();
        let mut text = String::new();
        frame(&ctx, &mut text, vec![]);
        ctx.memory_mut(|m| m.request_focus(id()));
        frame(&ctx, &mut text, vec![egui::Event::Text("hello".into())]);
        assert_eq!(text, "hello");
        ctx.memory_mut(|m| m.surrender_focus(id()));
        frame(&ctx, &mut text, vec![]);
        assert_eq!(history(&ctx, id(), &text), (true, false));
        assert!(step(&ctx, id(), &mut text, false));
        assert_eq!(text, "");
        assert_eq!(ctx.memory(|m| m.focused()), None, "undo took focus");
        assert_eq!(history(&ctx, id(), &text), (false, true));
        // The same history Ctrl+Y walks.
        ctx.memory_mut(|m| m.request_focus(id()));
        frame(&ctx, &mut text, vec![key(egui::Key::Y)]);
        assert_eq!(text, "hello");
    }

    /// R-M2: a right-click inside the selection opens the menu and keeps it;
    /// over a link the menu knows the address.
    #[test]
    fn a_right_click_opens_the_menu_and_keeps_the_selection() {
        let ctx = egui::Context::default();
        let mut text = "see [docs](https://example.com) now".to_owned();
        frame(&ctx, &mut text, vec![]);
        ctx.memory_mut(|m| m.request_focus(id()));
        select(&ctx, 4, 31);
        frame(&ctx, &mut text, vec![]);
        // Over "docs": about 8 characters in on the first row.
        let p = egui::pos2(60.0, 14.0);
        let btn = |pressed| egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&ctx, &mut text, vec![egui::Event::PointerMoved(p)]);
        frame(&ctx, &mut text, vec![btn(true)]);
        frame(&ctx, &mut text, vec![btn(false)]);
        frame(&ctx, &mut text, vec![]);
        assert!(egui::Popup::is_any_open(&ctx), "no menu");
        let st = TextEditState::load(&ctx, id()).unwrap();
        let r = st.cursor.char_range().unwrap();
        assert_eq!(r.sorted_cursors().map(|c| c.index.0), [4, 31]);
        let link: Option<String> = ctx.data(|d| d.get_temp(id().with("menu-link"))).flatten();
        assert_eq!(link.as_deref(), Some("https://example.com"));
    }

    /// R-M2, R-Q15: a right-click outside the selection puts the caret where
    /// it pressed, and the open menu keeps that caret, not the old selection.
    #[test]
    fn a_right_click_outside_the_selection_moves_the_caret() {
        let ctx = egui::Context::default();
        let mut text = "see [docs](https://example.com) now".to_owned();
        frame(&ctx, &mut text, vec![]);
        ctx.memory_mut(|m| m.request_focus(id()));
        select(&ctx, 0, 3);
        frame(&ctx, &mut text, vec![]);
        let p = egui::pos2(60.0, 14.0);
        let btn = |pressed| egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&ctx, &mut text, vec![egui::Event::PointerMoved(p)]);
        frame(&ctx, &mut text, vec![btn(true)]);
        frame(&ctx, &mut text, vec![btn(false)]);
        for _ in 0..2 {
            frame(&ctx, &mut text, vec![]);
        }
        assert!(egui::Popup::is_any_open(&ctx), "no menu");
        let r = TextEditState::load(&ctx, id())
            .and_then(|s| s.cursor.char_range())
            .unwrap();
        assert!(r.is_empty(), "the old selection came back: {r:?}");
        assert!(
            r.primary.index.0 > 3,
            "the caret is not where it pressed: {r:?}"
        );
    }

    /// R-K1g (1)(c): the Menu key and Shift+F10 open the menu at the caret,
    /// the keyboard route to everything it offers.
    #[test]
    fn menu_key_and_shift_f10_open_the_menu_at_the_caret() {
        for (k, m) in [
            (egui::Key::Menu, egui::Modifiers::NONE),
            (egui::Key::F10, egui::Modifiers::SHIFT),
        ] {
            let ctx = egui::Context::default();
            let mut text = "one\ntwo three\n".to_owned();
            frame(&ctx, &mut text, vec![]);
            ctx.memory_mut(|mem| mem.request_focus(id()));
            select(&ctx, 8, 8);
            frame(&ctx, &mut text, vec![]);
            let press = egui::Event::Key {
                key: k,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: m,
            };
            frame(&ctx, &mut text, vec![press]);
            frame(&ctx, &mut text, vec![]);
            assert!(egui::Popup::is_any_open(&ctx), "{k:?} opened no menu");
            let at = ctx
                .memory(|mem| mem.area_rect(id().with("popup")))
                .unwrap_or_else(|| panic!("{k:?}: no menu rect"))
                .min;
            // The caret is on the second row, four characters in.
            assert!(at.y > 14.0 && at.y < 60.0 && at.x > 20.0, "{k:?} at {at:?}");
        }
    }

    /// Review 03 S12: the menu opened by keyboard over a link offers it, as a
    /// right-click there does.
    #[test]
    fn a_keyboard_menu_over_a_link_offers_it() {
        let ctx = egui::Context::default();
        let mut text = "see [x](https://a.example) end\n".to_owned();
        frame(&ctx, &mut text, vec![]);
        ctx.memory_mut(|mem| mem.request_focus(id()));
        select(&ctx, 5, 5);
        frame(&ctx, &mut text, vec![]);
        let press = egui::Event::Key {
            key: egui::Key::F10,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::SHIFT,
        };
        frame(&ctx, &mut text, vec![press]);
        frame(&ctx, &mut text, vec![]);
        let link: Option<String> = ctx.data(|d| d.get_temp(id().with("menu-link"))).flatten();
        assert_eq!(link.as_deref(), Some("https://a.example"));
    }

    /// One frame of a lone document editor (Format rows on), 600 by 600;
    /// a pick lands in `picked`.
    fn doc_frame(
        ctx: &egui::Context,
        text: &mut String,
        events: Vec<egui::Event>,
        picked: &mut Option<crate::markdown::format::Command>,
    ) -> Vec<egui::epaint::ClippedShape> {
        let keys = crate::config::shortcuts::Shortcuts::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 600.0),
            )),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            let o = egui::TextEdit::multiline(text).id(id()).show(ui);
            if let Some(c) = attach(ui, &o, text, false, true, Some(&keys), false) {
                *picked = Some(c);
            }
        });
        out.textures_delta.clear();
        out.shapes
    }

    fn press(k: egui::Key) -> egui::Event {
        egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// The words drawn in `shapes`, with their centres.
    fn words(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, egui::Pos2)> {
        shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some((
                    t.galley.text().to_owned(),
                    t.visual_bounding_rect().center(),
                )),
                _ => None,
            })
            .collect()
    }

    /// A document editor over "one two" with "one" selected and the menu
    /// opened by the Menu key.
    fn open_doc_menu(ctx: &egui::Context, text: &mut String) {
        let mut p = None;
        doc_frame(ctx, text, vec![], &mut p);
        ctx.memory_mut(|m| m.request_focus(id()));
        select(ctx, 0, 3);
        doc_frame(ctx, text, vec![], &mut p);
        doc_frame(ctx, text, vec![press(egui::Key::Menu)], &mut p);
        for _ in 0..2 {
            doc_frame(ctx, text, vec![], &mut p);
        }
    }

    /// R-Q15: the top level is the short list, in its fixed order; the rest
    /// of the Format commands wait in the Format submenu.
    #[test]
    fn the_top_level_rows_are_the_short_list_in_order() {
        let ctx = egui::Context::default();
        let mut text = "one two\n".to_owned();
        open_doc_menu(&ctx, &mut text);
        let shapes = doc_frame(&ctx, &mut text, vec![], &mut None);
        let menu = ctx
            .memory(|m| m.area_rect(id().with("popup")))
            .expect("no menu");
        let mut rows: Vec<(String, egui::Pos2)> = words(&shapes)
            .into_iter()
            .filter(|(_, p)| menu.contains(*p) && p.x < menu.center().x)
            .collect();
        rows.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
        let rows: Vec<String> = rows.into_iter().map(|(w, _)| w).collect();
        assert_eq!(
            rows,
            [
                "Undo",
                "Redo",
                "Cut",
                "Copy",
                "Paste",
                "Select all",
                "Bold",
                "Italic",
                "Link",
                "Format"
            ]
        );
    }

    /// Drive F9 (menus.md, Submenus): the row whose submenu is open keeps its
    /// highlight while the focus is in the submenu.
    #[test]
    fn an_open_submenus_row_stays_highlighted() {
        let ctx = egui::Context::default();
        let mut text = "one two\n".to_owned();
        open_doc_menu(&ctx, &mut text);
        let mut p = None;
        let mut shapes = Vec::new();
        for k in [egui::Key::ArrowUp, egui::Key::ArrowRight] {
            doc_frame(&ctx, &mut text, vec![press(k)], &mut p);
            for _ in 0..3 {
                shapes = doc_frame(&ctx, &mut text, vec![], &mut p);
            }
        }
        assert!(
            words(&shapes).iter().any(|(w, _)| w == "Heading 1"),
            "no submenu"
        );
        let (_, at) = words(&shapes)
            .into_iter()
            .find(|(w, _)| w == "Format")
            .expect("no Format row");
        let lit = shapes.iter().any(|s| match &s.shape {
            egui::Shape::Rect(r) => {
                r.fill != egui::Color32::TRANSPARENT
                    && r.rect.contains(at)
                    && r.rect.height() < 30.0
            }
            _ => false,
        });
        assert!(lit, "the Format row lost its highlight");
    }

    /// R-Q15: Menu key, then Up to the Format row (the last), Right opens the
    /// submenu and Left closes it back to its row; Escape does the same, and
    /// Enter on a submenu row runs it on the kept selection.
    #[test]
    fn right_opens_the_format_submenu_and_left_closes_it() {
        use crate::markdown::format::{Command, Inline};
        let ctx = egui::Context::default();
        let mut text = "one two\n".to_owned();
        open_doc_menu(&ctx, &mut text);
        let mut picked = None;
        let mut go = |text: &mut String, k: egui::Key| {
            let mut shapes = doc_frame(&ctx, text, vec![press(k)], &mut picked);
            for _ in 0..3 {
                shapes = doc_frame(&ctx, text, vec![], &mut picked);
            }
            words(&shapes).into_iter().any(|(w, _)| w == "Heading 1")
        };
        assert!(
            !go(&mut text, egui::Key::ArrowUp),
            "a submenu opened by itself"
        );
        assert!(
            go(&mut text, egui::Key::ArrowRight),
            "Right opened no submenu"
        );
        assert!(!go(&mut text, egui::Key::ArrowLeft), "Left left it open");
        assert!(egui::Popup::is_any_open(&ctx), "Left closed the whole menu");
        assert!(
            go(&mut text, egui::Key::ArrowRight),
            "Right did not reopen it"
        );
        assert!(!go(&mut text, egui::Key::Escape), "Escape left it open");
        assert!(
            egui::Popup::is_any_open(&ctx),
            "Escape closed the whole menu"
        );
        assert!(go(&mut text, egui::Key::ArrowRight));
        // Inline code, then Strikethrough.
        go(&mut text, egui::Key::ArrowDown);
        go(&mut text, egui::Key::Enter);
        drop(go);
        assert_eq!(picked, Some(Command::Inline(Inline::Strike)));
        let r = TextEditState::load(&ctx, id())
            .and_then(|s| s.cursor.char_range())
            .unwrap();
        assert_eq!(
            r.sorted_cursors().map(|c| c.index.0),
            [0, 3],
            "the selection went"
        );
    }

    /// Gate review of R-Q15: a menu opens below and after the press, above
    /// it when there is no room below, and as low as fits when neither
    /// fits; a submenu sits after its row, else before it, raised to fit.
    #[test]
    fn menus_are_placed_inside_the_page() {
        use egui::{pos2, vec2};
        let page = egui::Rect::from_min_max(pos2(8.0, 8.0), pos2(592.0, 392.0));
        let size = vec2(240.0, 200.0);
        assert_eq!(place(pos2(100.0, 50.0), size, page), pos2(100.0, 50.0));
        assert_eq!(place(pos2(500.0, 300.0), size, page), pos2(352.0, 100.0));
        assert_eq!(place(pos2(100.0, 250.0), size, page), pos2(100.0, 50.0));
        let tall = vec2(240.0, 300.0);
        assert_eq!(place(pos2(100.0, 150.0), tall, page), pos2(100.0, 92.0));
        let taller = vec2(240.0, 500.0);
        assert_eq!(place(pos2(100.0, 150.0), taller, page), pos2(100.0, 8.0));
        let row = egui::Rect::from_min_max(pos2(100.0, 350.0), pos2(340.0, 374.0));
        assert_eq!(place_beside(row, size, page), pos2(342.0, 180.0));
        let row = row.translate(vec2(200.0, 0.0));
        assert_eq!(place_beside(row, size, page), pos2(58.0, 180.0));
    }

    /// Gate on R-Q15: a submenu overlaps its parent's edge by 4 pt rather
    /// than meeting it in a seam; one that must rise ends level with its
    /// row; with no room either side it lies over the parent clear of the
    /// row; a page narrower than a menu narrows the menu.
    #[test]
    fn submenus_overlap_their_parent_and_rise_from_their_row() {
        use egui::{pos2, vec2};
        let page = egui::Rect::from_min_max(pos2(8.0, 8.0), pos2(592.0, 392.0));
        let size = vec2(240.0, 200.0);
        let row = egui::Rect::from_min_max(pos2(100.0, 100.0), pos2(340.0, 124.0));
        // The parent's frame ends 6 pt past its rows.
        assert_eq!(place_beside(row, size, page), pos2(342.0, 94.0));
        let low = row.translate(vec2(0.0, 250.0));
        let at = place_beside(low, size, page);
        assert_eq!(at.y + size.y - 6.0, low.bottom(), "{at:?}");
        let narrow = egui::Rect::from_min_max(pos2(8.0, 8.0), pos2(300.0, 392.0));
        let row = egui::Rect::from_min_max(pos2(15.0, 100.0), pos2(293.0, 124.0));
        let wide = vec2(278.0, 200.0);
        let at = place_beside(row, wide, narrow);
        assert!(
            narrow.contains_rect(egui::Rect::from_min_size(at, wide)),
            "{at:?}"
        );
        assert!(at.y >= row.bottom(), "the submenu covers its row: {at:?}");
        assert_eq!(menu_width(narrow), crate::views::format::MENU_WIDTH);
        let tiny = egui::Rect::from_min_max(pos2(8.0, 8.0), pos2(208.0, 392.0));
        assert_eq!(menu_width(tiny), 200.0 - 14.0);
    }

    /// Gate on R-Q15: a menu opened by the Menu key low in the page is
    /// placed from its real size on its first frame, never drawn once at
    /// the caret and moved.
    #[test]
    fn a_keyboard_menu_is_placed_on_its_first_frame() {
        let ctx = egui::Context::default();
        let mut text = "line\n".repeat(22);
        frame(&ctx, &mut text, vec![]);
        ctx.memory_mut(|mem| mem.request_focus(id()));
        let end = text.chars().count();
        select(&ctx, end, end);
        frame(&ctx, &mut text, vec![]);
        let press = egui::Event::Key {
            key: egui::Key::Menu,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&ctx, &mut text, vec![press]);
        let menu = ctx
            .memory(|mem| mem.area_rect(id().with("popup")))
            .expect("no menu");
        assert!(menu.bottom() <= 392.0 && menu.height() > 50.0, "{menu:?}");
    }

    /// R-Q15: the menu holds the keys while open; Escape closes it and gives
    /// the editor back its focus and the selection it had.
    #[test]
    fn escape_gives_the_editor_back_its_selection() {
        let ctx = egui::Context::default();
        let mut text = "one two\n".to_owned();
        open_doc_menu(&ctx, &mut text);
        assert!(
            !ctx.memory(|m| m.has_focus(id())),
            "the editor kept the keys"
        );
        let mut p = None;
        doc_frame(&ctx, &mut text, vec![press(egui::Key::Escape)], &mut p);
        for _ in 0..2 {
            doc_frame(&ctx, &mut text, vec![], &mut p);
        }
        assert!(!egui::Popup::is_any_open(&ctx), "Escape left the menu");
        assert!(ctx.memory(|m| m.has_focus(id())), "the editor has no focus");
        let r = TextEditState::load(&ctx, id())
            .and_then(|s| s.cursor.char_range())
            .unwrap();
        assert_eq!(r.sorted_cursors().map(|c| c.index.0), [0, 3]);
    }

    /// R-K1g (1)(c), R-Q15: in a document the menu offers the Format
    /// commands with their chords; Bold sits at the top level, the rest in
    /// the Format submenu, and a pick there hands it back to run.
    #[test]
    fn the_menu_has_a_format_section_that_returns_the_pick() {
        use crate::markdown::format::{Block, Command};
        let ctx = egui::Context::default();
        let mut text = "one two\n".to_owned();
        open_doc_menu(&ctx, &mut text);
        let mut picked = None;
        let shapes = doc_frame(&ctx, &mut text, vec![], &mut picked);
        let words0 = words(&shapes);
        let at = |ws: &[(String, egui::Pos2)], w: &str| {
            ws.iter()
                .find(|(t, _)| t == w)
                .map(|(_, p)| *p)
                .unwrap_or_else(|| panic!("no {w} in {ws:?}"))
        };
        at(&words0, "Ctrl+B");
        assert!(
            !words0.iter().any(|(w, _)| w == "Ctrl+Shift+2"),
            "Heading 2 is at the top level"
        );
        let format = at(&words0, "Format");
        let mut shapes = doc_frame(
            &ctx,
            &mut text,
            vec![egui::Event::PointerMoved(format)],
            &mut picked,
        );
        for _ in 0..3 {
            shapes = doc_frame(&ctx, &mut text, vec![], &mut picked);
        }
        let ws = words(&shapes);
        at(&ws, "Ctrl+Shift+2");
        let h2 = at(&ws, "Heading 2");
        let click = |pressed| egui::Event::PointerButton {
            pos: h2,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        doc_frame(
            &ctx,
            &mut text,
            vec![egui::Event::PointerMoved(h2)],
            &mut picked,
        );
        doc_frame(&ctx, &mut text, vec![click(true)], &mut picked);
        doc_frame(&ctx, &mut text, vec![click(false)], &mut picked);
        assert_eq!(picked, Some(Command::Block(Block::Heading(2))));
    }
}
