//! Editable Read (R-K1, R-K1a): Read is the shared editor. Markers are laid out
//! transparent and zero wide outside the caret's leaf block, and tables,
//! images, rules, task boxes, bullets, quote bars and code surfaces are drawn
//! over the text by Read's own renderer. The galley text is the source text,
//! so caret, undo, find, save and recovery are the editor's.

use super::{R, copy_control, is_web, model};
use crate::config::groups::Typography;
use crate::doc::Document;
use crate::fonts;
use crate::markdown::page::{self, Container, Drawn, Page};
use crate::markdown::spans::{Style, spans};
use crate::theme::Palette;
use crate::views::{Env, editor_id, live, source};
use eframe::egui::{
    self, Color32, CursorIcon, FontId, Galley, Id, OpenUrl, Rect, Stroke, TextBuffer, TextFormat,
    UiBuilder, pos2,
    text::{LayoutJob, LayoutSection},
    vec2,
};
use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

/// Something drawn over the text; `at` is a char index in the galley and `x`
/// is from the galley's left edge.
#[derive(Clone, Debug)]
enum Paint {
    Bullet {
        at: usize,
        x: f32,
        depth: usize,
        quoted: bool,
    },
    Task {
        at: usize,
        x: f32,
        done: bool,
        byte: usize,
    },
    /// A quote bar beside the rows of chars `from..=to`.
    Bar {
        from: usize,
        to: usize,
        x: f32,
    },
    Rule {
        at: usize,
    },
    /// A table or image drawn in the top `h` (or, `below`, the bottom `h`) of
    /// the row at `at`, from the source lines `src`.
    Drawn {
        at: usize,
        x: f32,
        h: f32,
        below: bool,
        src: Range<usize>,
    },
    /// A code surface over chars `chars`; `code` is the bytes it copies.
    Code {
        chars: Range<usize>,
        code: Range<usize>,
    },
}

/// What the layouter needs besides the text, and what it made.
#[derive(Clone)]
struct Cached {
    key: u64,
    galley: Arc<Galley>,
    paints: Arc<Vec<Paint>>,
    reveal: Vec<Range<usize>>,
    page: Arc<Page>,
    /// The hash of the source text laid out: the galley's text differs from
    /// it where soft breaks show as spaces (ruling A1).
    text: u64,
}

fn cache_id(doc: u64) -> Id {
    Id::unique(("read-edit", doc))
}

/// The galley the layouter made last for tab `doc`.
pub fn last_galley(ctx: &egui::Context, doc: u64) -> Option<Arc<Galley>> {
    ctx.data(|d| d.get_temp::<Cached>(cache_id(doc)))
        .map(|c| c.galley)
}

/// The page for `text`, parsed once per text.
pub fn page_for(ctx: &egui::Context, doc: u64, text: &str) -> Arc<Page> {
    let id = Id::unique(("read-page", doc));
    let h = egui::util::hash(text);
    if let Some((k, p)) = ctx.data(|d| d.get_temp::<(u64, Arc<Page>)>(id))
        && k == h
    {
        return p;
    }
    let p = Arc::new(page::parse(text));
    ctx.data_mut(|d| d.insert_temp(id, (h, p.clone())));
    p
}

/// A format that takes no room: the marker is in the text, not on the page.
fn hidden(line_height: f32) -> TextFormat {
    TextFormat {
        font_id: FontId::new(0.001, fonts::family(fonts::BODY)),
        color: Color32::TRANSPARENT,
        line_height: Some(line_height),
        ..Default::default()
    }
}

/// Read's space above a block (`read::gap`), from the heading levels around a
/// blank line; `scale` is tighter inside lists and quotes.
fn gap(prev: Option<u8>, next: Option<u8>, b: f32, scale: f32, t: &Typography) -> f32 {
    let base = match (prev, next) {
        (_, Some(1 | 2)) => t.space_above_h1_h2,
        (_, Some(_)) => t.space_above_heading,
        (Some(_), _) => t.space_below_heading,
        _ => t.paragraph_spacing,
    };
    b * base * scale
}

/// Inputs to one layout job.
struct Inputs<'a> {
    page: &'a Page,
    reveal: &'a [Range<usize>],
    /// Drawn blocks' heights by the hash of their source.
    reserve: &'a HashMap<u64, f32>,
    /// Lay soft breaks out as spaces: a hard-wrapped file whose column the
    /// window clamps (ruling A1).
    reflow: bool,
}

/// Advances `i` past ranges of the sorted `v` that end at or before `at`, and
/// returns the one holding `at`, if any.
fn find<'v, T>(v: &'v [(Range<usize>, T)], i: &mut usize, at: usize) -> Option<&'v T> {
    while v.get(*i).is_some_and(|(r, _)| r.end <= at) {
        *i += 1;
    }
    v.get(*i).filter(|(r, _)| r.start <= at).map(|(_, t)| t)
}

fn job(
    text: &str,
    inp: &Inputs,
    pal: &Palette,
    b: f32,
    t: &Typography,
    measure: &mut dyn FnMut(&str, &FontId) -> f32,
) -> (LayoutJob, Vec<Paint>) {
    let page = inp.page;
    let mut rt = *t;
    rt.code_size = t.read_code_size;
    let gutter = super::list_gutter(b, 0.0);
    let quote_w = b * 1.1;
    // The card hangs CODE_HANG into the margin; the text keeps its inset in it.
    let code_pad = b - super::super::CODE_HANG;
    let bytes = text.as_bytes();

    // Pieces: spans cut at line starts and at the edges of what is drawn
    // differently (revealed lines, footnote carets, list markers).
    let mut cuts: Vec<usize> = Vec::new();
    for r in inp.reveal {
        cuts.extend([r.start, r.end]);
    }
    for h in &page.hidden {
        cuts.extend([h.start, h.end]);
    }
    for (_, c) in &page.containers {
        if let Container::Item { marker, .. } = c {
            cuts.extend([marker.start, marker.end]);
        }
        if let Some(h) = item_head(text, c) {
            cuts.push(h.end);
        }
    }
    cuts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
    // Ruling A1: each reflowed break is its own piece, as are a CRLF's `\r`
    // and the quote marks and indent that start the line after it.
    let soft: &[usize] = if inp.reflow { &page.soft_breaks } else { &[] };
    let lead_end = |ls: usize| {
        ls + text[ls..]
            .bytes()
            .take_while(|b| matches!(b, b' ' | b'\t' | b'>'))
            .count()
    };
    for &i in soft {
        cuts.extend([i, lead_end(i + 1)]);
        if i > 0 && bytes[i - 1] == b'\r' {
            cuts.push(i - 1);
        }
    }
    cuts.sort_unstable();
    cuts.dedup();
    let mut pieces: Vec<(Range<usize>, Style)> = Vec::new();
    let mut ci = 0;
    for (r, s) in spans(text) {
        let mut a = r.start;
        while cuts.get(ci).is_some_and(|&c| c <= a) {
            ci += 1;
        }
        while let Some(&c) = cuts.get(ci).filter(|&&c| c < r.end) {
            pieces.push((a..c, s));
            a = c;
            ci += 1;
        }
        pieces.push((a..r.end, s));
    }

    // A page has a few dozen styles: a scan beats hashing every piece.
    let mut formats: Vec<(Style, TextFormat)> = Vec::new();
    let mut fmt = |s: Style| {
        if let Some((_, f)) = formats.iter().find(|(k, _)| *k == s) {
            return f.clone();
        }
        let mut f = live::format(s, pal, b, &rt);
        // Quotes are italic only where Read sets them so (Dracula).
        if s.quote && !s.emphasis && !pal.quote_italic {
            let plain = Style { quote: false, ..s };
            f.font_id = live::format(plain, pal, b, &rt).font_id;
        }
        formats.push((s, f.clone()));
        f
    };
    let link_line = super::link_mark(pal.syntax.link.0);
    // One family for every hidden piece: `fonts::family` allocates.
    let hid = hidden(0.0);
    let hidden = |h: f32| TextFormat {
        line_height: Some(h),
        ..hid.clone()
    };
    let mut job = LayoutJob {
        text: text.to_owned(),
        ..Default::default()
    };
    let mut paints = Vec::new();
    let (mut pc, mut pd, mut pf, mut pm, mut ph, mut pn) = (0, 0, 0, 0, 0, 0);
    let code: Vec<(Range<usize>, ())> = page.code.iter().map(|r| (r.clone(), ())).collect();
    let fences: Vec<(Range<usize>, ())> = page.fences.iter().map(|r| (r.clone(), ())).collect();
    let meta: Vec<(Range<usize>, ())> = page.meta.iter().map(|r| (r.clone(), ())).collect();
    let notes: Vec<(Range<usize>, ())> = page.hidden.iter().map(|r| (r.clone(), ())).collect();
    // Containers open at the current line, outermost first.
    let mut open: Vec<usize> = Vec::new();
    let mut next_con = 0;
    let mut prev_heading: Option<Option<u8>> = None;
    let mut prev_blank = false;
    // The blank run being laid out: (index, length, text follows, gap).
    let mut run = (0, 0, false, 0.0);
    let mut code_start: Option<usize> = None;
    let mut chars = 0;
    let mut k = 0;
    while k < pieces.len() {
        let ls = pieces[k].0.start;
        let mut end = k + 1;
        while end < pieces.len() && bytes[pieces[end].0.start - 1] != b'\n' {
            end += 1;
        }
        let line = &pieces[k..end];
        let le = line.last().map_or(ls, |p| p.0.end);
        k = end;
        let line_chars = text[ls..le].chars().count();
        let line_char = chars;
        chars += line_chars;
        let last_char = line_char + text[ls..le].trim_end_matches(['\n', '\r']).chars().count();
        // The line goes on its paragraph's row after a reflowed break: its
        // leading quote marks and indent take no room.
        let cont = ls > 0 && soft.binary_search(&(ls - 1)).is_ok();
        let lead = if cont { lead_end(ls) } else { ls };

        open.retain(|&i| page.containers[i].0.end > ls);
        while page
            .containers
            .get(next_con)
            .is_some_and(|(r, _)| r.start < le)
        {
            if page.containers[next_con].0.end > ls {
                open.push(next_con);
            }
            next_con += 1;
        }
        let revealed = inp.reveal.iter().any(|r| r.contains(&ls));
        let in_code = find(&code, &mut pc, ls).is_some();
        let fence = find(&fences, &mut pf, ls).is_some();
        let in_meta = find(&meta, &mut pm, ls).is_some();
        let drawn = find(&page.drawn, &mut pd, ls).map(|d| (d, page.drawn[pd].0.clone()));
        let heading = find(&page.headings, &mut ph, ls).copied();
        let blank = !in_code
            && text[ls..le]
                .trim_matches([' ', '\t', '>', '\n', '\r'])
                .is_empty();

        // Where this line's text starts: one gutter per item, one bar per quote.
        let mut x = 0.0;
        let mut quoted = false;
        let mut depth = 0;
        for (level, &i) in open.iter().enumerate() {
            let (_, c) = &page.containers[i];
            // Past NEST_MAX levels the text keeps its column and quotes add
            // no bar (a11y-edge AE-8).
            let deep = level >= super::NEST_MAX;
            match c {
                Container::Quote => {
                    if !revealed && !deep {
                        // One bar down the quote: extend the bar of the line above.
                        let above = paints.iter_mut().rev().take(8).find_map(|p| match p {
                            Paint::Bar { to, x: bx, .. } if *bx == x && line_char <= *to + 2 => {
                                Some(to)
                            }
                            _ => None,
                        });
                        match above {
                            Some(to) => *to = last_char,
                            None => paints.push(Paint::Bar {
                                from: line_char,
                                to: last_char,
                                x,
                            }),
                        }
                    }
                    quoted = true;
                    if !deep {
                        x += quote_w;
                    }
                }
                Container::Item { marker, task, .. } => {
                    if !deep {
                        x += gutter;
                    }
                    let typed = item_head(text, c).is_some();
                    if (!revealed || typed) && !blank && (ls..le).contains(&marker.start) {
                        let mx = x - gutter * 0.55;
                        match task {
                            Some((done, r)) => paints.push(Paint::Task {
                                at: line_char,
                                x: mx,
                                done: *done,
                                byte: r.start,
                            }),
                            None if !is_ordered(c) => paints.push(Paint::Bullet {
                                at: line_char,
                                x: mx,
                                depth,
                                quoted,
                            }),
                            None => {}
                        }
                    }
                    depth += 1;
                }
            }
        }

        // The line's height when the line itself is not drawn as text.
        let mut whole: Option<f32> = None;
        if blank {
            let scale = match open.last().map(|&i| &page.containers[i].1) {
                Some(Container::Item { .. }) => 0.45,
                Some(Container::Quote) => 0.7,
                None => 1.0,
            };
            if prev_blank {
                run.0 += 1;
            } else {
                let (k, more) = blank_run(text, ls);
                // Between two items of one list the blank line is no break:
                // plain Read draws them one item gap apart.
                let g = if joins_items(text, ls, page) {
                    0.0
                } else {
                    prev_heading.map_or(0.0, |prev| {
                        gap(prev, next_heading(text, le, page), b, scale, t)
                    })
                };
                run = (0, k, more, g);
            }
            // A run's first and last lines are Read's gap; any between, and a
            // run that ends the file, are empty lines a caret sits on (R-K1c).
            let (j, k, more, g) = run;
            let mut h = if (j == 0 && (more || k > 1)) || (j + 1 == k && more) {
                g
            } else {
                b * t.body_line_height
            };
            // A revealed image's picture sits in the blank line above its source.
            if let Some((r, Drawn::Image { .. })) =
                page.drawn.get(pd).filter(|(r, _)| r.start == le)
                && inp.reveal.iter().any(|v| v.contains(&le))
                && let Some(&ih) = inp.reserve.get(&egui::util::hash(&text[r.clone()]))
            {
                paints.push(Paint::Drawn {
                    at: line_char,
                    x,
                    h: ih,
                    below: true,
                    src: r.clone(),
                });
                h += ih;
            }
            whole = Some(h);
        } else if let Some((d, r)) = drawn.as_ref().filter(|_| !revealed) {
            let first = r.start == ls;
            whole = Some(match d {
                _ if !first => 0.0,
                Drawn::Rule => {
                    paints.push(Paint::Rule { at: line_char });
                    b * 1.2
                }
                Drawn::Table | Drawn::Image { .. } => {
                    let h = inp
                        .reserve
                        .get(&egui::util::hash(&text[r.clone()]))
                        .copied()
                        .unwrap_or(b * t.body_line_height);
                    paints.push(Paint::Drawn {
                        at: line_char,
                        x,
                        h,
                        below: false,
                        src: r.clone(),
                    });
                    h
                }
            });
        } else if fence && !revealed {
            // A block with no lines keeps one, so its Copy control fits
            // (a11y-edge AE-19).
            let empty = in_code && {
                let blk = &page.code[pc];
                let fenced: usize = (page.fences.iter())
                    .filter(|f| blk.start <= f.start && f.end <= blk.end)
                    .map(|f| f.len())
                    .sum();
                ls == blk.start && fenced >= blk.len()
            };
            let line = b * rt.code_size * t.code_line_height;
            whole = Some(b * 0.8 + if empty { line } else { 0.0 });
        }
        if in_code {
            let block = page.code[pc].clone();
            if ls == block.start {
                code_start = Some(line_char);
            }
            if le >= block.end
                && let Some(start) = code_start.take()
            {
                let mut code = block.clone();
                for f in page
                    .fences
                    .iter()
                    .filter(|f| block.start <= f.start && f.end <= block.end)
                {
                    if f.start == code.start {
                        code.start = f.end;
                    } else if f.end == code.end {
                        code.end = f.start.max(code.start);
                    }
                }
                paints.push(Paint::Code {
                    chars: start..chars,
                    code,
                });
            }
        }

        // Sections: each line starts its own, carrying the indent.
        // An item's first line carries Read's space between items, split
        // above and below its text, so a reveal never moves it.
        let item_line = whole.is_none()
            && open.iter().any(|&i| match &page.containers[i] {
                (_, Container::Item { marker, .. }) => (ls..le).contains(&marker.start),
                _ => false,
            });
        let mut prefix = 0.0;
        let mut in_prefix = true;
        let first_section = job.sections.len();
        for (r, s) in line {
            let (r, s) = (r.clone(), *s);
            let ordered_marker = open.iter().any(|&i| match &page.containers[i].1 {
                c @ Container::Item { marker, .. } => is_ordered(c) && marker.contains(&r.start),
                _ => false,
            });
            let note = find(&notes, &mut pn, r.start).is_some();
            // A typed item marker is drawn, never shown, caret or not (R-K1e).
            let head = open.iter().find_map(|&i| {
                let c = &page.containers[i].1;
                item_head(text, c)
                    .filter(|h| h.contains(&r.start))
                    .map(|_| is_ordered(c))
            });
            // A bare marker (`-` with no space yet) is still text.
            let bare = open.iter().any(|&i| match &page.containers[i].1 {
                c @ Container::Item { marker, .. } => {
                    marker.contains(&r.start) && item_head(text, c).is_none()
                }
                _ => false,
            });
            let crlf = text[r.clone()] == *"\r" && soft.binary_search(&r.end).is_ok();
            let f = if let Some(h) = whole {
                hidden(h)
            } else if r.len() == 1 && soft.binary_search(&r.start).is_ok() {
                // A reflowed break shows as a space in the text around it.
                fmt(Style { marker: false, ..s })
            } else if crlf || r.end <= lead {
                hidden(0.0)
            } else if head == Some(false) {
                // Body height, so an empty item keeps its row and its bullet.
                hidden(fmt(Style::default()).line_height.unwrap_or(0.0))
            } else if head == Some(true) {
                let mut f = fmt(Style::default());
                f.color = pal.syntax.list.0;
                f
            } else if bare {
                fmt(Style::default())
            } else if revealed {
                let mut f = fmt(s);
                if s.link && !s.marker {
                    f.underline = link_line;
                }
                f
            } else if in_meta && !fence {
                fmt(Style {
                    code_block: true,
                    ..Style::default()
                })
            } else if note {
                hidden(0.0)
            } else if ordered_marker {
                let mut f = fmt(Style::default());
                f.color = pal.syntax.list.0;
                f
            } else if s.marker {
                hidden(0.0)
            } else {
                let mut f = fmt(s);
                if s.link {
                    f.underline = link_line;
                }
                f
            };
            let mut f = f;
            if item_line && let Some(h) = f.line_height.filter(|h| *h > 0.0) {
                f.line_height = Some(h + b * t.list_item_spacing);
            }
            // A table's pipes are no hanging indent: a delimiter row is all
            // marker, and would push its wrapped rows off the page (drive F3).
            let hang = (s.marker && !s.table) || ordered_marker || head.is_some();
            if in_prefix && hang && !in_code {
                prefix += measure(text[r.clone()].trim_end_matches('\n'), &f.font_id);
            } else {
                in_prefix = false;
            }
            let n = job.sections.len();
            match job.sections.last_mut() {
                Some(last) if n > first_section && last.format == f => {
                    last.byte_range.end = r.end.into()
                }
                _ => job.sections.push(LayoutSection {
                    leading_space: 0.0,
                    wrap_indent: 0.0,
                    byte_range: r.start.into()..r.end.into(),
                    format: f,
                }),
            }
        }
        let pad = if in_code && whole.is_none() {
            code_pad
        } else {
            0.0
        };
        if let Some(first) = job.sections.get_mut(first_section) {
            first.leading_space = if cont {
                0.0
            } else {
                (x - prefix).max(0.0) + pad
            };
            first.wrap_indent = x.max(prefix) + pad;
        }
        // An indented block has no fence rows to inset its first and last
        // lines from the card's edges: the line's hidden indent takes a fence
        // row's height on top of the line's, and the text is set to the far
        // side of it (drive F12). A taller visible section would centre its
        // text instead.
        let blk = page.code.get(pc).filter(|_| in_code && whole.is_none());
        if let Some(blk) = blk.filter(|k| !page.fences.iter().any(|f| f.start == k.start)) {
            let top = ls == blk.start;
            let bottom = le >= blk.end;
            let secs = &mut job.sections[first_section..];
            let tallest = (secs.iter())
                .filter_map(|s| s.format.line_height)
                .fold(0.0, f32::max);
            if (top || bottom) && secs.len() > 1 {
                let extra = b * 0.8 * f32::from(u8::from(top) + u8::from(bottom));
                secs[0].format.line_height = Some(tallest + extra);
                let valign = match (top, bottom) {
                    (true, true) => egui::Align::Center,
                    (true, false) => egui::Align::Max,
                    _ => egui::Align::Min,
                };
                for s in &mut secs[1..] {
                    s.format.valign = valign;
                }
            }
        }
        if !blank {
            prev_heading = Some(heading);
        }
        prev_blank = blank;
    }
    // Same length, one char for one: caret, find and undo offsets hold.
    for &i in soft {
        job.text.replace_range(i..i + 1, " ");
    }
    super::super::space_out(&mut job, t, b);
    (job, paints)
}

/// An item's marker and task box, up to its text, once the marker is typed
/// out with the space after it: Read draws it and never shows it (R-K1e).
pub(super) fn item_head(text: &str, c: &Container) -> Option<Range<usize>> {
    let Container::Item { marker, task, .. } = c else {
        return None;
    };
    // A marker range takes the space after it; a bare `-` has none yet.
    let typed = text[marker.clone()].ends_with(char::is_whitespace);
    let end = match task {
        Some((_, t)) => t.end + usize::from(text[t.end..].starts_with(' ')),
        None => marker.end,
    };
    typed.then_some(marker.start..end)
}

fn is_ordered(c: &Container) -> bool {
    matches!(c, Container::Item { ordered: true, .. })
}

/// How many blank lines run from `from`, and whether text follows them.
fn blank_run(text: &str, from: usize) -> (usize, bool) {
    let mut n = 0;
    for line in text[from..].split_inclusive('\n') {
        if !line.trim_matches([' ', '\t', '>', '\r', '\n']).is_empty() {
            return (n, true);
        }
        n += 1;
    }
    (n, false)
}

/// Whether the blank line at `from` lies between two items of one list:
/// the next non-blank line starts an item of a list that holds `from` too.
fn joins_items(text: &str, from: usize, page: &Page) -> bool {
    let (n, more) = blank_run(text, from);
    if !more {
        return false;
    }
    let next = text[from..]
        .split_inclusive('\n')
        .take(n)
        .map(str::len)
        .sum::<usize>()
        + from;
    let first = next + text[next..].len() - text[next..].trim_start_matches([' ', '\t', '>']).len();
    page.containers
        .iter()
        .any(|(_, c)| matches!(c, Container::Item { marker, .. } if marker.start == first))
        && page
            .lists
            .iter()
            .any(|(r, _)| r.contains(&from) && r.contains(&first))
}

/// The heading level of the first non-blank line at or after `from`.
fn next_heading(text: &str, from: usize, page: &Page) -> Option<u8> {
    let mut at = from;
    while at < text.len() {
        let end = text[at..].find('\n').map_or(text.len(), |i| at + i + 1);
        if !text[at..end].trim().is_empty() {
            return page
                .headings
                .iter()
                .find(|(r, _)| r.contains(&at))
                .map(|(_, l)| *l);
        }
        at = end;
    }
    None
}

/// The caret's byte in `text`, from the editor's char cursor.
fn byte_of(text: &str, ch: usize) -> usize {
    text.char_indices().nth(ch).map_or(text.len(), |(b, _)| b)
}

/// The editor's layouter for Read. The job is cached on (text, reveal, drawn
/// heights, theme, size, type scale); the reveal is found from the caret's byte
/// in the text the editor passes, so it follows typing in the same frame.
#[allow(clippy::too_many_arguments)]
fn layouter(
    doc: u64,
    caret: Option<usize>,
    find_at: Option<usize>,
    table_text: Option<Range<usize>>,
    frozen: Option<Vec<Range<usize>>>,
    reserve: Arc<HashMap<u64, f32>>,
    reflow: bool,
    pal: Palette,
    b: f32,
    t: Typography,
) -> impl FnMut(&egui::Ui, &dyn TextBuffer, f32) -> Arc<Galley> {
    move |ui, buf, wrap| {
        let text = buf.as_str();
        let page = page_for(ui.ctx(), doc, text);
        let reveal: Vec<Range<usize>> = frozen.clone().unwrap_or_else(|| {
            let mut v: Vec<_> = [caret, find_at]
                .into_iter()
                .flatten()
                .filter_map(|at| page::leaf_at(&page, at.min(text.len())))
                .collect();
            v.extend(table_text.clone());
            v.dedup();
            v
        });
        let key = egui::util::hash((
            egui::util::hash(text),
            &reveal,
            {
                let mut v: Vec<_> = reserve.iter().map(|(k, v)| (*k, v.to_bits())).collect();
                v.sort_unstable();
                v
            },
            format!("{pal:?}{b}{t:?}"),
            reflow,
            crate::fonts::installed(ui.ctx()),
        ));
        let id = cache_id(doc);
        let (job, paints) = match ui.data(|d| d.get_temp::<Cached>(id)) {
            Some(c) if c.key == key => ((*c.galley.job).clone(), c.paints),
            _ => {
                let inp = Inputs {
                    page: &page,
                    reveal: &reveal,
                    reserve: &reserve,
                    reflow,
                };
                let (job, paints) = ui.fonts_mut(|f| {
                    let (mut job, paints) = job(text, &inp, &pal, b, &t, &mut |s, font| {
                        s.chars().map(|c| f.glyph_width(font, c)).sum()
                    });
                    super::super::seat_code(&mut job, f);
                    (job, paints)
                });
                (job, Arc::new(paints))
            }
        };
        let mut job = job;
        job.wrap.max_width = wrap;
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        let c = Cached {
            key,
            galley: galley.clone(),
            paints,
            reveal,
            page,
            text: egui::util::hash(text),
        };
        ui.data_mut(|d| d.insert_temp(id, c));
        galley
    }
}

/// The drawn blocks' heights at `width`, measured once by drawing them unseen.
fn reserve(ui: &mut egui::Ui, doc: &mut Document, env: &Env, page: &Page) -> HashMap<u64, f32> {
    let width = ui.available_width();
    let mut out = HashMap::new();
    let dir = doc.path.as_deref().and_then(Path::parent);
    let mut copied = None;
    let mut r = renderer(env, doc.id, dir, &mut doc.read.images, &mut copied);
    // Everything that sizes a drawn block, so a profile or font change at the
    // same width measures again.
    let look = egui::util::hash((
        format!(
            "{:?}{}{:?}",
            env.pal, env.settings.base_size, env.settings.typography
        ),
        crate::fonts::installed(ui.ctx()),
    ));
    for (range, d) in &page.drawn {
        if *d == Drawn::Rule {
            continue;
        }
        let src = &doc.text[range.clone()];
        let h = egui::util::hash(src);
        let key = egui::util::hash((h, width.to_bits(), look));
        let got = match doc.read.drawn.get(&key) {
            Some(v) => *v,
            None => {
                let Some(blk) = model::parse(src).into_iter().next() else {
                    continue;
                };
                let rect = Rect::from_min_size(ui.cursor().min, vec2(width, f32::INFINITY));
                let mut child = ui.new_child(UiBuilder::new().max_rect(rect).invisible());
                child.spacing_mut().item_spacing = vec2(0.0, 0.0);
                super::block(&mut child, &mut r, &blk, false);
                let v = child.min_rect().height();
                if doc.read.drawn.len() > 512 {
                    doc.read.drawn.clear();
                }
                doc.read.drawn.insert(key, v);
                v
            }
        };
        // The table card floats over the page: no room is kept for it.
        out.insert(h, got);
    }
    out
}

fn renderer<'a>(
    env: &'a Env,
    doc_id: u64,
    dir: Option<&'a Path>,
    images: &'a mut super::images::Images,
    copied: &'a mut Option<String>,
) -> R<'a> {
    R {
        pal: env.pal,
        b: env.settings.base_size,
        t: env.settings.typography,
        dracula: env.pal.quote_italic,
        dir,
        doc_id,
        images,
        copied,
        depth: 0,
        nest: 0,
        code_n: 0,
        table_n: 0,
        inert: true,
        cells: Vec::new(),
        table_wide: false,
        numeric: Vec::new(),
        lining: Vec::new(),
        aligns: Vec::new(),
        frozen: None,
        rule_after: false,
        items: None,
        top_list: None,
    }
}

/// Where the table card's three groups (row, column, as text) start a new
/// row, from their widths: all on one row when they fit, else the row group
/// alone and the other two together, so no group sits alone on a short last
/// row (after R-T2). A group wider than `room` still gets its own.
fn card_breaks(w: [f32; 3], room: f32) -> [bool; 3] {
    if w.iter().sum::<f32>() <= room {
        return [false; 3];
    }
    [false, true, w[1] + w[2] > room]
}

#[cfg(test)]
mod card_tests {
    /// Round-21 review N1: an empty cell lays out as tall as a filled one,
    /// so the box keeps its height on the first keystroke and its caret is
    /// full height.
    #[test]
    fn an_empty_cell_is_as_tall_as_a_filled_one() {
        let ctx = eframe::egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let pal = crate::theme::builtin("Light");
        let t = crate::settings::Settings::default().typography;
        let plain = eframe::egui::TextFormat {
            font_id: eframe::egui::FontId::proportional(18.0),
            line_height: Some(18.0 * 1.55),
            ..Default::default()
        };
        let mut h = [0.0; 2];
        let mut out = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
            for (i, src) in ["", "a"].into_iter().enumerate() {
                let job = super::cell_job(src, &plain, &pal, 18.0, &t);
                h[i] = ui.fonts_mut(|f| f.layout_job(job)).rect.height();
            }
        });
        out.textures_delta.clear();
        assert_eq!(h[0], h[1], "empty {} against filled {}", h[0], h[1]);
    }

    /// Round-22 review N1: under text spacing (the Wide profile) the empty
    /// cell keeps its line too, as the cell's layouter spaces it out.
    #[test]
    fn a_spaced_empty_cell_is_as_tall_as_a_filled_one() {
        let ctx = eframe::egui::Context::default();
        crate::fonts::install(&ctx, None, None);
        let pal = crate::theme::builtin("Light");
        let mut t = crate::settings::Settings::default().typography;
        t.letter_spacing = 0.12;
        let plain = eframe::egui::TextFormat {
            font_id: crate::fonts::body(18.0),
            line_height: Some(18.0 * 1.55),
            ..Default::default()
        };
        let mut h = [0.0; 2];
        let mut out = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
            for (i, src) in ["", "a"].into_iter().enumerate() {
                let mut job = super::cell_job(src, &plain, &pal, 18.0, &t);
                crate::views::space_out(&mut job, &t, 18.0);
                h[i] = ui.fonts_mut(|f| f.layout_job(job)).rect.height();
            }
        });
        out.textures_delta.clear();
        assert_eq!(h[0], h[1], "empty {} against filled {}", h[0], h[1]);
    }

    /// The table card never leaves "Edit table as text" alone on a short
    /// last row: it breaks before the column group instead.
    #[test]
    fn the_table_card_keeps_no_group_alone() {
        // About the measured widths at 13 px: row group, column group, as text.
        let w = [225.0, 265.0, 110.0];
        assert_eq!(
            super::card_breaks(w, 640.0),
            [false, false, false],
            "all fit"
        );
        assert_eq!(super::card_breaks(w, 520.0), [false, true, false]);
        assert_eq!(
            super::card_breaks(w, 300.0),
            [false, true, true],
            "each alone"
        );
    }
}

/// Read as the shared editor (R-K1a).
/// `reflow`: the file is hard-wrapped and the window clamps its column, so
/// soft breaks lay out as spaces (ruling A1).
pub fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    env: &mut Env,
    reflow: bool,
) -> egui::text_edit::TextEditOutput {
    let b = env.settings.base_size;
    let ctx = ui.ctx().clone();
    let id = editor_id(doc);
    doc.read.images.begin_frame();
    let page = page_for(&ctx, doc.id, &doc.text);
    let reserve = Arc::new(reserve(ui, doc, env, &page));
    let focused = ctx.memory(|m| m.has_focus(id));
    // R-K1h: only `caret_block` reveals the caret's (or the find hit's) block.
    let reveal = env.settings.read_markers == crate::settings::ReadMarkers::CaretBlock;
    let caret = egui::text_edit::TextEditState::load(&ctx, id)
        .and_then(|s| s.cursor.char_range())
        .filter(|_| focused)
        .filter(|_| reveal)
        .map(|r| byte_of(&doc.text, r.primary.index.0));
    // The reveal holds still while a button is down, so a click or drag maps
    // onto the page it started on.
    let reveal_id = Id::unique(("read-reveal", doc.id));
    let frozen = ctx
        .input(|i| i.pointer.any_down() || i.pointer.any_released())
        .then(|| ctx.data(|d| d.get_temp::<Vec<Range<usize>>>(reveal_id)))
        .flatten();
    let find_at = env
        .find_highlight
        .as_ref()
        .filter(|_| reveal)
        .map(|h| h.start);
    let behind = ui.painter().add(egui::Shape::Noop);
    // "Edit table as text" holds until the caret leaves the table.
    let table_text = as_text(&ctx, id).filter(|t| {
        let at = egui::text_edit::TextEditState::load(&ctx, id)
            .and_then(|s| s.cursor.char_range())
            .map(|r| byte_of(&doc.text, r.primary.index.0));
        let keep = t.end <= doc.text.len() && at.is_none_or(|b| t.start <= b && b <= t.end);
        if !keep {
            ctx.data_mut(|d| d.insert_temp::<Option<Range<usize>>>(as_text_id(id), None));
        }
        keep
    });
    let frozen = match (frozen, table_text.clone()) {
        (Some(mut f), Some(t)) => {
            f.push(t);
            Some(f)
        }
        (f, _) => f,
    };
    let mut lay = layouter(
        doc.id,
        caret,
        find_at,
        table_text,
        frozen,
        reserve,
        reflow,
        *env.pal,
        b,
        env.settings.typography,
    );
    let text_before = egui::util::hash(&doc.text);
    if !reveal && !doc.read_only && focused {
        super::super::format::type_pending(ui, doc, id);
    }
    let before = egui::text_edit::TextEditState::load(&ctx, id).and_then(|s| s.cursor.char_range());
    // A find hit in a drawn table is marked on its cell (final review G2).
    let in_cell = (env.find_highlight.as_ref()).is_some_and(|h| {
        !reveal && as_text(&ctx, id).is_none() && table_at(&page, h.start).is_some()
    });
    ctx.data_mut(|d| d.insert_temp(crate::find::in_cell_id(id), in_cell));
    let out = source::editor(ui, doc, env, fonts::body(b), Some(&mut lay));
    // Room past the page's end only, so a card under a last table can still
    // scroll into view (R-T2) while no text moves.
    if let Some(c) = cell_edit(&ctx, id).filter(|c| c.card.is_positive()) {
        ui.add_space(c.card.height() + 8.0);
    }
    // An edit puts the caret where it means to; only moves settle. A find
    // hit in a table cell is not moved off to the table's stop (G2).
    if egui::util::hash(&doc.text) == text_before && !in_cell {
        let tables = !reveal && as_text(&ctx, id).is_none();
        settle(&ctx, id, &out.galley, before, &doc.text, &page, tables);
    }
    super::super::format::bubble(ui, doc, &out, env);
    let Some(c) = ctx.data(|d| d.get_temp::<Cached>(cache_id(doc.id))) else {
        return out;
    };
    // A card (Remove link) may have changed the text after it was laid out:
    // its ranges are stale, so this frame paints nothing more.
    if c.text != egui::util::hash(&doc.text) {
        ctx.request_repaint();
        return out;
    }
    ctx.data_mut(|d| d.insert_temp(reveal_id, c.reveal.clone()));
    paint(ui, doc, env, &out, &c, behind);
    links(ui, doc, &out, &c, id, !reveal);
    out
}

/// Rows by char index, found by binary search (a lookup per row would make
/// painting a long page quadratic).
struct Rows<'a> {
    out: &'a egui::text_edit::TextEditOutput,
    starts: Vec<usize>,
}

impl<'a> Rows<'a> {
    fn new(out: &'a egui::text_edit::TextEditOutput) -> Self {
        let mut n = 0;
        let starts = out
            .galley
            .rows
            .iter()
            .map(|r| {
                let s = n;
                n += r.char_count_including_newline().0;
                s
            })
            .collect();
        Rows { out, starts }
    }

    /// The screen rect of the row holding char `at`.
    fn rect(&self, at: usize) -> Rect {
        let i = self.starts.partition_point(|&s| s <= at).saturating_sub(1);
        self.out.galley.rows.get(i).map_or(Rect::NOTHING, |r| {
            r.rect().translate(self.out.galley_pos.to_vec2())
        })
    }
}

fn paint(
    ui: &mut egui::Ui,
    doc: &mut Document,
    env: &mut Env,
    out: &egui::text_edit::TextEditOutput,
    c: &Cached,
    behind: egui::layers::ShapeIdx,
) {
    let pal = env.pal;
    let b = env.settings.base_size;
    let clip = ui.clip_rect();
    let left = out.galley_pos.x;
    let right = out.response.rect.right();
    let p = ui.painter().clone();
    let mut copied = None;
    let mut toggle = None;
    let mut code_n = 0;
    let mut surfaces = Vec::new();
    let editor = editor_id(doc);
    let editable = !doc.read_only;
    let mut lang_commit: Option<(usize, String)> = None;
    // The caret, when it is one and the editor has focus: an image or rule
    // under it shows a ring (R-K1g (5)).
    let caret = Some(super::super::format::selection(ui.ctx(), doc))
        .filter(|(a, b)| a == b && ui.memory(|m| m.has_focus(editor)))
        .map(|(_, b)| b);
    let mut images: Vec<(Range<usize>, Rect)> = Vec::new();
    let mut tables: Vec<TableDrawn> = Vec::new();
    let dir = doc.path.clone();
    let dir = dir.as_deref().and_then(Path::parent);
    let mut r = renderer(env, doc.id, dir, &mut doc.read.images, &mut copied);
    super::paint_link_lines_cached(ui, cache_id(doc.id), &p, &out.galley, out.galley_pos);
    let rows = Rows::new(out);
    let click = out
        .response
        .clicked()
        .then(|| out.response.interact_pointer_pos())
        .flatten();
    for paint in c.paints.iter() {
        match paint {
            Paint::Bullet {
                at,
                x,
                depth,
                quoted,
            } => {
                let cy = rows.rect(*at).center().y;
                if !(clip.min.y - b..=clip.max.y + b).contains(&cy) {
                    continue;
                }
                let color = if *quoted {
                    pal.syntax.quote.0
                } else {
                    pal.syntax.list.0
                };
                let at = pos2(left + x, cy);
                let rad = b * 0.15;
                let _ = match depth % 3 {
                    0 => p.circle_filled(at, rad, color),
                    1 => p.circle_stroke(at, rad, Stroke::new(1.2, color)),
                    _ => {
                        p.rect_filled(Rect::from_center_size(at, vec2(rad, rad) * 1.7), 0.0, color)
                    }
                };
            }
            Paint::Task { at, x, done, byte } => {
                let cy = rows.rect(*at).center().y;
                let s = b * 0.78;
                let rect = Rect::from_center_size(pos2(left + x, cy), vec2(s, s));
                if !clip.intersects(rect) {
                    continue;
                }
                if *done {
                    p.rect_filled(rect, crate::style::TASK_BOX, pal.accent.0);
                    let pts = [
                        rect.lerp_inside(vec2(0.22, 0.52)),
                        rect.lerp_inside(vec2(0.42, 0.72)),
                        rect.lerp_inside(vec2(0.78, 0.3)),
                    ];
                    p.line(pts.to_vec(), Stroke::new(b * 0.11, pal.page.0));
                } else {
                    p.rect_stroke(
                        rect,
                        crate::style::TASK_BOX,
                        Stroke::new(1.3, pal.mark()),
                        egui::StrokeKind::Inside,
                    );
                }
                if click.is_some_and(|q| rect.expand(3.0).contains(q)) {
                    toggle = Some((*byte, *done));
                }
            }
            Paint::Bar { from, to, x } => {
                let (top, bottom) = (rows.rect(*from).top(), rows.rect(*to).bottom());
                if bottom < clip.top() || top > clip.bottom() {
                    continue;
                }
                let bar = Rect::from_min_max(pos2(left + x, top), pos2(left + x + 3.0, bottom));
                p.rect_filled(bar, crate::style::QUOTE_BAR, pal.accent.0);
            }
            Paint::Rule { at } => {
                let rr = rows.rect(*at);
                if !clip.intersects(rr) {
                    continue;
                }
                let on = caret.is_some_and(|b| {
                    let ch = doc.text[..b.min(doc.text.len())].chars().count();
                    (rows.rect(ch).center().y - rr.center().y).abs() < 1.0
                });
                let color = if on {
                    pal.accent.0
                } else {
                    pal.mark().gamma_multiply(0.45)
                };
                p.hline(
                    left..=right,
                    rr.center().y,
                    Stroke::new(if on { 2.0 } else { 1.0 }, color),
                );
            }
            Paint::Drawn {
                at,
                x,
                h,
                below,
                src,
            } => {
                let rr = rows.rect(*at);
                let top = if *below { rr.bottom() - h } else { rr.top() };
                let rect = Rect::from_min_max(pos2(left + x, top), pos2(right, top + h));
                if !clip.intersects(rect) {
                    continue;
                }
                let Some(blk) = model::parse(&doc.text[src.clone()]).into_iter().next() else {
                    continue;
                };
                // Its own id, so a wide table keeps its sideways scroll while
                // blocks above it leave the view.
                let salt = ("drawn", src.start);
                let mut child = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(salt));
                r.table_n = 0;
                // One pixel lower: the closing rule sits centred on the
                // bottom edge.
                let grown = Rect::from_min_max(rect.min, rect.max + vec2(0.0, 1.0));
                child.set_clip_rect(grown.intersect(clip));
                child.spacing_mut().item_spacing = vec2(0.0, 0.0);
                r.cells.clear();
                // A column's figures and alignment stay put while one of its
                // cells is edited (R-Q11, R-Q16).
                r.frozen = cell_edit(ui.ctx(), editor)
                    .filter(|c| c.table == src.start)
                    .and_then(|c| c.numeric);
                // A thematic break right after a table closes it (review 08 P3).
                r.rule_after = (c.page.drawn.iter())
                    .find(|(d, k)| *k == Drawn::Rule && d.start >= src.end)
                    .is_some_and(|(d, _)| doc.text[src.end..d.start].trim().is_empty());
                super::block(&mut child, &mut r, &blk, false);
                let image = c
                    .page
                    .drawn
                    .iter()
                    .any(|(d, k)| d.start == src.start && matches!(k, Drawn::Image { .. }));
                let used = child.min_rect().intersect(rect);
                // The stop's ring: anywhere on an image's line, at a table's start.
                let on = |b: usize| match image {
                    true => src.start <= b && b < src.end,
                    false => b == src.start,
                };
                // Also while this image's card is open and has the focus.
                let card = image && card_line(ui.ctx(), editor) == Some(src.start);
                if caret.is_some_and(on) || card {
                    let ring = Stroke::new(2.0, pal.accent.0);
                    let cr = crate::style::control(ui.visuals());
                    p.rect_stroke(used.expand(3.0), cr, ring, egui::StrokeKind::Outside);
                }
                if !image && !r.cells.is_empty() {
                    let cells = std::mem::take(&mut r.cells);
                    // A click on a cell edits it in place (R-K1g (5)).
                    let hit = click.and_then(|at| cells.iter().find(|(_, _, a)| a.contains(at)));
                    if editable
                        && !r.table_wide
                        && let Some(&(row, col, _)) = hit
                    {
                        open_cell_at(ui.ctx(), editor, src.start, row, col, click);
                    }
                    tables.push(TableDrawn {
                        src: src.clone(),
                        rect: used,
                        cells,
                        numeric: std::mem::take(&mut r.numeric),
                        lining: std::mem::take(&mut r.lining),
                        aligns: std::mem::take(&mut r.aligns),
                        wide: r.table_wide,
                        column: right,
                    });
                }
                if image {
                    if editable && click.is_some_and(|at| used.contains(at)) {
                        open_image_card(ui.ctx(), editor, src.start);
                    }
                    images.push((src.clone(), used));
                }
            }
            Paint::Code { chars, code } => {
                let n = code_n;
                code_n += 1;
                let rows = rows
                    .rect(chars.start)
                    .union(rows.rect(chars.end.saturating_sub(1)));
                let left = out.response.rect.left() - super::super::CODE_HANG;
                let rect = Rect::from_x_y_ranges(left..=right, rows.y_range());
                if !clip.intersects(rect) {
                    continue;
                }
                surfaces.push(egui::Shape::rect_filled(
                    rect,
                    crate::style::control(ui.visuals()),
                    pal.code_bg.0,
                ));
                let cid = Id::unique(("read-edit-code", doc.id, n));
                copy_control(ui, &mut r, rect, cid, &doc.text[code.clone()]);
                if let Some(f) = c.page.fences.iter().find(|f| f.end == code.start)
                    && let Some(l) = language_label(ui, &doc.text, f, rect, editor, editable, pal)
                {
                    lang_commit = Some((f.start, l));
                }
            }
        }
    }
    ui.painter().set(behind, egui::Shape::Vec(surfaces));
    image_card(ui, doc, editor, caret, &images);
    // Each cell's area, for the context menu's row and column actions.
    let rects: Vec<(usize, usize, usize, Rect)> = (tables.iter())
        .flat_map(|t| t.cells.iter().map(|&(r, c, a)| (t.src.start, r, c, a)))
        .collect();
    ui.ctx()
        .data_mut(|d| d.insert_temp(cell_id().with(editor), rects));
    find_in_cells(ui, doc, env, editor, &tables);
    table_cells(ui, doc, editor, &tables, env, out);
    if let Some((start, lang)) = lang_commit
        && let Some(f) = c.page.fences.iter().find(|f| f.start == start)
    {
        let t = page::set_language(&doc.text, f, &lang);
        let delta = t.len() as isize - doc.text.len() as isize;
        let (a, b) = super::super::format::selection(ui.ctx(), doc);
        let keep = |x: usize| {
            if x > f.start {
                x.saturating_add_signed(delta)
            } else {
                x
            }
        };
        source::commit(ui.ctx(), editor, doc, t, keep(a), keep(b));
    }
    if let Some(code) = copied {
        ui.ctx().copy_text(code);
        env.toast.show(ui.ctx(), "Copied");
    }
    if let Some((byte, done)) = toggle {
        toggle_task(ui.ctx(), doc, byte, done);
    }
}

/// The drawn table holding byte `at`.
fn table_at(page: &Page, at: usize) -> Option<Range<usize>> {
    (page.drawn.iter())
        .find(|(r, d)| *d == Drawn::Table && r.start <= at && at < r.end)
        .map(|(r, _)| r.clone())
}

/// Find in drawn tables (final review G2): a cell holding a match takes
/// find's tint, the current match's cell its wash and underline. When the
/// bar closes back to the page (Escape) on a match in a cell, that cell
/// opens with the match selected, so the caret stays on it.
fn find_in_cells(ui: &egui::Ui, doc: &Document, env: &Env, editor: Id, tables: &[TableDrawn]) {
    let ctx = ui.ctx();
    let cell_of = |at: usize| {
        let t = tables.iter().find(|t| t.src.contains(&at))?;
        let (row, col, off) =
            crate::markdown::table::locate(&doc.text[t.src.clone()], at - t.src.start)?;
        let &(_, _, rect) = t.cells.iter().find(|c| (c.0, c.1) == (row, col))?;
        Some(((t.src.start, row, col), off, rect))
    };
    // The last hit in a cell, for when the bar closes.
    let kept = crate::find::in_cell_id(editor).with("hit");
    let Some(h) = &env.find_highlight else {
        let Some(h) = ctx.data_mut(|d| d.remove_temp::<Range<usize>>(kept)) else {
            return;
        };
        if doc.read_only || !ctx.memory(|m| m.has_focus(editor)) {
            return;
        }
        let Some(((t, row, col), off, _)) = cell_of(h.start) else {
            return;
        };
        let src = tables
            .iter()
            .find(|x| x.src.start == t)
            .map(|x| x.src.clone());
        let Some(text) = (src.and_then(|r| crate::markdown::table::parse(&doc.text[r])))
            .and_then(|m| m.rows.get(row)?.get(col).cloned())
        else {
            return;
        };
        open_cell(ctx, editor, t, row, col);
        let from = text.get(..off).map_or(0, |s| s.chars().count());
        let n = doc.text.get(h.clone()).map_or(0, |s| s.chars().count());
        let field = cell_id().with("field");
        let mut st = egui::text_edit::TextEditState::load(ctx, field).unwrap_or_default();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(from),
            egui::text::CCursor::new(from + n),
        )));
        st.store(ctx, field);
        // Focused before it shows: egui drops an unfocused field's selection.
        ctx.memory_mut(|m| m.request_focus(field));
        return;
    };
    let cur = cell_of(h.start);
    ctx.data_mut(|d| {
        if cur.is_some() {
            d.insert_temp(kept, h.clone());
        } else {
            d.remove::<Range<usize>>(kept);
        }
    });
    if tables.is_empty() {
        return;
    }
    let p = ui.painter();
    let mut done: Vec<_> = cur.iter().map(|c| c.0).collect();
    for m in crate::find::shared(ctx, &doc.text)
        .iter()
        .flat_map(|v| v.iter())
    {
        if let Some((cell, _, rect)) = cell_of(m.start)
            && !done.contains(&cell)
        {
            done.push(cell);
            p.rect_filled(rect, crate::style::MARK, crate::find::other_tint(env.pal));
        }
    }
    if let Some((_, _, rect)) = cur {
        // The underline sits inside the cell, clear of the table's rules.
        crate::find::mark_current(p, rect.shrink(1.0).shrink2(vec2(0.0, 2.0)), env.pal);
    }
}

fn as_text_id(editor: Id) -> Id {
    editor.with("table-as-text")
}

/// The table shown as text in the editor `editor`, if any ("Edit table as text",
/// R-K1g (5)): its source rows show, Live-styled, until the caret leaves.
pub fn as_text(ctx: &egui::Context, editor: Id) -> Option<Range<usize>> {
    ctx.data(|d| d.get_temp::<Option<Range<usize>>>(as_text_id(editor)))
        .flatten()
}

/// Whether char `ch` of `doc` is the stop of a drawn table or image, which
/// shows a ring instead of a caret (drive N4).
pub fn ringed(ctx: &egui::Context, doc: &Document, ch: usize) -> bool {
    let b = byte_of(&doc.text, ch);
    if as_text(ctx, editor_id(doc)).is_some_and(|t| t.start <= b && b <= t.end) {
        return false;
    }
    let page = page_for(ctx, doc.id, &doc.text);
    page.drawn.iter().any(|(r, k)| match k {
        Drawn::Table => b == r.start,
        Drawn::Image { .. } => r.start <= b && b < r.end,
        Drawn::Rule => false,
    })
}

/// Shows the table holding byte `at` in the editor `editor` as text.
pub fn edit_table_as_text(ctx: &egui::Context, editor: Id, text: &str, at: usize) -> bool {
    let t = page::parse(text)
        .drawn
        .into_iter()
        .find(|(r, d)| *d == Drawn::Table && r.start <= at && at < r.end)
        .map(|(r, _)| r);
    let found = t.is_some();
    ctx.data_mut(|d| d.insert_temp(as_text_id(editor), t));
    found
}

/// A code block's language being edited: the editor, the opening fence's
/// start, the field's text and whether it still wants focus.
#[derive(Clone, Debug, PartialEq)]
struct LangEdit {
    editor: Id,
    fence: usize,
    buf: String,
    focus: bool,
}

fn lang_key() -> Id {
    Id::unique("read-code-language")
}

/// Opens the language field of the code block whose opening fence starts at
/// `fence` (the label's click and the context menu's "Code language").
pub fn edit_language(ctx: &egui::Context, editor: Id, text: &str, fence: Range<usize>) {
    let buf = text[page::language(text, &fence)].to_owned();
    let e = LangEdit {
        editor,
        fence: fence.start,
        buf,
        focus: true,
    };
    ctx.data_mut(|d| d.insert_temp(lang_key(), Some(e)));
}

/// The code block's language (R-K1g (5)): a small muted label left of the
/// Copy control; a click opens a field over it. Enter returns the new
/// language; Escape or a click away leaves it as it was.
fn language_label(
    ui: &mut egui::Ui,
    text: &str,
    fence: &Range<usize>,
    area: Rect,
    editor: Id,
    editable: bool,
    pal: &Palette,
) -> Option<String> {
    use egui::{Align2, Sense, TextEdit, pos2, vec2};
    let key = lang_key();
    let font = FontId::proportional(12.5);
    let right = area.right() - 60.0;
    let editing: Option<LangEdit> = ui
        .data(|d| d.get_temp::<Option<LangEdit>>(key))
        .flatten()
        .filter(|e| e.editor == editor && e.fence == fence.start && editable);
    if let Some(mut e) = editing {
        let rect = Rect::from_min_max(
            pos2(right - 140.0, area.top() + 4.0),
            pos2(right, area.top() + 26.0),
        );
        let resp = ui
            .scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                // 2 px above and below keeps it inside the 22 px band.
                crate::style::field_in(
                    ui,
                    TextEdit::singleline(&mut e.buf)
                        .id(key.with("field"))
                        .font(font)
                        .hint_text("Language")
                        .desired_width(rect.width() - 2.0 * crate::style::S2),
                    egui::Margin::symmetric(crate::style::S2 as i8, 2),
                )
            })
            .inner
            .response
            .response;
        if e.focus {
            resp.request_focus();
            e.focus = false;
        }
        let (enter, escape) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
            )
        });
        let mut out = None;
        if resp.lost_focus() || escape {
            if enter && !escape {
                out = Some(e.buf.clone());
            }
            ui.data_mut(|d| d.insert_temp::<Option<LangEdit>>(key, None));
            ui.memory_mut(|m| m.request_focus(editor));
        } else {
            ui.data_mut(|d| d.insert_temp(key, Some(e)));
        }
        return out;
    }
    let lang = &text[page::language(text, fence)];
    if lang.is_empty() {
        return None;
    }
    let g = ui
        .painter()
        .layout_no_wrap(lang.to_owned(), font, pal.muted_on_code());
    let rect = Rect::from_min_size(
        pos2(right - g.size().x - 12.0, area.top() + 4.0),
        vec2(g.size().x + 12.0, 22.0),
    );
    let sense = if editable {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(rect, editor.with(("code-language", fence.start)), sense);
    // Backed like Copy, so a long first line never shows through.
    let fill = if editable && resp.hovered() {
        pal.code_bg.0.lerp_to_gamma(pal.ink.0, 0.08)
    } else {
        pal.code_bg.0
    };
    ui.painter()
        .rect_filled(rect, crate::style::control(ui.visuals()), fill);
    ui.painter().galley(
        Align2::CENTER_CENTER
            .anchor_size(rect.center(), g.size())
            .min,
        g,
        pal.muted_on_code(),
    );
    let name = format!("Code language: {lang}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, editable, &name));
    if resp.clicked() {
        edit_language(ui.ctx(), editor, text, fence.clone());
    }
    None
}

/// A table drawn this frame: its source lines, its area and its cells.
struct TableDrawn {
    src: Range<usize>,
    rect: Rect,
    cells: Vec<(usize, usize, Rect)>,
    /// Columns of numbers, those drawn in the interface face (R-Q11) and
    /// each column's alignment as drawn (R-Q16).
    numeric: Vec<bool>,
    lining: Vec<bool>,
    aligns: Vec<super::model::Align>,
    wide: bool,
    /// The text column's right edge: the card never passes it.
    column: f32,
}

/// The cell being edited in place: the editor, the table's start byte, the
/// cell, its text so far (`None` until read), whether it wants focus, and
/// the table card's area last frame.
#[derive(Clone, Debug, PartialEq)]
struct CellEdit {
    editor: Id,
    table: usize,
    row: usize,
    col: usize,
    buf: Option<String>,
    focus: bool,
    card: Rect,
    /// The card's button ids last frame: focus there keeps the session.
    card_ids: Vec<Id>,
    /// Frames left in which the view scrolls to show the cell and its card
    /// S2 clear of the view's edges (the card's room appears a frame late).
    settle: u8,
    /// The document before this cell's first keystroke: typing writes the
    /// cell into the document at once, Escape puts this back
    /// and leaving the cell makes the whole edit one undo step.
    orig: Option<String>,
    /// The table's columns of numbers, frozen while its cells are edited
    /// (R-Q11, R-Q16).
    numeric: Option<Vec<bool>>,
    /// Entered by Tab or Shift+Tab: the cell's text comes selected, so
    /// typing replaces it, as in a spreadsheet (drive N4).
    select: bool,
    /// The pointer moved onto the card, with no button down, while the card
    /// stayed where it was: its buttons act on a press (R-Q27).
    armed: bool,
    /// Whether the press under way began on an armed card.
    press_ok: bool,
    /// Where the pointer was last frame.
    last_hover: Option<egui::Pos2>,
    /// The cell a card action was taken from: undoing it reopens that cell,
    /// not the one the action left open (round 19 S1).
    back: Option<(usize, usize)>,
    /// The document with the cell's typing, before its first Undo: what a
    /// Redo brings back once the document has stepped back past the cell
    /// (round 22 N3).
    top: Option<String>,
    /// Where the click that opened the cell landed; the caret goes there on
    /// the field's first frame.
    at: Option<egui::Pos2>,
}

fn cell_id() -> Id {
    Id::unique("read-table-cell")
}

/// Starts editing cell (`row`, `col`) of the table starting at byte `table`.
pub fn open_cell(ctx: &egui::Context, editor: Id, table: usize, row: usize, col: usize) {
    open_cell_at(ctx, editor, table, row, col, None);
}

/// As `open_cell`, with the caret put at `at`, where a click landed.
fn open_cell_at(
    ctx: &egui::Context,
    editor: Id,
    table: usize,
    row: usize,
    col: usize,
    at: Option<egui::Pos2>,
) {
    let c = CellEdit {
        editor,
        table,
        row,
        col,
        buf: None,
        focus: true,
        card: Rect::NOTHING,
        card_ids: Vec::new(),
        settle: 3,
        orig: None,
        numeric: None,
        select: false,
        armed: false,
        press_ok: false,
        last_hover: None,
        back: None,
        top: None,
        at,
    };
    ctx.data_mut(|d| {
        d.insert_temp(cell_id(), Some(c));
        d.remove::<bool>(cell_id().with("field").with("menu-open"));
    });
    fresh_field(ctx);
}

/// Every cell shares one field: a newly entered cell starts with no caret
/// and no undo history, so Ctrl+Z never brings back another cell's text
/// (round 17 B1).
fn fresh_field(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<egui::text_edit::TextEditState>(cell_id().with("field")));
    ctx.data_mut(|d| d.remove::<(bool, bool)>(cell_id().with("field").with("edge")));
    crate::text_menu::forget_redo(ctx, cell_id().with("field"));
}

/// Whether the bar's Undo and Redo can act while a cell of `editor` is
/// open: as Ctrl+Z and Ctrl+Y there would (round 22 N3). `None` with no
/// cell open.
pub fn cell_history(ctx: &egui::Context, editor: Id) -> Option<(bool, bool)> {
    cell_edit(ctx, editor)?;
    let field = cell_id().with("field");
    Some(ctx.data(|d| d.get_temp(field.with("history")).unwrap_or_default()))
}

/// The bar's Undo (or Redo) while a cell of `editor` is open goes to the
/// cell, which steps as Ctrl+Z (Ctrl+Y) would. False with no cell open.
pub fn request_history(ctx: &egui::Context, editor: Id, redo: bool) -> bool {
    let open = cell_edit(ctx, editor).is_some();
    if open {
        crate::text_menu::request_cell_history(ctx, cell_id().with("field"), redo);
    }
    open
}

/// Where an Undo (or a Redo) in an open cell goes: the cell's own history
/// first, else the document's; typing in the cell ends the document's redo,
/// as typing does. One rule for the chords, the cell's menu and the bar
/// (round 22 N3).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hist {
    Cell,
    Doc,
    Nothing,
}

fn hist_route(redo: bool, cell: (bool, bool), doc: (bool, bool), typed: bool) -> Hist {
    match redo {
        false if cell.0 => Hist::Cell,
        false if doc.0 => Hist::Doc,
        true if cell.1 => Hist::Cell,
        true if doc.1 && !typed => Hist::Doc,
        _ => Hist::Nothing,
    }
}

/// The cell editor's frame and the cell it edits, as last drawn (tests).
#[cfg(test)]
pub fn editor_and_cell(ctx: &egui::Context) -> Option<(Rect, Rect)> {
    ctx.data(|d| d.get_temp(cell_id().with("shown")))
}

/// The open table card's rect last frame.
#[cfg(test)]
pub fn card_rect(ctx: &egui::Context) -> Option<Rect> {
    ctx.data(|d| d.get_temp::<Option<CellEdit>>(cell_id()))
        .flatten()
        .map(|c| c.card)
        .filter(|r| r.is_positive())
}

/// A Format command while a cell of `editor` is open: an inline format
/// wraps the cell's selection, as a cell holds inline Markdown (round 16
/// N1); any other command says it does not apply, as a passing hint (round
/// 17 N1). `None` with no cell open.
pub fn format_cell(
    ctx: &egui::Context,
    editor: Id,
    cmd: crate::markdown::format::Command,
) -> Option<super::super::format::Said> {
    use crate::markdown::format::Command;
    let mut c = cell_edit(ctx, editor)?;
    let field = cell_id().with("field");
    let Command::Inline(kind) = cmd else {
        return Some(Ok(Some("Only text formats apply in a table cell.".into())));
    };
    let buf = c.buf.clone()?;
    let mut st = egui::text_edit::TextEditState::load(ctx, field).unwrap_or_default();
    let r = st.cursor.char_range().unwrap_or_default();
    let (a, b) = (
        byte_of(&buf, r.secondary.index.0),
        byte_of(&buf, r.primary.index.0),
    );
    if a == b {
        return Some(Ok(Some(format!(
            "{} needs text selected in the cell.",
            kind.name()
        ))));
    }
    let Some((t, a, b)) = crate::markdown::format::inline_in(&buf, &page::parse(&buf), a, b, kind)
    else {
        return Some(Err("Can't format that here".into()));
    };
    let ch = |at: usize| egui::text::CCursor::new(t[..at].chars().count());
    st.cursor
        .set_char_range(Some(egui::text::CCursorRange::two(ch(a), ch(b))));
    st.store(ctx, field);
    c.buf = Some(t);
    c.focus = true;
    ctx.data_mut(|d| d.insert_temp(cell_id(), Some(c)));
    Some(Ok(None))
}

fn cell_edit(ctx: &egui::Context, editor: Id) -> Option<CellEdit> {
    ctx.data(|d| d.get_temp::<Option<CellEdit>>(cell_id()))
        .flatten()
        .filter(|c| c.editor == editor)
}

/// The view the open table card was kept inside last frame.
#[cfg(test)]
pub fn view_rect(ctx: &egui::Context) -> Option<Rect> {
    ctx.data(|d| d.get_temp::<Rect>(cell_id().with("view")))
}

/// The cell drawn at `pos` over `editor` last frame: its table's start byte,
/// row and column.
pub fn cell_under(
    ctx: &egui::Context,
    editor: Id,
    pos: egui::Pos2,
) -> Option<(usize, usize, usize)> {
    let rects: Vec<(usize, usize, usize, Rect)> = ctx
        .data(|d| d.get_temp(cell_id().with(editor)))
        .unwrap_or_default();
    rects
        .into_iter()
        .find(|(_, _, _, a)| a.contains(pos))
        .map(|(t, r, c, _)| (t, r, c))
}

/// The in-place cell editor's text field.
#[cfg(test)]
pub fn cell_field() -> Id {
    cell_id().with("field")
}

/// The cell being edited over `editor`, as (row, column).
#[cfg(test)]
pub fn cell_at(ctx: &egui::Context, editor: Id) -> Option<(usize, usize)> {
    cell_edit(ctx, editor).map(|c| (c.row, c.col))
}

/// What a key or a card button does to the cell being edited.
#[derive(Clone, Copy, PartialEq)]
enum CellMove {
    Next,
    Prev,
    Up,
    Down,
    Close,
    Cancel,
    Table(crate::markdown::table::Action),
    AsText,
    /// Ctrl+Z (`false`) or Ctrl+Y (`true`) with nothing to take back in
    /// the cell: the document's step (round 18 S2).
    History(bool),
}

/// The field over the cell being edited and the table card under the table:
/// Tab and Shift+Tab between cells, Enter down a row, Escape to leave, and
/// row and column actions (R-K1g (5), second landing). Each commit rewrites
/// the table lined up, as one undo step.
/// A cell's source laid out as Read draws the cell (R-K1g: markers hidden,
/// code in its face), so the editor looks like the cell and wraps where it
/// does (drive R4); `plain` is the face of unformatted text.
fn cell_job(src: &str, plain: &TextFormat, pal: &Palette, b: f32, t: &Typography) -> LayoutJob {
    // shortcut: the caret may rest inside a hidden marker here (a step of
    // zero pixels, R-K1g (3)); reuse the main editor's stops if that bites.
    // Parsed as a one-cell table, so the text is read as inline only.
    let wrapped = format!("| {src} |\n|---|\n");
    let mut rt = *t;
    rt.code_size = t.read_code_size;
    let lh = plain.line_height;
    let mut job = LayoutJob {
        text: src.to_owned(),
        ..Default::default()
    };
    for (r, s) in spans(&wrapped) {
        let (a, e) = (
            r.start.clamp(2, 2 + src.len()) - 2,
            r.end.clamp(2, 2 + src.len()) - 2,
        );
        if a >= e {
            continue;
        }
        let s = Style { table: false, ..s };
        // A space typed at either end is shown as it is typed.
        let f = if s.marker && !src[a..e].trim().is_empty() {
            hidden(lh.unwrap_or(0.0))
        } else if s == Style::default() || s.marker {
            plain.clone()
        } else {
            let mut f = live::format(s, pal, b, &rt);
            f.line_height = lh;
            f
        };
        job.sections.push(LayoutSection {
            leading_space: 0.0,
            wrap_indent: 0.0,
            byte_range: a.into()..e.into(),
            format: f,
        });
    }
    if src.is_empty() {
        // An empty cell still lays out one line in the cell's face, so its
        // box and caret keep a filled cell's height (round 21 N1).
        job.sections.push(LayoutSection {
            leading_space: 0.0,
            wrap_indent: 0.0,
            byte_range: 0.into()..0.into(),
            format: plain.clone(),
        });
    }
    job
}

fn table_cells(
    ui: &mut egui::Ui,
    doc: &mut Document,
    editor: Id,
    tables: &[TableDrawn],
    env: &Env,
    out: &egui::text_edit::TextEditOutput,
) {
    use crate::markdown::table;
    let ctx = ui.ctx().clone();
    let Some(mut c) = cell_edit(&ctx, editor) else {
        return;
    };
    let close =
        |ctx: &egui::Context| ctx.data_mut(|d| d.insert_temp::<Option<CellEdit>>(cell_id(), None));
    let Some(t) = tables.iter().find(|t| t.src.start == c.table) else {
        if !page_for(&ctx, doc.id, &doc.text)
            .drawn
            .iter()
            .any(|(r, _)| r.start == c.table)
        {
            close(&ctx);
        }
        return;
    };
    let end = t.src.start + doc.text[t.src.clone()].trim_end_matches(['\n', '\r']).len();
    // Malformed or wider than the column: the table is edited as text.
    let model = table::parse(&doc.text[t.src.start..end]).filter(|_| !t.wide);
    let Some(mut model) = model else {
        close(&ctx);
        edit_table_as_text(&ctx, editor, &doc.text, c.table);
        // The caret goes to the open row's first cell, so typing lands there (drive V2).
        let src = &doc.text[t.src.start..end];
        let line = if c.row == 0 { 0 } else { c.row + 1 };
        if let Some(l) = src.split_inclusive('\n').nth(line) {
            let start: usize = src.split_inclusive('\n').take(line).map(str::len).sum();
            let at = start + l.find('|').map_or(0, |p| p + 1);
            let at = at + usize::from(src[at..].starts_with(' '));
            set_caret(&ctx, editor, &doc.text, t.src.start + at);
        }
        return;
    };
    let Some(&(_, _, area)) = t.cells.iter().find(|(r, k, _)| (*r, *k) == (c.row, c.col)) else {
        close(&ctx);
        return;
    };
    let mut buf = c
        .buf
        .clone()
        .unwrap_or_else(|| model.rows[c.row][c.col].clone());
    c.numeric.get_or_insert_with(|| t.numeric.clone());
    // The editor draws the cell's face: the interface face in a lining
    // column, unless the cell is the header or bold or italic (R-Q11).
    let styled = ["**", "__", "*", "_"].iter().any(|m| buf.contains(m));
    let lining = c.row > 0 && !styled && t.lining.get(c.col) == Some(&true);
    // The drawn cell's alignment, so the text does not jump (R-Q16).
    let halign = match t.aligns.get(c.col) {
        Some(super::model::Align::Right) => egui::Align::Max,
        Some(super::model::Align::Center) => egui::Align::Center,
        _ => egui::Align::Min,
    };
    // The header is drawn bold, so its editor is too (round 22 N2, R-K1g).
    let face = match (lining, c.row == 0) {
        (true, _) => super::lining_font(env.settings.base_size),
        (false, true) => fonts::body_bold(env.settings.base_size),
        (false, false) => fonts::body(env.settings.base_size),
    };
    let field = cell_id().with("field");
    if std::mem::take(&mut c.select) {
        let mut st = egui::text_edit::TextEditState::load(&ctx, field).unwrap_or_default();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(buf.chars().count()),
        )));
        st.store(&ctx, field);
    }
    let focused = ctx.memory(|m| m.has_focus(field));
    // A click on the bar's Format word or popover keeps the cell and its
    // selection, so Bold there formats it (round 16 N1).
    let kept =
        egui::text_edit::TextEditState::load(&ctx, field).and_then(|s| s.cursor.char_range());
    let over_format = (ui.input(|i| i.pointer.interact_pos()))
        .is_some_and(|p| super::super::format::keeps_focus(&ctx, p));
    // The cell's menu was open last frame: an Escape now closed the menu
    // only, and the cell stays as it was (round 16 N2).
    let menu_key = field.with("menu-open");
    let menu_was = ctx.data(|d| d.get_temp::<bool>(menu_key)).unwrap_or(false);
    // Whether the caret sat on the field's first and last line last frame:
    // Up and Down leave the cell only from there, so a wrapped cell's lines
    // are still walked.
    let edge = ctx.data(|d| d.get_temp::<(bool, bool)>(field.with("edge")));
    let (first, last) = edge.unwrap_or_default();
    // The card's buttons, by id: focus there is still this cell's session.
    let card_ids = c.card_ids.clone();
    let mut ids = Vec::new();
    let in_card = ctx.memory(|m| m.focused().is_some_and(|f| card_ids.contains(&f)));
    // The keys are taken before the field sees them: Tab would move focus.
    let mut act = None;
    let mut to_card = false;
    if in_card && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        // Escape in the card goes back to the cell.
        c.focus = true;
    }
    // What the cell itself can take back or redo; a fresh cell has nothing,
    // so its Ctrl+Z steps the document, as the bar's Undo does (round 18 S2).
    let cell_hist = crate::text_menu::history(&ctx, field, &buf);
    let typed = c.orig.is_some();
    let doc_hist = crate::text_menu::history(&ctx, editor, c.orig.as_ref().unwrap_or(&doc.text));
    let route = |redo| hist_route(redo, cell_hist, doc_hist, typed);
    let enabled = (route(false) != Hist::Nothing, route(true) != Hist::Nothing);
    ctx.data_mut(|d| d.insert_temp(field.with("history"), enabled));
    let mut ask = None;
    if focused {
        ui.input_mut(|i| {
            // Shift+F10 or the Menu key: the card's actions, by keyboard
            // (R-K1g (1)(c), R-O1 rule 1).
            to_card = i.consume_key(egui::Modifiers::SHIFT, egui::Key::F10)
                || i.consume_key(egui::Modifiers::NONE, egui::Key::Menu);
            let cmd = egui::Modifiers::COMMAND;
            act = if i.consume_key(cmd | egui::Modifiers::SHIFT, egui::Key::Z)
                || i.consume_key(cmd, egui::Key::Y)
            {
                ask = Some(true);
                None
            } else if i.consume_key(cmd, egui::Key::Z) {
                ask = Some(false);
                None
            } else if i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab) {
                Some(CellMove::Prev)
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Tab) {
                Some(CellMove::Next)
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) {
                Some(CellMove::Down)
            } else if first && i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                Some(CellMove::Up)
            } else if last && i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                Some(CellMove::Down)
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
                (!menu_was).then_some(CellMove::Cancel)
            } else {
                None
            };
        });
    }
    // The cell's own context menu, with the card's actions (drive F6).
    crate::text_menu::set_cell_menu(&ctx, field, enabled);
    if act.is_none()
        && let Some(pick) = crate::text_menu::take_cell_pick(&ctx, field)
    {
        act = Some(pick.map_or(CellMove::AsText, CellMove::Table));
    }
    // Ctrl+Z or Ctrl+Y here, or Undo or Redo from the menu or the bar.
    if let Some(redo) = ask.or_else(|| crate::text_menu::take_cell_history(&ctx, field))
        && act.is_none()
    {
        match route(redo) {
            Hist::Cell => {
                if !redo && !cell_hist.1 {
                    c.top = Some(doc.text.clone());
                }
                crate::text_menu::step(&ctx, field, &mut buf, redo);
                c.focus = true;
            }
            Hist::Doc => act = Some(CellMove::History(redo)),
            Hist::Nothing => {}
        }
    }
    let b = env.settings.base_size;
    let lh = env.settings.typography.body_line_height;
    // The first column's text sits on the text edge:
    // its editor hangs its padding into the margin.
    let lead = if c.col == 0 { b * 0.7 } else { 0.0 };
    // The inner margin below is whole pixels; the Area gets the fraction back.
    let (px, py) = (b * 0.7 - 1.5, b * 0.4 - 1.5);
    let shown = egui::Area::new(cell_id().with("area"))
        .order(egui::Order::Foreground)
        .fixed_pos(area.min - vec2(lead, 0.0) + vec2(px.fract(), py.fract()))
        .show(&ctx, |ui| {
            let fill = ui.visuals().text_edit_bg_color();
            egui::Frame::new()
                .fill(fill)
                .stroke(crate::style::focus_stroke(env.pal))
                .corner_radius(crate::style::control(ui.visuals()))
                .inner_margin(egui::Margin::symmetric(px as i8, py as i8))
                .show(ui, |ui| {
                    let w = (area.width() + lead - 2.0 * b * 0.7).max(b);
                    // The Area remembers its last size; without this the editor
                    // keeps the width it had before the column grew.
                    ui.set_width(w);
                    // The drawn cell's line height, so the text does not jump.
                    let ink = ui.visuals().text_color();
                    let plain = egui::TextFormat {
                        font_id: face.clone(),
                        line_height: Some(b * lh),
                        color: ink,
                        ..Default::default()
                    };
                    let typo = env.settings.typography;
                    let mut lay = |ui: &egui::Ui, t: &dyn egui::TextBuffer, wrap: f32| {
                        let mut job = cell_job(t.as_str(), &plain, env.pal, b, &typo);
                        // The page's text spacing, as the drawn cell has it
                        // (R-Q4c, round 18 N2).
                        super::super::space_out(&mut job, &typo, b);
                        job.wrap.max_width = wrap;
                        let g = ui.fonts_mut(|f| {
                            super::super::seat_code(&mut job, f);
                            f.layout_job(job)
                        });
                        match lining {
                            true => super::seat_lining(ui.ctx(), g, b, lh),
                            false => g,
                        }
                    };
                    let o = egui::TextEdit::singleline(&mut buf)
                        .id(field)
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::ZERO)
                        .layouter(&mut lay)
                        // shortcut: a wrapped cell's lines stay left inside the
                        // aligned block; align each row if a long cell asks.
                        .align(egui::Align2([halign, egui::Align::Center]))
                        .desired_width(w)
                        // Tab moves between cells, never to the card: a key typed
                        // the frame after it still lands.
                        .lock_focus(true)
                        .show(ui);
                    // shortcut: the click maps through the raw Markdown galley, so
                    // in a cell with hidden markers the caret lands at the nearest
                    // source character; map through the drawn cell if it bites.
                    if let Some(p) = c.at.take() {
                        let mut st = o.state.clone();
                        let at = o.galley.cursor_from_pos(p - o.galley_pos);
                        st.cursor
                            .set_char_range(Some(egui::text::CCursorRange::one(at)));
                        st.store(ui.ctx(), field);
                    }
                    crate::text_menu::attach(ui, &o, &mut buf, false, false, None, false);
                    let end = egui::text::CCursor::new(o.galley.text().chars().count());
                    let cur = o.state.cursor.char_range().map_or(end, |r| r.primary);
                    let row = o.galley.layout_from_cursor(cur).row;
                    let edge = (row == 0, row + 1 >= o.galley.rows.len());
                    ui.data_mut(|d| d.insert_temp(field.with("edge"), edge));
                    let r = o.response;
                    if focused && over_format && !r.has_focus() {
                        let mut st = o.state;
                        st.cursor.set_char_range(kept);
                        st.store(ui.ctx(), field);
                        c.focus = true;
                    }
                    // Only when it lacks focus: a request resets the lock above.
                    if std::mem::take(&mut c.focus) && !r.has_focus() {
                        r.request_focus();
                    }
                    r
                })
                .inner
        });
    // The table card: row actions, column actions and the table as text,
    // in three groups, 13 px, wrapping inside the text column (design review).
    // The card scrolls with its table and, like the text, under the bar.
    let view = ui.clip_rect();
    #[cfg(test)]
    ctx.data_mut(|d| {
        d.insert_temp(cell_id().with("view"), view);
        d.insert_temp(cell_id().with("shown"), (shown.response.rect, area));
    });
    let room = (t.column - t.rect.left()).max(240.0);
    // R-Q27: a press on the card acts only if the pointer came onto it
    // beforehand; one that is not is a click away, to the text under it.
    let (hover, down, pressed) = ctx.input(|i| {
        let p = &i.pointer;
        (p.hover_pos(), p.any_down(), p.any_pressed())
    });
    // An unarmed press: the card is click-through and empty this frame, so
    // no button of it owns the release and the page, under the pointer
    // then, keeps the focus the click away gives it (round 19 S2).
    let mut through = false;
    if pressed {
        c.press_ok = c.armed && hover.is_some_and(|p| c.card.contains(p));
        if !c.press_ok && act.is_none() && hover.is_some_and(|p| c.card.contains(p)) {
            act = Some(CellMove::Close);
            through = true;
        }
    }
    let (press_ok, armed) = (c.press_ok, c.armed);
    let card = egui::Area::new(cell_id().with("card"))
        .order(egui::Order::Foreground)
        // Under the table, or under the cell editor when it runs lower.
        .fixed_pos(pos2(
            t.rect.left(),
            t.rect.bottom().max(shown.response.rect.bottom()) + 8.0,
        ))
        // It scrolls with its table, never pinned over other text.
        .constrain(false)
        .interactable(!through)
        .show(&ctx, |ui| {
            if through {
                return;
            }
            ui.set_clip_rect(view);
            egui::Frame::popup(ui.style())
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.set_max_width(room - 16.0);
                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                    ui.spacing_mut().button_padding = vec2(4.0, 4.0);
                    if !armed {
                        // A press would not act, so no hover invites one
                        // (round 19 N1).
                        let h = &mut ui.visuals_mut().widgets.hovered;
                        h.weak_bg_fill = egui::Color32::TRANSPARENT;
                        h.bg_stroke = egui::Stroke::NONE;
                    }
                    let items: Vec<_> = table::Action::ALL
                        .map(|(a, label)| (label, CellMove::Table(a)))
                        .into_iter()
                        .chain([("Edit table as text", CellMove::AsText)])
                        .collect();
                    let rule = ui.visuals().widgets.noninteractive.bg_stroke;
                    // Groups (row, column, as text) wrap whole, never a label,
                    // with a rule between groups on one row.
                    let font = egui::FontId::proportional(13.0);
                    let widths: Vec<f32> = ui.fonts_mut(|f| {
                        (items.iter())
                            .map(|(l, _)| {
                                let g = f.layout_no_wrap(
                                    (*l).into(),
                                    font.clone(),
                                    egui::Color32::WHITE,
                                );
                                g.size().x + 8.0 + 4.0
                            })
                            .collect()
                    });
                    let (mut seps, mut sep_y) = (Vec::new(), Vec::new());
                    let spans = [0..3, 3..6, 6..7];
                    let group = spans
                        .clone()
                        .map(|sp| 17.0 + sp.map(|i| widths[i]).sum::<f32>());
                    let breaks = card_breaks(group, room - 16.0);
                    ui.horizontal_wrapped(|ui| {
                        // egui trims a button's margin by its state's edge,
                        // which the card never draws; one edge width in every
                        // state, so focus or hover lifts no label (round 20 N1).
                        let w = &mut ui.visuals_mut().widgets;
                        let edge = w.inactive.bg_stroke.width;
                        for s in [&mut w.hovered, &mut w.active, &mut w.open] {
                            s.bg_stroke.width = edge;
                        }
                        let mut x = 0.0;
                        for (g, span) in spans.into_iter().enumerate() {
                            let w = group[g];
                            if breaks[g] {
                                ui.end_row();
                                x = 0.0;
                            }
                            if x > 0.0 {
                                let gap = 17.0 - ui.spacing().item_spacing.x;
                                let (r, _) =
                                    ui.allocate_exact_size(vec2(gap, 1.0), egui::Sense::hover());
                                seps.push(r.center().x - ui.spacing().item_spacing.x / 2.0);
                            }
                            x += w;
                            for i in span {
                                let (label, m) = items[i];
                                let r = ui
                                    .push_id(i, |ui| {
                                        // One size focused or not, so focus
                                        // moves no label (round 19 N2, 20 N1).
                                        let b = crate::style::button_look(ui, label, false)
                                            .frame_when_inactive(false)
                                            .min_size(vec2(widths[i], 0.0))
                                            .wrap_mode(egui::TextWrapMode::Extend);
                                        crate::style::show_button(ui, b)
                                    })
                                    .inner;
                                ids.push(r.id);
                                if to_card && i == 0 {
                                    r.request_focus();
                                }
                                // Enter or Space on a focused button is always armed.
                                let by_key = !r.clicked_by(egui::PointerButton::Primary);
                                if r.clicked() && (press_ok || by_key) {
                                    act = Some(m);
                                }
                                if seps.len() > sep_y.len() {
                                    sep_y.push(r.rect.shrink2(vec2(0.0, 5.0)).y_range());
                                }
                            }
                        }
                    });
                    for (x, y) in seps.into_iter().zip(sep_y.drain(..)) {
                        ui.painter().vline(x, y, rule);
                    }
                });
        });
    super::super::format::keep_focus_over(&ctx, "table-card", Some(card.response.rect));
    if c.settle > 0 {
        // Opened or moved: show the cell and the card S2 clear of the view's
        // edges, as the find bar floats S2 clear of the bar (R-T2).
        c.settle -= 1;
        let gap = crate::style::S2;
        let shown = Rect::from_x_y_ranges(
            card.response.rect.x_range(),
            area.top() - gap..=card.response.rect.bottom() + gap,
        );
        ui.scroll_to_rect(shown, None);
    }
    let resp = shown.inner;
    let over_card = ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|p| c.card.contains(p));
    let in_card = in_card || to_card;
    // The cell's menu takes the keys while it is open; the cell stays.
    let menu = egui::Popup::is_id_open(&ctx, egui::Popup::default_response_id(&resp));
    ctx.data_mut(|d| d.insert_temp(menu_key, menu));
    if act.is_none() && !menu && menu_was {
        c.focus = true;
    } else if act.is_none() && resp.lost_focus() && !menu {
        // egui drops a field's focus on Escape before the key reaches us;
        // Escape leaves even with the pointer resting on the card (drive
        // test R6), a click there keeps the cell.
        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if escape {
            act = Some(CellMove::Cancel);
        } else if !over_card && !in_card && !over_format {
            act = Some(CellMove::Close);
        } else if !in_card {
            // A click on the card that is no action gives the cell its
            // focus back (round 15 S1).
            c.focus = true;
        }
    }
    // Neither the cell nor the card holds the focus: a click away (R-Q10).
    let held = c.focus || in_card || menu || ctx.memory(|m| m.has_focus(field));
    if act.is_none() && !held {
        act = Some(CellMove::Close);
    }
    // Armed by a move onto the card, not by the card appearing or moving
    // under a resting pointer (R-Q27). Only its place counts: a hovered
    // button may change its width.
    let new = card.response.rect;
    let on = hover.is_some_and(|p| new.contains(p));
    c.armed = on && new.min == c.card.min && (c.armed || (!down && hover != c.last_hover));
    c.last_hover = hover;
    c.card = card.response.rect;
    c.card_ids = ids;
    let Some(act) = act else {
        // Typed text goes into the document now, so it is saved, counted as
        // unsaved and kept by recovery; the table relays out with it, so
        // the column widens as it is typed, so the editor never spills over the rows below.
        if model.rows[c.row][c.col] != table::cell_text(&buf) {
            let mut m = model.clone();
            m.set(c.row, c.col, &buf);
            let written = m.write_over(&doc.text[t.src.start..end]);
            if written != doc.text[t.src.start..end] {
                if !doc.is_dirty() {
                    c.orig = None;
                }
                c.orig.get_or_insert_with(|| doc.text.clone());
                doc.text.replace_range(t.src.start..end, &written);
            }
        }
        c.buf = Some(buf);
        ctx.data_mut(|d| d.insert_temp(cell_id(), Some(c)));
        return;
    };
    // Saved text is never taken back (round-2 drive N2).
    if !doc.is_dirty() {
        c.orig = None;
    }
    if let CellMove::History(redo) = act {
        // Nothing left to take back in the cell: what it holds is what it
        // was entered with, so the document before its typing is the same.
        if let Some(orig) = c.orig.take() {
            doc.text = orig;
        }
        // The cell's undone typing stays a step to redo, after the one this
        // takes back (round 19 S1's two steps, round 22 N3).
        if let Some(top) = c.top.take().filter(|_| !redo && cell_hist.1) {
            crate::text_menu::keep_redo(&ctx, editor, &doc.text, top);
        }
        crate::text_menu::step(&ctx, editor, &mut doc.text, redo);
        if let Some((r, k)) = c.back.take().filter(|_| !redo) {
            (c.row, c.col) = (r, k);
        }
        // The same cell opens again if the table still has it.
        let still = page::parse(&doc.text)
            .drawn
            .iter()
            .find(|(r, _)| r.start == c.table)
            .and_then(|(r, _)| table::parse(doc.text[r.clone()].trim_end_matches(['\n', '\r'])))
            .is_some_and(|m| c.row < m.rows.len() && c.col < m.columns());
        if still {
            c.buf = None;
            c.numeric = None;
            c.focus = true;
            c.settle = 3;
            ctx.data_mut(|d| d.insert_temp(cell_id(), Some(c)));
            fresh_field(&ctx);
        } else {
            close(&ctx);
            ctx.memory_mut(|m| m.request_focus(editor));
        }
        return;
    }
    if act == CellMove::Cancel {
        if let Some(orig) = c.orig.take() {
            // One undo step brings the typing back.
            let at = c.table.min(orig.len());
            source::commit(&ctx, editor, doc, orig, at, at);
        }
        close(&ctx);
        set_caret(&ctx, editor, &doc.text, c.table);
        ctx.memory_mut(|m| m.request_focus(editor));
        return;
    }
    // What the cell held before it was typed into: written once, as one undo step.
    let mut typed = c.orig.take();
    // A card or menu action is a step apart from the typing before it, so
    // undoing the action keeps the typing (round 19 S1).
    if matches!(act, CellMove::Table(_) | CellMove::AsText)
        && let Some(orig) = typed.take()
    {
        let now = std::mem::replace(&mut doc.text, orig);
        source::commit(&ctx, editor, doc, now, c.table, c.table);
    }
    let before = model.clone();
    model.set(c.row, c.col, &buf);
    let (rows, cols) = (model.rows.len(), model.columns());
    let (mut row, mut col) = (c.row, c.col);
    let mut leave = false;
    match act {
        CellMove::Next if col + 1 < cols => col += 1,
        CellMove::Next if row + 1 < rows => (row, col) = (row + 1, 0),
        CellMove::Next => {
            model.insert_row(rows);
            (row, col) = (rows, 0);
        }
        CellMove::Prev if col > 0 => col -= 1,
        CellMove::Prev if row > 0 => (row, col) = (row - 1, cols - 1),
        CellMove::Prev => {}
        CellMove::Up if row > 0 => row -= 1,
        CellMove::Up => {}
        CellMove::Down if row + 1 < rows => row += 1,
        CellMove::Down
        | CellMove::Close
        | CellMove::Cancel
        | CellMove::AsText
        | CellMove::History(_) => leave = true,
        CellMove::Table(a) => {
            (row, col) = model.apply(a, row, col);
            // Columns moved or changed: class them afresh.
            c.numeric = None;
        }
    }
    // Only a change rewrites the table; a visit leaves its source alone.
    let changed = model != before || typed.is_some();
    let written = if changed {
        model.write_over(&doc.text[t.src.start..end])
    } else {
        doc.text[t.src.start..end].to_owned()
    };
    // Leaving puts the caret on the line after the table, in the same step;
    // a click away puts it where the click landed (round 16 S1).
    let after = c.table + written.len() + 1;
    let clicked = (act == CellMove::Close)
        .then(|| {
            ctx.input(|i| {
                let p = &i.pointer;
                (p.primary_down() || p.primary_released())
                    .then(|| p.interact_pos())
                    .flatten()
            })
        })
        .flatten()
        .filter(|p| out.response.rect.contains(*p) && out.galley.text() == doc.text)
        .map(|p| {
            byte_of(
                &doc.text,
                out.galley.cursor_from_pos(p - out.galley_pos).index.0,
            )
        })
        .filter(|&at| at < t.src.start || at >= end)
        .map(|at| match at >= end {
            true => at + written.len() - (end - t.src.start),
            false => at,
        });
    let caret = if let Some(at) = clicked {
        at
    } else if leave && act != CellMove::AsText {
        after
    } else {
        c.table
    };
    if changed {
        let mut text = doc.text.clone();
        text.replace_range(t.src.start..end, &written);
        let caret = caret.min(text.len());
        if let Some(orig) = typed {
            doc.text = orig;
        }
        source::commit(&ctx, editor, doc, text, caret, caret);
    } else {
        set_caret(&ctx, editor, &doc.text, caret.min(doc.text.len()));
    }
    if act == CellMove::AsText {
        close(&ctx);
        edit_table_as_text(&ctx, editor, &doc.text, c.table);
        ctx.memory_mut(|m| m.request_focus(editor));
    } else if leave {
        close(&ctx);
        ctx.memory_mut(|m| m.request_focus(editor));
    } else {
        c.back = matches!(act, CellMove::Table(_)).then_some((c.row, c.col));
        c.row = row;
        c.col = col;
        c.buf = None;
        c.focus = true;
        c.select = matches!(act, CellMove::Next | CellMove::Prev);
        c.at = None;
        c.settle = 3;
        ctx.data_mut(|d| d.insert_temp(cell_id(), Some(c)));
        fresh_field(&ctx);
    }
}

/// Whether an image's card or a table cell's card is open over `editor`:
/// a link's hover card then waits.
pub fn card_open(ctx: &egui::Context, editor: Id) -> bool {
    card_line(ctx, editor).is_some() || cell_edit(ctx, editor).is_some()
}

/// Puts the caret of `editor` at byte `at` of `text`, writing nothing.
fn set_caret(ctx: &egui::Context, editor: Id, text: &str, at: usize) {
    let mut st = egui::text_edit::TextEditState::load(ctx, editor).unwrap_or_default();
    let ch = egui::text::CCursor::new(text[..at].chars().count());
    st.cursor
        .set_char_range(Some(egui::text::CCursorRange::one(ch)));
    st.store(ctx, editor);
}

/// The image card being shown: the editor, the image line's start, its two
/// fields and whether the first still wants focus.
#[derive(Clone, Debug, PartialEq)]
struct ImageCard {
    editor: Id,
    line: usize,
    fields: Option<(String, String)>,
    focus: bool,
}

fn image_card_id() -> Id {
    Id::unique("read-image-card")
}

/// The line start of the image whose card is open over `editor`.
fn card_line(ctx: &egui::Context, editor: Id) -> Option<usize> {
    ctx.data(|d| d.get_temp::<Option<ImageCard>>(image_card_id()))
        .flatten()
        .filter(|c| c.editor == editor)
        .map(|c| c.line)
}

/// Opens the card of the image whose line starts at byte `line`: a click
/// on the picture, Ctrl+K on its stop, or "Image details" (R-K1g (5)).
pub fn open_image_card(ctx: &egui::Context, editor: Id, line: usize) {
    let c = ImageCard {
        editor,
        line,
        fields: None,
        focus: true,
    };
    ctx.data_mut(|d| d.insert_temp(image_card_id(), Some(c)));
}

/// The image card under its picture: description and address fields and
/// Remove. Enter writes the line back as one undo step; Escape, or the caret
/// leaving the image, closes it.
fn image_card(
    ui: &mut egui::Ui,
    doc: &mut Document,
    editor: Id,
    caret: Option<usize>,
    images: &[(Range<usize>, Rect)],
) {
    let ctx = ui.ctx().clone();
    let key = image_card_id();
    let Some(mut c) = ctx
        .data(|d| d.get_temp::<Option<ImageCard>>(key))
        .flatten()
        .filter(|c| c.editor == editor)
    else {
        return;
    };
    let close =
        |ctx: &egui::Context| ctx.data_mut(|d| d.insert_temp::<Option<ImageCard>>(key, None));
    let Some((line, rect)) = images.iter().find(|(r, _)| r.start == c.line).cloned() else {
        // Off screen: keep it unless the line is gone.
        if !page_for(&ctx, doc.id, &doc.text)
            .drawn
            .iter()
            .any(|(r, _)| r.start == c.line)
        {
            close(&ctx);
        }
        return;
    };
    let fields_open = ctx.memory(|m| {
        m.focused()
            .is_some_and(|f| f == key.with("alt") || f == key.with("src"))
    });
    if !fields_open && !c.focus && caret.is_none_or(|b| !(line.start <= b && b < line.end)) {
        close(&ctx);
        return;
    }
    let (alt, src) = c.fields.clone().unwrap_or_else(|| {
        match page::parse(&doc.text)
            .drawn
            .into_iter()
            .find(|(r, _)| r.start == c.line)
        {
            Some((_, Drawn::Image { src, alt })) => (alt, src),
            _ => Default::default(),
        }
    });
    let (mut alt, mut src) = (alt, src);
    let mut commit = false;
    let mut remove = false;
    let mut cancel = false;
    let shown = egui::Area::new(key.with("area"))
        .order(egui::Order::Foreground)
        .fixed_pos(rect.left_bottom() + vec2(0.0, 8.0))
        .show(&ctx, |ui| {
            egui::Frame::popup(ui.style())
                .inner_margin(12.0)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 12.0);
                    // A 12 px muted caption 4 px over each field: the hint
                    // goes once a field is filled (design review).
                    let field = |ui: &mut egui::Ui, buf: &mut String, id: &str, hint: &str| {
                        let muted = ui.visuals().weak_text_color();
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            ui.label(egui::RichText::new(hint).size(12.0).color(muted));
                            crate::style::field(
                                ui,
                                egui::TextEdit::singleline(buf)
                                    .id(key.with(id))
                                    .desired_width(280.0),
                            )
                            .response
                            .response
                        })
                        .inner
                    };
                    let a = field(ui, &mut alt, "alt", "Description");
                    if std::mem::take(&mut c.focus) {
                        a.request_focus();
                    }
                    let s = field(ui, &mut src, "src", "Address");
                    let (enter, escape) = ui.input(|i| {
                        (
                            i.key_pressed(egui::Key::Enter),
                            i.key_pressed(egui::Key::Escape),
                        )
                    });
                    commit = enter && (a.lost_focus() || s.lost_focus());
                    cancel = escape;
                    ui.horizontal(|ui| {
                        remove = crate::style::button(ui, "Remove", false).clicked();
                    });
                });
        });
    super::super::format::keep_focus_over(&ctx, "image-card", Some(shown.response.rect));
    if remove || commit {
        let t = if remove {
            let e = crate::markdown::enter::drawn_key(
                &doc.text,
                line.start,
                crate::markdown::enter::DrawnKey::Remove,
            );
            e.map(|e| {
                let mut t = doc.text.clone();
                t.replace_range(e.range, &e.with);
                (t, e.caret)
            })
        } else {
            let body = doc.text[line.clone()].trim_end_matches(['\n', '\r']).len();
            let mut t = doc.text.clone();
            t.replace_range(
                line.start..line.start + body,
                &crate::markdown::link::image(&alt, &src),
            );
            Some((t, line.start))
        };
        if let Some((t, at)) = t {
            source::commit(&ctx, editor, doc, t, at, at);
        }
        close(&ctx);
        ctx.memory_mut(|m| m.request_focus(editor));
    } else if cancel {
        close(&ctx);
        ctx.memory_mut(|m| m.request_focus(editor));
    } else {
        c.fields = Some((alt, src));
        ctx.data_mut(|d| d.insert_temp(key, Some(c)));
    }
}

/// Ticks or clears the task box whose `[` is at `byte`, as one undo step.
fn toggle_task(ctx: &egui::Context, doc: &mut Document, byte: usize, done: bool) {
    if doc.read_only || doc.text.as_bytes().get(byte) != Some(&b'[') {
        return;
    }
    let id = editor_id(doc);
    let mut st = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let cursor = st.cursor.char_range().unwrap_or_default();
    let mut undo = st.undoer();
    undo.add_undo(&(cursor, doc.text.clone()));
    doc.text
        .replace_range(byte + 1..byte + 2, if done { " " } else { "x" });
    undo.add_undo(&(cursor, doc.text.clone()));
    st.set_undoer(undo);
    st.store(ctx, id);
}

/// Links: in a block that is not revealed a click opens them as Read does; in
/// the revealed block Ctrl+click does (R-K1a). With markers `hidden` (R-K1g
/// (5)) a plain click places the caret and Ctrl+click opens.
fn links(
    ui: &egui::Ui,
    doc: &Document,
    out: &egui::text_edit::TextEditOutput,
    c: &Cached,
    id: Id,
    hidden: bool,
) {
    let Some(pos) = out.response.hover_pos() else {
        return;
    };
    let Some(ci) = super::super::char_at(&out.galley, pos - out.galley_pos) else {
        return;
    };
    let at = byte_of(&doc.text, ci);
    let Some((_, url)) = c.page.links.iter().find(|(r, _)| r.contains(&at)) else {
        return;
    };
    let revealed = hidden || c.reveal.iter().any(|r| r.contains(&at));
    if revealed && !ui.input(|i| i.modifiers.command) {
        return;
    }
    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    if out.response.clicked() {
        if is_web(url) {
            ui.ctx().open_url(OpenUrl::new_tab(url));
        } else if let Some(p) = super::super::format::local_target(doc, url) {
            super::super::format::request_open(ui.ctx(), p);
        }
        if !revealed {
            ui.ctx().memory_mut(|m| m.surrender_focus(id));
        }
    }
}

/// The Read job for `text` with nothing revealed: for measuring a line's
/// width (R-K1b) and for the benchmark.
pub fn plain_job(
    text: &str,
    pal: &Palette,
    b: f32,
    t: &Typography,
    measure: &mut dyn FnMut(&str, &FontId) -> f32,
) -> LayoutJob {
    let page = page::parse(text);
    let reserve = HashMap::new();
    let inp = Inputs {
        page: &page,
        reveal: &[],
        reserve: &reserve,
        reflow: false,
    };
    job(text, &inp, pal, b, t, measure).0
}

/// No caret stop that Read does not show (R-K1e, R-K1f). Caret positions
/// that draw at the same place (either side of hidden markers) form a group;
/// a caret in a group rests at its first position, so typing takes the format
/// of the text before it, as in a word processor, or at its last when the
/// group starts a line (after an item's marker, a heading's `#`). A step that
/// stayed inside its group goes on to the next visible character. Positions
/// inside a link are passed over when the group has one outside (R-K1g (3)(b)).
fn settle(
    ctx: &egui::Context,
    id: Id,
    galley: &egui::Galley,
    before: Option<egui::text::CCursorRange>,
    text: &str,
    page: &Page,
    tables: bool,
) {
    use egui::text::{CCursor, CCursorRange};
    let Some(mut st) = egui::text_edit::TextEditState::load(ctx, id) else {
        return;
    };
    let Some(r) = st.cursor.char_range() else {
        return;
    };
    if before == Some(r) {
        return;
    }
    let n = galley.end().index.0;
    let pos = |i: usize| galley.pos_from_cursor(CCursor::new(i));
    // The row holding char `i`: its first position, its last (before any
    // newline), and whether it starts a line.
    let row = |i: usize| {
        let mut start = 0;
        let mut line = true;
        for r in &galley.rows {
            let end = start + r.char_count_excluding_newline().0;
            if i <= end {
                return (start, end, line);
            }
            start += r.char_count_including_newline().0;
            line = r.ends_with_newline;
        }
        (start, start, line)
    };
    // A hidden glyph can still shift the next by a fraction of a pixel.
    let same = |a: egui::Rect, b: egui::Rect| (a.left() - b.left()).abs() < 1.0;
    let group = |i: usize| {
        let (lo, hi, line) = row(i);
        let p = pos(i);
        let mut s = i;
        while s > lo && same(pos(s - 1), p) {
            s -= 1;
        }
        let mut e = i;
        while e < hi && same(pos(e + 1), p) {
            e += 1;
        }
        (s, e, line && s == lo)
    };
    let in_link = |i: usize| {
        let b = byte_of(text, i);
        page.links.iter().any(|(r, _)| r.start < b && b < r.end)
    };
    // Never inside a grapheme cluster, whose positions draw at one place too
    // (NEW-2).
    let edge = |i: usize| {
        let b = byte_of(text, i);
        crate::markdown::format::cluster_edge(text, b, true) == b
    };
    let rest = |i: usize| {
        let (s, e, first) = group(i);
        let mut outside = (s..=e).filter(|&k| !in_link(k) && edge(k));
        let pick = if first {
            outside.next_back()
        } else {
            outside.next()
        };
        pick.unwrap_or(if first { e } else { s })
    };
    let old = before.map(|b| b.primary.index.0);
    let mut at = r.primary.index.0;
    // Fence lines are not stops (R-K1g (3)(b)): go on past them the way the
    // caret was moving.
    let fence = |i: usize| {
        let b = byte_of(text, i);
        page.fences
            .iter()
            .find(|f| f.start <= b && b < f.end)
            .cloned()
    };
    let chars = |b: usize| text[..b].chars().count();
    let forward = old.is_none_or(|o| at > o);
    let mut moved = false;
    while let Some(f) = fence(at) {
        let next = if forward {
            (f.end < text.len()).then(|| chars(f.end))
        } else {
            (f.start > 0).then(|| chars(f.start - 1))
        };
        match next {
            Some(n) if n != at => {
                at = n;
                moved = true;
            }
            _ => break,
        }
    }
    // A table is one stop, at its start (R-K1g (5)); from there a move goes
    // on past it.
    let table = |i: usize| {
        let b = byte_of(text, i);
        (page.drawn.iter())
            .find(|(r, d)| tables && *d == Drawn::Table && r.start <= b && b < r.end)
            .map(|(r, _)| r.clone())
    };
    if let Some(t) = table(at) {
        let from = old.and_then(table).is_some_and(|o| o == t);
        let target = match (from, forward) {
            (false, _) => t.start,
            (true, true) => t.end.min(text.len()),
            (true, false) => t.start.saturating_sub(1),
        };
        // The stop is the table's start itself, not its hidden row's end.
        let at = chars(target);
        if at != r.primary.index.0 {
            let c = CCursor::new(at);
            let range = if r.is_empty() {
                CCursorRange::one(c)
            } else {
                CCursorRange::two(r.secondary, c)
            };
            st.cursor.set_char_range(Some(range));
            st.store(ctx, id);
            ctx.request_repaint();
        }
        return;
    }
    let (s, e, _) = group(at);
    if s == e && !moved {
        return;
    }
    at = match old {
        Some(o) if (s..=e).contains(&o) && at > o && e < n => rest(e + 1),
        Some(o) if (s..=e).contains(&o) && at < o && s > 0 => rest(s - 1),
        _ => rest(at),
    };
    if at == r.primary.index.0 {
        return;
    }
    let primary = CCursor::new(at);
    let range = if r.is_empty() {
        CCursorRange::one(primary)
    } else {
        CCursorRange::two(r.secondary, primary)
    };
    st.cursor.set_char_range(Some(range));
    st.store(ctx, id);
    ctx.request_repaint();
}
