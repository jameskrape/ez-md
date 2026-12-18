//! Tab and Shift+Tab on list items (R-K1d): an item moves one level in or out
//! with its children, and numbered lists renumber. Pure text edits.

use super::page::{self, Container, Page};
use std::ops::Range;

/// One list item: its whole range, its marker, and whether it is numbered.
struct Item {
    range: Range<usize>,
    marker: Range<usize>,
}

fn items(p: &Page) -> Vec<Item> {
    p.containers
        .iter()
        .filter_map(|(r, c)| match c {
            Container::Item { marker, .. } => Some(Item {
                range: r.clone(),
                marker: marker.clone(),
            }),
            _ => None,
        })
        .collect()
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

fn col(text: &str, at: usize) -> usize {
    at - line_start(text, at)
}

/// The innermost list holding byte `at`.
fn list_of(p: &Page, at: usize) -> Option<usize> {
    (0..p.lists.len())
        .filter(|&i| p.lists[i].0.contains(&at))
        .min_by_key(|&i| p.lists[i].0.len())
}

/// The innermost item other than `i` whose range holds `i`'s marker.
fn parent(items: &[Item], i: usize) -> Option<usize> {
    let at = items[i].marker.start;
    (0..items.len())
        .filter(|&j| j != i && items[j].range.start < at && at < items[j].range.end)
        .min_by_key(|&j| items[j].range.len())
}

/// Moves the list items touched by the selection `a..b` (bytes, either order)
/// one level in, or out when `out`. Returns the new text and where `a` and `b`
/// land, or `None` when no item can move.
pub fn indent(text: &str, a: usize, b: usize, out: bool) -> Option<(String, usize, usize)> {
    let p = page::parse(text);
    let items = items(&p);
    let (lo, hi) = (a.min(b), a.max(b));
    let first = line_start(text, lo);
    // A selection that ends at a line start leaves that line alone.
    let last = if hi > lo && hi == line_start(text, hi) {
        hi - 1
    } else {
        hi
    };
    // The whole last line: a caret before a marker's indent is on its item.
    let last = text[last..].find('\n').map_or(text.len(), |n| last + n);
    let mut sel: Vec<usize> = (0..items.len())
        .filter(|&i| (first..=last).contains(&items[i].marker.start))
        .collect();
    if sel.is_empty() {
        sel.extend(
            (0..items.len())
                .filter(|&i| items[i].range.start <= lo && lo < items[i].range.end)
                .min_by_key(|&i| items[i].range.len()),
        );
    }
    // Children move with their item.
    let moving = sel.clone();
    sel.retain(|&i| {
        !moving.iter().any(|&j| {
            j != i
                && items[j].range.start < items[i].marker.start
                && items[i].marker.start < items[j].range.end
        })
    });
    let from_one = sel
        .iter()
        .any(|&i| list_of(&p, items[i].marker.start).is_some_and(|l| p.lists[l].1 == Some(1)));
    let numbered: Vec<usize> = sel
        .iter()
        .filter(|&&i| list_of(&p, items[i].marker.start).is_some_and(|l| p.lists[l].1 == Some(1)))
        .map(|&i| items[i].marker.start)
        .collect();

    // (position, bytes removed, spaces inserted)
    let mut edits: Vec<(usize, usize, usize)> = Vec::new();
    for &i in &sel {
        let it = &items[i];
        let here = col(text, it.marker.start);
        let (at_col, delta) = if out {
            let Some(pa) = parent(&items, i) else {
                continue;
            };
            let to = col(text, items[pa].marker.start);
            (to, here.saturating_sub(to))
        } else {
            let list = list_of(&p, it.marker.start);
            let prev = (0..items.len())
                .filter(|&j| {
                    items[j].marker.start < it.marker.start
                        && list_of(&p, items[j].marker.start) == list
                        && parent(&items, j) == parent(&items, i)
                })
                .max_by_key(|&j| items[j].marker.start);
            let Some(prev) = prev else { continue };
            // The content column of the item above: one level, no deeper.
            let to = col(text, items[prev].marker.end);
            (here, to.saturating_sub(here))
        };
        if delta == 0 {
            continue;
        }
        let lines = page::lines(text, it.marker.start..it.range.end.max(it.marker.end));
        let mut ls = lines.start;
        while ls < lines.end {
            let le = text[ls..].find('\n').map_or(text.len(), |n| ls + n + 1);
            let line = &text[ls..le];
            if !line.trim().is_empty() {
                let lead = line.bytes().take_while(|b| b" \t>".contains(b)).count();
                if out {
                    let from = ls + at_col.min(lead);
                    let n = text[from..le]
                        .bytes()
                        .take(delta)
                        .take_while(|&b| b == b' ')
                        .count();
                    edits.push((from, n, 0));
                } else {
                    edits.push((ls + at_col.min(lead), 0, delta));
                }
            }
            ls = le;
        }
    }
    if edits.is_empty() {
        return None;
    }
    let (mut t, mut a, mut b) = apply(text, &edits, a, b);
    // A number other than 1 cannot start a nested list (it would read as
    // text), so a moved item takes its number from the lines above it first.
    for m in numbered {
        let m = map(&edits, m);
        let s = number_at(&t, m).to_string();
        let digits = t[m..].bytes().take_while(u8::is_ascii_digit).count();
        let shift = |p: usize| if p > m { p + s.len() - digits } else { p };
        (a, b) = (shift(a), shift(b));
        t.replace_range(m..m + digits, &s);
    }
    let lo = edits.first().map_or(0, |e| e.0);
    let hi = map(&edits, edits.last().map_or(0, |e| e.0 + e.1));
    // The whole last moved line, so a list that now starts inside it counts.
    let hi = t[hi..].find('\n').map_or(t.len(), |n| hi + n);
    let (t2, a, b) = renumber(&t, lo..hi.max(lo + 1), from_one, a, b);
    t = t2;
    Some((t, a, b))
}

/// Tab over a selection outside a list (drive test E1): every line the
/// selection touches moves `tab` spaces in (blank lines stay empty), or up to
/// `tab` spaces out when `out`. `None` when no line can move.
pub fn lines(
    text: &str,
    a: usize,
    b: usize,
    tab: usize,
    out: bool,
) -> Option<(String, usize, usize)> {
    let (lo, hi) = (a.min(b), a.max(b));
    // A selection that ends at a line start leaves that line alone.
    let last = if hi > lo && hi == line_start(text, hi) {
        hi - 1
    } else {
        hi
    };
    let mut edits = Vec::new();
    let mut ls = line_start(text, lo);
    loop {
        let le = text[ls..].find('\n').map_or(text.len(), |n| ls + n);
        let line = &text[ls..le];
        if out {
            let n = line.bytes().take(tab).take_while(|&c| c == b' ').count();
            if n > 0 {
                edits.push((ls, n, 0));
            }
        } else if !line.trim().is_empty() {
            edits.push((ls, 0, tab));
        }
        if le >= last || le == text.len() {
            break;
        }
        ls = le + 1;
    }
    if edits.is_empty() {
        return None;
    }
    let (t, mut na, mut nb) = apply(text, &edits, a, b);
    // A selection from a line start takes in the line's new indent.
    if lo == line_start(text, lo) {
        if a <= b {
            na = lo;
        } else {
            nb = lo;
        }
    }
    Some((t, na, nb))
}

/// The number a numbered marker at byte `m` takes: one more than the nearest
/// numbered line above at its column, or 1 when a shallower line comes first.
fn number_at(text: &str, m: usize) -> u64 {
    let c = col(text, m);
    let mut ls = line_start(text, m);
    while ls > 0 {
        ls = line_start(text, ls - 1);
        let line = text[ls..].lines().next().unwrap_or("");
        if line.trim().is_empty() {
            continue;
        }
        let lead = line.bytes().take_while(|b| b" \t>".contains(b)).count();
        if lead < c {
            return 1;
        }
        if lead == c {
            let d: String = line[lead..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            return d.parse::<u64>().map_or(1, |n| n + 1);
        }
    }
    1
}

/// Applies `edits` (sorted, not overlapping) and maps `a` and `b` through them.
fn apply(
    text: &str,
    edits: &[(usize, usize, usize)],
    a: usize,
    b: usize,
) -> (String, usize, usize) {
    let mut out = text.to_owned();
    for &(at, del, ins) in edits.iter().rev() {
        out.replace_range(at..at + del, &" ".repeat(ins));
    }
    (out, map(edits, a), map(edits, b))
}

fn map(edits: &[(usize, usize, usize)], p: usize) -> usize {
    let mut q = p as isize;
    for &(at, del, ins) in edits {
        if at < p || (at == p && del == 0) {
            let cut = del.min(p.saturating_sub(at));
            q += ins as isize - cut as isize;
        }
    }
    q.max(0) as usize
}

/// Numbers the items of each numbered list touching `region` from 1 when it
/// was numbered from 1 (or `from_one`: items moved out of such a list).
fn renumber(
    text: &str,
    region: Range<usize>,
    from_one: bool,
    a: usize,
    b: usize,
) -> (String, usize, usize) {
    let p = page::parse(text);
    let items = items(&p);
    let mut swaps: Vec<(Range<usize>, String)> = Vec::new();
    for (l, (range, start)) in p.lists.iter().enumerate() {
        let Some(start) = start else { continue };
        if range.end <= region.start || region.end <= range.start || (*start != 1 && !from_one) {
            continue;
        }
        let mut n = 1;
        for it in &items {
            if list_of(&p, it.marker.start) != Some(l) {
                continue;
            }
            let digits = text[it.marker.clone()]
                .bytes()
                .take_while(u8::is_ascii_digit)
                .count();
            let r = it.marker.start..it.marker.start + digits;
            if text[r.clone()] != n.to_string() {
                swaps.push((r, n.to_string()));
            }
            n += 1;
        }
    }
    swaps.sort_by_key(|s| s.0.start);
    let mut out = text.to_owned();
    let shift = |p: usize| {
        let mut q = p as isize;
        for (r, s) in &swaps {
            if r.end <= p {
                q += s.len() as isize - r.len() as isize;
            }
        }
        q as usize
    };
    for (r, s) in swaps.iter().rev() {
        out.replace_range(r.clone(), s);
    }
    (out, shift(a), shift(b))
}

/// The item whose text starts at byte `at`, when it is nested: Backspace there
/// lifts it a level (R-K1d).
pub fn backspace_outdent(text: &str, at: usize) -> Option<(String, usize, usize)> {
    let p = page::parse(text);
    let items = items(&p);
    let i = (0..items.len()).find(|&i| content(text, &p, &items[i]) == at)?;
    parent(&items, i)?;
    indent(text, at, at, true)
}

/// Where an item's text starts: after its marker and any task box.
fn content(text: &str, p: &Page, it: &Item) -> usize {
    p.containers
        .iter()
        .find_map(|(_, c)| match c {
            Container::Item {
                marker,
                task: Some((_, t)),
                ..
            } if *marker == it.marker => {
                Some(t.end + usize::from(text.as_bytes().get(t.end) == Some(&b' ')))
            }
            _ => None,
        })
        .unwrap_or(it.marker.end)
}

/// The top-level item whose text starts at byte `at`: its marker (and task
/// box), which Backspace there removes in Read (R-K1e).
pub fn top_marker(text: &str, at: usize) -> Option<Range<usize>> {
    let p = page::parse(text);
    let items = items(&p);
    let i = (0..items.len()).find(|&i| content(text, &p, &items[i]) == at)?;
    parent(&items, i)
        .is_none()
        .then(|| items[i].marker.start..at)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs on `doc` with the selection between the `|` marks (one `|` is a
    /// caret) and shows the result the same way.
    fn run(doc: &str, out: bool) -> Option<String> {
        let a = doc.find('|').unwrap();
        let rest = doc.replacen('|', "", 1);
        let b = rest.find('|').unwrap_or(a);
        let text = rest.replacen('|', "", 1);
        let (mut t, a, b) = indent(&text, a, b, out)?;
        let (lo, hi) = (a.min(b), a.max(b));
        if hi > lo {
            t.insert(hi, '|');
        }
        t.insert(lo, '|');
        Some(t)
    }

    #[test]
    fn tab_nests_an_item_under_the_one_above() {
        assert_eq!(run("- a\n- |b\n", false).unwrap(), "- a\n  - |b\n");
        assert_eq!(run("- a\n- b|\n", false).unwrap(), "- a\n  - b|\n");
        // With its children, and never deeper than one level.
        assert_eq!(
            run("- a\n- |b\n  - c\n", false).unwrap(),
            "- a\n  - |b\n    - c\n"
        );
        assert_eq!(run("- a\n  - |b\n", false), None);
        // The first item has nothing to nest under.
        assert_eq!(run("- |a\n- b\n", false), None);
        assert_eq!(run("* a\n* |b\n", false).unwrap(), "* a\n  * |b\n");
        assert_eq!(run("> - a\n> - |b\n", false).unwrap(), "> - a\n>   - |b\n");
    }

    #[test]
    fn shift_tab_lifts_an_item() {
        assert_eq!(run("- a\n  - |b\n", true).unwrap(), "- a\n- |b\n");
        assert_eq!(
            run("- a\n  - |b\n    - c\n", true).unwrap(),
            "- a\n- |b\n  - c\n"
        );
        assert_eq!(run("- |a\n", true), None);
    }

    #[test]
    fn a_selection_moves_every_item_it_touches() {
        assert_eq!(
            run("- a\n- |b\n- c|\n", false).unwrap(),
            "- a\n  - |b\n  - c|\n"
        );
        assert_eq!(
            run("- a\n  - |b\n  - c|\n", true).unwrap(),
            "- a\n- |b\n- c|\n"
        );
    }

    #[test]
    fn numbered_items_renumber_at_their_new_level() {
        assert_eq!(
            run("1. a\n2. |b\n3. c\n", false).unwrap(),
            "1. a\n   1. |b\n2. c\n"
        );
        assert_eq!(
            run("1. a\n   1. |b\n2. c\n", true).unwrap(),
            "1. a\n2. |b\n3. c\n"
        );
    }

    /// Drive test E10: a caret at the start of a line, before the marker's
    /// indent, moves that line's item, not the item around it.
    #[test]
    fn a_caret_at_a_line_start_moves_that_lines_item() {
        assert_eq!(
            run("1. a\n2. b\n   1. c\n|   2. d\n", false).unwrap(),
            "1. a\n2. b\n   1. c\n|      1. d\n"
        );
        assert_eq!(run("- a\n|  - b\n", true).unwrap(), "- a\n|- b\n");
    }

    #[test]
    fn backspace_lifts_a_nested_item_and_finds_a_top_marker() {
        let t = "- a\n  - b\n";
        let (out, at, _) = backspace_outdent(t, t.find('b').unwrap()).unwrap();
        assert_eq!((out.as_str(), at), ("- a\n- b\n", 6));
        assert_eq!(backspace_outdent(t, t.find('a').unwrap()), None);
        assert_eq!(top_marker(t, t.find('a').unwrap()), Some(0..2));
        let t = "- [ ] a\n";
        assert_eq!(top_marker(t, t.find('a').unwrap()), Some(0..6));
    }
}
