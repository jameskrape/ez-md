//! Formatting commands on the active editor (R-K1f, R-K1g): the chords, the
//! Format popover, the bubble and the context menu all end here.

use crate::doc::{Document, Mode};
use crate::markdown::format::{self, Command, Inline};
use crate::settings::ReadMarkers;
use eframe::egui::{self, Id};

/// A format waiting for the next typed run, when Ctrl+B and the like were
/// pressed with no selection in word-processor Read (R-K1g (3)(c), (d)).
#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    pub doc: u64,
    /// The caret it was set at, in chars; a caret elsewhere drops it.
    pub at: usize,
    pub kind: Inline,
    /// A space typed at a run's inner end went outside it: the closing
    /// marker at these bytes moves after the next visible character.
    pub close: Option<std::ops::Range<usize>>,
}

pub fn pending_id() -> Id {
    Id::unique("format-pending")
}

pub fn pending(ctx: &egui::Context) -> Option<Pending> {
    ctx.data(|d| d.get_temp::<Option<Pending>>(pending_id()))
        .flatten()
}

pub fn set_pending(ctx: &egui::Context, p: Option<Pending>) {
    ctx.data_mut(|d| d.insert_temp(pending_id(), p));
}

/// Whether the markers of `doc` are hidden (word-processor Read).
pub fn hides_markers(doc: &Document, read_markers: ReadMarkers) -> bool {
    super::shown_mode(doc) == Mode::Read && read_markers == ReadMarkers::Never
}

fn byte(text: &str, ch: usize) -> usize {
    text.char_indices().nth(ch).map_or(text.len(), |(b, _)| b)
}

/// Puts what [`run`] said where it belongs: a confirmation in the bar's
/// slot, a refusal as a failure that stays until dismissed and is drawn out
/// of the accent (R-O1 rules 7 and 11, drive test E14).
pub fn say(ctx: &egui::Context, toast: &mut crate::toast::Toast, said: Said) {
    match said {
        Ok(Some(words)) => crate::corner::flash(ctx, words),
        Ok(None) => {}
        Err(why) => toast.error(ctx, why),
    }
}

/// Words for the bar (R-F15's slot) such as "Bold on", or why nothing was
/// written.
pub type Said = Result<Option<String>, String>;

/// Runs `cmd` on `doc`'s editor.
pub fn run(
    ctx: &egui::Context,
    doc: &mut Document,
    cmd: Command,
    read_markers: ReadMarkers,
) -> Said {
    // Read past its edit cap is the read-only block renderer (drive R3-1).
    let read_only_read = super::shown_mode(doc) == Mode::Read && !super::read::editable(doc);
    if read_only_read {
        return Ok(Some("Read only. Ctrl+Shift+E to edit".into()));
    }
    if doc.read_only {
        return Ok(None);
    }
    let id = super::editor_id(doc);
    if let Some(said) = super::read::edit::format_cell(ctx, id, cmd) {
        return said;
    }
    let st = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let range = st
        .cursor
        .char_range()
        .unwrap_or(egui::text::CCursorRange::one(egui::text::CCursor::new(0)));
    let text = doc.text.clone();
    let a = byte(&text, range.secondary.index.0);
    let b = byte(&text, range.primary.index.0);
    let hidden = hides_markers(doc, read_markers);
    ctx.memory_mut(|m| m.request_focus(id));
    // The page Read already parsed for this text: the command scans only the
    // selection's block (the 256 KB bench).
    let page = super::read::edit::page_for(ctx, doc.id, &text);
    let inline =
        matches!(cmd, Command::Link | Command::Inline(_)) && cmd != Command::Inline(Inline::Code);
    if inline && format::holds_in(&text, &page, a, b, Inline::Code) {
        // Name the command and the way out (drive E14, R-O1 rule 11).
        return Err(match cmd {
            Command::Inline(k) => format!(
                "{} doesn't apply inside inline code. Select text outside it.",
                k.name()
            ),
            _ => "A link can't go inside inline code. Select text outside it.".into(),
        });
    }
    let edit = match cmd {
        Command::Inline(kind) if a == b => {
            return Ok(empty_toggle(
                ctx,
                doc,
                id,
                kind,
                b,
                range.primary.index.0,
                hidden,
            ));
        }
        Command::Inline(kind) => match format::inline_in(&text, &page, a, b, kind) {
            Some(e) => e,
            None => return Err("Can't format that here".into()),
        },
        Command::Block(kind) => match format::block(&text, a, b, kind) {
            Some(e) => e,
            None => return Ok(None),
        },
        Command::ToggleTask => match toggle_task(&text, b) {
            Some(e) => e,
            None => return Ok(None),
        },
        Command::Link => {
            // On an image's stop Ctrl+K opens its card (R-K1g (5)).
            let image = crate::markdown::page::parse(&text)
                .drawn
                .into_iter()
                .find(|(r, d)| {
                    hidden
                        && matches!(d, crate::markdown::page::Drawn::Image { .. })
                        && r.start <= b
                        && b < r.end
                });
            match image {
                Some((r, _)) => super::read::edit::open_image_card(ctx, id, r.start),
                None => open_field(ctx, doc, a, b),
            }
            return Ok(None);
        }
    };
    super::source::commit(ctx, id, doc, edit.0, edit.1, edit.2);
    Ok(None)
}

/// Ctrl+B and the like with no selection. Where markers show, the pair is
/// written with the caret between. In word-processor Read nothing is
/// written: at a run's inner edge the caret crosses its marker (continue
/// becomes leave), elsewhere the format waits for the next typed run.
fn empty_toggle(
    ctx: &egui::Context,
    doc: &mut Document,
    id: Id,
    kind: Inline,
    at: usize,
    ch: usize,
    hidden: bool,
) -> Option<String> {
    let text = doc.text.clone();
    if !hidden {
        let m = match kind {
            Inline::Bold => "**",
            Inline::Italic => "*",
            Inline::Strike => "~~",
            Inline::Code => "`",
        };
        let mut t = text;
        t.insert_str(at, &format!("{m}{m}"));
        super::source::commit(ctx, id, doc, t, at + m.len(), at + m.len());
        return None;
    }
    let runs = format::runs(&text, kind);
    let cross = runs.iter().find_map(|r| {
        if at == r.close.start {
            Some((r.close.end, false))
        } else if at == r.close.end {
            Some((r.close.start, true))
        } else if at == r.open.end {
            Some((r.open.start, false))
        } else if at == r.open.start {
            Some((r.open.end, true))
        } else {
            None
        }
    });
    let on = |b: bool| format!("{} {}", kind.name(), if b { "on" } else { "off" });
    if let Some((to, inside)) = cross {
        let mut st = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
        let c = egui::text::CCursor::new(text[..to].chars().count());
        st.cursor
            .set_char_range(Some(egui::text::CCursorRange::one(c)));
        st.store(ctx, id);
        set_pending(ctx, None);
        return Some(on(inside));
    }
    let has = runs.iter().any(|r| r.open.end <= at && at <= r.close.start);
    let p = Pending {
        doc: doc.id,
        at: ch,
        kind,
        close: None,
    };
    // A second press takes the pending format back.
    if pending(ctx).as_ref() == Some(&p) {
        set_pending(ctx, None);
        return Some(on(has));
    }
    set_pending(ctx, Some(p));
    Some(on(!has))
}

/// Ctrl+Enter: ticks or unticks the caret's task item.
fn toggle_task(text: &str, at: usize) -> Option<(String, usize, usize)> {
    let p = crate::markdown::page::parse(text);
    let r = p.containers.iter().find_map(|(range, c)| match c {
        crate::markdown::page::Container::Item {
            task: Some((done, r)),
            marker,
            ..
        } if crate::markdown::page::lines(text, marker.clone()).contains(&at)
            || range.start <= at
                && at <= range.end
                && text[marker.start..at].lines().count() <= 1 =>
        {
            Some((*done, r.clone()))
        }
        _ => None,
    })?;
    let mut t = text.to_owned();
    let mid = r.1.start + 1;
    t.replace_range(mid..mid + 1, if r.0 { " " } else { "x" });
    Some((t, at, at))
}

/// Typing with a pending format, in word-processor Read: the typed run is
/// written wrapped (or split out of the run around it), and a space at a
/// run's inner end goes outside until the next visible character pulls it
/// back in, so no keystroke ever shows a marker. Takes the typed text out of
/// the input when it handles it.
pub fn type_pending(ui: &mut egui::Ui, doc: &mut Document, id: Id) {
    let ctx = ui.ctx().clone();
    let Some(range) =
        egui::text_edit::TextEditState::load(&ctx, id).and_then(|s| s.cursor.char_range())
    else {
        return;
    };
    let typed: String = ui.input(|i| {
        i.events
            .iter()
            .filter_map(|e| match e {
                egui::Event::Text(t) => Some(t.as_str()),
                _ => None,
            })
            .collect()
    });
    let p = pending(&ctx).filter(|p| p.doc == doc.id);
    if let Some(p) = &p
        && p.at != range.primary.index.0
    {
        set_pending(&ctx, None);
    }
    if typed.is_empty() || !range.is_empty() {
        return;
    }
    let p = p.filter(|p| p.at == range.primary.index.0);
    let text = doc.text.clone();
    let at = byte(&text, range.primary.index.0);
    let space = typed.trim().is_empty();
    let edit = match p {
        // The space went outside the run: bring it, and this, back in.
        Some(Pending {
            kind,
            close: Some(close),
            ..
        }) if !space => {
            let m = text[close.clone()].to_owned();
            let mut t = text.clone();
            t.insert_str(at, &format!("{typed}{m}"));
            t.replace_range(close.clone(), "");
            let caret = at + typed.len() - m.len();
            let _ = kind;
            Some((t, caret))
        }
        Some(Pending {
            kind, close: None, ..
        }) if !space => {
            let m = match kind {
                Inline::Bold => "**",
                Inline::Italic => "*",
                Inline::Strike => "~~",
                Inline::Code => "`",
            };
            let mut t = text.clone();
            t.insert_str(at, &format!("{m}{typed}{m}"));
            let mut plain = text.clone();
            plain.insert_str(at, &typed);
            // The law: if the wrap would show a marker, type plainly.
            (format::visible(&t) == format::visible(&plain))
                .then_some((t, at + m.len() + typed.len()))
        }
        _ if space => {
            // A space at the inner end of a run goes outside it.
            [Inline::Bold, Inline::Italic, Inline::Strike]
                .into_iter()
                .find_map(|k| {
                    let r = format::runs(&text, k)
                        .into_iter()
                        .find(|r| r.close.start == at)?;
                    Some((k, r))
                })
                .map(|(k, r)| {
                    let mut t = text.clone();
                    t.insert_str(r.close.end, &typed);
                    let caret = r.close.end + typed.len();
                    set_pending(
                        &ctx,
                        Some(Pending {
                            doc: doc.id,
                            at: t[..caret].chars().count(),
                            kind: k,
                            close: Some(r.close.clone()),
                        }),
                    );
                    (t, caret)
                })
        }
        _ => None,
    };
    let Some((t, caret)) = edit else { return };
    ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_))));
    let keep = pending(&ctx).filter(|p| p.close.is_some() && space);
    super::source::commit(&ctx, id, doc, t, caret, caret);
    set_pending(&ctx, keep);
}

/// One command in the Format popover, the bubble's Text menu or the context
/// menu: its words, its chord and whether it holds at the caret or across
/// the whole selection.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub cmd: Command,
    pub label: String,
    pub chord: String,
    pub on: bool,
    /// False for the other inline commands inside inline code (R-K1g (4)).
    pub enabled: bool,
}

/// Whether `cmd` is dimmed for the selection `a..b`: inside inline code only
/// Inline code itself and the block commands act (R-K1g (4)).
pub fn dimmed(text: &str, a: usize, b: usize, cmd: Command) -> bool {
    let inline =
        matches!(cmd, Command::Link) || matches!(cmd, Command::Inline(k) if k != Inline::Code);
    inline && crate::markdown::format::holds(text, a, b, Inline::Code)
}

/// The Format commands in their groups (R-K1g (1)(a)) for `text` with the
/// selection `a..b` in bytes.
pub fn entries(
    text: &str,
    a: usize,
    b: usize,
    keys: &crate::config::shortcuts::Shortcuts,
) -> Vec<Vec<Entry>> {
    use crate::markdown::format::{Block, block_at, holds};
    let (block, quoted) = block_at(text, a, b);
    let entry = |cmd: Command, label: &str, on: bool| Entry {
        cmd,
        label: label.to_owned(),
        chord: keys.label(crate::app::Action::Format(cmd)),
        on,
        enabled: !dimmed(text, a, b, cmd),
    };
    let inline = |k: Inline, label: &str| entry(Command::Inline(k), label, holds(text, a, b, k));
    let blk = |k: Block, label: &str| entry(Command::Block(k), label, block == Some(k));
    let mut heads = vec![blk(Block::Normal, "Normal text")];
    for n in 1..=3 {
        heads.push(blk(Block::Heading(n), &format!("Heading {n}")));
    }
    if let Some(Block::Heading(n @ 4..)) = block {
        heads.push(blk(Block::Heading(n), &format!("Heading {n}")));
    }
    vec![
        vec![
            inline(Inline::Bold, "Bold"),
            inline(Inline::Italic, "Italic"),
            inline(Inline::Code, "Inline code"),
            inline(Inline::Strike, "Strikethrough"),
            entry(Command::Link, "Link", false),
        ],
        heads,
        vec![
            blk(Block::Bullet, "Bullet list"),
            blk(Block::Numbered, "Numbered list"),
            blk(Block::Task, "Task list"),
        ],
        vec![
            entry(Command::Block(Block::Quote), "Quote", quoted),
            blk(Block::Code, "Code block"),
        ],
    ]
}

/// The selection of `doc`'s editor in bytes (anchor, caret); the caret is
/// kept while the editor is unfocused, so a menu acts where the person was.
pub fn selection(ctx: &egui::Context, doc: &Document) -> (usize, usize) {
    let r = egui::text_edit::TextEditState::load(ctx, super::editor_id(doc))
        .and_then(|s| s.cursor.char_range())
        .unwrap_or_default();
    (
        byte(&doc.text, r.secondary.index.0),
        byte(&doc.text, r.primary.index.0),
    )
}

/// The Format commands as menu rows in their groups, no taller than `room`;
/// returns the one picked.
pub fn menu(
    ui: &mut egui::Ui,
    doc: &Document,
    keys: &crate::config::shortcuts::Shortcuts,
    room: f32,
) -> Option<Command> {
    let (a, b) = selection(ui.ctx(), doc);
    ui.set_width(MENU_WIDTH);
    // Read past its edit cap runs no command: every row is dimmed (drive V5).
    let live = super::shown_mode(doc) != Mode::Read || super::read::editable(doc);
    fit(ui, room, |ui| {
        section(ui, &doc.text, a, b, keys, live, |_| true)
    })
}

/// The width of a menu of rows: the Format popover's and the context menu's.
pub const MENU_WIDTH: f32 = 240.0;

/// Runs `show` (a popup) with egui's default area as tall as `room`: that
/// default (400 by 600) caps a popup's first, sizing pass, so a menu stopped
/// at 400 px in any window (drive N5).
pub fn with_room<R>(ctx: &egui::Context, room: f32, show: impl FnOnce() -> R) -> R {
    let was = ctx.global_style().spacing.default_area_size;
    ctx.global_style_mut(|s| s.spacing.default_area_size.y = room.max(48.0));
    let out = show();
    ctx.global_style_mut(|s| s.spacing.default_area_size = was);
    out
}

/// A menu's rows in a scroll area no taller than `room`, so every row can be
/// reached in a short window (drive tests E8, AE-5).
pub fn fit<R>(ui: &mut egui::Ui, room: f32, rows: impl FnOnce(&mut egui::Ui) -> R) -> R {
    // The bar takes its own room when it shows, never the chords' column;
    // the settings popup's quiet bar, not one in the ink colour (a11y R3-7).
    ui.spacing_mut().scroll = crate::style::panel_scroll();
    egui::ScrollArea::vertical()
        .max_height(room.max(48.0))
        .show(ui, rows)
        .inner
}

/// The Format rows for `text` with the selection `a..b` (bytes), groups
/// divided by rules; the popover and the context menu share them, the menu
/// split by `show` between its top level and its Format submenu (R-Q15).
/// Not `live`: every row is dimmed.
pub fn section(
    ui: &mut egui::Ui,
    text: &str,
    a: usize,
    b: usize,
    keys: &crate::config::shortcuts::Shortcuts,
    live: bool,
    show: impl Fn(Command) -> bool,
) -> Option<Command> {
    let mut picked = None;
    let groups = entries(text, a, b, keys)
        .into_iter()
        .map(|g| g.into_iter().filter(|e| show(e.cmd)).collect::<Vec<_>>())
        .filter(|g| !g.is_empty());
    for (i, group) in groups.enumerate() {
        if i > 0 {
            ui.separator();
        }
        for e in &group {
            if row(ui, &e.label, &e.chord, e.on, live && e.enabled).clicked() {
                picked = Some(e.cmd);
                ui.close();
            }
        }
    }
    picked
}

/// One menu row: a tick when `on`, the words, the chord on the right, in
/// the interface font with 12 px insets (R-O1 rules 2 and 5). A row that is
/// not `enabled` is drawn dimmed and takes no click.
pub fn row(ui: &mut egui::Ui, label: &str, chord: &str, on: bool, enabled: bool) -> egui::Response {
    let v = ui.visuals().clone();
    use egui::{Align2, FontId, Sense, Stroke, pos2, vec2};
    let w = ui.available_width();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 24.0), sense);
    let p = ui.painter();
    if enabled && (resp.hovered() || resp.has_focus()) {
        p.rect_filled(
            rect,
            crate::style::control(&v),
            ui.visuals().widgets.hovered.weak_bg_fill,
        );
    }
    if on {
        let c = pos2(rect.left() + 14.0, rect.center().y);
        let s = Stroke::new(1.5, v.text_cursor.stroke.color);
        p.line_segment([c + vec2(-4.0, 0.0), c + vec2(-1.0, 3.0)], s);
        p.line_segment([c + vec2(-1.0, 3.0), c + vec2(4.0, -3.5)], s);
    }
    let font = FontId::proportional(13.0);
    // A row that cannot run is dimmed as the bar dims its words (AE-20).
    let off = crate::ui_bar::dimmed(v.weak_text_color(), v.window_fill);
    p.text(
        pos2(rect.left() + 28.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font.clone(),
        if enabled { v.text_color() } else { off },
    );
    p.text(
        pos2(rect.right() - 12.0, rect.center().y),
        Align2::RIGHT_CENTER,
        chord,
        font,
        if enabled { v.weak_text_color() } else { off },
    );
    let name = if chord.is_empty() {
        label.to_owned()
    } else {
        format!("{label}, {chord}")
    };
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::MenuItemCheckBox, enabled, on, &name)
    });
    resp
}

/// The link card (R-K1g (5)): an address field after Ctrl+K, or the card a
/// still hover brings, with the address, Open, Edit and Remove.
#[derive(Clone, Debug, PartialEq)]
struct Card {
    doc: u64,
    /// The selection or link it acts on, in bytes.
    a: usize,
    b: usize,
    editing: bool,
    addr: String,
    /// The address of the link it was opened on, if any.
    url: Option<String>,
    /// Brought by hovering: goes when the pointer leaves.
    hover: bool,
    /// The field wants the focus next frame.
    focus: bool,
}

fn card_id() -> Id {
    Id::unique("link-card")
}

fn card(ctx: &egui::Context) -> Option<Card> {
    ctx.data(|d| d.get_temp::<Option<Card>>(card_id()))
        .flatten()
}

fn set_card(ctx: &egui::Context, c: Option<Card>) {
    ctx.data_mut(|d| d.insert_temp(card_id(), c));
}

/// Where the link card or address field was drawn this frame.
pub fn link_card(ctx: &egui::Context) -> Option<egui::Rect> {
    ctx.data(|d| d.get_temp::<Option<egui::Rect>>(Id::unique(("format-keep", "card"))))
        .flatten()
}

/// The address field's id.
pub fn link_field_id() -> Id {
    Id::unique("link-field")
}

#[cfg(test)]
/// The address in the open card or field.
pub fn card_address(ctx: &egui::Context) -> Option<String> {
    card(ctx).map(|c| c.addr)
}

/// Ctrl+K: the address field under the selection, or on the link at it.
pub(crate) fn open_field(ctx: &egui::Context, doc: &Document, a: usize, b: usize) {
    let link = crate::markdown::link::at(&doc.text, a.min(b)).filter(|l| a.max(b) <= l.whole.end);
    let (a, b) = link.as_ref().map_or((a, b), |l| (l.text.start, l.text.end));
    set_card(
        ctx,
        Some(Card {
            doc: doc.id,
            a,
            b,
            editing: true,
            addr: link.as_ref().map(|l| l.url.clone()).unwrap_or_default(),
            url: link.map(|l| l.url),
            hover: false,
            focus: true,
        }),
    );
}

/// The tint over the text a card acts on while its field has the focus.
pub fn pending_tint(pal: &crate::theme::Palette) -> egui::Color32 {
    pal.selection.0.gamma_multiply(0.35)
}

/// The file a local link names beside `doc`, when it is there (drive test
/// R14).
pub(crate) fn local_target(doc: &Document, url: &str) -> Option<std::path::PathBuf> {
    let p = beside(doc.path.as_deref()?.parent()?, url)?;
    p.is_file().then_some(p)
}

/// The path a link names in `dir`, without touching the disk. A leading
/// separator is refused: `//host/share` would join into a network path, and
/// probing it sends the user's credentials to that host (as images, S15).
fn beside(dir: &std::path::Path, url: &str) -> Option<std::path::PathBuf> {
    if url.contains(':') || url.starts_with(['#', '/', '\\']) {
        return None;
    }
    // shortcut: only %20 is decoded; other escapes need a real decoder.
    let name = url.split('#').next()?.replace("%20", " ");
    Some(dir.join(name))
}

fn open_request_id() -> Id {
    Id::unique("open-request")
}

/// Asks the app to open `path` in a tab next frame.
pub(crate) fn request_open(ctx: &egui::Context, path: std::path::PathBuf) {
    ctx.data_mut(|d| d.insert_temp(open_request_id(), path));
}

/// The file a link asked to open in a tab this frame, taken once (the app
/// opens it).
pub fn take_open_request(ctx: &egui::Context) -> Option<std::path::PathBuf> {
    ctx.data_mut(|d| d.remove_temp::<std::path::PathBuf>(open_request_id()))
}

fn openable(url: &str) -> bool {
    ["http://", "https://", "mailto:"]
        .iter()
        .any(|p| url.starts_with(p))
}

/// Draws the link card for the editor in `out`, starts one after a still
/// hover on a link in Read, and writes what it commits.
pub fn link_ui(
    ui: &egui::Ui,
    doc: &mut Document,
    out: &egui::text_edit::TextEditOutput,
    env: &super::Env,
) {
    use egui::{Rect, pos2, vec2};
    let ctx = ui.ctx().clone();
    let id = out.response.id;
    let drawn_before = link_card(&ctx);
    keep_focus_over(&ctx, "card", None);
    let hidden = hides_markers(doc, env.settings.read_markers);
    let now = ui.input(|i| i.time);
    // A still hover on a link in Read brings its card (about 600 ms); never
    // while a menu is open, which it would cover (drive tests AE-4, R13).
    let hover_key = Id::unique("link-hover");
    let menu = egui::Popup::is_any_open(&ctx);
    let over = out
        .response
        .hover_pos()
        .filter(|_| hidden && !doc.read_only && !menu)
        .filter(|_| !ui.input(|i| i.pointer.any_down() || i.pointer.is_moving()))
        .and_then(|p| super::char_at(&out.galley, p - out.galley_pos).map(|c| byte(&doc.text, c)))
        .and_then(|at| crate::markdown::link::at(&doc.text, at));
    let typed = ui.input(|i| {
        i.events
            .iter()
            .any(|e| matches!(e, egui::Event::Text(_) | egui::Event::Key { .. }))
    });
    match (&over, card(&ctx)) {
        (Some(l), None) if !typed && !super::read::edit::card_open(&ctx, id) => {
            let since = ctx
                .data(|d| d.get_temp::<Option<(usize, f64)>>(hover_key))
                .flatten();
            match since {
                Some((s, t)) if s == l.whole.start && now - t >= 0.6 => {
                    set_card(
                        &ctx,
                        Some(Card {
                            doc: doc.id,
                            a: l.text.start,
                            b: l.text.end,
                            editing: false,
                            addr: l.url.clone(),
                            url: Some(l.url.clone()),
                            hover: true,
                            focus: false,
                        }),
                    );
                }
                Some((s, t)) if s == l.whole.start => {
                    ctx.request_repaint_after_secs((0.6 - (now - t)) as f32);
                }
                _ => {
                    ctx.data_mut(|d| d.insert_temp(hover_key, Some((l.whole.start, now))));
                    ctx.request_repaint_after_secs(0.6);
                }
            }
        }
        (None, _) => {
            ctx.data_mut(|d| d.insert_temp::<Option<(usize, f64)>>(hover_key, None));
        }
        _ => {}
    }
    let Some(mut c) = card(&ctx).filter(|c| c.doc == doc.id) else {
        return;
    };
    // A hover card goes when the pointer leaves both the link and the card,
    // or a menu opens.
    let pointer = ui.input(|i| i.pointer.hover_pos());
    if c.hover
        && !c.editing
        && over.is_none()
        && (menu
            || !pointer.is_some_and(|p| drawn_before.is_some_and(|r| r.expand(8.0).contains(p))))
    {
        set_card(&ctx, None);
        return;
    }
    if c.b > doc.text.len() || c.a > doc.text.len() {
        set_card(&ctx, None);
        return;
    }
    // Under the text it acts on.
    let ch = |b: usize| egui::text::CCursor::new(doc.text[..b].chars().count());
    let start = out.galley.pos_from_cursor(ch(c.a.min(c.b)));
    let end = out.galley.pos_from_cursor(ch(c.a.max(c.b)));
    let at = pos2(
        out.galley_pos.x + start.left(),
        out.galley_pos.y + end.bottom() + 8.0,
    );
    // The text the link will wrap stays marked while the field has the focus
    // (the editor's own selection hides without it).
    if c.editing && c.a != c.b {
        let (a, b) = (ch(c.a.min(c.b)), ch(c.a.max(c.b)));
        mark(ui, out, a, b, pending_tint(env.pal));
    }
    let field = link_field_id();
    let mut commit: Option<String> = None;
    let mut close = false;
    let mut open_url = None;
    let shown = egui::Area::new(card_id().with("area"))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(&ctx, |ui| {
            egui::Frame::popup(ui.style())
                .inner_margin(12.0)
                .show(ui, |ui| {
                    let v = ui.visuals().clone();
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    if c.editing {
                        let r = crate::style::field(
                            ui,
                            egui::TextEdit::singleline(&mut c.addr)
                                .id(field)
                                .hint_text("Address")
                                .desired_width(280.0),
                        )
                        .response
                        .response;
                        if c.focus {
                            r.request_focus();
                            c.focus = false;
                        }
                        let (enter, escape) = ui.input(|i| {
                            (
                                i.key_pressed(egui::Key::Enter),
                                i.key_pressed(egui::Key::Escape),
                            )
                        });
                        if r.lost_focus() && enter {
                            commit = Some(c.addr.clone());
                        } else if escape || (r.lost_focus() && !c.focus) {
                            close = true;
                        }
                    } else {
                        let label = egui::RichText::new(&c.addr).color(v.weak_text_color());
                        ui.add(egui::Label::new(label).truncate());
                    }
                    // A new link has no actions yet: no empty row under its field.
                    if let Some(u) = &c.url {
                        ui.horizontal(|ui| {
                            let button = crate::style::button;
                            let local = (!openable(u)).then(|| local_target(doc, u)).flatten();
                            if (openable(u) || local.is_some())
                                && button(ui, "Open", false).clicked()
                            {
                                open_url = Some(u.clone());
                                if let Some(p) = local {
                                    request_open(&ctx, p);
                                    open_url = None;
                                    close = true;
                                }
                            }
                            if !c.editing && button(ui, "Edit", false).clicked() {
                                c.editing = true;
                                c.hover = false;
                                c.focus = true;
                            }
                            if button(ui, "Remove", false).clicked() {
                                commit = Some(String::new());
                            }
                        });
                    }
                });
        });
    let rect: Rect = shown.response.rect;
    keep_focus_over(&ctx, "card", Some(rect));
    if let Some(u) = open_url {
        ctx.open_url(egui::OpenUrl::new_tab(u));
        close = true;
    }
    if let Some(addr) = commit {
        if let Some((t, a, b)) = crate::markdown::link::set(&doc.text, c.a, c.b, &addr) {
            super::source::commit(&ctx, id, doc, t, a, b);
        }
        close = true;
    }
    if close {
        set_card(&ctx, None);
        ctx.memory_mut(|m| m.request_focus(id));
    } else {
        set_card(&ctx, Some(c));
    }
}

/// Marks the text from `a` to `b` in the editor `out` with `tint`: what a
/// card or menu acts on while the editor's own selection hides.
pub fn mark(
    ui: &egui::Ui,
    out: &egui::text_edit::TextEditOutput,
    a: egui::text::CCursor,
    b: egui::text::CCursor,
    tint: egui::Color32,
) {
    let (start, end) = (out.galley.pos_from_cursor(a), out.galley.pos_from_cursor(b));
    let o = out.galley_pos.to_vec2();
    for row in &out.galley.rows {
        let r = row.rect();
        let (top, bottom) = (r.top().max(start.top()), r.bottom().min(end.bottom()));
        if bottom - top < 1.0 {
            continue;
        }
        let first = (r.center().y - start.center().y).abs() < 1.0;
        let last = (r.center().y - end.center().y).abs() < 1.0;
        let x0 = if first { start.left() } else { r.left() };
        let x1 = if last { end.left() } else { r.right() };
        if x1 > x0 {
            let band = egui::Rect::from_x_y_ranges(x0..=x1, r.y_range()).translate(o);
            ui.painter().rect_filled(band, crate::style::MARK, tint);
        }
    }
}

/// Floating format controls that a click may land on without the editor
/// losing its selection: the bar's Format word, its popover and the bubble.
/// Each writes its rect every frame it draws (`None` when it does not).
pub fn keep_focus_over(ctx: &egui::Context, key: &'static str, rect: Option<egui::Rect>) {
    ctx.data_mut(|d| d.insert_temp(Id::unique(("format-keep", key)), rect));
}

/// Whether `p` is over one of the controls `keep_focus_over` registered.
pub fn keeps_focus(ctx: &egui::Context, p: egui::Pos2) -> bool {
    [
        "bar",
        "popover",
        "bubble",
        "bubble-menu",
        "menu",
        "submenu",
        "card",
        "history",
    ]
    .iter()
    .any(|k| kept_rect(ctx, k).is_some_and(|r| r.contains(p)))
}

/// The rect `keep_focus_over` last registered under `key`.
pub fn kept_rect(ctx: &egui::Context, key: &'static str) -> Option<egui::Rect> {
    ctx.data(|d| d.get_temp::<Option<egui::Rect>>(Id::unique(("format-keep", key))))
        .flatten()
}

/// What the bubble remembers: the selection it was raised for, and where
/// the text sat, so a scroll sends it away.
#[derive(Clone, Copy, PartialEq)]
struct Bubble {
    doc: u64,
    range: egui::text::CCursorRange,
    origin: egui::Pos2,
}

/// Set by a capture run (EZ_MD_CAPTURE_UI=bubble:a,b) to raise the bubble once.
pub fn capture_bubble_id() -> Id {
    Id::unique("capture-bubble")
}

fn bubble_id() -> Id {
    Id::unique("format-bubble")
}

/// Where the Read bubble was drawn this frame, if it was.
pub fn bubble_rect(ctx: &egui::Context) -> Option<egui::Rect> {
    ctx.data(|d| d.get_temp::<Option<egui::Rect>>(Id::unique(("format-keep", "bubble"))))
        .flatten()
}

/// Where a bubble label goes so its baseline sits 19 px below the top of its
/// 28 px button, centred across: every label shares one baseline whatever
/// its font (Impeccable, R-K1g (8)).
fn on_baseline(r: egui::Rect, g: &egui::Galley) -> egui::Pos2 {
    let base = g.rows.first().map_or(g.size().y, |row| {
        row.pos.y + row.row.glyphs.first().map_or(row.height(), |c| c.pos.y)
    });
    egui::pos2(
        r.center().x - g.size().x / 2.0,
        (r.top() + 19.0 - base).round(),
    )
}

/// The bubble's buttons: a glyph drawn in its own style, the command, and
/// the words for its tooltip.
const BUBBLE: [(&str, Inline, &str); 4] = [
    ("B", Inline::Bold, "Bold"),
    ("I", Inline::Italic, "Italic"),
    ("</>", Inline::Code, "Inline code"),
    ("S", Inline::Strike, "Strikethrough"),
];

/// R-K1g (1)(b): in Read, after a selection made with the pointer, a small
/// pill above it (below when there is no room) with bold, italic, inline
/// code, strikethrough, link and a Text menu. It goes on typing, a caret
/// move, a scroll, Escape or a press elsewhere, never takes the focus and is
/// not in the Tab order.
pub fn bubble(
    ui: &egui::Ui,
    doc: &mut Document,
    out: &egui::text_edit::TextEditOutput,
    env: &mut super::Env,
) {
    use crate::settings::FormatBubble;
    use egui::{FontId, Rect, Sense, pos2, vec2};
    let ctx = ui.ctx().clone();
    let drawn_before = bubble_rect(&ctx);
    keep_focus_over(&ctx, "bubble", None);
    keep_focus_over(&ctx, "bubble-menu", None);
    if env.settings.format_bubble == FormatBubble::Off || doc.read_only {
        return;
    }
    let sel = out.state.cursor.char_range();
    let r = &out.response;
    let by_pointer = r.drag_stopped()
        || r.clicked()
        || r.double_clicked()
        || r.triple_clicked()
        || ctx
            .data_mut(|d| d.remove_temp::<bool>(capture_bubble_id()))
            .unwrap_or(false);
    if let Some(range) = sel.filter(|s| by_pointer && !s.is_empty()) {
        let b = Bubble {
            doc: doc.id,
            range,
            origin: out.galley_pos,
        };
        ctx.data_mut(|d| d.insert_temp(bubble_id(), Some(b)));
    }
    let Some(b) = ctx
        .data(|d| d.get_temp::<Option<Bubble>>(bubble_id()))
        .flatten()
    else {
        return;
    };
    let pressed_elsewhere = ui.input(|i| {
        i.pointer.any_pressed()
            && !i
                .pointer
                .interact_pos()
                .is_some_and(|p| drawn_before.is_some_and(|r| r.contains(p)))
            && !by_pointer
    });
    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
    if b.doc != doc.id
        || sel != Some(b.range)
        || b.origin != out.galley_pos
        || escape
        || pressed_elsewhere
    {
        ctx.data_mut(|d| d.insert_temp::<Option<Bubble>>(bubble_id(), None));
        return;
    }
    // The selection's box on screen.
    let [s, e] = b.range.sorted_cursors();
    let top = out.galley.pos_from_cursor(s);
    let bottom = out.galley.pos_from_cursor(e);
    let left = out.galley_pos.x + top.left().min(bottom.left());
    let (top, bottom) = (
        out.galley_pos.y + top.top(),
        out.galley_pos.y + bottom.bottom(),
    );
    let btn = vec2(28.0, 28.0);
    let font = FontId::proportional(13.0);
    let words = ["Link", "Text"].map(|w| {
        ctx.fonts_mut(|f| {
            f.layout_no_wrap(w.into(), font.clone(), egui::Color32::WHITE)
                .size()
                .x
        }) + 16.0
    });
    let size = vec2(4.0 * btn.x + words[0] + words[1] + 8.0, btn.y + 8.0);
    let above = top - 8.0 - size.y;
    let y = if above >= ui.clip_rect().top() {
        above
    } else {
        bottom + 8.0
    };
    let x = left.clamp(
        ui.clip_rect().left(),
        (ui.clip_rect().right() - size.x).max(ui.clip_rect().left()),
    );
    let rect = Rect::from_min_size(pos2(x, y), size);
    keep_focus_over(&ctx, "bubble", Some(rect));
    let (a_b, c_b) = (
        byte(&doc.text, b.range.secondary.index.0),
        byte(&doc.text, b.range.primary.index.0),
    );
    let keys = &env.settings.shortcuts;
    let mut picked = None;
    // The four formats' states, kept while the text and selection hold: each
    // is a whole-document scan, too slow to repeat every frame at 256 KB.
    let marks_id = bubble_id().with("marks");
    let key = (egui::util::hash(&doc.text), a_b, c_b);
    let marks = match ctx.data(|d| d.get_temp::<((u64, usize, usize), [bool; 4])>(marks_id)) {
        Some((k, m)) if k == key => m,
        _ => {
            let m = BUBBLE.map(|(_, k, _)| crate::markdown::format::holds(&doc.text, a_b, c_b, k));
            ctx.data_mut(|d| d.insert_temp(marks_id, (key, m)));
            m
        }
    };
    let code_on = BUBBLE
        .iter()
        .zip(marks)
        .any(|((_, k, _), on)| *k == Inline::Code && on);
    let dim = |cmd: Command| {
        code_on && (cmd == Command::Link || matches!(cmd, Command::Inline(k) if k != Inline::Code))
    };
    egui::Area::new(bubble_id().with("area"))
        .order(egui::Order::Foreground)
        .fixed_pos(rect.min)
        .show(&ctx, |ui| {
            let v = ui.visuals().clone();
            egui::Frame::popup(ui.style())
                .inner_margin(4.0)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    let cr = crate::style::control(&v);
                    ui.horizontal(|ui| {
                        let button = |ui: &mut egui::Ui,
                                      w: f32,
                                      text: egui::text::LayoutJob,
                                      on: bool,
                                      tip: String| {
                            let (r, resp) = ui.allocate_exact_size(vec2(w, btn.y), Sense::CLICK);
                            if on {
                                ui.painter().rect_filled(r, cr, v.selection.bg_fill);
                            }
                            if resp.hovered() {
                                ui.painter()
                                    .rect_filled(r, cr, v.widgets.hovered.weak_bg_fill);
                            }
                            let g = ui.painter().layout_job(text);
                            let at = on_baseline(r, &g);
                            ui.painter().galley(at, g, v.text_color());
                            let label = tip.clone();
                            resp.widget_info(|| {
                                egui::WidgetInfo::selected(egui::Role::Button, true, on, &label)
                            });
                            resp.on_hover_text(tip).clicked()
                        };
                        let ink = |cmd| match dim(cmd) {
                            true => v.weak_text_color(),
                            false => v.text_color(),
                        };
                        for ((glyph, kind, name), on) in BUBBLE.into_iter().zip(marks) {
                            let cmd = Command::Inline(kind);
                            let mut f = egui::TextFormat {
                                font_id: font.clone(),
                                color: ink(cmd),
                                ..Default::default()
                            };
                            match kind {
                                Inline::Bold => f.font_id = crate::fonts::body_bold(14.0),
                                Inline::Italic => f.font_id = crate::fonts::body_italic(14.0),
                                Inline::Code => f.font_id = crate::fonts::mono(12.0),
                                Inline::Strike => {
                                    f.strikethrough = egui::Stroke::new(1.0, v.text_color())
                                }
                            }
                            let job = egui::text::LayoutJob::single_section(glyph.into(), f);
                            let tip = tip_for(name, &keys.label(crate::app::Action::Format(cmd)));
                            if button(ui, btn.x, job, on, tip) && !dim(cmd) {
                                picked = Some(cmd);
                            }
                        }
                        let plain = |w: &str| {
                            egui::text::LayoutJob::simple_singleline(
                                w.into(),
                                font.clone(),
                                v.text_color(),
                            )
                        };
                        let link = Command::Link;
                        let tip = tip_for("Link", &keys.label(crate::app::Action::Format(link)));
                        let mut word = plain("Link");
                        word.sections[0].format.color = ink(link);
                        if button(ui, words[0], word, false, tip) && !dim(link) {
                            picked = Some(link);
                        }
                        let (r, resp) = ui.allocate_exact_size(vec2(words[1], btn.y), Sense::CLICK);
                        if resp.hovered() {
                            ui.painter()
                                .rect_filled(r, cr, v.widgets.hovered.weak_bg_fill);
                        }
                        let g = ui.painter().layout_job(plain("Text"));
                        ui.painter().galley(on_baseline(r, &g), g, v.text_color());
                        resp.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                true,
                                "Text: the block type",
                            )
                        });
                        let resp = resp.on_hover_text("The block type");
                        // It floats free of the bubble's row: all four corners round.
                        let frame =
                            crate::style::panel_frame(ui.style(), crate::style::Touch::None)
                                .inner_margin(crate::style::S1);
                        let shown = egui::Popup::menu(&resp).frame(frame).show(|ui| {
                            ui.set_width(240.0);
                            let blocks: Vec<Vec<Entry>> = entries(&doc.text, a_b, c_b, keys)
                                .into_iter()
                                .skip(1)
                                .collect();
                            for (i, g) in blocks.iter().enumerate() {
                                if i > 0 {
                                    ui.separator();
                                }
                                for e in g {
                                    if row(ui, &e.label, &e.chord, e.on, e.enabled).clicked() {
                                        picked = Some(e.cmd);
                                        ui.close();
                                    }
                                }
                            }
                        });
                        keep_focus_over(ui.ctx(), "bubble-menu", shown.map(|s| s.response.rect));
                    });
                });
        });
    if let Some(cmd) = picked {
        let said = run(&ctx, doc, cmd, env.settings.read_markers);
        say(&ctx, env.toast, said);
        // The bubble stays with the new selection, as Word's does.
        let range = egui::text_edit::TextEditState::load(&ctx, out.response.id)
            .and_then(|s| s.cursor.char_range());
        let b = range.map(|range| Bubble { range, ..b });
        ctx.data_mut(|d| d.insert_temp(bubble_id(), b));
    }
}

fn tip_for(name: &str, chord: &str) -> String {
    crate::style::tip(name, chord)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A link that starts with a separator never names a file beside the
    /// document: on Windows `//host/share` joins into a network path.
    #[test]
    fn a_link_to_a_network_share_is_not_a_local_file() {
        let dir = std::path::Path::new("docs");
        assert_eq!(beside(dir, "notes.md#top"), Some(dir.join("notes.md")));
        for url in [
            "//evil.example/s/x.md",
            r"\\evil.example\s\x.md",
            "/x.md",
            r"\x.md",
        ] {
            assert_eq!(beside(dir, url), None, "{url}");
        }
    }
    use crate::config::shortcuts::Shortcuts;
    use crate::markdown::format::Block;

    fn find<'a>(g: &'a [Vec<Entry>], label: &str) -> &'a Entry {
        g.iter()
            .flatten()
            .find(|e| e.label == label)
            .unwrap_or_else(|| panic!("no {label} in {g:?}"))
    }

    /// Drive a11y R3-7, NEW-16: a menu's scroll bar is the settings popup's
    /// quiet solid bar, 6 pt in the widget colours, never egui's floating
    /// default drawn in the ink colour.
    #[test]
    fn a_menu_scrolls_with_the_settings_popup_bar() {
        let ctx = egui::Context::default();
        let mut seen = None;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            fit(ui, 100.0, |ui| seen = Some(ui.spacing().scroll));
        });
        out.textures_delta.clear();
        let s = seen.expect("no rows drawn");
        assert_eq!(s, crate::style::panel_scroll());
        assert!(
            !s.foreground_color && !s.floating && s.bar_width == 6.0,
            "{s:?}"
        );
    }

    /// Drive V5: on a Read view past its edit cap the Format rows are dimmed
    /// (as Undo and Redo dim), since no command can run there.
    #[test]
    fn the_format_rows_dim_on_a_read_only_read_view() {
        let bold_colour = |text: String| {
            let ctx = egui::Context::default();
            let mut d = Document::new_untitled(Mode::Read);
            d.text = text;
            let mut colour = None;
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                menu(ui, &d, &Shortcuts::default(), 600.0);
            });
            out.textures_delta.clear();
            for s in &out.shapes {
                if let egui::Shape::Text(t) = &s.shape
                    && t.galley.text() == "Bold"
                {
                    colour = Some(t.galley.job.sections[0].format.color);
                }
            }
            colour.expect("no Bold row")
        };
        let live = bold_colour("word\n".into());
        let big = bold_colour("word ".repeat(super::super::READ_EDIT_MAX / 5 + 10));
        assert_ne!(live, big, "the read-only rows look live");
    }

    #[test]
    fn the_popover_lists_every_command_with_its_chord_and_tick() {
        let keys = Shortcuts::default();
        let g = entries("**bold** text\n", 3, 5, &keys);
        let labels: Vec<Vec<&str>> = g
            .iter()
            .map(|g| g.iter().map(|e| e.label.as_str()).collect())
            .collect();
        assert_eq!(
            labels,
            [
                vec!["Bold", "Italic", "Inline code", "Strikethrough", "Link"],
                vec!["Normal text", "Heading 1", "Heading 2", "Heading 3"],
                vec!["Bullet list", "Numbered list", "Task list"],
                vec!["Quote", "Code block"],
            ]
        );
        assert_eq!(find(&g, "Bold").chord, "Ctrl+B");
        assert!(find(&g, "Bold").on, "the selection is bold");
        assert!(!find(&g, "Italic").on);
        assert!(find(&g, "Normal text").on);
        // A deeper heading adds its own row; the caret's block is ticked.
        let g = entries("#### Deep\n", 6, 6, &keys);
        let h4 = find(&g, "Heading 4");
        assert_eq!(h4.cmd, Command::Block(Block::Heading(4)));
        assert!(h4.on && !find(&g, "Normal text").on);
        let g = entries("- [ ] a\n", 7, 7, &keys);
        assert!(find(&g, "Task list").on && !find(&g, "Bullet list").on);
        // A rebound chord shows; an unbound one shows nothing.
        let keys = Shortcuts {
            bold: vec![],
            ..Shortcuts::default()
        };
        assert_eq!(find(&entries("a\n", 0, 0, &keys), "Bold").chord, "");
    }

    /// R-K1g (4): inside inline code the other inline commands are dimmed;
    /// Inline code itself and the block commands stay live.
    #[test]
    fn inline_commands_dim_inside_inline_code() {
        let keys = Shortcuts::default();
        let t = "a `co de` b\n";
        for (a, b) in [(4, 6), (5, 5)] {
            let g = entries(t, a, b, &keys);
            for off in ["Bold", "Italic", "Strikethrough", "Link"] {
                assert!(!find(&g, off).enabled, "{off} at {a}..{b}");
            }
            for live in ["Inline code", "Heading 1", "Quote"] {
                assert!(find(&g, live).enabled, "{live} at {a}..{b}");
            }
        }
        assert!(find(&entries(t, 0, 1, &keys), "Bold").enabled);
    }

    /// Drive E14: a refusal inside inline code names the command and says
    /// what to do instead (R-O1 rule 11).
    #[test]
    fn a_refusal_in_inline_code_names_the_command_and_the_way_out() {
        let ctx = egui::Context::default();
        let mut doc = Document::new_untitled(crate::doc::Mode::Source);
        doc.text = "a `code` b\n".into();
        let id = crate::views::editor_id(&doc);
        let mut st = egui::text_edit::TextEditState::default();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(4),
            egui::text::CCursor::new(6),
        )));
        st.store(&ctx, id);
        let said = run(
            &ctx,
            &mut doc,
            Command::Inline(Inline::Strike),
            ReadMarkers::Never,
        );
        assert_eq!(
            said,
            Err("Strikethrough doesn't apply inside inline code. Select text outside it.".into())
        );
        let said = run(&ctx, &mut doc, Command::Link, ReadMarkers::Never);
        assert_eq!(
            said,
            Err("A link can't go inside inline code. Select text outside it.".into())
        );
    }
}
