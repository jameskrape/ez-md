# Interface

There is no title bar and no menu: just the document, a thin bar that holds
your tabs, and a folded corner that does everything else.

## Three ways to see one file

<p align="center">
  <img src="images/modes.webp" width="800" height="329" alt="The same plan document side by side in Source, Live and Read, in the Dark theme">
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
  <img src="images/bar-top.webp" width="800" height="310" alt="The bar at the top of the window in the Light theme, with three tabs, Undo, Redo, Copy document, the window buttons, the settings dots and the mode tab at the top right">
</p>

## Settings

<p align="center">
  <img src="images/settings.webp" width="324" height="844" alt="The settings popup in the Dark theme, unfolded from the corner: file actions, a profile picker set to Writing, theme swatches, fonts, sizes, and at the bottom 'Want the advanced configuration? Ask your agent' with a Copy prompt button">
  <img src="images/all-settings.webp" width="324" height="892" alt="The All settings page: theme, fonts, text size, zoom, heading sizes for H1 to H6, line heights and spacing, each one editable">
</p>

The first time ez-md starts, it offers two ways to set it up: **Talk to your
AI to set up**, which copies a prompt for your coding agent, or **Set up in
the app**, one page of live examples. You can skip it. **Run setup again**,
at the bottom of the settings popup, brings it back any time. Both paths are
described in the [agent guide](agent-guide.md#how-the-person-sets-it-up).

At the bottom of the settings popup sits **Want the advanced configuration?
Ask your agent**, with a **Copy prompt** button. It copies one line, with the
full path on your machine:

```text
Read %APPDATA%\ez-md\AGENT_GUIDE.md and follow it to interview me and configure ez-md for me.
```

ez-md writes that guide into its config folder and refreshes it when it
starts, so it always matches the version you run. It tells the agent how to
interview you, the format of every file, recipes for profiles and themes,
and one firm rule: touch nothing outside the ez-md config folder, and back
up `settings.json` before the first edit.

What there is to change:

- **Every setting and palette role,** from the heading scale and line
  heights to the bar's height, the corner's colors, tab behavior and every
  shortcut. All of them are on the **All settings** page with plain labels,
  and all of them live in one `settings.json` with a JSON Schema beside it.
- **Profiles** for different kinds of work, such as Writing, Code notes and
  Presenting. Each one changes only what it names, and you switch between
  them from the popup.
- **Theme files.** See [themes](themes.md#theme-files).
- **Live reload.** Edit the files yourself or let your agent do it; the
  window follows. A value the app cannot use falls back to its default on
  its own, without throwing away the rest of the file, and is listed at the
  top of All settings.

## Files

- **Your work is safe.** Saves go to a temporary file first and then replace
  the original, so a crash mid-save never leaves half a file. Unsaved edits
  are kept for recovery after a crash, and a file changed on disk by another
  program is noticed. Saving is yours to do unless you turn on "Save as you
  type" (`files.autosave`), which saves a named file after a pause in
  typing and never over a change another program made.
- **Drop a file to open it.** Drop one or many; each gets a tab. A file that
  is already open switches to its tab.
- **One window.** Opening another file from Explorer adds a tab to the
  window you already have.
- **Copy as it stands.** Copy document in the bar copies the whole
  document's Markdown, not HTML, and in Read every code block has its own
  Copy. Undo and Redo sit beside it, and a right-click on any text gives
  cut, copy and paste.
- **Size limits.** Live styling stops at 300 KB (the `files.live_max_kb`
  setting), so a larger file in Live shows as Source, and Read stops editing
  above 256 KB.

Things it does not do: export to HTML or PDF, plugins, sync, or fetch remote
images. Spell check is off until you turn it on in All settings; on Windows it
flags words the Windows dictionary does not know, in prose only, and a
right-click on a flagged word offers up to five suggestions, Add to
dictionary and Ignore.

## Find

<p align="center">
  <img src="images/find.webp" width="800" height="408" alt="Find in Live mode with the Dracula theme: the query fts5 typed in the find bar, '1 of 6' matches, and the first match marked in the heading">
</p>

**Find** works in all three modes (Ctrl+F), with a match count and case
matching. The rest of the keys are in [keyboard](keyboard.md).

Back to the [docs](README.md).
