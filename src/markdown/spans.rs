//! Live mode styling: Markdown text to contiguous styled spans (R-F25).

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::ops::Range;

/// The style of one run of text. Markers are the Markdown syntax itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Style {
    /// Heading level 1..=6, 0 for none.
    pub heading: u8,
    pub strong: bool,
    pub emphasis: bool,
    pub strike: bool,
    pub code: bool,
    pub code_block: bool,
    pub link: bool,
    pub list: bool,
    pub quote: bool,
    pub marker: bool,
    /// Inside a table: laid out in the code font so pipes line up (R-A9).
    pub table: bool,
    /// Raw HTML, a tag or a block: kept out of spell check (R-Q30).
    pub html: bool,
}

// Per-byte style bits while scanning; the heading level sits in the low 3 bits.
const STRONG: u16 = 1 << 3;
const EMPHASIS: u16 = 1 << 4;
const STRIKE: u16 = 1 << 5;
const CODE: u16 = 1 << 6;
const CODE_BLOCK: u16 = 1 << 7;
const LINK: u16 = 1 << 8;
const LIST: u16 = 1 << 9;
const QUOTE: u16 = 1 << 10;
const MARKER: u16 = 1 << 11;
const TABLE: u16 = 1 << 12;
const HTML: u16 = 1 << 13;

impl Style {
    fn from_bits(b: u16) -> Style {
        Style {
            heading: (b & 7) as u8,
            strong: b & STRONG != 0,
            emphasis: b & EMPHASIS != 0,
            strike: b & STRIKE != 0,
            code: b & CODE != 0,
            code_block: b & CODE_BLOCK != 0,
            link: b & LINK != 0,
            list: b & LIST != 0,
            quote: b & QUOTE != 0,
            marker: b & MARKER != 0,
            table: b & TABLE != 0,
            html: b & HTML != 0,
        }
    }
}

/// Contiguous spans covering `0..text.len()`, each cut on a char boundary.
pub fn spans(text: &str) -> Vec<(Range<usize>, Style)> {
    // One style per byte: containers mark their whole range as marker, then the
    // literal text inside clears it, so whatever syntax is left stays dimmed.
    let mut st = vec![0u16; text.len()];
    let opts = Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_TABLES;
    // Front matter stays dimmed: its text is not cleared.
    let mut in_meta = false;
    for (ev, r) in Parser::new_ext(text, opts).into_offset_iter() {
        let r = r.start.min(text.len())..r.end.min(text.len());
        let mask = match ev {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => {
                    match setext_underline(text, r.clone()) {
                        // Under three characters it is a list or rule being typed.
                        Some(u) if text[u.clone()].trim().len() < 3 => continue,
                        Some(u) => {
                            st[r.clone()]
                                .iter_mut()
                                .for_each(|b| *b |= level as u16 | MARKER);
                            // The underline is a marker at body size.
                            st[u].iter_mut().for_each(|b| *b &= !7);
                            continue;
                        }
                        None => level as u16,
                    }
                }
                Tag::Strong => STRONG,
                Tag::Emphasis => EMPHASIS,
                Tag::Strikethrough => STRIKE,
                Tag::Link { .. } | Tag::Image { .. } => LINK,
                Tag::Item => LIST,
                Tag::BlockQuote(_) => QUOTE,
                Tag::CodeBlock(kind) => {
                    // An indented block's range starts after the first
                    // line's indent; take the indent in (drive N1).
                    if matches!(kind, pulldown_cmark::CodeBlockKind::Indented) {
                        let pad = text.as_bytes()[..r.start]
                            .iter()
                            .rev()
                            .take_while(|&&b| b == b' ' || b == b'\t')
                            .count();
                        let r = r.start - pad..r.end;
                        st[r].iter_mut().for_each(|b| *b |= CODE_BLOCK | MARKER);
                        continue;
                    }
                    CODE_BLOCK
                }
                Tag::Table(_) => TABLE,
                Tag::MetadataBlock(_) => {
                    in_meta = true;
                    0
                }
                _ => continue,
            },
            Event::End(TagEnd::MetadataBlock(_)) => {
                in_meta = false;
                continue;
            }
            Event::Code(_) => {
                let bytes = &mut st[r.clone()];
                let src = &text.as_bytes()[r.clone()];
                let open = src.iter().take_while(|&&b| b == b'`').count();
                let close = src.iter().rev().take_while(|&&b| b == b'`').count();
                let inner = open..bytes.len() - close.min(bytes.len() - open);
                bytes.iter_mut().for_each(|b| *b |= CODE | MARKER);
                bytes[inner].iter_mut().for_each(|b| *b &= !MARKER);
                continue;
            }
            Event::TaskListMarker(_) | Event::Rule => 0,
            Event::Html(_) | Event::InlineHtml(_) if !in_meta => {
                st[r].iter_mut().for_each(|b| *b = (*b & !MARKER) | HTML);
                continue;
            }
            Event::Text(_) if !in_meta => {
                st[r].iter_mut().for_each(|b| *b &= !MARKER);
                continue;
            }
            _ => continue,
        };
        st[r].iter_mut().for_each(|b| *b |= mask | MARKER);
    }
    let mut out: Vec<(Range<usize>, Style)> = Vec::new();
    let mut start = 0;
    for i in 1..=st.len() {
        if i == st.len() || (st[i] != st[start] && text.is_char_boundary(i)) {
            out.push((start..i, Style::from_bits(st[start])));
            start = i;
        }
    }
    out
}

/// The underline line of a setext heading at `r`, or `None` for an ATX one.
fn setext_underline(text: &str, r: Range<usize>) -> Option<Range<usize>> {
    let src = &text[r.clone()];
    if src.trim_start().starts_with('#') {
        return None;
    }
    let body = src.trim_end_matches(['\n', '\r']);
    let at = body.rfind('\n')? + 1;
    Some(r.start + at..r.start + body.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOSTILE: &[&str] = &[
        "",
        "#",
        "# ",
        "plain",
        "héllo wörld, 日本語のテキスト",
        "emoji 👩‍👩‍👧 **b👍ld** `c🎉de`",
        "line\r\nnext\r\n# head\r\n",
        "**unclosed bold",
        "***x***",
        "``code with ` inside`` and ```triple```",
        "Setext\n======\n\nTwo\n---\n",
        "| a | b |\n|---|---|\n| 1 | 2 |\n",
        "<div>\n*html*\n</div>\n\ntext <b>inline</b>",
        "> quote **b**\n> - item\n\n1. one\n2. two\n",
        "```rust\nlet x = \"é\";\n```\n",
        "```\nunclosed fence\n",
        r"[link](http://x.y) <http://auto.link> \*esc\* &amp; ~~gone~~",
        "- [ ] task\n  - nested *é*\n",
        "\u{feff}# bom",
    ];

    fn assert_tiles(text: &str) {
        let s = spans(text);
        let mut at = 0;
        for (r, _) in &s {
            assert_eq!(r.start, at, "gap or overlap at {at} in {text:?}");
            assert!(r.end > r.start, "empty span in {text:?}");
            assert!(text.is_char_boundary(r.start) && text.is_char_boundary(r.end));
            at = r.end;
        }
        assert_eq!(at, text.len(), "spans do not cover {text:?}");
    }

    #[test]
    fn tiles_hostile() {
        for t in HOSTILE {
            assert_tiles(t);
        }
        assert!(!spans("x").is_empty());
    }

    /// The style of the byte at `needle`'s first occurrence.
    fn at(text: &str, needle: &str) -> Style {
        let i = text.find(needle).unwrap();
        spans(text)
            .into_iter()
            .find(|(r, _)| r.contains(&i))
            .unwrap()
            .1
    }

    #[test]
    fn styles_text_and_dims_markers() {
        let t = "## Head\n\n**bo** *it* `co` ~~st~~ [li](u)\n\n> qu\n\n- it\n\n```\nfe\n```\n";
        let h = at(t, "Head");
        assert_eq!((h.heading, h.marker), (2, false));
        assert_eq!(at(t, "## ").heading, 2);
        assert!(at(t, "## ").marker);
        assert!(at(t, "bo").strong && !at(t, "bo").marker);
        assert!(at(t, "**").strong && at(t, "**").marker);
        assert!(at(t, "it*").emphasis);
        assert!(at(t, "co").code && !at(t, "co").marker);
        assert!(at(t, "`").code && at(t, "`").marker);
        assert!(at(t, "st").strike);
        assert!(at(t, "li").link && !at(t, "li").marker);
        assert!(at(t, "(u)").link && at(t, "(u)").marker);
        assert!(at(t, "> ").quote && at(t, "> ").marker);
        assert!(at(t, "qu").quote && !at(t, "qu").marker);
        assert!(at(t, "- ").list && at(t, "- ").marker);
        assert!(at(t, "fe").code_block && !at(t, "fe").marker);
        assert!(at(t, "```").code_block && at(t, "```").marker);
        let setext = "Title\n=====\n";
        assert_eq!(at(setext, "Title").heading, 1);
        assert!(at(setext, "===").marker);
        assert_eq!(at("plain", "plain"), Style::default());
    }

    /// Drive N1: every line of an indented code block, the first too, has
    /// its indent styled as the block's marker, so the lines line up.
    #[test]
    fn an_indented_code_block_indents_every_line_alike() {
        let t = "    one\n    two\n    three\n\nafter\n";
        let first = spans(t)
            .into_iter()
            .find(|(r, _)| r.contains(&0))
            .unwrap()
            .1;
        let second = at(t, "    two");
        assert!(second.code_block && second.marker);
        assert_eq!(first, second, "the first line's indent is styled apart");
    }

    #[test]
    fn front_matter_and_partial_setext_are_not_headings() {
        // YAML front matter is dimmed metadata, not an H2 (review 06 S1).
        let fm = "---\ntitle: x\ntags: y\n---\n# Real\n";
        assert_eq!(at(fm, "title").heading, 0);
        assert!(at(fm, "title").marker);
        assert_eq!(at(fm, "Real").heading, 1);
        // A list or `=` begun under a paragraph does not flash it as a
        // heading while the underline is shorter than three (S2).
        for t in ["Things:\n-", "Things:\n- ", "Things:\n=", "Things:\n--"] {
            assert_eq!(at(t, "Things").heading, 0, "{t:?}");
        }
        assert_eq!(at("Things:\n===", "Things").heading, 1);
        // The setext underline is a dimmed marker at body size (S3).
        let u = at("Title\n=====\n", "===");
        assert_eq!((u.heading, u.marker), (0, true));
        // A thematic break is a marker (N1).
        assert!(at("a\n\n***\n", "***").marker);
    }
}
