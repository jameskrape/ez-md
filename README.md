# ez-md

<p align="center">
  <img src="docs/images/readme-title-ez-md.png" alt="The ez-md title card: the logo and name beside a small native editor window in the Dracula theme, with a heading set large and the Markdown markers dimmed beside it.">
</p>

<p align="center">
  <a href="https://github.com/jameskrape/ez-md/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/jameskrape/ez-md/ci.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=CI" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/jameskrape/ez-md?style=for-the-badge" alt="License: MIT"></a>
  <img src="https://img.shields.io/badge/Rust-1.95%2B-b7410e?style=for-the-badge&logo=rust&logoColor=white" alt="Rust 1.95 or newer">
  <img src="https://img.shields.io/badge/Platform-Windows-0078d4?style=for-the-badge&logo=windows&logoColor=white" alt="Platform: Windows">
</p>

<p align="center">
  A Markdown editor that opens in a blink and gets out of the way,<br>
  and a setup you change by telling your coding agent how you like to work.
</p>

## Why it exists

Most Markdown tools are a text box with a preview pane bolted on, or a whole
writing suite with a sidebar, a menu bar and a toolbar. ez-md is one small
native program with none of that. There is no title bar and no menu: just
the document, a thin bar that holds your tabs, and a folded corner that does
everything else.

Small does not mean fixed. Every color, size, spacing and shortcut is a
setting, and you do not have to learn any of them. Copy the "Ask your agent"
prompt from the settings popup, paste it into Claude Code, Codex or any
coding agent, and talk about how you read and write. The agent edits the
settings and the window changes while you watch.

## Make it yours

The first time ez-md starts, it offers two ways to set it up:

- **Talk to your AI to set up** copies a prompt for your coding agent (Claude
  Code, Codex or any other), the same prompt as the popup's "Ask your agent". The agent asks what you like and writes your
  settings, and the window changes as it does. The rest of this section is
  that path.
- **Set up in the app** opens one page of live examples: your own document
  drawn in each theme, text size, reading font, view mode and bar position.
  Click the one you like and it applies at once.

You can skip it. **Run setup again**, at the bottom of the settings popup,
brings it back any time.

<p align="center">
  <img src="docs/images/settings.png" width="324" alt="The settings popup in the Dark theme, unfolded from the corner: file actions, a profile picker set to Writing, theme swatches, fonts, sizes, and at the bottom 'Want the advanced configuration? Ask your agent' with a Copy prompt button">
  <img src="docs/images/all-settings.png" width="324" alt="The All settings page: theme, fonts, text size, zoom, heading sizes for H1 to H6, line heights and spacing, each one editable">
</p>

At the bottom of the settings popup sits **Want the advanced configuration?
Ask your agent**, with a **Copy prompt** button. It copies one line:

```text
Read %APPDATA%\ez-md\AGENT_GUIDE.md and follow it to interview me and configure ez-md for me.
```

with the full path on your machine. ez-md writes that guide into its config
folder and refreshes it when it starts, so it always matches the version you
run. It tells the agent how to interview you, the format of every file,
recipes for profiles and themes, and one firm rule: touch nothing outside the
ez-md config folder, and back up `settings.json` before the first edit.

A session goes something like this:

> **Agent:** What do you mostly open in ez-md: your own notes, READMEs from
> projects, or plans and specs from agents? And do you mostly read them or
> edit them?
>
> **You:** Plans from agents, mostly. I read far more than I edit.
>
> **Agent:** How far are you from the screen, and how does the text size
> feel? The default is 18 points; at 70 cm or more, 20 reads better. And
> light, dark or Dracula?
>
> **You:** About 75 cm, so bigger. And dark, I do this in the evening.
>
> **Agent:** Here is the plan: Dark theme, and a "Reviewing" profile that
> opens files in Read at 20 points with a 66 character column. Backing up
> your settings first. Go ahead?

The result is a few lines of JSON, and the open window picks them up on its
own, with no restart:

```json
{
  "theme": "Dark",
  "profile": "Reviewing",
  "profiles": {
    "Reviewing": { "default_mode": "Read", "base_size": 20, "line_width": 66 }
  }
}
```

What there is to change:

- **122 settings and 23 palette roles,** from the heading scale and line
  heights to the bar's height, the corner's colors, tab behavior and every
  shortcut. All of them are on the **All settings** page with plain labels,
  and all of them live in one `settings.json` with a JSON Schema beside it.
- **Profiles** for different kinds of work, such as Writing, Code notes and
  Presenting. Each one changes only what it names, and you switch between
  them from the popup.
- **Theme files.** Drop a JSON file in the `themes` folder, name a base
  theme and the colors you want different, and it appears in the theme
  picker. Corner radii are settings and the panel shadow is a theme role,
  so a theme can go flat, and two settings make it square.
- **Live reload.** Edit the files yourself or let your agent do it; the
  window follows. A value the app cannot use falls back to its default on
  its own, without throwing away the rest of the file, and is listed at the
  top of All settings.

<p align="center">
  <img src="docs/images/custom-themes.png" alt="The same document in three themes made as theme files: Fieldnotes, a pale green paper theme; Harbor, deep blue with teal links; and Sundown, warm brown with amber headings">
</p>

Three themes, each one small JSON file on top of a built-in. Sundown is all
of this:

```json
{
  "name": "Sundown", "base": "Dark",
  "page": "#2A201D", "bar": "#211916", "ink": "#F2E6DC", "muted": "#B8A293",
  "accent": "#F2A65A", "code_bg": "#362A26",
  "syntax": { "heading": "#F2A65A", "link": "#E8C170", "code": "#A8D5A2", "quote": "#D9B8A6" }
}
```

Not sure what you want? Say so. The agent writes two or three themes and
runs `ez-md --compare a.json b.json c.json`, and the window splits into one
column per theme on your own document, scrolling together. Click a column,
click it again to keep it (or press 1, 2 or 3), and it is copied into your
themes and set. Esc keeps what you had.

<p align="center">
  <img src="docs/images/compare.png" alt="A theme comparison: one document in three columns, in the Paper, Night owl and Forest sample themes, the first column marked as focused, its header saying how to keep it">
</p>

The same works for how the page is set. Ask for a roomier page or a
different font, and the agent compares two or three profiles: font, size,
line width and spacing, each drawn at its real size. If they cannot fit side
by side at that size, the window shows one at a time and 1, 2, 3 switch.
Keeping one saves it to your active profile, and your agent can put back
what you had. Agents that read images can ask for a picture first:
`ez-md --render page.png roomy.json notes.md` draws the page off screen and
writes the contrast figures beside it.

<p align="center">
  <img src="docs/images/compare-profiles.png" alt="A profile comparison: one document in two columns, each at its own font, size and line width, the header naming what differs">
</p>

## Three ways to see one file

<p align="center">
  <img src="docs/images/modes.png" alt="The same plan document side by side in Source, Live and Read, in the Dark theme">
</p>

- **Source** is the file as plain text in a monospace face, with the
  Markdown markers dimmed.
- **Live** is where you write. A `#` heading is set at heading size and
  weight as you type it, bold is bold, code sits on its own surface, and the
  markers stay in the text, dimmed, so what you see is exactly what is saved.
- **Read** is the finished page: task boxes, tables, quotes, code with its
  own Copy button, and local images. It is also where new tabs open, and you
  edit it like a word processor: the Markdown markers stay hidden, Ctrl+B
  and the other chords, the Format word in the bar or the bubble over a
  selection format the text, and the file changes as you type. Click a task
  box to tick it.

Each tab keeps its own mode, and switching keeps your place in the document.
Ctrl+Shift+E cycles through the three.

## The corner

Bottom right of the window, the bar ends in a tab with the current mode's
name, its corner folded back like the dog-eared corner of a page. With the
three dots beside it, it stands in for the menu bar.

- The **mode tab** shows the current view mode. Click it to pick Source,
  Live or Read from a short menu; Ctrl+Shift+E cycles through them. The
  settings popup's Mode button row makes a click cycle instead, or turns
  the tab into three icons, one per mode.
- The **three dots** unfold the settings popup from the corner. It holds
  what a menu bar would (New, Open, Save, Save as, Find, Quit) and the
  settings people change most, with the rest one click away.

The bar beside it is the window's handle. Drag it to move the window,
double-click it to maximize, and drag the edges to resize. Tabs live in the
bar, and the whole bar can sit at the top instead.

<p align="center">
  <img src="docs/images/bar-top.png" alt="The bar at the top of the window in the Light theme, with three tabs, Undo, Redo, Copy document, the window buttons, the settings dots and the mode tab at the top right">
</p>

## Themes

<p align="center">
  <img src="docs/images/themes.png" alt="One document in Read mode, cut on the diagonal into the five built-in themes: Light, Sepia, Dark, Dracula and High contrast">
</p>

Five themes are built in: Light, Dark, Sepia, Dracula and High contrast.
System picks Light or Dark to match your computer, switching when it does.
Sepia is a warm page that some readers find easier; its links are blue, so
they stay distinct for red-green colour blindness. High contrast is white on
black with every piece of text at 7:1 or better, for low vision. Dracula is
built on the official
palette, with its purple, orange, yellow, green and cyan carried into Live
mode's markers; its dimmed markers are a lighter Comment so they read at
4.5:1. Dark themes are a matter of preference, not a remedy for tired eyes.
Fonts come from your system: the reading font and the code font are both
yours to pick.

For dyslexia, spacing is the part with evidence behind it. **Text spacing**
in the settings popup widens letters and words together. Serif or Sans, the
italics switch and the built-in **Wide spacing** profile (wider spacing, an
upright sans face and a shorter line) help some readers and not others, so
try them on your own documents. Atkinson Hyperlegible, a face made for low
vision, is not bundled; once installed, pick it from the Reading font list.

There is no separate colour-blind theme because the built-ins do not need
one. Every built-in theme is checked in the test suite under simulated
protanopia, deuteranopia and tritanopia (Machado et al. 2009): text stays at
4.5:1 or better and the selection stays visible. Dracula keeps its canonical
red and selection, the one accepted exception. Theme files get the same check,
written to `settings-notices.txt` for you or your agent to read.

## Everything else you would expect

<p align="center">
  <img src="docs/images/find.png" alt="Find in Live mode with the Dracula theme: the query fts5 typed in the find bar, '1 of 6' matches, and the first match marked in the heading">
</p>

- **Find** in all three modes (Ctrl+F), with a match count and case
  matching.
- **Drop a file to open it.** Drop one or many; each gets a tab. A file that
  is already open switches to its tab.
- **Copy as it stands.** Copy document in the bar copies the whole
  document's Markdown, not HTML, and in Read every code block has its own
  Copy. Undo and Redo sit beside it, and a right-click on any text gives
  cut, copy and paste.
- **Your work is safe.** Saves go to a temporary file first and then replace
  the original, so a crash mid-save never leaves half a file. Unsaved edits
  are kept for recovery after a crash, and a file changed on disk by another
  program is noticed. Saving is yours to do unless you turn on "Save as you
  type" (`files.autosave`), which saves a named file after a pause in
  typing and never over a change another program made.
- **One window.** Opening another file from Explorer adds a tab to the
  window you already have.

Things it does not do: export to HTML or PDF, spell check, plugins, sync, or
fetch remote images. Live styling stops at 300 KB (the `files.live_max_kb`
setting), so a larger file in Live shows as Source, and Read stops editing
above 256 KB.

## Keyboard

| Keys | Does |
|---|---|
| Ctrl+Shift+E | Cycle Source, Live, Read |
| Ctrl+N / Ctrl+O | New, open |
| Ctrl+S / Ctrl+Shift+S | Save, save as |
| Ctrl+W / Ctrl+Q | Close tab, quit |
| Ctrl+Tab / Ctrl+Shift+Tab | Next and previous tab (also Ctrl+PageDown / Ctrl+PageUp) |
| Ctrl+F | Find; Enter or F3 for the next match, Shift with either for the previous |
| Ctrl+Shift+C | Copy the whole document |
| Ctrl+, | Settings |
| Ctrl+= / Ctrl+- / Ctrl+0 | Zoom in, out, reset (Ctrl+wheel zooms too) |
| Esc | Close the popup or find |
| Tab / Shift+Tab | In a list, nest or lift the item; over a selection, indent or outdent its lines; in a Read table cell, go to the next or previous cell with its text selected; elsewhere Tab indents |
| Esc, then Tab | Leave the editor for the bar |
| Ctrl+B / Ctrl+I / Ctrl+E | Bold, italic, inline code (Ctrl+Shift+X strikes through) |
| Ctrl+K | Link: type the address, Enter writes it, Esc cancels; Ctrl+click opens a link |
| Ctrl+Shift+1 to 6 / Ctrl+Shift+N | Heading 1 to 6, normal text |
| Ctrl+Shift+7 / 8 / 9 | Numbered, bullet, task list |
| Ctrl+Shift+. / Ctrl+Shift+K | Quote, code block |
| Ctrl+Enter | Tick or untick a task |
| Menu key / Shift+F10 | The right-click menu at the caret, with every format |

Each formatting key works in every mode and toggles: press it again to take
the format off.

Each shortcut in the `shortcuts` table can be rebound, given a second
chord, or turned off in `settings.json`. Tab and Shift+Tab, Esc then Tab,
Enter and F3 in Find, and the menu keys are fixed.

## Build and run

You need a Rust toolchain ([rustup](https://rustup.rs)). Then:

```sh
git clone https://github.com/jameskrape/ez-md.git
cd ez-md
cargo run --release -- samples/tour.md
```

The program lands in `target/release/`. Pass it any Markdown file, or make it
the app that opens `.md` files. It is made and tested on Windows.

## Development

`cargo test` runs the tests alone. The gate runs formatting, lints, the tests
and the repository checks in one command (it needs bash; Git Bash works on
Windows):

```sh
bash scripts/check.sh
```

Code comments and the research briefs cite rule codes (R-...) and review,
round and drive test numbers from the design record, which is not
published. This is a personal project shared to show how it is made; it
does not take contributions.

The Dracula theme follows the [Dracula](https://draculatheme.com) palette,
and the Night owl sample theme follows Sarah Drasner's Night Owl.

## License

[MIT](LICENSE)
