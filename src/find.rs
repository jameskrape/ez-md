//! Find (R-F28): Ctrl+F opens a small bar by the corner; next, previous, match
//! count, no replace. The matching is plain functions; the bar is thin.

use crate::style;
use crate::theme::Palette;
use crate::views::Env;
use eframe::egui::{
    self, Align, Align2, Area, Color32, Id, Key, Margin, Modifiers, Order, Rect, RichText, Sense,
    Stroke, TextEdit, pos2, text::CCursor, text_edit::TextEditOutput, text_selection::CCursorRange,
    vec2,
};
use std::hash::{Hash, Hasher};
use std::ops::Range;

/// The find bar's state while it is open.
#[derive(Default)]
pub struct Find {
    pub query: String,
    /// Match case; off by default.
    pub case: bool,
    matches: Vec<Range<usize>>,
    current: Option<usize>,
    /// Hash of what `matches` was computed from: query and document, then text.
    query_key: u64,
    text_key: u64,
    /// The view should select and scroll to the current match this frame.
    pub jump: bool,
    focus: bool,
}

fn hash(v: impl Hash) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

impl Find {
    pub fn new() -> Find {
        Find {
            focus: true,
            ..Find::default()
        }
    }

    /// Puts the cursor back in the field (Ctrl+F while already open).
    pub fn refocus(&mut self) {
        self.focus = true;
    }

    /// Recomputes the matches when the query, the document or its text changed.
    /// Only a new query or document jumps; edits to the text just keep up.
    pub fn refresh(&mut self, doc_id: u64, text: &str) {
        let (qk, tk) = (hash((doc_id, &self.query, self.case)), hash(text));
        if (qk, tk) == (self.query_key, self.text_key) {
            return;
        }
        let from = self.hit().map_or(0, |m| m.start);
        self.matches = find_all(text, &self.query, self.case);
        self.current = pick(&self.matches, from, true);
        self.jump |= qk != self.query_key;
        (self.query_key, self.text_key) = (qk, tk);
    }

    pub fn step(&mut self, forward: bool) {
        if let Some(m) = self.hit() {
            let from = if forward { m.start + 1 } else { m.start };
            self.current = pick(&self.matches, from, forward);
            self.jump = true;
        }
    }

    /// The current match's byte range.
    pub fn hit(&self) -> Option<Range<usize>> {
        self.current.and_then(|i| self.matches.get(i)).cloned()
    }

    fn count_label(&self) -> String {
        match self.current {
            _ if self.query.is_empty() => String::new(),
            Some(i) => format!("{} of {}", i + 1, self.matches.len()),
            None => "No matches".to_owned(),
        }
    }
}

#[derive(Clone, Copy)]
enum Icon {
    Up,
    Down,
    Close,
}

/// A small painted glyph button, so it never depends on what the fonts cover.
fn icon_button(ui: &mut egui::Ui, icon: Icon, tip: &str, pal: &Palette) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    let color = if resp.hovered() || resp.has_focus() {
        pal.ink.0
    } else {
        pal.tab_inactive.0
    };
    if resp.has_focus() {
        ui.painter().rect_stroke(
            rect,
            crate::style::control(ui.visuals()),
            crate::style::focus_stroke(pal),
            egui::StrokeKind::Inside,
        );
    }
    let c = rect.center();
    let s = Stroke::new(1.4, color);
    let p = ui.painter();
    match icon {
        Icon::Up => {
            p.line(
                vec![c + vec2(-4.0, 2.0), c + vec2(0.0, -2.0), c + vec2(4.0, 2.0)],
                s,
            );
        }
        Icon::Down => {
            p.line(
                vec![
                    c + vec2(-4.0, -2.0),
                    c + vec2(0.0, 2.0),
                    c + vec2(4.0, -2.0),
                ],
                s,
            );
        }
        Icon::Close => {
            p.line_segment([c + vec2(-3.5, -3.5), c + vec2(3.5, 3.5)], s);
            p.line_segment([c + vec2(-3.5, 3.5), c + vec2(3.5, -3.5)], s);
        }
    }
    resp.on_hover_text(tip)
}

/// Scroll room below the page while the find bar floats over its bottom
/// (the bar at the bottom), so the last lines can scroll clear of it;
/// nothing moves when find opens (finish review 5).
pub fn bottom_inset(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp(Id::unique("find-bottom-inset")))
        .unwrap_or(0.0)
}

/// Sets `bottom_inset` for this frame.
pub fn set_bottom_inset(ctx: &egui::Context, inset: f32) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("find-bottom-inset"), inset));
}

/// Where the find bar was drawn last, if it is open.
pub fn rect(ctx: &egui::Context) -> Option<Rect> {
    ctx.memory(|m| m.area_rect(Id::unique("find-bar")))
}

/// Draws the find bar by the corner. Returns true when it should close.
pub fn bar(
    ctx: &egui::Context,
    find: &mut Find,
    anchor: Rect,
    at_bottom: bool,
    pal: &Palette,
) -> bool {
    let field = field_id();
    let in_field = ctx.memory(|m| m.has_focus(field));
    ctx.input_mut(|i| {
        if i.consume_key(Modifiers::SHIFT, Key::F3)
            || (in_field && i.consume_key(Modifiers::SHIFT, Key::Enter))
        {
            find.step(false);
        }
        if i.consume_key(Modifiers::NONE, Key::F3)
            || (in_field && i.consume_key(Modifiers::NONE, Key::Enter))
        {
            find.step(true);
        }
    });
    let (pivot, pos) = if at_bottom {
        (
            Align2::RIGHT_BOTTOM,
            pos2(anchor.right() - style::S2, anchor.top() - style::S2),
        )
    } else {
        (
            Align2::RIGHT_TOP,
            pos2(anchor.right() - style::S2, anchor.bottom() + style::S2),
        )
    };
    share(ctx, find);
    let mut close = false;
    Area::new(Id::unique("find-bar"))
        .order(Order::Foreground)
        .pivot(pivot)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            // Touches nothing, so all four corners round (R-T2).
            style::panel_frame(ui.style(), style::Touch::None)
                .inner_margin(Margin::same(style::S2 as i8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let edit = style::field(
                            ui,
                            TextEdit::singleline(&mut find.query)
                                .id(field)
                                .hint_text("Find")
                                .desired_width(180.0),
                        );
                        crate::text_menu::attach(
                            ui,
                            &edit,
                            &mut find.query,
                            false,
                            false,
                            None,
                            false,
                        );
                        if std::mem::take(&mut find.focus) {
                            edit.response.request_focus();
                        }
                        // A fixed slot, so the field does not move as the count changes
                        // (review 08 S8, 05 N3).
                        ui.add_sized(
                            [72.0, 20.0],
                            egui::Label::new(
                                RichText::new(find.count_label())
                                    .size(12.0)
                                    .color(pal.tab_inactive.0),
                            ),
                        );
                        let case = ui
                            .selectable_label(find.case, RichText::new("Aa").size(13.0))
                            .on_hover_text("Match case");
                        if case.clicked() {
                            find.case = !find.case;
                        }
                        if icon_button(ui, Icon::Up, "Previous (Shift+Enter)", pal).clicked() {
                            find.step(false);
                        }
                        if icon_button(ui, Icon::Down, "Next (Enter)", pal).clicked() {
                            find.step(true);
                        }
                        close = icon_button(ui, Icon::Close, "Close (Esc)", pal).clicked();
                    });
                });
        });
    close
}

/// The find field: its id.
pub fn field_id() -> Id {
    Id::unique("find-field")
}

/// Marks the current match in the shared editor and, on a jump, selects it and
/// scrolls to it. The editor's own selection only shows while it has focus, and
/// the focus stays in the find field, so the match is painted here.
pub fn mark_editor(ui: &egui::Ui, out: &TextEditOutput, id: Id, text: &str, env: &Env) {
    // The range was found before this frame's edits; it may now be stale or cut a
    // character in two (review 05 B1). Skip the mark then; next frame recomputes it.
    let Some(r) = env.find_highlight.clone() else {
        return;
    };
    let (Some(before), Some(hit)) = (text.get(..r.start), text.get(r.clone())) else {
        return;
    };
    let a = CCursor::new(before.chars().count());
    let b = CCursor::new(a.index + hit.chars().count());
    let g = &out.galley;
    let (mut ra, mut rb) = (g.pos_from_cursor(a), g.pos_from_cursor(b));
    // A hit only in hidden text (a link's address, a marker) marks the shown
    // text that owns it; anything else hidden marks its row (R-K1g (6)).
    if (rb.left() - ra.left()).abs() < 1.0 && (ra.top() - rb.top()).abs() < 1.0 {
        let at = |b: usize| CCursor::new(text[..b].chars().count());
        match crate::markdown::format::hidden_owner(text, r.start, r.end) {
            Some(o) => (ra, rb) = (g.pos_from_cursor(at(o.start)), g.pos_from_cursor(at(o.end))),
            None => {
                ra = Rect::from_x_y_ranges(g.rect.left()..=g.rect.left(), ra.y_range());
                rb = Rect::from_x_y_ranges(g.rect.right()..=g.rect.right(), ra.y_range());
            }
        }
    }
    // shortcut: a match broken across wrapped rows marks only its first row; fine for
    // short needles, mark every row if long queries become common.
    let end = if (ra.top() - rb.top()).abs() < 1.0 {
        rb.right_bottom()
    } else {
        pos2(g.rect.right(), ra.bottom())
    };
    let rect = Rect::from_min_max(ra.left_top(), end).translate(out.galley_pos.to_vec2());
    mark_others(ui, out, text, &r, env.pal);
    // A hit in a drawn Read table is marked on its cell; its source line is
    // hidden (final review G2).
    if !ui
        .data(|d| d.get_temp::<bool>(in_cell_id(id)))
        .unwrap_or(false)
    {
        mark_current(ui.painter(), rect, env.pal);
    }
    if env.find_scroll {
        reveal(ui, rect);
        let mut st = out.state.clone();
        st.cursor.set_char_range(Some(CCursorRange::two(a, b)));
        st.store(ui.ctx(), id);
    }
}

/// Scrolls `hit` to the middle of the page only when some of it is out of
/// view or under the find bar; a match already in plain view stays put
/// (round 14 N1).
pub fn reveal(ui: &egui::Ui, hit: Rect) {
    let mut seen = ui.clip_rect();
    if let Some(bar) = rect(ui.ctx()) {
        if bar.center().y > seen.center().y {
            seen.max.y = seen.max.y.min(bar.top());
        } else {
            seen.min.y = seen.min.y.max(bar.bottom());
        }
    }
    if !seen.contains_rect(hit) {
        ui.scroll_to_rect(hit, Some(Align::Center));
    }
}

/// Set by Read while the current match lies in a table it draws: the editor
/// leaves the mark to the cell.
pub fn in_cell_id(editor: Id) -> Id {
    editor.with("find-in-cell")
}

/// The current match's wash, 1 px round `rect`, and its underline.
pub fn mark_current(p: &egui::Painter, rect: Rect, pal: &Palette) {
    p.rect_filled(
        rect.expand(1.0),
        crate::style::MARK,
        pal.accent.0.gamma_multiply(0.22),
    );
    p.hline(
        rect.x_range(),
        rect.bottom() + 1.0,
        Stroke::new(1.5, pal.accent.0),
    );
}

/// Tint for the matches besides the current one: quieter than its wash,
/// and with no underline, so the current one stands out by more than colour
/// (drive F8).
pub fn other_tint(pal: &Palette) -> Color32 {
    pal.accent.0.gamma_multiply(0.12)
}

fn shared_id() -> Id {
    Id::unique("find-matches")
}

/// The bar's matches, with the hash of the text they were found in.
type Shared = (u64, std::sync::Arc<Vec<Range<usize>>>);

/// Hands the bar's matches to the editors' painters (drive F8). The bar is
/// drawn after the page, so a change asks for one more frame.
pub fn share(ctx: &egui::Context, find: &Find) {
    let key = hash((find.query_key, find.text_key));
    let old: Option<(u64, Shared)> = ctx.data(|d| d.get_temp(shared_id()));
    if old.is_none_or(|(k, _)| k != key) {
        let v = (
            key,
            (find.text_key, std::sync::Arc::new(find.matches.clone())),
        );
        ctx.data_mut(|d| d.insert_temp(shared_id(), v));
        ctx.request_repaint();
    }
}

/// The bar's matches, if they were found in `text`.
pub fn shared(ctx: &egui::Context, text: &str) -> Option<std::sync::Arc<Vec<Range<usize>>>> {
    let (_, (key, all)) = ctx.data(|d| d.get_temp::<(u64, Shared)>(shared_id()))?;
    (key == hash(text)).then_some(all)
}

/// Tints every match but the current one `cur` in the editor's view, as
/// macOS text views do (drive F8). Only the rows in view are measured.
fn mark_others(ui: &egui::Ui, out: &TextEditOutput, text: &str, cur: &Range<usize>, pal: &Palette) {
    let Some(all) = shared(ui.ctx(), text) else {
        return;
    };
    let g = &out.galley;
    let view = ui.clip_rect().translate(-out.galley_pos.to_vec2());
    let first = g.cursor_from_pos(view.left_top().to_vec2()).index.0;
    let last = g.cursor_from_pos(view.right_bottom().to_vec2()).index.0;
    let (mut byte, mut ch) = (0, 0);
    for m in all.iter().filter(|m| *m != cur) {
        let (Some(gap), Some(hit)) = (text.get(byte..m.start), text.get(m.clone())) else {
            return;
        };
        ch += gap.chars().count();
        byte = m.start;
        if ch > last {
            break;
        }
        let end = ch + hit.chars().count();
        if end < first {
            continue;
        }
        let (ra, rb) = (
            g.pos_from_cursor(CCursor::new(ch)),
            g.pos_from_cursor(CCursor::new(end)),
        );
        // Hidden text (a link's address) has nothing to mark; a match broken
        // across rows marks its first row, as the current one does.
        let right = if (ra.top() - rb.top()).abs() < 1.0 {
            rb.right()
        } else {
            g.rect.right()
        };
        if right - ra.left() < 1.0 {
            continue;
        }
        let rect = Rect::from_x_y_ranges(ra.left()..=right, ra.y_range())
            .translate(out.galley_pos.to_vec2());
        ui.painter()
            .rect_filled(rect.expand(1.0), crate::style::MARK, other_tint(pal));
    }
}

/// Tint for the Read block that holds the match.
pub fn block_tint(pal: &Palette) -> Color32 {
    pal.accent.0.gamma_multiply(0.10)
}

/// Byte ranges of every non-overlapping match of `needle` in `hay`, in order.
/// Case-insensitive unless `case` is set; compared a char at a time so ranges
/// always land on char boundaries.
pub fn find_all(hay: &str, needle: &str, case: bool) -> Vec<Range<usize>> {
    let same = |a: char, b: char| a == b || (!case && a.to_lowercase().eq(b.to_lowercase()));
    let mut out = Vec::new();
    if needle.is_empty() {
        return out;
    }
    let mut start = 0;
    while start < hay.len() {
        let mut h = hay[start..].char_indices();
        let mut end = Some(start);
        for n in needle.chars() {
            end = match h.next() {
                Some((i, c)) if same(c, n) => Some(start + i + c.len_utf8()),
                _ => None,
            };
            if end.is_none() {
                break;
            }
        }
        match end {
            Some(e) => {
                out.push(start..e);
                start = e;
            }
            None => start += hay[start..].chars().next().map_or(1, char::len_utf8),
        }
    }
    out
}

/// Index of the match to go to from byte offset `from`: forward, the first that
/// starts at or after it; backward, the last that starts before it. Wraps.
pub fn pick(matches: &[Range<usize>], from: usize, forward: bool) -> Option<usize> {
    if forward {
        matches
            .iter()
            .position(|m| m.start >= from)
            .or((!matches.is_empty()).then_some(0))
    } else {
        matches
            .iter()
            .rposition(|m| m.start < from)
            .or(matches.len().checked_sub(1))
    }
}

/// Index of the top-level Read block whose source holds byte `at`, given that
/// Read shows `count` top-level blocks. `None` when this walk and Read's model
/// disagree on the count, so a mismatch tints nothing rather than the wrong block.
pub fn block_index(text: &str, at: usize, count: usize) -> Option<usize> {
    use pulldown_cmark::{Event, Parser, Tag};
    let opts = crate::views::read::model::OPTIONS;
    let mut depth = 0usize;
    let mut starts = Vec::new();
    for (ev, r) in Parser::new_ext(text, opts).into_offset_iter() {
        match ev {
            Event::Start(t) => {
                // Read drops a block that is only an HTML comment (review 03 S6).
                let comment = matches!(t, Tag::HtmlBlock) && {
                    let s = text[r.clone()].trim();
                    s.starts_with("<!--") && s.ends_with("-->")
                };
                if depth == 0 && !comment {
                    starts.push(r.start);
                }
                depth += 1;
            }
            Event::End(_) => depth = depth.saturating_sub(1),
            _ if depth == 0 => starts.push(r.start),
            _ => {}
        }
    }
    if starts.len() != count {
        return None;
    }
    starts.iter().rposition(|&s| s <= at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_index_counts_front_matter_as_one_block() {
        let t = "---\ntitle: x\n---\n# Real\n";
        let n = crate::views::read::model::parse(t).len();
        assert_eq!(block_index(t, t.find("Real").unwrap(), n), Some(1));
    }

    #[test]
    fn block_index_skips_html_comments_like_read_does() {
        let t = "# Title

<!-- x -->

After x
";
        let n = crate::views::read::model::parse(t).len();
        assert_eq!(block_index(t, t.find("After").unwrap(), n), Some(1));
        let t = "Text[^1] x

[^1]: Note y

Last z
";
        let n = crate::views::read::model::parse(t).len();
        assert_eq!(block_index(t, t.find("Last").unwrap(), n), Some(n - 1));
    }

    #[test]
    fn block_index_matches_read_model_blocks() {
        let t = "# Title\n\nPara one\nmore.\n\n- a\n- b\n\n> quote\n\n```\ncode x\n```\n\n---\n\n| h |\n|---|\n| c |\n\nEnd x\n";
        let n = crate::views::read::model::parse(t).len();
        let at = |s: &str| t.find(s).unwrap();
        assert_eq!(block_index(t, at("Title"), n), Some(0));
        assert_eq!(block_index(t, at("more"), n), Some(1));
        assert_eq!(block_index(t, at("b\n"), n), Some(2));
        assert_eq!(block_index(t, at("quote"), n), Some(3));
        assert_eq!(block_index(t, at("code x"), n), Some(4));
        assert_eq!(block_index(t, at("| c"), n), Some(6));
        assert_eq!(block_index(t, at("End"), n), Some(7));
        assert_eq!(block_index(t, 0, n + 1), None);
    }

    #[test]
    fn finds_every_match_case_insensitively_by_default() {
        let t = "Alpha alpha ALPHA";
        assert_eq!(find_all(t, "alpha", false), vec![0..5, 6..11, 12..17]);
        assert_eq!(find_all(t, "alpha", true), vec![6..11]);
        assert_eq!(find_all(t, "", false), vec![]);
        assert_eq!(find_all("aaaa", "aa", false), vec![0..2, 2..4]);
    }

    #[test]
    fn ranges_land_on_char_boundaries_in_multibyte_text() {
        let t = "été ÉTÉ 🙂x";
        assert_eq!(find_all(t, "été", false), vec![0..5, 6..11]);
        let r = find_all(t, "x", false);
        assert_eq!(&t[r[0].clone()], "x");
        // A needle longer than the rest of the text must not run off the end.
        assert_eq!(find_all("ab", "abc", false), vec![]);
    }

    #[test]
    fn pick_goes_forward_and_back_and_wraps() {
        let m = vec![2..4, 10..12, 20..22];
        assert_eq!(pick(&m, 0, true), Some(0));
        assert_eq!(pick(&m, 3, true), Some(1));
        assert_eq!(pick(&m, 21, true), Some(0));
        assert_eq!(pick(&m, 10, false), Some(0));
        assert_eq!(pick(&m, 2, false), Some(2));
        assert_eq!(pick(&[], 0, true), None);
    }

    /// Review 05 B1: the app refreshes the matches, then the editor applies the
    /// frame's keys, then the match is marked; a multi-byte character typed
    /// before the match leaves the old range inside a character.
    #[test]
    fn typing_a_multibyte_char_before_the_match_does_not_panic() {
        use crate::doc::{Document, Mode};
        let ctx = egui::Context::default();
        let settings = crate::settings::Settings::default();
        let pal = crate::theme::builtin(&settings.theme);
        let mut toast = crate::toast::Toast::default();
        let mut doc = Document::new_untitled(Mode::Source);
        doc.text = "ab".to_owned();
        let id = crate::views::editor_id(&doc);
        let mut find = Find::new();
        find.query = "b".to_owned();
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0))),
                events,
                focused: true,
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    find.refresh(doc.id, &doc.text);
                    let mut env = Env {
                        pal: &pal,
                        settings: &settings,
                        toast: &mut toast,
                        find_highlight: find.hit(),
                        find_scroll: std::mem::take(&mut find.jump),
                    };
                    crate::views::show(ui, &mut doc, &mut env);
                });
            });
            full.textures_delta.clear();
        };
        frame(vec![]);
        let mut st = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
        st.cursor
            .set_char_range(Some(CCursorRange::one(CCursor::new(0))));
        st.store(&ctx, id);
        ctx.memory_mut(|m| m.request_focus(id));
        frame(vec![]);
        frame(vec![egui::Event::Text("\u{e9}".into())]);
        drop(frame);
        assert_eq!(doc.text, "\u{e9}ab");
    }

    /// Review 08 S8: the bar keeps its width as the count changes.
    #[test]
    fn the_bar_keeps_its_width_as_the_count_changes() {
        let pal = crate::theme::ThemeKind::Light.palette();
        let anchor = Rect::from_min_size(pos2(868.0, 568.0), vec2(32.0, 32.0));
        let width = |text: &str| {
            let ctx = egui::Context::default();
            let mut f = Find::new();
            f.query = "ab".into();
            f.refresh(1, text);
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 600.0))),
                    ..Default::default()
                };
                let mut full = ctx.run_ui(input, |ui| {
                    bar(ui.ctx(), &mut f, anchor, true, &pal);
                });
                full.textures_delta.clear();
            }
            let id = egui::LayerId::new(Order::Foreground, Id::unique("find-bar")).id;
            ctx.memory(|m| m.area_rect(id)).unwrap().width()
        };
        assert_eq!(width("ab ab ab"), width("nothing here"));
    }

    /// R-T2: the find bar touches nothing, so all four corners round at the
    /// panel radius; its field shows the one accent focus stroke.
    #[test]
    fn the_find_bar_rounds_all_four_corners() {
        let pal = crate::theme::ThemeKind::Light.palette();
        let anchor = Rect::from_min_size(pos2(868.0, 568.0), vec2(32.0, 32.0));
        let mut f = Find::new();
        let field = Id::unique("find-field");
        let strokes = crate::style::tests::accent_strokes(Some(field), |ui| {
            bar(ui.ctx(), &mut f, anchor, true, &pal);
        });
        assert_eq!(strokes.len(), 1, "{strokes:?}");
        assert_eq!(strokes[0].corner_radius, crate::style::CONTROL.into());
        let ctx = crate::style::tests::still_ctx(&pal);
        let mut f = Find::new();
        let mut shapes = Vec::new();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 600.0))),
                ..Default::default()
            };
            let mut full = ctx.run_ui(input, |ui| {
                bar(ui.ctx(), &mut f, anchor, true, &pal);
            });
            full.textures_delta.clear();
            shapes = full.shapes;
        }
        let panel = crate::style::tests::rects(&shapes)
            .into_iter()
            .find(|r| r.fill == pal.bar.0)
            .expect("no find bar");
        assert_eq!(panel.corner_radius, crate::style::PANEL.into());
    }
}
