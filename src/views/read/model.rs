//! Read mode's block model: the document parsed once into blocks and inline
//! spans, independent of egui so it can be tested.

use pulldown_cmark::{Alignment, CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use std::iter::Peekable;
use std::path::{Path, PathBuf};

/// How a run of text is styled.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub strong: bool,
    pub emphasis: bool,
    pub strike: bool,
    pub code: bool,
    pub link: Option<String>,
}

/// One piece of inline content.
#[derive(Clone, Debug, PartialEq)]
pub enum Inline {
    Text(String, Style),
    /// A hard line break.
    Break,
    /// An image; `src` is the destination as written.
    Image {
        alt: String,
        src: String,
        /// The link around the image, if any (a badge).
        link: Option<String>,
    },
    /// A task list marker, lifted into its item by the parser.
    Task(bool),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    /// No colon in the delimiter (`---`): the view picks (R-Q16).
    None,
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// `Some(checked)` for a task list item.
    pub task: Option<bool>,
    pub blocks: Vec<Block>,
}

pub type Cell = Vec<Inline>;

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading(u8, Vec<Inline>),
    Paragraph(Vec<Inline>),
    /// `start` is the first number of an ordered list.
    List {
        start: Option<u64>,
        items: Vec<Item>,
    },
    Quote(Vec<Block>),
    Code {
        lang: String,
        code: String,
    },
    Table {
        aligns: Vec<Align>,
        head: Vec<Cell>,
        rows: Vec<Vec<Cell>>,
    },
    Rule,
}

type Events<'a> = Peekable<Parser<'a>>;

/// Deepest container nesting kept; deeper quotes and lists are flattened into
/// their parent so neither the parser nor the renderer recurses without bound.
pub const MAX_DEPTH: usize = 32;

/// Parser options for Read, shared with find so block counts agree.
pub const OPTIONS: Options = Options::ENABLE_TABLES
    .union(Options::ENABLE_STRIKETHROUGH)
    .union(Options::ENABLE_TASKLISTS)
    .union(Options::ENABLE_YAML_STYLE_METADATA_BLOCKS)
    .union(Options::ENABLE_FOOTNOTES);

/// Parses Markdown into blocks.
pub fn parse(text: &str) -> Vec<Block> {
    let mut ev = Parser::new_ext(text, OPTIONS).peekable();
    let mut out = Vec::new();
    blocks(&mut ev, &mut out, 0);
    out
}

fn is_inline(e: &Event) -> bool {
    matches!(
        e,
        Event::Text(_)
            | Event::Code(_)
            | Event::InlineHtml(_)
            | Event::SoftBreak
            | Event::HardBreak
            | Event::TaskListMarker(_)
            | Event::FootnoteReference(_)
            | Event::InlineMath(_)
            | Event::DisplayMath(_)
            | Event::Start(
                Tag::Emphasis
                    | Tag::Strong
                    | Tag::Strikethrough
                    | Tag::Link { .. }
                    | Tag::Image { .. }
                    | Tag::Superscript
                    | Tag::Subscript
            )
    )
}

/// Reads blocks until the end of the enclosing container (consumed) or the input.
/// `depth` is the container nesting of `out`; containers opened at
/// `MAX_DEPTH` and unknown containers are flattened into `out` without
/// recursing (`open` counts them so their end tags are matched).
fn blocks(ev: &mut Events, out: &mut Vec<Block>, depth: usize) {
    let mut open = 0usize;
    loop {
        match ev.peek() {
            None => return,
            Some(Event::End(_)) => {
                ev.next();
                if open == 0 {
                    return;
                }
                open -= 1;
                continue;
            }
            // Tight list items hold inline content without a paragraph.
            Some(e) if is_inline(e) => {
                let mut inl = Vec::new();
                inlines(ev, &mut inl, true);
                out.push(Block::Paragraph(inl));
                continue;
            }
            _ => {}
        }
        let Some(e) = ev.next() else { return };
        let deep = depth >= MAX_DEPTH;
        match e {
            Event::Start(Tag::Paragraph) => {
                let mut inl = Vec::new();
                inlines(ev, &mut inl, false);
                out.push(Block::Paragraph(inl));
            }
            Event::Start(Tag::Heading { level, .. }) => {
                let mut inl = Vec::new();
                inlines(ev, &mut inl, false);
                out.push(Block::Heading(level as u8, inl));
            }
            Event::Start(Tag::BlockQuote(_)) if !deep => {
                let mut inner = Vec::new();
                blocks(ev, &mut inner, depth + 1);
                out.push(Block::Quote(inner));
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let lang = match kind {
                    CodeBlockKind::Fenced(info) => {
                        info.split_whitespace().next().unwrap_or("").to_owned()
                    }
                    CodeBlockKind::Indented => String::new(),
                };
                let code = raw_text(ev);
                out.push(Block::Code {
                    lang,
                    code: code.strip_suffix('\n').unwrap_or(&code).to_owned(),
                });
            }
            // YAML front matter is metadata: shown as written, on the code surface.
            Event::Start(Tag::MetadataBlock(_)) => {
                let code = raw_text(ev);
                out.push(Block::Code {
                    lang: "yaml".into(),
                    code: code.trim_end().to_owned(),
                });
            }
            // Raw HTML is shown as written, on the code surface; a comment is
            // not content (review 03 S6).
            Event::Start(Tag::HtmlBlock) => {
                let code = raw_text(ev);
                let trimmed = code.trim();
                if trimmed.starts_with("<!--") && trimmed.ends_with("-->") {
                    continue;
                }
                out.push(Block::Code {
                    lang: String::new(),
                    code: code.trim_end().to_owned(),
                });
            }
            Event::Start(Tag::List(start)) if !deep => {
                let mut items = Vec::new();
                while let Some(e) = ev.next() {
                    match e {
                        Event::Start(Tag::Item) => {
                            let mut inner = Vec::new();
                            blocks(ev, &mut inner, depth + 1);
                            items.push(item(inner));
                        }
                        Event::End(_) => break,
                        _ => {}
                    }
                }
                out.push(Block::List { start, items });
            }
            Event::Start(Tag::Table(al)) => out.push(table(ev, al)),
            Event::Rule => out.push(Block::Rule),
            // Too-deep quotes and lists, footnote definitions, metadata and the
            // rest: keep their content in `out`.
            Event::Start(_) => open += 1,
            _ => {}
        }
    }
}

/// Collects the text of a code or HTML block up to its end (consumed).
fn raw_text(ev: &mut Events) -> String {
    let mut s = String::new();
    for e in ev.by_ref() {
        match e {
            Event::Text(t) | Event::Html(t) => s.push_str(&t),
            Event::End(_) => break,
            _ => {}
        }
    }
    s
}

/// Lifts a leading task marker out of an item's first paragraph.
fn item(mut blocks: Vec<Block>) -> Item {
    let mut task = None;
    if let Some(Block::Paragraph(inl)) = blocks.first_mut()
        && let Some(Inline::Task(done)) = inl.first()
    {
        task = Some(*done);
        inl.remove(0);
    }
    Item { task, blocks }
}

fn table(ev: &mut Events, al: Vec<Alignment>) -> Block {
    let aligns = al
        .iter()
        .map(|a| match a {
            Alignment::Center => Align::Center,
            Alignment::Right => Align::Right,
            Alignment::Left => Align::Left,
            Alignment::None => Align::None,
        })
        .collect();
    let (mut head, mut rows, mut row) = (Vec::new(), Vec::new(), Vec::new());
    while let Some(e) = ev.next() {
        match e {
            Event::Start(Tag::TableCell) => {
                let mut cell = Vec::new();
                inlines(ev, &mut cell, false);
                row.push(cell);
            }
            Event::End(TagEnd::TableHead) => head = std::mem::take(&mut row),
            Event::End(TagEnd::TableRow) => rows.push(std::mem::take(&mut row)),
            Event::End(TagEnd::Table) => break,
            _ => {}
        }
    }
    Block::Table { aligns, head, rows }
}

/// Reads inline content. With `implicit` the run has no end tag of its own and
/// stops before the next block event; otherwise it consumes its end tag.
fn inlines(ev: &mut Events, out: &mut Vec<Inline>, implicit: bool) {
    let mut st = Style::default();
    let (mut strong, mut em, mut strike) = (0u32, 0u32, 0u32);
    loop {
        let Some(e) = ev.peek() else { return };
        if !is_inline(e) && !is_inline_end(e) {
            if !implicit && matches!(e, Event::End(_)) {
                ev.next();
            }
            return;
        }
        let e = ev.next().expect("peeked");
        let mut text = |s: &str, st: &Style| match out.last_mut() {
            Some(Inline::Text(t, s0)) if s0 == st => t.push_str(s),
            _ => out.push(Inline::Text(s.to_owned(), st.clone())),
        };
        match e {
            Event::InlineHtml(t) if is_br(&t) => out.push(Inline::Break),
            Event::Text(t)
            | Event::InlineHtml(t)
            | Event::InlineMath(t)
            | Event::DisplayMath(t) => text(&t, &st),
            Event::Code(t) => {
                let mut c = st.clone();
                c.code = true;
                text(&t, &c);
            }
            Event::SoftBreak => text(" ", &st),
            Event::HardBreak => out.push(Inline::Break),
            Event::TaskListMarker(done) => out.push(Inline::Task(done)),
            Event::FootnoteReference(l) => text(&format!("[{l}]"), &st),
            Event::Start(Tag::Strong) => strong += 1,
            Event::Start(Tag::Emphasis) => em += 1,
            Event::Start(Tag::Strikethrough) => strike += 1,
            Event::Start(Tag::Link { dest_url, .. }) => st.link = Some(dest_url.into_string()),
            Event::Start(Tag::Image { dest_url, .. }) => {
                let alt = raw_inline_text(ev);
                out.push(Inline::Image {
                    alt,
                    src: dest_url.into_string(),
                    link: st.link.clone(),
                });
            }
            Event::End(TagEnd::Strong) => strong = strong.saturating_sub(1),
            Event::End(TagEnd::Emphasis) => em = em.saturating_sub(1),
            Event::End(TagEnd::Strikethrough) => strike = strike.saturating_sub(1),
            Event::End(TagEnd::Link) => st.link = None,
            _ => {}
        }
        st.strong = strong > 0;
        st.emphasis = em > 0;
        st.strike = strike > 0;
    }
}

fn is_inline_end(e: &Event) -> bool {
    matches!(
        e,
        Event::End(
            TagEnd::Emphasis
                | TagEnd::Strong
                | TagEnd::Strikethrough
                | TagEnd::Link
                | TagEnd::Superscript
                | TagEnd::Subscript
        )
    )
}

/// An image's alt text: the plain text up to its end tag (consumed).
fn raw_inline_text(ev: &mut Events) -> String {
    let mut s = String::new();
    let mut depth = 0;
    for e in ev.by_ref() {
        match e {
            Event::Text(t) | Event::Code(t) => s.push_str(&t),
            Event::SoftBreak | Event::HardBreak => s.push(' '),
            Event::Start(_) => depth += 1,
            Event::End(_) if depth == 0 => break,
            Event::End(_) => depth -= 1,
            _ => {}
        }
    }
    s
}

/// `<br>`, `<br/>` or `<br />` in any case.
fn is_br(html: &str) -> bool {
    let h = html.trim().to_ascii_lowercase();
    let inner = h.strip_prefix("<br").and_then(|r| r.strip_suffix('>'));
    inner.is_some_and(|r| r.trim().trim_end_matches('/').trim().is_empty())
}

/// Decodes `%XX` escapes; anything malformed stays as written.
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = b
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok());
        match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(v) if b[i] == b'%' => {
                out.push(v);
                i += 3;
            }
            _ => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The local file an image destination names, resolved against the document's
/// folder. Remote and other URLs give `None`: they are never fetched.
pub fn resolve_image(src: &str, doc_dir: Option<&Path>) -> Option<PathBuf> {
    let src = src.trim();
    let path = match src.split_once(':') {
        // A one-letter scheme is a Windows drive (`C:\x.png`).
        Some((scheme, rest)) if scheme.len() > 1 => {
            if !scheme.eq_ignore_ascii_case("file") {
                return None;
            }
            // Only `file:///path`: a host (`file://host/`) or `file:////host` is a share.
            let rest = rest
                .strip_prefix("///")
                .filter(|r| !r.starts_with(['/', '\\']))?;
            // file:///C:/x.png keeps the drive; file:///home/x.png keeps the root.
            if rest.get(1..2) == Some(":") {
                rest.to_owned()
            } else {
                format!("/{rest}")
            }
        }
        _ => src.to_owned(),
    };
    // Two leading separators name a network host (`//host`, `\\host\share`, `\\?\UNC`).
    let unc = path
        .chars()
        .take(2)
        .filter(|c| matches!(c, '/' | '\\'))
        .count()
        == 2;
    if path.is_empty() || unc {
        return None;
    }
    // A query or fragment is not part of a file name.
    let path = path.split(['?', '#']).next().unwrap_or("");
    let path = PathBuf::from(percent_decode(path));
    let path = if path.is_absolute() {
        path
    } else {
        doc_dir?.join(path)
    };
    // On Windows only a drive path, or one relative to the document, is a
    // local file: a share, device or NT path never is (review 03 N12).
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        let local = match path.components().next() {
            Some(Component::Prefix(p)) => {
                matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
            }
            Some(Component::RootDir) => false,
            _ => true,
        };
        if !local {
            return None;
        }
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_matter_is_a_yaml_block_not_a_heading() {
        let b = parse("---\ntitle: x\n---\n# Real\n");
        assert_eq!(
            b[0],
            Block::Code {
                lang: "yaml".into(),
                code: "title: x".into()
            }
        );
        assert!(matches!(b[1], Block::Heading(1, _)));
    }

    fn t(s: &str) -> Inline {
        Inline::Text(s.to_owned(), Style::default())
    }
    fn styled(s: &str, f: impl FnOnce(&mut Style)) -> Inline {
        let mut st = Style::default();
        f(&mut st);
        Inline::Text(s.to_owned(), st)
    }

    #[test]
    fn headings_and_paragraphs() {
        let b = parse("# One\n\nSome text\nhere.\n\n###### Six\n");
        assert_eq!(
            b,
            vec![
                Block::Heading(1, vec![t("One")]),
                Block::Paragraph(vec![t("Some text here.")]),
                Block::Heading(6, vec![t("Six")]),
            ]
        );
    }

    #[test]
    fn inline_styles() {
        let b = parse("a **b** *c* ***d*** `e` ~~f~~ [g](http://x)  \nh");
        let Block::Paragraph(inl) = &b[0] else {
            panic!("{b:?}")
        };
        assert_eq!(
            inl,
            &vec![
                t("a "),
                styled("b", |s| s.strong = true),
                t(" "),
                styled("c", |s| s.emphasis = true),
                t(" "),
                styled("d", |s| {
                    s.strong = true;
                    s.emphasis = true
                }),
                t(" "),
                styled("e", |s| s.code = true),
                t(" "),
                styled("f", |s| s.strike = true),
                t(" "),
                styled("g", |s| s.link = Some("http://x".into())),
                Inline::Break,
                t("h"),
            ]
        );
    }

    #[test]
    fn nested_lists_and_tasks() {
        let b = parse("- a\n  - b\n- c\n\n3. x\n4. y\n\n- [x] done\n- [ ] open\n");
        assert_eq!(b.len(), 3);
        let Block::List { start: None, items } = &b[0] else {
            panic!("{b:?}")
        };
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].blocks[0], Block::Paragraph(vec![t("a")]));
        let Block::List { items: inner, .. } = &items[0].blocks[1] else {
            panic!("{items:?}")
        };
        assert_eq!(inner[0].blocks, vec![Block::Paragraph(vec![t("b")])]);
        let Block::List { start, items } = &b[1] else {
            panic!()
        };
        assert_eq!((*start, items.len()), (Some(3), 2));
        let Block::List { items, .. } = &b[2] else {
            panic!()
        };
        assert_eq!(items[0].task, Some(true));
        assert_eq!(items[1].task, Some(false));
        assert_eq!(items[1].blocks, vec![Block::Paragraph(vec![t("open")])]);
    }

    #[test]
    fn loose_task_list_keeps_state() {
        let b = parse("- [x] one\n\n- [ ] two\n");
        let Block::List { items, .. } = &b[0] else {
            panic!("{b:?}")
        };
        assert_eq!(items[0].task, Some(true));
        assert_eq!(items[0].blocks, vec![Block::Paragraph(vec![t("one")])]);
        assert_eq!(items[1].task, Some(false));
    }

    #[test]
    fn quote_code_rule_table() {
        let md = "> q\n>\n> > deep\n\n```rust extra\nfn x() {}\n```\n\n---\n\n| A | B | C |\n|:--|:-:|--:|\n| 1 | **2** | 3 |\n";
        let b = parse(md);
        assert_eq!(
            b[0],
            Block::Quote(vec![
                Block::Paragraph(vec![t("q")]),
                Block::Quote(vec![Block::Paragraph(vec![t("deep")])]),
            ])
        );
        assert_eq!(
            b[1],
            Block::Code {
                lang: "rust".into(),
                code: "fn x() {}".into()
            }
        );
        assert_eq!(b[2], Block::Rule);
        assert_eq!(
            b[3],
            Block::Table {
                aligns: vec![Align::Left, Align::Center, Align::Right],
                head: vec![vec![t("A")], vec![t("B")], vec![t("C")]],
                rows: vec![vec![
                    vec![t("1")],
                    vec![styled("2", |s| s.strong = true)],
                    vec![t("3")]
                ]],
            }
        );
    }

    #[test]
    fn images_keep_alt_and_src() {
        let b = parse("![a *cat*](img/cat.png) and ![web](https://x/y.png)");
        assert_eq!(
            b[0],
            Block::Paragraph(vec![
                Inline::Image {
                    alt: "a cat".into(),
                    src: "img/cat.png".into(),
                    link: None,
                },
                t(" and "),
                Inline::Image {
                    alt: "web".into(),
                    src: "https://x/y.png".into(),
                    link: None,
                },
            ])
        );
    }

    #[test]
    fn image_paths_resolve_against_the_doc_folder() {
        let dir = Path::new("notes");
        assert_eq!(
            resolve_image("img/cat.png", Some(dir)),
            Some(dir.join("img/cat.png"))
        );
        assert_eq!(
            resolve_image("my%20cat.jpg", Some(dir)),
            Some(dir.join("my cat.jpg"))
        );
        // An untitled document has no folder, so relative paths have nothing to resolve.
        assert_eq!(resolve_image("cat.png", None), None);
        let abs = std::env::temp_dir().join("cat.png");
        assert_eq!(resolve_image(abs.to_str().unwrap(), Some(dir)), Some(abs));
    }

    /// Review 03 S13: a document opened by its canonical path (`\\?\C:\...`
    /// on Windows) still finds the image beside it.
    #[test]
    fn an_image_beside_a_canonical_path_resolves() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.png"), b"x").unwrap();
        let canon = std::fs::canonicalize(dir.path()).unwrap();
        let p = resolve_image("a.png", Some(&canon)).expect("not resolved");
        assert!(p.is_file(), "{}", p.display());
    }

    #[test]
    fn remote_images_are_never_resolved() {
        let dir = Some(Path::new("notes"));
        for src in [
            "http://example.com/a.png",
            "https://example.com/a.png",
            "HTTPS://example.com/a.png",
            "//example.com/a.png",
            "data:image/png;base64,AAAA",
            "ftp://x/a.png",
            // UNC paths would send the user's credentials to the named host (S15).
            r"\\server\share\a.png",
            r"\\?\UNC\server\share\a.png",
            "file://server/share/a.png",
            "file:////server/share/a.png",
            "",
        ] {
            assert_eq!(resolve_image(src, dir), None, "{src}");
        }
        // An NT path names the share with one separator (review 03 N12);
        // backslashes are separators on Windows only.
        #[cfg(windows)]
        assert_eq!(resolve_image(r"\??\UNC\server\share\a.png", dir), None);
    }
}

#[cfg(test)]
mod depth_tests {
    use super::*;

    /// Deepest container nesting in a block tree.
    fn depth(blocks: &[Block]) -> usize {
        blocks
            .iter()
            .map(|b| match b {
                Block::Quote(inner) => 1 + depth(inner),
                Block::List { items, .. } => {
                    1 + items.iter().map(|i| depth(&i.blocks)).max().unwrap_or(0)
                }
                _ => 0,
            })
            .max()
            .unwrap_or(0)
    }

    /// Runs `f` on a thread with a small stack, so unbounded recursion shows up
    /// as an overflow here instead of only on big inputs.
    fn small_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
        std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(f)
            .unwrap()
            .join()
            .unwrap()
    }

    #[test]
    fn deep_nesting_is_capped_not_recursed() {
        let quotes = format!("{} x\n", ">".repeat(5000));
        let lists = format!("{}x\n", "- ".repeat(5000));
        for md in [quotes, lists] {
            let blocks = small_stack(move || parse(&md));
            let d = depth(&blocks);
            assert!((1..=MAX_DEPTH).contains(&d), "depth {d}");
        }
    }
}

#[cfg(test)]
mod review_tests {
    use super::*;

    fn t(s: &str) -> Inline {
        Inline::Text(s.to_owned(), Style::default())
    }

    #[test]
    fn html_comments_are_not_content() {
        let b = parse("<!-- INTERNAL-ONLY: x -->\n\ntext\n\n<div>kept</div>\n");
        assert_eq!(b[0], Block::Paragraph(vec![t("text")]));
        assert_eq!(b.len(), 2, "{b:?}");
    }

    #[test]
    fn inline_br_is_a_line_break() {
        let b = parse("a<br>b<BR/>c\n");
        assert_eq!(
            b[0],
            Block::Paragraph(vec![t("a"), Inline::Break, t("b"), Inline::Break, t("c")])
        );
    }

    #[test]
    fn footnotes_are_not_links() {
        let b = parse("Text[^1].\n\n[^1]: Note.\n");
        assert_eq!(b[0], Block::Paragraph(vec![t("Text[1].")]));
        assert_eq!(b[1], Block::Paragraph(vec![t("Note.")]));
    }

    #[test]
    fn badges_keep_their_link() {
        let b = parse("[![CI](https://x/ci.svg)](https://x/ci) text\n");
        assert_eq!(
            b[0],
            Block::Paragraph(vec![
                Inline::Image {
                    alt: "CI".into(),
                    src: "https://x/ci.svg".into(),
                    link: Some("https://x/ci".into()),
                },
                t(" text"),
            ])
        );
    }

    #[test]
    fn image_paths_are_percent_decoded_without_query_or_fragment() {
        let dir = Path::new("notes");
        assert_eq!(
            resolve_image("my%20cat%28b%29.png?raw=true#top", Some(dir)),
            Some(dir.join("my cat(b).png"))
        );
    }
}
