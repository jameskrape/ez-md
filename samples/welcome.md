# Welcome to ez-md

A small, fast Markdown viewer and editor. This page uses every feature the
renderer supports, so it doubles as a test card.

## Text

Plain text with **bold**, *italic*, ***both***, `inline code`, ~~strike~~ and
a [link to the CommonMark spec](https://spec.commonmark.org/).

### Lists

- Click the mode tab in the corner to pick a mode
- Drop a file to open it
  - Nested items indent
  - And keep their markers
- Tabs live in the bar

1. Open a file
2. Read it at its proper shape
3. Edit without ceremony

- [x] A finished task
- [ ] One still open

#### Quote

> The document is the interface.
>
> Everything else stays quiet.

##### Code

```rust
fn main() {
    println!("hello from a fenced block");
}
```

###### Table

| Mode   | What it shows                  |
|--------|--------------------------------|
| Source | The Markdown as typed          |
| Live   | The Markdown, styled as typed  |
| Read   | The page, edited as a page     |

---

That is the whole tour. Press Ctrl+Shift+E to cycle the view mode.
