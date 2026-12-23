<p align="center">
  <img src="assets/logo/ez-md-64.png" width="64" height="64" alt="">
</p>
<h1 align="center">ez-md</h1>

<h3 align="center">A code editor should be a code editor.<br>A Markdown editor should be a Markdown editor.</h3>

<p align="center">
  A small native Markdown editor for Windows, written in Rust.<br>
  Three views of one file, Source, Live and Read, and you can edit in all three.
</p>

<p align="center">
  <a href="#download"><b>Download for Windows</b></a>&nbsp;&nbsp;&nbsp;
  <a href="#three-views-edit-in-any-of-them">Three views</a>&nbsp;&nbsp;&nbsp;
  <a href="#make-it-yours">Make it yours</a>&nbsp;&nbsp;&nbsp;
  <a href="docs/README.md">Docs</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/hero-themes-dark.webp">
    <img src="docs/images/hero-themes.webp" width="800" height="592" alt="The same Markdown page in ez-md's Read view, cycling through eight themes: the five built-in themes Light, Sepia, Dark, Dracula and High contrast, and the sample theme files Forest, Night owl and Paper.">
  </picture>
</p>

## Why not just use VS Code?

VS Code is a great code editor. In a code editor, Markdown is text, and the
page sits in a second pane. ez-md gives you the page, and you write on it.

| | VS Code | ez-md |
|---|---|---|
| Writing and reading | Text pane, preview in a second pane | One page in three views, all editable |
| Around the document | Activity bar, side bar, panels, minimap | The page, a thin bar with tabs, one corner |
| Built on | Electron, plus extensions | Native Rust, one exe, no browser engine |

## Three views. Edit in any of them.

<p align="center">
  <img src="docs/images/edit-anywhere.webp" width="800" height="592" alt="One file edited in all three views: words typed in Source, a task ticked in Live, then a sentence typed straight into the finished page in Read.">
</p>

- **Read** is the finished page, and you write on it like a word processor:
  no markers, even at the caret; tables edited cell by cell, with Tab to the
  next cell; click a task box to tick it. New tabs open in Read.
- **Live** is the Markdown with its markers, styled as you type.
- **Source** is the plain text, markers dimmed.

Ctrl+Shift+E cycles the views. Ctrl+F finds in all three. The full keyboard
is in [docs/keyboard.md](docs/keyboard.md).

## Download

**Windows 11.** Get the zip for your PC from the [latest release](https://github.com/jameskrape/ez-md/releases/latest), unzip it and run `ez-md.exe`. No installer, nothing to compile.

| Your PC | Download |
|---|---|
| Most Windows PCs (Intel or AMD processor) | `ez-md-0.1.0-windows-x64.zip` |
| ARM PCs (Snapdragon, Surface Pro X, Copilot+ ARM laptops) | `ez-md-0.1.0-windows-arm64.zip` (not tried on ARM hardware yet) |

Not sure? Open **Settings > System > About** and read **System type**: "x64-based processor" means x64, "ARM-based processor" means arm64.

The app is not code-signed yet, so the first launch may show "Windows protected your PC". Choose **More info**, then **Run anyway**. Each zip has a `.sha256` file beside it; in PowerShell, `Get-FileHash <zip>` should print the same hash (in capitals).

## Make it yours

<p align="center">
  <img src="docs/images/agent-theme.webp" width="800" height="400" alt="On the left, the Copy prompt pasted into a coding agent, an answer asking for Forest with amber headings and a lighter page, and the agent's edits to the settings and theme files; on the right, the ez-md window switches to Forest, then its headings turn amber and its page lightens as each edit lands.">
  <br><sub>Illustrated.</sub>
</p>

Open settings (the three dots by the corner) and press **Copy prompt**.<br>
Paste it into your coding agent.<br>
Watch the window change as it writes your theme and settings.

```text
Read %APPDATA%\ez-md\AGENT_GUIDE.md and follow it to interview me and configure ez-md for me.
```

122 settings and 23 palette roles, all in one `settings.json` with a JSON
Schema beside it, and the window follows your edits without a restart.

<p align="center">
  <img src="docs/images/custom-themes.webp" width="800" height="757" alt="The same document in three themes made as theme files: Fieldnotes, a pale green paper theme; Harbor, deep blue with teal links; and Sundown, warm brown with amber headings">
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

Not sure what you want? Your agent can run `ez-md --compare a.json b.json c.json`
to show themes side by side on your own document
([details](docs/themes.md#compare)).

## Small and native

One `ez-md.exe` with the C runtime built in: about 9 MB, about 4 MB zipped
(x64). No installer.

While you type in a 106 KB file, a frame takes a median 6 ms of CPU work in
Live and 7 ms in Read (Ryzen 9 7900X, measured without a window by
[the benchmark](scripts/bench-live.sh)).

## Themes

Five built-in themes, Light, Sepia, Dark, Dracula and High contrast, each
checked in the test suite for contrast, including under simulated colour
blindness. Theme files, the checks and the one Dracula exception are in
[docs/themes.md](docs/themes.md).

## What it leaves out

It is a Markdown editor and nothing else: no export to HTML or PDF, spell
check, plugins, sync or remote images. Read edits files up to 256 KB; above
that it is a read-only page. Live styles up to 300 KB; above that it shows
as Source.

Saves are atomic, and unsaved edits survive a crash ([details](docs/interface.md#files)).

## Build from source

You need a Rust toolchain ([rustup](https://rustup.rs)). Then:

```sh
git clone https://github.com/jameskrape/ez-md.git
cd ez-md
cargo run --release -- samples/tour.md
```

The program lands in `target/release/`. Pass it any Markdown file, or make it
the app that opens `.md` files. It is made and tested on Windows.

## Development

[![CI](https://img.shields.io/github/actions/workflow/status/jameskrape/ez-md/ci.yml?branch=main&label=CI)](https://github.com/jameskrape/ez-md/actions/workflows/ci.yml)

`cargo test` runs the tests alone. The gate runs formatting, lints, the tests
and the repository checks in one command (it needs bash; Git Bash works on
Windows):

```sh
bash scripts/check.sh
```

Personal project; not taking contributions.

The Dracula theme follows the [Dracula](https://draculatheme.com) palette,
and the Night owl sample theme follows Sarah Drasner's Night Owl.

## License

[MIT](LICENSE)
