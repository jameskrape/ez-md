//! Word-like formatting commands as Markdown edits (R-K1f, R-K1g): bold,
//! italic, strikethrough and inline code on a selection, and block types on
//! the blocks a selection touches. Every edit obeys R-K1g's law: the visible
//! text never changes and no marker is left showing; an edit that would break
//! it is narrowed or refused.

use super::page;
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use std::ops::Range;

/// A formatting command, as a shortcut or the surface runs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Inline(Inline),
    Block(Block),
    Link,
    ToggleTask,
}

/// An inline format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inline {
    Bold,
    Italic,
    Strike,
    Code,
}

impl Inline {
    /// The marker a command writes.
    fn mark(self) -> &'static str {
        match self {
            Inline::Bold => "**",
            Inline::Italic => "*",
            Inline::Strike => "~~",
            Inline::Code => "`",
        }
    }

    /// The name the bar shows ("Bold on").
    pub fn name(self) -> &'static str {
        match self {
            Inline::Bold => "Bold",
            Inline::Italic => "Italic",
            Inline::Strike => "Strikethrough",
            Inline::Code => "Inline code",
        }
    }
}

/// A run of one format: its opening and closing markers, in bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub open: Range<usize>,
    pub close: Range<usize>,
}

impl Run {
    fn content(&self) -> Range<usize> {
        self.open.end..self.close.start
    }
}

#[cfg(test)]
thread_local! {
    /// Whole-text scans on this thread, so a test can prove a frame skips them.
    pub static SCANS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Bytes those scans read.
    pub static SCANNED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn parser(text: &str) -> impl Iterator<Item = (Event<'_>, Range<usize>)> {
    #[cfg(test)]
    SCANS.with(|n| n.set(n.get() + 1));
    #[cfg(test)]
    SCANNED.with(|n| n.set(n.get() + text.len()));
    Parser::new_ext(text, crate::views::read::model::OPTIONS).into_offset_iter()
}

/// The runs of `kind` in `text`.
pub fn runs(text: &str, kind: Inline) -> Vec<Run> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    for (ev, r) in parser(text) {
        let n = match (&ev, kind) {
            (Event::Start(Tag::Strong), Inline::Bold) => 2,
            (Event::Start(Tag::Emphasis), Inline::Italic) => 1,
            (Event::Start(Tag::Strikethrough), Inline::Strike) => {
                if b[r.start..].starts_with(b"~~") {
                    2
                } else {
                    1
                }
            }
            (Event::Code(_), Inline::Code) => {
                let ticks = b[r.clone()].iter().take_while(|&&c| c == b'`').count();
                let inner = &text[r.start + ticks..r.end - ticks];
                // One space each side is stripped when both are there.
                let pad = usize::from(
                    inner.len() > 2
                        && inner.starts_with(' ')
                        && inner.ends_with(' ')
                        && !inner.trim().is_empty(),
                );
                out.push(Run {
                    open: r.start..r.start + ticks + pad,
                    close: r.end - ticks - pad..r.end,
                });
                continue;
            }
            _ => continue,
        };
        if r.len() >= 2 * n {
            out.push(Run {
                open: r.start..r.start + n,
                close: r.end - n..r.end,
            });
        }
    }
    out
}

/// Every run and link as (its whole source, its shown text).
fn whole_and_shown(text: &str) -> Vec<(Range<usize>, Range<usize>)> {
    let kinds = [Inline::Bold, Inline::Italic, Inline::Strike, Inline::Code];
    let mut all: Vec<(Range<usize>, Range<usize>)> = (kinds.iter())
        .flat_map(|k| runs(text, *k))
        .map(|r| (r.open.start..r.close.end, r.content()))
        .collect();
    for (r, _) in crate::markdown::page::parse(text).links {
        if let Some(m) = text[r.clone()]
            .rfind("](")
            .filter(|_| text[r.clone()].starts_with('['))
        {
            all.push((r.clone(), r.start + 1..r.start + m));
        }
    }
    all
}

/// The shown text that owns `a..b` when it lies only in a run's markers or
/// a link's address, hidden in Read (R-K1g (6)); `None` when the range shows.
pub fn hidden_owner(text: &str, a: usize, b: usize) -> Option<Range<usize>> {
    whole_and_shown(text)
        .into_iter()
        .filter(|(w, s)| {
            let outside = b <= s.start || a >= s.end;
            w.start <= a && b <= w.end && outside && !s.is_empty()
        })
        .min_by_key(|(w, _)| w.len())
        .map(|(_, s)| s)
}

/// The bytes Copy and Cut take for the selection `a..b` where markers are
/// hidden: a run (or link) whose whole visible text is selected comes with
/// its markers, so it pastes back formatted (R-K1g (3)(g)).
pub fn copy_range(text: &str, a: usize, b: usize) -> (usize, usize) {
    let (mut lo, mut hi) = (a.min(b), a.max(b));
    if lo == hi {
        return (lo, hi);
    }
    let all = whole_and_shown(text);
    // Widening can complete an outer run, so go round until nothing moves.
    loop {
        let before = (lo, hi);
        for (full, inner) in &all {
            if !inner.is_empty() && lo <= inner.start && inner.end <= hi {
                lo = lo.min(full.start);
                hi = hi.max(full.end);
            }
        }
        if (lo, hi) == before {
            return (lo, hi);
        }
    }
}

/// What a reader sees: the text of every text, code and break event, so two
/// sources that show the same thing give the same string.
pub fn visible(text: &str) -> String {
    let mut s = String::new();
    for (ev, _) in parser(text) {
        match ev {
            Event::Text(t) | Event::Code(t) | Event::InlineHtml(t) | Event::Html(t) => {
                s.push_str(&t)
            }
            Event::SoftBreak => s.push(' '),
            Event::HardBreak => s.push('\n'),
            Event::End(TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item) => s.push('\n'),
            Event::TaskListMarker(done) => s.push(if done { 'x' } else { 'o' }),
            _ => {}
        }
    }
    s
}

/// Byte flags: shown as text (in a text event), and inside a run of `kind`.
fn flags(text: &str, kind: Inline) -> (Vec<bool>, Vec<bool>, Vec<Run>) {
    let mut shown = vec![false; text.len()];
    for (ev, r) in parser(text) {
        if let Event::Text(_) = ev {
            shown[r].iter_mut().for_each(|x| *x = true);
        }
    }
    let rs = runs(text, kind);
    let mut has = vec![false; text.len()];
    for run in &rs {
        let c = run.content();
        if kind == Inline::Code {
            shown[c.clone()].iter_mut().for_each(|x| *x = true);
        }
        has[c].iter_mut().for_each(|x| *x = true);
    }
    (shown, has, rs)
}

/// An edit: delete `del` bytes at `at`, then insert `ins` there.
type Ed = (usize, usize, String);

fn apply(text: &str, mut eds: Vec<Ed>, a: usize, b: usize) -> (String, usize, usize) {
    eds.sort_by_key(|e| (e.0, e.1));
    let mut out = text.to_owned();
    for (at, del, ins) in eds.iter().rev() {
        out.replace_range(*at..at + del, ins);
    }
    // The selection keeps what it covered: an insert at its start goes
    // before it, one at its end after it.
    let map = |p: usize, end: bool| {
        let mut q = p as isize;
        for (at, del, ins) in &eds {
            if *at < p || (*at == p && !end && *del == 0) {
                q += ins.len() as isize - (*del).min(p - at) as isize;
            }
        }
        q.max(0) as usize
    };
    let (lo, hi) = (a.min(b), a.max(b));
    // A bare caret stays bare: it moves past an insert at it (drive F1).
    let (nlo, nhi) = (map(lo, false), map(hi, lo < hi));
    if a <= b {
        (out, nlo, nhi)
    } else {
        (out, nhi, nlo)
    }
}

/// Toggles `kind` over the selection `a..b` (bytes) the way a word processor
/// does: when every selected visible character has it, it goes; otherwise
/// all of them get it. Returns the new text and selection, or `None` when no
/// edit keeps the visible text (R-K1g's law).
#[cfg(test)]
pub fn inline(text: &str, a: usize, b: usize, kind: Inline) -> Option<(String, usize, usize)> {
    inline_in(text, &page::parse(text), a, b, kind)
}

/// A caret at the very end of the text, after a last line with no newline,
/// is in that line's block (drive F2).
fn at_end(l: &Range<usize>, lo: usize, len: usize) -> bool {
    lo == len && l.end == len && l.end > l.start
}

/// The prose blocks (not code) that `lo..hi` touches.
fn touched(p: &page::Page, lo: usize, hi: usize) -> Vec<Range<usize>> {
    p.leaves
        .iter()
        .filter(|l| l.start < hi.max(lo + 1) && lo < l.end)
        .filter(|l| !p.code.iter().any(|c| c.start <= l.start && l.end <= c.end))
        .cloned()
        .collect()
}

/// The lines of the one block `lo..hi` lies in, when they read alone as that
/// same block; otherwise the whole text. Inline formats never cross a block,
/// so a command scans and checks only these (R-K1g: "reparses the blocks it
/// touched"). A reference definition anywhere could change how the lines
/// read, so then it is the whole text too.
fn own_lines(text: &str, p: &page::Page, lo: usize, hi: usize) -> (usize, usize) {
    let whole = (0, text.len());
    let Ok([l]) = <[Range<usize>; 1]>::try_from(touched(p, lo, hi)) else {
        return whole;
    };
    // A leaf may carry the blank line after it; its lines end at its text.
    let end = l.start + text[l.clone()].trim_end_matches(['\n', '\r']).len();
    let s = text[..l.start].rfind('\n').map_or(0, |i| i + 1);
    let e = text[end..].find('\n').map_or(text.len(), |i| end + i);
    if text.contains("]:") {
        return whole;
    }
    let lines = &text[s..e];
    let q = page::parse(lines);
    // A leaf at the slice's end loses its newline; compare without it.
    let bare =
        |r: &Range<usize>| r.start..r.start + lines[r.clone()].trim_end_matches(['\n', '\r']).len();
    let leaf = l.start - s..end - s;
    let code = q
        .code
        .iter()
        .any(|c| c.start <= leaf.start && leaf.end <= c.end);
    let same = q.leaves.len() == 1 && bare(&q.leaves[0]) == leaf;
    if same && !code { (s, e) } else { whole }
}

/// [`inline`] with the page of `text` already parsed.
pub fn inline_in(
    text: &str,
    p: &page::Page,
    a: usize,
    b: usize,
    kind: Inline,
) -> Option<(String, usize, usize)> {
    let (lo, hi) = (a.min(b), a.max(b));
    // A selection across blocks applies block by block.
    let leaves = touched(p, lo, hi);
    if leaves.len() > 1 {
        let all = leaves
            .iter()
            .all(|l| state(text, lo.max(l.start), hi.min(l.end), kind) != Some(false));
        let mut t = text.to_owned();
        let (mut na, mut nb) = (a, b);
        for l in leaves.iter().rev() {
            let (s, e) = (lo.max(l.start), hi.min(l.end));
            let want_off = all;
            if state(&t, s, e, kind).is_some_and(|on| on == want_off)
                && let Some((t2, _, _)) = one(&t, s, e, kind)
            {
                let d = t2.len() as isize - t.len() as isize;
                if na >= e {
                    na = (na as isize + d) as usize;
                }
                if nb >= e {
                    nb = (nb as isize + d) as usize;
                }
                t = t2;
            }
        }
        return (t != text).then_some((t, na, nb));
    }
    let (s, e) = own_lines(text, p, lo, hi);
    let block = &text[s..e];
    let (mut lo, mut hi) = (lo.clamp(s, e) - s, hi.clamp(s, e) - s);
    // Trim to word-safe bounds; then narrow past punctuation if the law fails.
    for _ in 0..4 {
        if let Some((t, x, y)) = one(block, lo, hi, kind) {
            let r = (format!("{}{t}{}", &text[..s], &text[e..]), x + s, y + s);
            return Some(if a <= b { r } else { (r.0, r.2, r.1) });
        }
        let text = block;
        let s = &text[lo..hi];
        let t = s.trim_matches(|c: char| c.is_ascii_punctuation() || c.is_whitespace());
        if t.len() == s.len() || t.is_empty() {
            return None;
        }
        lo += s.find(t).unwrap_or(0);
        hi = lo + t.len();
    }
    None
}

/// Whether every visible character in `lo..hi` has `kind` (`None` when there
/// is no visible character).
pub fn state(text: &str, lo: usize, hi: usize, kind: Inline) -> Option<bool> {
    let (shown, has, _) = flags(text, kind);
    let mut any = false;
    for i in lo..hi.min(text.len()) {
        if shown[i] && !text.as_bytes()[i].is_ascii_whitespace() {
            any = true;
            if !has[i] {
                return Some(false);
            }
        }
    }
    any.then_some(true)
}

fn one(text: &str, lo: usize, hi: usize, kind: Inline) -> Option<(String, usize, usize)> {
    let (shown, has, rs) = flags(text, kind);
    let bytes = text.as_bytes();
    let solid = |i: usize| shown[i] && !bytes[i].is_ascii_whitespace();
    // Word-safe bounds: the first and last visible non-space byte.
    let lo = (lo..hi).find(|&i| solid(i))?;
    let hi = (lo..hi).rev().find(|&i| solid(i))? + 1;
    let hi = (hi..text.len())
        .find(|&i| text.is_char_boundary(i))
        .unwrap_or(text.len());
    let all = (lo..hi).filter(|&i| solid(i)).all(|i| has[i]);
    let mark = kind.mark();
    let mut eds: Vec<Ed> = Vec::new();
    let inside = |i: usize| rs.iter().position(|r| r.content().contains(&i));
    if all {
        for r in rs.iter().filter(|r| r.open.start < hi && lo < r.close.end) {
            let c = r.content();
            let left = (c.start..lo).rev().find(|&i| solid(i));
            let right = (hi..c.end).find(|&i| solid(i));
            match left {
                Some(i) => eds.push((next_char(text, i), 0, text[r.close.clone()].to_owned())),
                None => eds.push((r.open.start, r.open.len(), String::new())),
            }
            match right {
                Some(i) => eds.push((i, 0, text[r.open.clone()].to_owned())),
                None => eds.push((r.close.start, r.close.len(), String::new())),
            }
        }
    } else {
        let mut start = lo;
        let mut end = hi;
        let mut open = true;
        let mut close = true;
        if let Some(k) = inside(lo) {
            start = rs[k].open.start;
        }
        if let Some(k) = inside(hi - 1) {
            end = rs[k].close.end;
        }
        let mut code_tick = mark.to_owned();
        if kind == Inline::Code {
            // Longer than any backtick run that stays shown inside.
            let mut longest = 0;
            let mut n = 0;
            for i in start..end {
                n = if shown[i] && bytes[i] == b'`' {
                    n + 1
                } else {
                    0
                };
                longest = longest.max(n);
            }
            code_tick = "`".repeat(longest + 1);
        }
        for r in &rs {
            if r.open.start >= start && r.close.end <= end {
                eds.push((r.open.start, r.open.len(), String::new()));
                eds.push((r.close.start, r.close.len(), String::new()));
            } else if kind != Inline::Code && r.close.end == start {
                // Touching the run before: grow it instead of opening another.
                eds.push((r.close.start, r.close.len(), String::new()));
                open = false;
            } else if kind != Inline::Code && r.open.start == end {
                eds.push((r.open.start, r.open.len(), String::new()));
                close = false;
            }
        }
        if open {
            eds.push((start, 0, code_tick.clone()));
        }
        if close {
            eds.push((end, 0, code_tick));
        }
    }
    let (t, na, nb) = apply(text, eds, lo, hi);
    if visible(&t) != visible(text) || t.contains("****") {
        return None;
    }
    // The format must now hold (or not) over the whole selection.
    let (na, nb) = (na.min(t.len()), nb.min(t.len()));
    (state(&t, na, nb, kind) == Some(!all)).then_some((t, na, nb))
}

fn next_char(text: &str, i: usize) -> usize {
    (i + 1..=text.len())
        .find(|&j| text.is_char_boundary(j))
        .unwrap_or(text.len())
}

/// The grapheme cluster boundary after byte `i` of `text` (or before it,
/// `back`): a key steps over what a reader sees as one character, never
/// into a ZWJ sequence, a skin tone or a combining mark (NEW-2). `i`
/// itself at the text's end (or start).
pub fn cluster_step(text: &str, i: usize, back: bool) -> usize {
    let mut c = unicode_segmentation::GraphemeCursor::new(i, text.len(), true);
    let to = match back {
        true => c.prev_boundary(text, 0),
        false => c.next_boundary(text, 0),
    };
    to.ok().flatten().unwrap_or(i)
}

/// `i` when it is a grapheme cluster boundary of `text`, else the boundary
/// before it (`back`) or after it.
pub fn cluster_edge(text: &str, i: usize, back: bool) -> usize {
    let mut c = unicode_segmentation::GraphemeCursor::new(i, text.len(), true);
    match c.is_boundary(text, 0) {
        Ok(false) => cluster_step(text, i, back),
        _ => i,
    }
}

/// Backspace (or Delete, `forward`) at `at` where markers are hidden: the
/// visible character beside the caret goes, never a marker byte, and a run
/// left empty takes its markers with it. `None` when the editor's own
/// deletion already does that.
pub fn erase(text: &str, at: usize, forward: bool) -> Option<(String, usize)> {
    let all: Vec<Run> = [Inline::Bold, Inline::Italic, Inline::Strike, Inline::Code]
        .into_iter()
        .flat_map(|k| runs(text, k))
        .collect();
    let marker = |i: usize| {
        all.iter()
            .any(|r| r.open.contains(&i) || r.close.contains(&i))
    };
    let mut p = at;
    let mut skipped = false;
    let c = loop {
        if forward {
            if p >= text.len() {
                return None;
            }
            if marker(p) {
                p += 1;
                skipped = true;
                continue;
            }
            break p..cluster_step(text, p, false);
        }
        if p == 0 {
            return None;
        }
        if marker(p - 1) {
            p -= 1;
            skipped = true;
            continue;
        }
        break cluster_step(text, p, true)..p;
    };
    let empties: Vec<&Run> = all.iter().filter(|r| r.content() == c).collect();
    if !skipped && empties.is_empty() {
        return None;
    }
    let mut cut: Vec<Range<usize>> = vec![c.clone()];
    for r in empties {
        cut.push(r.open.clone());
        cut.push(r.close.clone());
    }
    cut.sort_by_key(|r| std::cmp::Reverse(r.start));
    let mut t = text.to_owned();
    let mut caret = if forward { at } else { c.start };
    for r in &cut {
        t.replace_range(r.clone(), "");
        if r.end <= caret {
            caret -= r.len();
        }
    }
    Some((t, caret))
}

/// A block type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Normal,
    Heading(u8),
    Bullet,
    Numbered,
    Task,
    Quote,
    Code,
}

/// One touched leaf: its whole lines, and the prefix of its first line that a
/// block command replaces (heading hashes, item marker and task box).
struct Leaf {
    lines: Range<usize>,
    kind: Block,
    head: Range<usize>,
    done: bool,
    quoted: bool,
    setext: Option<Range<usize>>,
}

fn lead_len(line: &str) -> usize {
    line.bytes().take_while(|b| b" \t>".contains(b)).count()
}

fn leaves(text: &str, p: &page::Page, lo: usize, hi: usize) -> Vec<Leaf> {
    let mut out = Vec::new();
    for l in &p.leaves {
        if !(l.start < hi.max(lo + 1) && (lo < l.end || at_end(l, lo, text.len()))) {
            continue;
        }
        if p.code.iter().any(|c| c.start <= l.start && l.end <= c.end) {
            continue;
        }
        let first = &text[l.start..];
        let first = &first[..first.find('\n').unwrap_or(first.len())];
        let lead = l.start + lead_len(first);
        let quoted = text[l.start..lead].contains('>');
        let mut leaf = Leaf {
            lines: l.clone(),
            kind: Block::Normal,
            head: lead..lead,
            done: false,
            quoted,
            setext: None,
        };
        if let Some((r, n)) = p.headings.iter().find(|(r, _)| r.start == l.start) {
            leaf.kind = Block::Heading(*n);
            let hashes = text[lead..].bytes().take_while(|&b| b == b'#').count();
            if hashes > 0 {
                let sp = text[lead + hashes..]
                    .bytes()
                    .take_while(|&b| b == b' ')
                    .count();
                leaf.head = lead..lead + hashes + sp;
            } else {
                // Setext: the underline is the leaf's last line.
                let body = text[r.clone()].trim_end_matches('\n');
                let at = body.rfind('\n').map_or(r.start, |i| r.start + i + 1);
                leaf.setext = Some(at..r.end);
            }
        }
        for (_, c) in &p.containers {
            if let page::Container::Item {
                marker,
                ordered,
                task,
            } = c
                && (l.start..l.start + first.len()).contains(&marker.start)
            {
                leaf.head = marker.start..marker.end;
                leaf.kind = if *ordered {
                    Block::Numbered
                } else {
                    Block::Bullet
                };
                if let Some((done, t)) = task {
                    leaf.kind = Block::Task;
                    leaf.done = *done;
                    leaf.head.end = t.end + usize::from(text[t.end..].starts_with(' '));
                }
            }
        }
        out.push(leaf);
    }
    out
}

/// Sets the block type of every block the selection `a..b` touches; when all
/// already have it, they go back to normal text (or out of the quote). Lists
/// number from 1. Returns the new text and selection.
pub fn block(text: &str, a: usize, b: usize, kind: Block) -> Option<(String, usize, usize)> {
    let (lo, hi) = (a.min(b), a.max(b));
    let p = page::parse(text);
    if kind == Block::Code {
        return code_block(text, &p, a, b);
    }
    // A bare caret on a blank line starts there, even just below a list
    // whose leaf carries the blank (drive N1); never inside code.
    if !p.code.iter().any(|c| c.start <= lo && lo < c.end)
        && let Some(done) = start_on_blank(text, lo, hi, kind)
    {
        return Some(done);
    }
    let ls = leaves(text, &p, lo, hi);
    if ls.is_empty() {
        return None;
    }
    let mut eds: Vec<Ed> = Vec::new();
    if kind == Block::Quote {
        let off = ls.iter().all(|l| l.quoted);
        let span = ls[0].lines.start..ls[ls.len() - 1].lines.end;
        let mut s = span.start;
        while s < span.end {
            let e = text[s..].find('\n').map_or(text.len(), |n| s + n + 1);
            if off {
                let line = &text[s..e];
                if let Some(i) = line.find('>') {
                    let n = 1 + usize::from(line[i + 1..].starts_with(' '));
                    eds.push((s + i, n, String::new()));
                }
            } else {
                let blank = text[s..e].trim().is_empty();
                eds.push((s, 0, if blank { ">".into() } else { "> ".into() }));
            }
            s = e;
        }
        let (t, na, nb) = apply(text, eds, a, b);
        return Some((t, na, nb));
    }
    let off = ls.iter().all(|l| l.kind == kind);
    let target = if off { Block::Normal } else { kind };
    let mut n = 0;
    for l in &ls {
        let new = match target {
            Block::Normal | Block::Quote | Block::Code => String::new(),
            Block::Heading(h) => format!("{} ", "#".repeat(h.clamp(1, 6) as usize)),
            Block::Bullet => "- ".into(),
            Block::Numbered => {
                n += 1;
                format!("{n}. ")
            }
            Block::Task => format!("- [{}] ", if l.done { 'x' } else { ' ' }),
        };
        eds.push((l.head.start, l.head.len(), new));
        if let Some(u) = &l.setext {
            eds.push((u.start, u.len(), String::new()));
        }
        // An ATX heading is one line: join the leaf's other lines.
        if matches!(target, Block::Heading(_)) && l.setext.is_none() {
            let body = text[l.lines.clone()].trim_end_matches('\n');
            let mut at = l.lines.start;
            while let Some(i) = text[at..l.lines.start + body.len()].find('\n') {
                let nl = at + i;
                let next = &text[nl + 1..];
                let lead = lead_len(next);
                eds.push((nl, 1 + lead, " ".into()));
                at = nl + 1 + lead;
            }
        }
    }
    let (t, na, nb) = apply(text, eds, a, b);
    (t != text).then_some((t, na, nb))
}

/// A bare caret on a blank line starts the block there: its marker, the
/// caret after it (drive V1). Anything else on a blank line is no edit.
fn start_on_blank(text: &str, lo: usize, hi: usize, kind: Block) -> Option<(String, usize, usize)> {
    let start = text[..lo].rfind('\n').map_or(0, |i| i + 1);
    let end = text[lo..].find('\n').map_or(text.len(), |i| lo + i);
    if lo != hi || !text[start..end].trim().is_empty() {
        return None;
    }
    let mark = match kind {
        Block::Heading(h) => format!("{} ", "#".repeat(h.clamp(1, 6) as usize)),
        Block::Bullet => "- ".into(),
        Block::Numbered => "1. ".into(),
        Block::Task => "- [ ] ".into(),
        Block::Quote => "> ".into(),
        Block::Normal | Block::Code => return None,
    };
    let (t, a, b) = apply(text, vec![(start, end - start, mark)], lo, hi);
    Some((t, a, b))
}

/// The block type every block in `a..b` shares, and whether all are quoted.
pub fn block_at(text: &str, a: usize, b: usize) -> (Option<Block>, bool) {
    let (lo, hi) = (a.min(b), a.max(b));
    let p = page::parse(text);
    if p.code
        .iter()
        .any(|c| c.start <= lo && hi <= c.end && !p.meta.contains(c))
    {
        return (Some(Block::Code), false);
    }
    let ls = leaves(text, &p, lo, hi);
    let first = ls.first().map(|l| l.kind);
    let same = ls.iter().all(|l| Some(l.kind) == first);
    let quoted = !ls.is_empty() && ls.iter().all(|l| l.quoted);
    (
        first
            .filter(|_| same)
            .or(ls.is_empty().then_some(Block::Normal)),
        quoted,
    )
}

/// Whether `kind` holds at the caret `a == b` or across `a..b`.
/// [`holds`] with the page of `text` already parsed: it scans only the
/// selection's own block.
pub fn holds_in(text: &str, p: &page::Page, a: usize, b: usize, kind: Inline) -> bool {
    let (s, e) = own_lines(text, p, a.min(b), a.max(b));
    holds(&text[s..e], a.clamp(s, e) - s, b.clamp(s, e) - s, kind)
}

pub fn holds(text: &str, a: usize, b: usize, kind: Inline) -> bool {
    let (lo, hi) = (a.min(b), a.max(b));
    if lo == hi {
        return runs(text, kind)
            .iter()
            .any(|r| r.open.end <= lo && lo <= r.close.start);
    }
    state(text, lo, hi, kind) == Some(true)
}

/// Wraps the selected lines in a fenced block, or unwraps the blocks they are
/// in. A new block holds at least one empty line.
fn code_block(text: &str, p: &page::Page, a: usize, b: usize) -> Option<(String, usize, usize)> {
    let (lo, hi) = (a.min(b), a.max(b));
    let r = page::lines(text, lo..hi.max(lo));
    let inside: Vec<&Range<usize>> = p
        .code
        .iter()
        .filter(|c| c.start < r.end && r.start < c.end && !p.meta.contains(c))
        .collect();
    if !inside.is_empty() && inside.iter().all(|c| c.start <= r.start || c.start <= lo) {
        let mut eds: Vec<Ed> = Vec::new();
        for f in p
            .fences
            .iter()
            .filter(|f| inside.iter().any(|c| c.start <= f.start && f.end <= c.end))
        {
            eds.push((f.start, f.len(), String::new()));
        }
        return (!eds.is_empty()).then(|| apply(text, eds, a, b));
    }
    // Quoted lines keep their quote: the fences carry its markers (drive F10).
    let first = text[r.clone()].lines().next().unwrap_or("");
    // Up to the last `>` and one space: more indent belongs to the text.
    let lead = first.len() - first.trim_start_matches(['>', ' ']).len();
    let quote = first[..lead]
        .rfind('>')
        .map_or(0, |i| i + 1 + usize::from(first[i + 1..].starts_with(' ')));
    let pre = &first[..quote];
    let pre = if text[r.clone()].lines().all(|l| l.starts_with(pre)) {
        pre
    } else {
        ""
    };
    let longest = text[r.clone()]
        .lines()
        .map(|l| {
            l[pre.len()..]
                .trim_start()
                .bytes()
                .take_while(|&c| c == b'`')
                .count()
        })
        .max()
        .unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    let body_empty = text[r.clone()].trim().is_empty();
    let mut eds: Vec<Ed> = vec![(r.start, 0, format!("{pre}{fence}\n"))];
    let tail = if text[..r.end].ends_with('\n') || r.end == r.start {
        format!("{pre}{fence}\n")
    } else {
        format!("\n{pre}{fence}\n")
    };
    if body_empty && r.is_empty() {
        eds[0].2 = format!("{fence}\n\n");
    }
    eds.push((r.end, 0, tail));
    let (t, na, nb) = apply(text, eds, a, b);
    if a == b {
        // A caret stays one, inside the block, never past its closing fence
        // (drive test E2).
        let c = a + pre.len() + fence.len() + 1;
        return Some((t, c, c));
    }
    Some((t, na, nb))
}

#[cfg(test)]
mod tests {
    /// R-K1g (3)(g): a selection over a run's whole visible text copies its
    /// markers too; a part of a run copies as it is.
    /// R-K1g (6): a find hit that lies only in hidden text belongs to the
    /// visible text of its link or run.
    #[test]
    fn a_hidden_hit_names_its_visible_owner() {
        let t = "See [docs](https://x.y/page) and **bold** here.\n";
        let url = t.find("page").unwrap();
        let docs = t.find("docs").unwrap();
        assert_eq!(hidden_owner(t, url, url + 4), Some(docs..docs + 4));
        let star = t.find("**").unwrap();
        let bold = t.find("bold").unwrap();
        assert_eq!(hidden_owner(t, star, star + 2), Some(bold..bold + 4));
        assert_eq!(hidden_owner(t, docs, docs + 2), None, "visible already");
        assert_eq!(hidden_owner(t, 0, 3), None, "plain text");
    }

    #[test]
    fn copy_takes_the_markers_of_whole_runs() {
        let cut = |doc: &str| {
            let a = doc.find('|').unwrap();
            let t = doc.replacen('|', "", 1);
            let b = t.find('|').unwrap();
            let t = t.replacen('|', "", 1);
            let (lo, hi) = copy_range(&t, a, b);
            t[lo..hi].to_owned()
        };
        assert_eq!(cut("a **|bold|** b"), "**bold**");
        assert_eq!(cut("a |**bold**| b"), "**bold**");
        assert_eq!(cut("a **b|ol|d** b"), "ol");
        assert_eq!(cut("|a **bold|** b"), "a **bold**");
        assert_eq!(cut("x *|it and `code`|* y"), "*it and `code`*");
        assert_eq!(cut("see [|docs|](https://x.y) now"), "[docs](https://x.y)");
        assert_eq!(cut("|plain| text"), "plain");
    }

    use super::*;

    /// Round-3 drive F1: a block format with a bare caret at the line's
    /// start leaves a caret after the new marker, never the marker selected,
    /// so the next key types after it.
    #[test]
    fn a_block_format_at_a_bare_caret_selects_nothing() {
        for (kind, want) in [
            (Block::Bullet, "- item\n"),
            (Block::Heading(2), "## item\n"),
        ] {
            let (t, a, b) = block("item\n", 0, 0, kind).expect("no edit");
            assert_eq!(t, want);
            assert_eq!(a, b, "{kind:?} left {:?} selected", &t[a.min(b)..a.max(b)]);
        }
    }

    /// Round-4 drive V1: a block format on an empty line (the usual way to
    /// start a list or a heading) writes its marker there, caret after it.
    #[test]
    fn a_block_format_starts_on_an_empty_line() {
        for (text, at, kind, want) in [
            ("a\n\nb\n", 2, Block::Bullet, "a\n- \nb\n"),
            ("a\n\n", 3, Block::Heading(2), "a\n\n## "),
            ("", 0, Block::Quote, "> "),
            ("a\n\n\nb\n", 3, Block::Numbered, "a\n\n1. \nb\n"),
            // Round-5 drive N1: the blank line below a list is its own.
            ("- a\n\n", 5, Block::Heading(2), "- a\n\n## "),
            ("1. a\n\n", 6, Block::Quote, "1. a\n\n> "),
            ("- a\n\n\n", 5, Block::Numbered, "- a\n\n1. \n"),
        ] {
            let (t, x, y) = block(text, at, at, kind)
                .unwrap_or_else(|| panic!("{kind:?} in {text:?}: no edit"));
            assert_eq!(t, want, "{kind:?} in {text:?}");
            assert_eq!(
                (x, y),
                (at + want.len() - text.len(), at + want.len() - text.len()),
                "{kind:?}: caret"
            );
        }
        // A blank line inside a fence is code, never a list.
        let fenced = "```\na\n\nb\n```\n";
        let got = block(fenced, 6, 6, Block::Bullet).map_or(fenced.to_owned(), |r| r.0);
        assert!(!got.contains("\n- \n"), "a marker went into code: {got:?}");
    }

    /// Round-3 drive F2: a block format works with the caret at the very
    /// end of a last line that has no newline.
    #[test]
    fn a_block_format_works_at_the_end_of_the_text() {
        let text = "one\n\ntwo";
        let (t, _, _) = block(text, text.len(), text.len(), Block::Bullet).expect("no edit");
        assert_eq!(t, "one\n\n- two");
        // Only the end of the text: a caret at a line's start is that line's.
        let (t, _, _) = block("# a\nb\n", 4, 4, Block::Bullet).expect("no edit");
        assert_eq!(t, "# a\n- b\n");
    }

    /// Runs `kind` on `doc` with the selection between the `|` marks.
    fn run(doc: &str, kind: Inline) -> Option<String> {
        let a = doc.find('|').unwrap();
        let rest = doc.replacen('|', "", 1);
        let b = rest.find('|').unwrap();
        let text = rest.replacen('|', "", 1);
        inline(&text, a, b, kind).map(|r| r.0)
    }

    #[test]
    fn bold_toggles_like_a_word_processor() {
        assert_eq!(run("a |b| c\n", Inline::Bold).unwrap(), "a **b** c\n");
        assert_eq!(run("a **|b|** c\n", Inline::Bold).unwrap(), "a b c\n");
        assert_eq!(run("|a **b** c|\n", Inline::Bold).unwrap(), "**a b c**\n");
        assert_eq!(
            run("**ab|cd|ef**\n", Inline::Bold).unwrap(),
            "**ab**cd**ef**\n"
        );
        // Touching runs merge.
        assert_eq!(run("**a**|b|\n", Inline::Bold).unwrap(), "**ab**\n");
        // Spaces at the edges stay outside.
        assert_eq!(run("x| word |y\n", Inline::Bold).unwrap(), "x **word** y\n");
    }

    #[test]
    fn italic_strike_and_code() {
        assert_eq!(run("a |b| c\n", Inline::Italic).unwrap(), "a *b* c\n");
        assert_eq!(run("a |b| c\n", Inline::Strike).unwrap(), "a ~~b~~ c\n");
        assert_eq!(run("a |b| c\n", Inline::Code).unwrap(), "a `b` c\n");
        assert_eq!(run("a `|b|` c\n", Inline::Code).unwrap(), "a b c\n");
        assert_eq!(run("***|a|***\n", Inline::Italic).unwrap(), "**a**\n");
        assert_eq!(run("_|a|_ b\n", Inline::Italic).unwrap(), "a b\n");
    }

    #[test]
    fn the_law_holds_or_nothing_is_written() {
        let corpus = [
            "Some **bold** and *it* and `code` and [a link](u) and ~~gone~~.\n",
            "a**(b)**c d_e_f (x) \"q\" 1*2*3\n",
            "***both*** __under__ _it_ intra**word**s\n",
            "# Head *x*\n\n- item **b**\n- [ ] task\n\n> quote `c`\n",
        ];
        for text in corpus {
            let n = text.len();
            for kind in [Inline::Bold, Inline::Italic, Inline::Strike, Inline::Code] {
                for a in 0..n {
                    for b in (a + 1..n).step_by(3) {
                        if !text.is_char_boundary(a) || !text.is_char_boundary(b) {
                            continue;
                        }
                        if let Some((t, _, _)) = inline(text, a, b, kind) {
                            assert_eq!(visible(&t), visible(text), "{kind:?} {a}..{b} {t:?}");
                            assert!(!t.contains("****") && !t.contains("``"), "{t:?}");
                        }
                    }
                }
            }
        }
    }

    /// R-K1g (8): the law as a property over the shipped samples and seeded
    /// random selections, each command applied and then applied again to the
    /// selection it returned.
    #[test]
    fn the_law_holds_over_the_samples() {
        let corpus = [
            include_str!("../../samples/tour.md"),
            include_str!("../../samples/welcome.md"),
            include_str!("../../samples/stress.md"),
        ];
        // A fixed LCG: reproducible, no dependency.
        let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as usize % n.max(1)
        };
        let kinds = [Inline::Bold, Inline::Italic, Inline::Strike, Inline::Code];
        let empty = ["****", "``", "~~~~", "[]("];
        let mut edits = 0;
        for text in corpus {
            let text = text.replace("\r\n", "\n");
            let shown = visible(&text);
            for _ in 0..600 {
                let a = next(text.len());
                let b = (a + 1 + next(24)).min(text.len());
                if !text.is_char_boundary(a) || !text.is_char_boundary(b) {
                    continue;
                }
                let kind = kinds[next(kinds.len())];
                let Some((t, na, nb)) = inline(&text, a, b, kind) else {
                    continue;
                };
                edits += 1;
                assert_eq!(visible(&t), shown, "{kind:?} {a}..{b}\n{t}");
                let new: Vec<_> = empty
                    .iter()
                    .filter(|e| t.contains(*e) && !text.contains(*e))
                    .collect();
                assert!(new.is_empty(), "{kind:?} {a}..{b} left {new:?}\n{t}");
                if let Some((t2, _, _)) = inline(&t, na, nb, kind) {
                    assert_eq!(visible(&t2), shown, "again {kind:?} {a}..{b}\n{t2}");
                }
            }
        }
        assert!(edits > 600, "too few edits exercised the law: {edits}");
    }

    /// R-K1g: a command reparses only the block it touched, so its cost does
    /// not grow with the document; lines that would read differently alone,
    /// and reference definitions, fall back to the whole text.
    #[test]
    fn a_command_scans_only_its_block() {
        let filler = "Plain filler prose for the page.\n\n".repeat(300);
        let text = format!("{filler}- an item with words\n  and a lazy line\n\n{filler}");
        let p = page::parse(&text);
        let at = text.find("item").unwrap();
        SCANNED.with(|n| n.set(0));
        let (t, _, _) = inline_in(&text, &p, at, at + 4, Inline::Bold).unwrap();
        assert!(
            t.contains("- an **item** with"),
            "{}",
            &t[filler.len()..filler.len() + 40]
        );
        assert!(holds_in(&t, &page::parse(&t), at + 2, at + 6, Inline::Bold));
        let read = SCANNED.with(|n| n.get());
        assert!(read < 2_000, "scanned {read} bytes of {}", text.len());
        // Indented four past an item: alone it would read as code.
        let deep = "1. a\n\n   - b\n\n         deep words\n";
        let at = deep.find("deep").unwrap();
        assert_eq!(
            own_lines(deep, &page::parse(deep), at, at + 4),
            (0, deep.len())
        );
        let refs = "See [x][r] here.\n\n[r]: https://e.com\n";
        assert_eq!(own_lines(refs, &page::parse(refs), 0, 3), (0, refs.len()));
    }

    fn blk(doc: &str, kind: Block) -> Option<String> {
        let a = doc.find('|').unwrap();
        let rest = doc.replacen('|', "", 1);
        let b = rest.find('|').unwrap_or(a);
        let text = rest.replacen('|', "", 1);
        block(&text, a, b, kind).map(|r| r.0)
    }

    #[test]
    fn block_commands_replace_and_toggle() {
        assert_eq!(
            blk("Some |text\n", Block::Heading(2)).unwrap(),
            "## Some text\n"
        );
        assert_eq!(
            blk("## Some |text\n", Block::Heading(2)).unwrap(),
            "Some text\n"
        );
        assert_eq!(
            blk("# Some |text\n", Block::Heading(3)).unwrap(),
            "### Some text\n"
        );
        assert_eq!(
            blk("one |two\nthree\n", Block::Heading(1)).unwrap(),
            "# one two three\n"
        );
        assert_eq!(
            blk("Title|\n=====\n", Block::Heading(2)).unwrap(),
            "## Title\n"
        );
        assert_eq!(blk("|a\n\nb|\n", Block::Bullet).unwrap(), "- a\n\n- b\n");
        assert_eq!(
            blk("- |a\n- b|\n", Block::Numbered).unwrap(),
            "1. a\n2. b\n"
        );
        assert_eq!(
            blk("1. |a\n2. b|\n", Block::Task).unwrap(),
            "- [ ] a\n- [ ] b\n"
        );
        assert_eq!(blk("- [x] |a\n", Block::Bullet).unwrap(), "- a\n");
        assert_eq!(blk("- |a\n", Block::Bullet).unwrap(), "a\n");
        assert_eq!(blk("|a\n\nb|\n", Block::Quote).unwrap(), "> a\n>\n> b\n");
        assert_eq!(blk("> |a\n", Block::Quote).unwrap(), "a\n");
        assert_eq!(blk("- |a\n", Block::Quote).unwrap(), "> - a\n");
        assert_eq!(blk("|x\n", Block::Code).unwrap(), "```\nx\n```\n");
        // Drive test E2: a caret stays a caret, inside the new block.
        for (doc, at, want) in [
            ("x", 1, ("```\nx\n```\n", 5)),
            ("x\n", 0, ("```\nx\n```\n", 4)),
            ("", 0, ("```\n\n```\n", 4)),
        ] {
            let (t, a, b) = block(doc, at, at, Block::Code).unwrap();
            assert_eq!((t.as_str(), a, b), (want.0, want.1, want.1), "{doc:?}");
        }
        assert_eq!(blk("```\n|x\n```\n", Block::Code).unwrap(), "x\n");
        assert_eq!(
            blk("|para\n\n```\nx\n```|\n", Block::Code).map(|t| t.starts_with("````")),
            Some(true)
        );
    }

    /// Drive F10: Code block on quoted lines fences them inside the quote,
    /// which stays one quote.
    #[test]
    fn a_code_block_in_a_quote_stays_in_the_quote() {
        assert_eq!(
            blk("> a\n> |b\n> c\n", Block::Code).unwrap(),
            "> a\n> ```\n> b\n> ```\n> c\n"
        );
        assert_eq!(
            blk("> |a\n> b|\n", Block::Code).unwrap(),
            "> ```\n> a\n> b\n> ```\n"
        );
        let (t, a, b) = block("> x", 3, 3, Block::Code).unwrap();
        assert_eq!((t.as_str(), a, b), ("> ```\n> x\n> ```\n", 9, 9));
        // And back out.
        assert_eq!(blk("> ```\n> |x\n> ```\n", Block::Code).unwrap(), "> x\n");
    }
}
