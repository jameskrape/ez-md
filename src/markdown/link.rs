//! Links in Read (R-K1g (5)): find the link at a place, write one over a
//! selection or a word, change its address, or take it away and keep the
//! text.

use std::ops::Range;

/// A link in the source: all of it, the part a reader sees, and its address.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub whole: Range<usize>,
    pub text: Range<usize>,
    pub url: String,
}

/// The link holding byte `at`, its ends included.
pub fn at(text: &str, at: usize) -> Option<Link> {
    use pulldown_cmark::{Event, Parser, Tag, TagEnd};
    let mut open: Option<(Range<usize>, String, Option<Range<usize>>)> = None;
    for (ev, r) in Parser::new_ext(text, crate::views::read::model::OPTIONS).into_offset_iter() {
        match ev {
            Event::Start(Tag::Link { dest_url, .. }) if open.is_none() => {
                open = Some((r, dest_url.to_string(), None));
            }
            Event::End(TagEnd::Link) => {
                if let Some((whole, url, inner)) = open.take()
                    && (whole.start..=whole.end).contains(&at)
                {
                    let text = inner.unwrap_or(whole.start + 1..whole.start + 1);
                    return Some(Link { whole, text, url });
                }
            }
            _ => {
                if let Some((_, _, inner)) = &mut open {
                    *inner = Some(match inner.take() {
                        Some(i) => i.start.min(r.start)..i.end.max(r.end),
                        None => r,
                    });
                }
            }
        }
    }
    None
}

/// An image line from its description and address (R-K1g (5)): brackets in
/// the description escaped, the address in angle form when it needs it.
pub fn image(alt: &str, url: &str) -> String {
    let alt = alt.trim().replace('[', "\\[").replace(']', "\\]");
    let url = url.trim();
    let url = if url.is_empty() {
        String::new()
    } else {
        dest(url)
    };
    format!("![{alt}]({url})")
}

/// An address that needs `<...>`: spaces, angle brackets or unbalanced
/// parentheses.
fn angled(url: &str) -> bool {
    let mut depth = 0i32;
    for c in url.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return true;
        }
    }
    depth != 0 || url.contains(|c: char| c.is_whitespace() || c == '<' || c == '>')
}

fn dest(url: &str) -> String {
    if angled(url) {
        // Inside `<...>` an angle bracket must be escaped (drive test E12).
        let url = url
            .replace('\\', "\\\\")
            .replace('<', "\\<")
            .replace('>', "\\>");
        format!("<{url}>")
    } else {
        url.to_owned()
    }
}

/// Ctrl+K's edit with the address `url` over the selection `a..b` (bytes):
/// a link the selection is in gets the new address (none takes the link
/// away and keeps its text); a selection, or else the word at the caret,
/// becomes the link text; with no word an autolink is written. Returns the
/// new text and the link text selected.
pub fn set(text: &str, a: usize, b: usize, url: &str) -> Option<(String, usize, usize)> {
    let (mut lo, mut hi) = (a.min(b), a.max(b));
    let url = url.trim();
    if let Some(l) = at(text, lo).filter(|l| hi <= l.whole.end) {
        let shown = &text[l.text.clone()];
        let with = if url.is_empty() {
            shown.to_owned()
        } else {
            format!("[{shown}]({})", dest(url))
        };
        let t = format!("{}{with}{}", &text[..l.whole.start], &text[l.whole.end..]);
        let s = l.whole.start + usize::from(!url.is_empty());
        return Some((t, s, s + shown.len()));
    }
    if url.is_empty() {
        return None;
    }
    let bytes = text.as_bytes();
    while lo < hi && bytes[lo].is_ascii_whitespace() {
        lo += 1;
    }
    while hi > lo && bytes[hi - 1].is_ascii_whitespace() {
        hi -= 1;
    }
    if lo == hi {
        let word = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
        lo = text[..lo]
            .char_indices()
            .rev()
            .take_while(|(_, c)| word(*c))
            .last()
            .map_or(lo, |(i, _)| i);
        hi += text[hi..]
            .chars()
            .take_while(|c| word(*c))
            .map(char::len_utf8)
            .sum::<usize>();
    }
    if lo == hi {
        let t = format!("{}<{url}>{}", &text[..lo], &text[lo..]);
        return Some((t, lo + 1, lo + 1 + url.len()));
    }
    let t = format!(
        "{}[{}]({}){}",
        &text[..lo],
        &text[lo..hi],
        dest(url),
        &text[hi..]
    );
    Some((t, lo + 1, hi + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// R-K1g (5): the image card writes its line back from its two fields.
    #[test]
    fn an_image_line_is_written_from_description_and_address() {
        assert_eq!(image(" A cat ", "cat.png"), "![A cat](cat.png)");
        assert_eq!(image("a [b]", "my pic.png"), "![a \\[b\\]](<my pic.png>)");
        assert_eq!(image("", ""), "![]()");
    }

    fn s(text: &str, a: usize, b: usize, url: &str) -> String {
        set(text, a, b, url)
            .map(|r| r.0)
            .unwrap_or_else(|| "NONE".into())
    }

    #[test]
    fn links_are_found_by_their_text_and_address() {
        let t = "see [the docs](https://x.y) now";
        let l = at(t, 6).unwrap();
        assert_eq!(&t[l.whole.clone()], "[the docs](https://x.y)");
        assert_eq!(&t[l.text.clone()], "the docs");
        assert_eq!(l.url, "https://x.y");
        assert_eq!(at(t, 2), None);
        let t = "go <https://e.com> now";
        let l = at(t, 8).unwrap();
        assert_eq!(&t[l.text.clone()], "https://e.com");
    }

    #[test]
    fn ctrl_k_writes_changes_and_removes_links() {
        assert_eq!(
            s("see docs now", 4, 8, "https://x.y"),
            "see [docs](https://x.y) now"
        );
        let (t, a, b) = set("see docs now", 4, 8, "u").unwrap();
        assert_eq!(&t[a..b], "docs");
        // The word at the caret.
        assert_eq!(s("see docs now", 6, 6, "u"), "see [docs](u) now");
        // No word: an autolink.
        assert_eq!(s("a  b", 2, 2, "https://e.com"), "a <https://e.com> b");
        // Awkward addresses take the angle form.
        assert_eq!(s("a b", 0, 1, "my file.md"), "[a](<my file.md>) b");
        assert_eq!(s("a b", 0, 1, "x(y"), "[a](<x(y>) b");
        assert_eq!(s("a b", 0, 1, "w(1)"), "[a](w(1)) b");
        // Drive test E12: angle brackets inside the angle form are escaped,
        // so the link still parses with the address as typed.
        let t = s("a b", 0, 1, "https://x/a)b<c>");
        assert_eq!(t, "[a](<https://x/a)b\\<c\\>>) b");
        assert_eq!(at(&t, 1).map(|l| l.url), Some("https://x/a)b<c>".into()));
        // An existing link: a new address, or none to take it away.
        assert_eq!(s("x [docs](old) y", 4, 4, "new"), "x [docs](new) y");
        assert_eq!(s("x [docs](old) y", 4, 4, ""), "x docs y");
        assert_eq!(s("x [docs](old) y", 3, 7, "  "), "x docs y");
        // Nothing to unlink, nothing to write.
        assert_eq!(s("a b", 0, 1, ""), "NONE");
        // Edges are trimmed of spaces, so no space sits inside the brackets.
        assert_eq!(s("a docs b", 1, 7, "u"), "a [docs](u) b");
    }
}
