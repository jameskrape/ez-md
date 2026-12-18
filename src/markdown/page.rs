//! Editable Read (R-K1a): where the page's blocks, containers and drawn things
//! sit in the source, so the editor can hide markers and draw the rest.

use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};
use std::ops::Range;

/// A container a line sits in, outermost first.
#[derive(Clone, Debug, PartialEq)]
pub enum Container {
    /// A list item; `marker` is its bullet or number and the space after.
    Item {
        marker: Range<usize>,
        ordered: bool,
        /// `Some(checked)` with the `[ ]` range for a task item.
        task: Option<(bool, Range<usize>)>,
    },
    Quote,
}

/// Something the page draws in place of source lines.
#[derive(Clone, Debug, PartialEq)]
pub enum Drawn {
    Table,
    /// An image alone in its paragraph.
    Image {
        src: String,
        alt: String,
    },
    Rule,
}

#[derive(Default, Debug)]
pub struct Page {
    /// Leaf blocks as whole lines: what a caret reveals.
    pub leaves: Vec<Range<usize>>,
    /// Containers with their source ranges.
    pub containers: Vec<(Range<usize>, Container)>,
    /// Drawn blocks as whole lines.
    pub drawn: Vec<(Range<usize>, Drawn)>,
    /// Fenced and indented code, and front matter, as whole lines.
    pub code: Vec<Range<usize>>,
    /// Fence lines (and front matter delimiters), whole lines.
    pub fences: Vec<Range<usize>>,
    /// Front matter, whole lines: shown as code, not hidden.
    pub meta: Vec<Range<usize>>,
    /// Headings as whole lines, with their level.
    pub headings: Vec<(Range<usize>, u8)>,
    /// Link ranges and where they go.
    pub links: Vec<(Range<usize>, String)>,
    /// Text Read does not show: a footnote reference's caret and a
    /// definition's label (`[^n]:`), so they read as Read draws them.
    pub hidden: Vec<Range<usize>>,
    /// Lists with their first number (`None` for bullets).
    pub lists: Vec<(Range<usize>, Option<u64>)>,
    /// The newline byte of each soft break outside headings: the breaks a
    /// clamped Read lays out as spaces (ruling A1).
    pub soft_breaks: Vec<usize>,
}

/// `r` widened to whole lines, the last newline included.
pub fn lines(text: &str, r: Range<usize>) -> Range<usize> {
    let start = text[..r.start].rfind('\n').map_or(0, |i| i + 1);
    let mut last = r
        .end
        .max(r.start + 1)
        .min(text.len())
        .saturating_sub(1)
        .max(start);
    // The byte before the end may sit inside a multi-byte character.
    while !text.is_char_boundary(last) {
        last -= 1;
    }
    let end = if text.as_bytes().get(last) == Some(&b'\n') {
        last + 1
    } else {
        text[last..].find('\n').map_or(text.len(), |i| last + i + 1)
    };
    start..end
}

#[cfg(test)]
thread_local! {
    /// Parses on this thread, so a test can prove a path never reparses.
    pub static PARSES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub fn parse(text: &str) -> Page {
    #[cfg(test)]
    PARSES.with(|n| n.set(n.get() + 1));
    let mut p = Page::default();
    let opts = crate::views::read::model::OPTIONS;
    // Open items: (range, marker end, nested list start) to cut the leaf.
    let mut items: Vec<(Range<usize>, Option<usize>)> = Vec::new();
    // The open image: its range, source, alt text and the paragraph around it.
    type Open = (Range<usize>, String, String, Option<Range<usize>>);
    let mut image: Option<Open> = None;
    let mut para: Vec<Range<usize>> = Vec::new();
    let mut ordered: Vec<bool> = Vec::new();
    let mut in_heading = false;
    for (ev, r) in Parser::new_ext(text, opts).into_offset_iter() {
        let r = r.start.min(text.len())..r.end.min(text.len());
        match ev {
            Event::Start(tag) => match tag {
                Tag::Paragraph => {
                    p.leaves.push(lines(text, r.clone()));
                    para.push(r);
                }
                Tag::Heading { level, .. } => {
                    in_heading = true;
                    let l = lines(text, r);
                    p.leaves.push(l.clone());
                    p.headings.push((l, level as u8));
                }
                Tag::Table(_) => {
                    let l = lines(text, r);
                    p.leaves.push(l.clone());
                    p.drawn.push((l, Drawn::Table));
                }
                Tag::CodeBlock(kind) => {
                    let l = lines(text, r);
                    p.leaves.push(l.clone());
                    p.code.push(l.clone());
                    if let CodeBlockKind::Fenced(_) = kind {
                        fences(text, l, &mut p.fences);
                    }
                }
                Tag::MetadataBlock(_) => {
                    let l = lines(text, r);
                    p.leaves.push(l.clone());
                    p.code.push(l.clone());
                    p.meta.push(l.clone());
                    fences(text, l, &mut p.fences);
                }
                Tag::FootnoteDefinition(_) => {
                    let src = &text[r.clone()];
                    if let Some(i) = src.find("]:") {
                        let pad = src[i + 2..].len() - src[i + 2..].trim_start_matches(' ').len();
                        p.hidden.push(r.start..r.start + i + 2 + pad);
                    }
                }
                Tag::HtmlBlock => p.leaves.push(lines(text, r)),
                Tag::List(start) => {
                    p.lists.push((r.clone(), start));
                    ordered.push(start.is_some());
                    if let Some(it) = items.last_mut() {
                        it.1.get_or_insert(r.start);
                    }
                }
                Tag::Item => {
                    let src = &text.as_bytes()[r.clone()];
                    let mut m = src
                        .iter()
                        .take_while(|b| b.is_ascii_digit() || b"-*+.)".contains(b))
                        .count();
                    m += src[m..].iter().take_while(|&&b| b == b' ').count().min(4);
                    p.containers.push((
                        r.clone(),
                        Container::Item {
                            marker: r.start..r.start + m,
                            ordered: ordered.last().copied().unwrap_or(false),
                            task: None,
                        },
                    ));
                    items.push((r, None));
                }
                Tag::BlockQuote(_) => p.containers.push((r, Container::Quote)),
                Tag::Link { dest_url, .. } => p.links.push((r, dest_url.to_string())),
                Tag::Image { dest_url, .. } => {
                    image = Some((r, dest_url.to_string(), String::new(), para.last().cloned()))
                }
                _ => {}
            },
            Event::End(TagEnd::Paragraph) => {
                para.pop();
            }
            Event::End(TagEnd::Heading(_)) => in_heading = false,
            Event::SoftBreak if !in_heading => {
                if let Some(i) = text[r.clone()].find('\n') {
                    p.soft_breaks.push(r.start + i);
                }
            }
            Event::End(TagEnd::List(_)) => {
                ordered.pop();
            }
            Event::End(TagEnd::Item) => {
                if let Some((it, nested)) = items.pop() {
                    // Its own lines: up to the line its nested list starts on.
                    let cut = nested.map_or(it.end, |n| lines(text, n..n).start);
                    p.leaves.push(lines(text, it.start..cut.max(it.start + 1)));
                }
            }
            Event::End(TagEnd::Image) => {
                if let Some((r, src, alt, para)) = image.take()
                    && para.is_some_and(|pr| text[pr].trim() == &text[r.clone()])
                {
                    p.drawn.push((lines(text, r), Drawn::Image { src, alt }));
                }
            }
            Event::Text(t) if image.is_some() => {
                if let Some(i) = image.as_mut() {
                    i.2.push_str(&t);
                }
            }
            Event::TaskListMarker(done) => {
                if let Some((_, Container::Item { task, .. })) = p
                    .containers
                    .iter_mut()
                    .rev()
                    .find(|(c, k)| matches!(k, Container::Item { .. }) && c.contains(&r.start))
                {
                    *task = Some((done, r));
                }
            }
            Event::Rule => {
                let l = lines(text, r);
                p.leaves.push(l.clone());
                p.drawn.push((l, Drawn::Rule));
            }
            Event::FootnoteReference(_) => p.hidden.push(r.start + 1..r.start + 2),
            // A Shift+Enter break's backslash (R-K1c): Read shows only the break.
            Event::HardBreak if text.as_bytes().get(r.start) == Some(&b'\\') => {
                p.hidden.push(r.start..r.start + 1)
            }
            _ => {}
        }
    }
    p.leaves
        .sort_by_key(|r| (r.start, std::cmp::Reverse(r.end)));
    p
}

/// The first and last lines of `block` when they are fences.
fn fences(text: &str, block: Range<usize>, out: &mut Vec<Range<usize>>) {
    let first = lines(text, block.start..block.start);
    out.push(first.clone());
    let body = text[block.clone()].trim_end_matches(['\n', '\r']);
    let last = lines(text, block.start + body.len()..block.start + body.len());
    // A quoted block's closing fence carries the quote's markers.
    let t = text[last.clone()].trim().trim_start_matches(['>', ' ']);
    if last != first && (t.starts_with("```") || t.starts_with("~~~") || t == "---" || t == "...") {
        out.push(last);
    }
}

/// The info string of the opening fence line `fence`: the code's language,
/// trimmed (R-K1g (5)).
pub fn language(text: &str, fence: &Range<usize>) -> Range<usize> {
    let line = text[fence.clone()].trim_end_matches(['\n', '\r']);
    let lead = line.len() - line.trim_start().len();
    let rest = &line[lead..];
    let mark = rest.chars().next().unwrap_or('`');
    let marks = rest.len() - rest.trim_start_matches(mark).len();
    let info = &line[lead + marks..];
    let start = fence.start + lead + marks + (info.len() - info.trim_start().len());
    start..fence.start + line.trim_end().len().max(start - fence.start)
}

/// `text` with the opening fence `fence` naming `lang` (trimmed; empty for
/// none).
pub fn set_language(text: &str, fence: &Range<usize>, lang: &str) -> String {
    let r = language(text, fence);
    let mut t = text.to_owned();
    t.replace_range(r, lang.trim());
    t
}

/// The smallest leaf holding byte `at` (a caret at a line's end is in it).
pub fn leaf_at(p: &Page, at: usize) -> Option<Range<usize>> {
    p.leaves
        .iter()
        .filter(|l| l.start <= at && at < l.end.max(l.start + 1))
        .min_by_key(|l| l.end - l.start)
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A range ending inside a multi-byte character (Devanagari, CJK) widens
    /// to whole lines without slicing mid-character (drive test AE-1).
    #[test]
    fn lines_never_slice_inside_a_character() {
        let t = "\u{915}\u{93f}\u{947} \u{4e2d}\n\u{6587}";
        for end in 1..=t.len() {
            for start in 0..end {
                if t.is_char_boundary(start) {
                    let r = lines(t, start..end);
                    assert!(
                        t.is_char_boundary(r.start) && t.is_char_boundary(r.end),
                        "{start}..{end}"
                    );
                }
            }
        }
        assert_eq!(lines(t, 0..2), 0..t.find('\n').unwrap() + 1);
    }

    /// R-K1g (5): a code block's language is its opening fence's info
    /// string, read and rewritten in place.
    #[test]
    fn a_fence_language_reads_and_writes_in_place() {
        let t = "Para.\n\n```rust\nlet x;\n```\n";
        let p = parse(t);
        let open = p.fences[0].clone();
        assert_eq!(&t[language(t, &open)], "rust");
        assert_eq!(
            set_language(t, &open, " py "),
            "Para.\n\n```py\nlet x;\n```\n"
        );
        assert_eq!(set_language(t, &open, ""), "Para.\n\n```\nlet x;\n```\n");
        let bare = "~~~\nx\n~~~\n";
        let open = parse(bare).fences[0].clone();
        assert_eq!(&bare[language(bare, &open)], "");
        assert_eq!(set_language(bare, &open, "js"), "~~~js\nx\n~~~\n");
    }

    const DOC: &str = "# Title\n\nSome **bold** text\nand more.\n\n- one\n  - [x] two\n- three\n\n> quoted\n> line\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n![pic](p.png)\n\n---\n\n```rust\nlet x = 1;\n```\n";

    fn at(s: &str) -> usize {
        DOC.find(s).unwrap()
    }

    #[test]
    fn a_caret_reveals_only_its_leaf_block() {
        let p = parse(DOC);
        let leaf = |s| leaf_at(&p, at(s)).map(|r| &DOC[r]);
        assert_eq!(leaf("bold"), Some("Some **bold** text\nand more.\n"));
        assert_eq!(leaf("Title"), Some("# Title\n"));
        // An item reveals its own line, not its children.
        assert_eq!(leaf("one"), Some("- one\n"));
        assert_eq!(leaf("two"), Some("  - [x] two\n"));
        assert_eq!(leaf("quoted"), Some("> quoted\n> line\n"));
        assert_eq!(leaf("| 1"), Some("| a | b |\n|---|---|\n| 1 | 2 |\n"));
        assert_eq!(leaf("let x"), Some("```rust\nlet x = 1;\n```\n"));
        // A blank line reveals nothing.
        assert_eq!(leaf_at(&p, at("\n\nSome") + 1), None);
        // The end of a line is still in it.
        assert_eq!(leaf_at(&p, at("# Title") + 7), Some(0..8));
    }

    #[test]
    fn drawn_blocks_containers_and_fences() {
        let p = parse(DOC);
        let drawn: Vec<_> = p.drawn.iter().map(|(r, d)| (&DOC[r.clone()], d)).collect();
        assert_eq!(drawn[0].0, "| a | b |\n|---|---|\n| 1 | 2 |\n");
        assert_eq!(
            drawn[1],
            (
                "![pic](p.png)\n",
                &Drawn::Image {
                    src: "p.png".into(),
                    alt: "pic".into()
                }
            )
        );
        assert_eq!(drawn[2], ("---\n", &Drawn::Rule));
        let fences: Vec<_> = p.fences.iter().map(|r| &DOC[r.clone()]).collect();
        assert_eq!(fences, ["```rust\n", "```\n"]);
        let task = p.containers.iter().find_map(|(_, c)| match c {
            Container::Item {
                task: Some((done, r)),
                marker,
                ..
            } => Some((*done, &DOC[r.clone()], &DOC[marker.clone()])),
            _ => None,
        });
        assert_eq!(task, Some((true, "[x]", "- ")));
        assert!(p.containers.iter().any(|(_, c)| *c == Container::Quote));
    }

    #[test]
    fn footnote_carets_definition_labels_and_break_slashes_are_hidden() {
        let t = "See this.[^1]\\\nNext.\n\n[^1]: The note.\n";
        let p = parse(t);
        let hidden: Vec<_> = p.hidden.iter().map(|r| &t[r.clone()]).collect();
        assert_eq!(hidden, ["^", "\\", "[^1]: "]);
    }

    #[test]
    fn an_image_inside_text_is_not_drawn_alone() {
        let p = parse("See ![pic](p.png) here.\n");
        assert!(p.drawn.is_empty());
    }
}
