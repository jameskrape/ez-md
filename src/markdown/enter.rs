//! Enter and Backspace that know the block they are in (R-K1c): Enter ends a
//! paragraph with a blank line and continues a list; Backspace at a block's
//! start joins it to the block above. Pure text edits, for the editors.

use super::page::{self, Container, Drawn, Page};
use std::ops::Range;

/// A replacement of `range` by `with`, leaving the caret at byte `caret`.
#[derive(Debug, PartialEq)]
pub struct Edit {
    pub range: Range<usize>,
    pub with: String,
    pub caret: usize,
}

/// What a line holds before its text: quote and indent `lead`, then an item's
/// marker and task box, then the text at `content`.
struct Line {
    start: usize,
    /// End of the line's text, before its newline.
    end: usize,
    lead: Range<usize>,
    item: Option<Range<usize>>,
    content: usize,
}

fn line(text: &str, p: &Page, at: usize) -> Line {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
    let end = if text[..end].ends_with('\r') {
        end - 1
    } else {
        end
    };
    let b = text.as_bytes();
    let mut q = start;
    while q < end && matches!(b[q], b' ' | b'\t' | b'>') {
        q += 1;
    }
    let item = p.containers.iter().find_map(|(_, c)| match c {
        Container::Item { marker, task, .. } if marker.start == q => {
            let to = task.as_ref().map_or(marker.end, |(_, t)| {
                let after = t.end + usize::from(b.get(t.end) == Some(&b' '));
                after.max(marker.end)
            });
            Some(marker.start..to.min(end))
        }
        _ => None,
    });
    // An item's own lead is its indent; a quote keeps its `>`.
    let lead = start..if item.is_some() { q } else { q.min(end) };
    let content = item.as_ref().map_or(lead.end, |m| m.end);
    Line {
        start,
        end,
        lead,
        item,
        content,
    }
}

/// In fenced or indented code, front matter or a table: Enter is a plain newline.
fn literal(p: &Page, at: usize) -> bool {
    let inside = |r: &Range<usize>| r.start <= at && at < r.end;
    p.code.iter().any(inside) || p.drawn.iter().any(|(r, d)| *d == Drawn::Table && inside(r))
}

/// The marker for the item after the one marked by `m`: same bullet, the next
/// number, an open box for a task.
fn next_marker(m: &str) -> String {
    let digits = m.chars().take_while(char::is_ascii_digit).count();
    let mut out = match m[digits..].chars().next() {
        Some(d @ ('.' | ')')) if digits > 0 => {
            let n: u64 = m[..digits].parse().unwrap_or(0);
            format!("{}{d} ", n + 1)
        }
        Some(c) => format!("{c} "),
        None => String::new(),
    };
    if m.contains('[') {
        out.push_str("[ ] ");
    }
    out
}

/// Enter at byte `at`. `read` is editable Read: paragraphs part with a blank
/// line there; Live only continues lists. `None` leaves it to the editor.
pub fn enter(text: &str, at: usize, shift: bool, read: bool) -> Option<Edit> {
    let p = page::parse(text);
    if literal(&p, at) {
        return None;
    }
    let l = line(text, &p, at);
    let lead = &text[l.lead.clone()];
    let insert = |with: String| Edit {
        range: at..at,
        caret: at + with.len(),
        with,
    };
    if shift {
        // A hard break, kept under the text above (a list item's indent).
        let hang = " ".repeat(l.item.as_ref().map_or(0, |m| m.len()));
        return read.then(|| insert(format!("\\\n{lead}{hang}")));
    }
    if let Some(m) = &l.item {
        if at < l.content {
            return None;
        }
        if text[l.content..l.end].trim().is_empty() {
            // Enter on an empty nested item lifts it a level (as Shift+Tab).
            if let Some((with, caret, _)) = super::indent::indent(text, at, at, true) {
                return Some(Edit {
                    range: 0..text.len(),
                    with,
                    caret,
                });
            }
            // On an empty top-level item it ends the list: a blank line, then
            // the caret.
            let quote = lead.trim_end_matches([' ', '\t']);
            let with = format!("{quote}\n{quote}");
            return Some(Edit {
                range: l.start..l.end,
                caret: l.start + with.len(),
                with,
            });
        }
        return Some(insert(format!("\n{lead}{}", next_marker(&text[m.clone()]))));
    }
    if !read {
        return None;
    }
    let quote = lead.trim_end_matches([' ', '\t']);
    if let Some(gt) = quote
        .rfind('>')
        .filter(|_| text[l.lead.end..l.end].trim().is_empty())
    {
        // An empty quoted line ends the quote, one level, with the blank quote
        // line above it (R-K1g (3)(f)).
        let mut start = l.start;
        if start > 0 {
            let above = text[..start - 1].rfind('\n').map_or(0, |i| i + 1);
            if text[above..start - 1].trim_end() == quote {
                start = above;
            }
        }
        let outer = quote[..gt].trim_end();
        let with = match outer {
            "" => "\n".to_owned(),
            o => format!("{o}\n{o} "),
        };
        return Some(Edit {
            range: start..l.end,
            caret: start + with.len(),
            with,
        });
    }
    if text[l.lead.end..l.end].trim().is_empty() {
        // An empty line between blocks: one more empty line.
        return Some(insert(format!("\n{lead}")));
    }
    Some(insert(format!("\n{quote}\n{lead}")))
}

/// Backspace at byte `at` in editable Read, at the text start of a block's
/// first line: a heading's hashes, the line's innermost quote mark, or a
/// fenced code block's fences go first (R-K1g (3)(e)).
pub fn unformat(text: &str, at: usize) -> Option<Edit> {
    let p = page::parse(text);
    let l = line(text, &p, at);
    let cut = |range: Range<usize>| Edit {
        caret: at - (range.end - range.start),
        range,
        with: String::new(),
    };
    // Code: the caret at the start of the line after an opening fence.
    if let Some(open) = p.fences.iter().find(|f| f.end == l.start && at == l.start) {
        let close = p.fences.iter().find(|f| f.start > open.start)?;
        let inside = p
            .code
            .iter()
            .any(|c| c.start <= open.start && close.end <= c.end);
        if !inside || l.start >= close.start {
            return None;
        }
        return Some(Edit {
            range: open.start..close.end,
            with: text[open.end..close.start].to_owned(),
            caret: open.start,
        });
    }
    if literal(&p, at) || l.item.is_some() {
        return None;
    }
    let hashes = text[l.content..l.end]
        .bytes()
        .take_while(|b| *b == b'#')
        .count();
    if (1..=6).contains(&hashes) && p.headings.iter().any(|(r, _)| r.start == l.start) {
        let body = l.content + hashes;
        let after = body + text[body..l.end].len() - text[body..l.end].trim_start().len();
        return (at == after).then(|| cut(l.content..after));
    }
    let leaf = page::leaf_at(&p, at)?;
    if at != l.content || leaf.start != l.start {
        return None;
    }
    let gt = l.lead.start + text[l.lead.clone()].rfind('>')?;
    let end = gt + 1 + usize::from(text.as_bytes().get(gt + 1) == Some(&b' '));
    Some(cut(gt..end.min(at)))
}

/// Down (or Up, `!down`) at byte `at` in editable Read, on the last (first)
/// line of a code block, quote, table or image that ends (starts) the
/// document: an empty paragraph after (before) it, and the caret there, so
/// no block is a trap (R-K1g (3)(f)).
pub fn past_end(text: &str, p: &page::Page, at: usize, down: bool) -> Option<Edit> {
    let l = line(text, p, at);
    // Only blank and fence lines lie between the caret's line and that end.
    let clear = |r: Range<usize>| {
        let mut s = r.start;
        text[r].split('\n').all(|ln| {
            let ok = ln.trim().is_empty() || p.fences.iter().any(|f| f.start == s);
            s += ln.len() + 1;
            ok
        })
    };
    let quotes = (p.containers.iter())
        .filter(|(_, c)| *c == Container::Quote)
        .map(|(r, _)| r);
    let drawn = (p.drawn.iter())
        .filter(|(_, d)| *d != Drawn::Rule)
        .map(|(r, _)| r);
    let held = |r: &&Range<usize>| r.start <= at && at <= r.end;
    let block = p.code.iter().chain(quotes).chain(drawn).find(held)?.clone();
    if down {
        let after = (l.end + 1).min(text.len());
        if !clear(after..text.len()) || !text[block.end.min(text.len())..].trim().is_empty() {
            return None;
        }
        let with = if text.ends_with('\n') { "\n" } else { "\n\n" }.to_owned();
        return Some(Edit {
            range: text.len()..text.len(),
            caret: text.len() + with.len(),
            with,
        });
    }
    if !clear(0..l.start.saturating_sub(1)) || !text[..block.start].trim().is_empty() {
        return None;
    }
    Some(Edit {
        range: 0..0,
        with: "\n\n".to_owned(),
        caret: 0,
    })
}

/// A key on an image or rule, which is one caret stop in Read (R-K1g (5)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DrawnKey<'a> {
    /// Backspace or Delete: the line goes.
    Remove,
    /// Enter: an empty paragraph below.
    Below,
    /// Shift+Enter: an empty paragraph above.
    Above,
    /// A typed character starts a paragraph below.
    Type(&'a str),
}

/// `key` on the image or rule line holding byte `at`, as one edit.
pub fn drawn_key(text: &str, at: usize, key: DrawnKey) -> Option<Edit> {
    let p = page::parse(text);
    let r = p
        .drawn
        .iter()
        .find(|(r, d)| {
            let open_end = at == r.end && !text[..r.end].ends_with('\n');
            // A table is never removed by one key; it only takes the rest.
            let kind = *d != Drawn::Table || key != DrawnKey::Remove;
            // Typed on the blank line under a table, text would join it as a
            // row (final review G4): it starts a paragraph below instead.
            let under = *d == Drawn::Table
                && matches!(key, DrawnKey::Type(_))
                && at == r.end
                && text[at..]
                    .lines()
                    .next()
                    .is_none_or(|l| l.trim().is_empty());
            under || kind && r.start <= at && (at < r.end || open_end)
        })
        .map(|(r, _)| r.clone())?;
    let nl = if text[..r.end].ends_with('\n') {
        ""
    } else {
        "\n"
    };
    Some(match key {
        DrawnKey::Remove => {
            let blank = text[r.end..]
                .lines()
                .next()
                .is_some_and(|l| l.trim().is_empty())
                && r.end < text.len();
            let end = if blank {
                r.end
                    + text[r.end..]
                        .find('\n')
                        .map_or(text.len() - r.end, |i| i + 1)
            } else {
                r.end
            };
            Edit {
                range: r.start..end,
                with: String::new(),
                caret: r.start,
            }
        }
        DrawnKey::Below => Edit {
            range: r.end..r.end,
            with: format!("{nl}\n\n"),
            caret: r.end + nl.len() + 1,
        },
        DrawnKey::Above => Edit {
            range: r.start..r.start,
            with: "\n\n".to_owned(),
            caret: r.start,
        },
        DrawnKey::Type(c) => Edit {
            range: r.end..r.end,
            with: format!("{nl}\n{c}\n"),
            caret: r.end + nl.len() + 1 + c.len(),
        },
    })
}

/// Backspace at byte `at` in editable Read: at the start of a block's text it
/// joins the block to the end of the one above.
pub fn backspace(text: &str, at: usize) -> Option<Edit> {
    let p = page::parse(text);
    if literal(&p, at) {
        return None;
    }
    let l = line(text, &p, at);
    let leaf = page::leaf_at(&p, at)?;
    if at != l.content || leaf.start != l.start || l.start == 0 {
        return None;
    }
    // The end of the last line above with text in it.
    let mut end = l.start - 1;
    loop {
        let s = text[..end].rfind('\n').map_or(0, |i| i + 1);
        let body = text[s..end].trim_end_matches('\r');
        if !body.trim_matches([' ', '\t', '>']).is_empty() {
            end = s + body.len();
            break;
        }
        if s == 0 {
            return None;
        }
        end = s - 1;
    }
    if literal(&p, end.saturating_sub(1)) {
        return None;
    }
    Some(Edit {
        range: end..at,
        with: String::new(),
        caret: end,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Applies the edit for the `|` caret in `doc` and shows the caret again.
    fn run(doc: &str, f: impl Fn(&str, usize) -> Option<Edit>) -> Option<String> {
        let at = doc.find('|').unwrap();
        let text = doc.replacen('|', "", 1);
        let e = f(&text, at)?;
        let mut out = text.clone();
        out.replace_range(e.range, &e.with);
        let caret = e.caret;
        out.insert(caret, '|');
        Some(out)
    }

    fn read(doc: &str) -> Option<String> {
        run(doc, |t, at| enter(t, at, false, true))
    }

    #[test]
    fn enter_parts_a_paragraph_with_a_blank_line() {
        assert_eq!(read("One |two.\n").unwrap(), "One \n\n|two.\n");
        assert_eq!(read("One two.|\n").unwrap(), "One two.\n\n|\n");
        assert_eq!(read("# Ti|tle\n").unwrap(), "# Ti\n\n|tle\n");
        assert_eq!(read("> One |two.\n").unwrap(), "> One \n>\n> |two.\n");
        // On an empty line it adds one empty line.
        assert_eq!(read("One.\n\n|\n").unwrap(), "One.\n\n\n|\n");
    }

    #[test]
    fn enter_continues_a_list_and_ends_it_on_an_empty_item() {
        assert_eq!(read("- one|\n").unwrap(), "- one\n- |\n");
        assert_eq!(read("- o|ne\n").unwrap(), "- o\n- |ne\n");
        assert_eq!(read("1. one|\n").unwrap(), "1. one\n2. |\n");
        assert_eq!(read("9) one|\n").unwrap(), "9) one\n10) |\n");
        assert_eq!(read("- [x] done|\n").unwrap(), "- [x] done\n- [ ] |\n");
        assert_eq!(read("- a\n  - b|\n").unwrap(), "- a\n  - b\n  - |\n");
        assert_eq!(read("- one\n- |\n").unwrap(), "- one\n\n|\n");
        // Live continues lists the same way and leaves paragraphs alone.
        let live = |d: &str| run(d, |t, at| enter(t, at, false, false));
        assert_eq!(live("- one|\n").unwrap(), "- one\n- |\n");
        assert_eq!(live("One |two.\n"), None);
    }

    #[test]
    fn enter_is_plain_in_code_and_tables() {
        assert_eq!(read("```\nlet |x;\n```\n"), None);
        assert_eq!(read("| a | b |\n|---|---|\n| 1 |2 |\n"), None);
    }

    #[test]
    fn shift_enter_is_a_hard_break() {
        let s = |d: &str| run(d, |t, at| enter(t, at, true, true));
        assert_eq!(s("One |two.\n").unwrap(), "One \\\n|two.\n");
        assert_eq!(s("- one |two\n").unwrap(), "- one \\\n  |two\n");
    }

    #[test]
    fn enter_on_an_empty_quoted_line_ends_the_quote() {
        assert_eq!(read("> a\n> |\n").unwrap(), "> a\n\n|\n");
        // The blank quote line a split left goes too.
        assert_eq!(read("> a\n>\n> |\n").unwrap(), "> a\n\n|\n");
        // A nested quote ends one level.
        assert_eq!(read("> > a\n> > |\n").unwrap(), "> > a\n>\n> |\n");
    }

    #[test]
    fn backspace_at_a_text_start_removes_the_block_format_first() {
        let u = |d: &str| run(d, unformat);
        assert_eq!(u("# |Title\n").unwrap(), "|Title\n");
        assert_eq!(u("Para.\n\n### |T\n").unwrap(), "Para.\n\n|T\n");
        assert_eq!(u("> |one\n> two\n").unwrap(), "|one\n> two\n");
        assert_eq!(u("> > |a\n").unwrap(), "> |a\n");
        assert_eq!(u("> # |T\n").unwrap(), "> |T\n");
        assert_eq!(
            u("```rust\n|let x;\n```\nnext\n").unwrap(),
            "|let x;\nnext\n"
        );
        // An empty block goes whole, leaving its empty line (R-K1g (5)).
        assert_eq!(u("Para.\n\n```\n|\n```\n").unwrap(), "Para.\n\n|\n");
        assert_eq!(u("# T|itle\n"), None);
        assert_eq!(u("One.\n\n|Two.\n"), None);
        assert_eq!(u("> one\n> |two\n"), None, "not the quote's first line");
        assert_eq!(u("```\na\n|b\n```\n"), None, "not the code's first line");
    }

    #[test]
    fn an_arrow_past_a_closing_block_adds_a_paragraph() {
        let down = |d: &str| run(d, |t, at| past_end(t, &page::parse(t), at, true));
        let up = |d: &str| run(d, |t, at| past_end(t, &page::parse(t), at, false));
        assert_eq!(down("```\nx|\n```\n").unwrap(), "```\nx\n```\n\n|");
        assert_eq!(down("> a\n> b|").unwrap(), "> a\n> b\n\n|");
        let table = "| a |\n|---|\n| 1 |\n";
        let e = past_end(table, &page::parse(table), table.find('1').unwrap(), true).unwrap();
        assert_eq!((e.range, e.with.as_str()), (table.len()..table.len(), "\n"));
        assert_eq!(down("![p](p.png)|\n").unwrap(), "![p](p.png)\n\n|");
        assert_eq!(down("> a|\n> b\n"), None, "a line below");
        assert_eq!(down("para|\n"), None, "a paragraph takes typing");
        assert_eq!(down("```\nx|\n```\n\nafter\n"), None, "not the end");
        assert_eq!(up("```\n|y\n```\n").unwrap(), "|\n\n```\ny\n```\n");
        assert_eq!(up("> |a\n").unwrap(), "|\n\n> a\n");
        assert_eq!(up("x\n\n```\n|y\n```\n"), None);
        assert_eq!(up("> a\n> |b\n"), None);
    }

    #[test]
    fn an_image_or_rule_is_one_stop_that_keys_act_on_whole() {
        let doc = "One.\n\n![pic](p.png)\n\nTwo.\n";
        let at = doc.find("p.png").unwrap();
        let apply = |e: Edit| {
            let mut t = doc.to_owned();
            t.replace_range(e.range, &e.with);
            t.insert(e.caret, '|');
            t
        };
        let k = |key| drawn_key(doc, at, key).map(apply);
        assert_eq!(k(DrawnKey::Remove).unwrap(), "One.\n\n|Two.\n");
        assert_eq!(
            k(DrawnKey::Below).unwrap(),
            "One.\n\n![pic](p.png)\n\n|\n\nTwo.\n"
        );
        assert_eq!(
            k(DrawnKey::Above).unwrap(),
            "One.\n\n|\n\n![pic](p.png)\n\nTwo.\n"
        );
        assert_eq!(
            k(DrawnKey::Type("x")).unwrap(),
            "One.\n\n![pic](p.png)\n\nx|\n\nTwo.\n"
        );
        let rule = "A.\n\n---\n";
        let e = drawn_key(rule, rule.find("---").unwrap() + 1, DrawnKey::Remove).unwrap();
        let mut t = rule.to_owned();
        t.replace_range(e.range, &e.with);
        assert_eq!(t, "A.\n\n");
        assert_eq!(
            drawn_key(doc, 1, DrawnKey::Remove),
            None,
            "not on a drawn line"
        );
        let next = doc.find("Two").unwrap();
        assert_eq!(
            drawn_key(doc, next, DrawnKey::Remove),
            None,
            "the next line"
        );
    }

    #[test]
    fn backspace_at_a_block_start_joins_it_to_the_block_above() {
        let b = |d: &str| run(d, backspace);
        assert_eq!(b("One.\n\n|Two.\n").unwrap(), "One.|Two.\n");
        assert_eq!(b("- one\n- |two\n").unwrap(), "- one|two\n");
        assert_eq!(b("One.\n\nT|wo.\n"), None);
        assert_eq!(b("|One.\n"), None);
    }
}
