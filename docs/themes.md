# Themes

<p align="center">
  <img src="images/themes.webp" width="800" height="545" alt="One document in Read mode, cut on the diagonal into the five built-in themes: Light, Sepia, Dark, Dracula and High contrast">
</p>

## Built-in themes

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

## Colour vision

There is no separate colour-blind theme because the built-ins do not need
one. Every built-in theme is checked in the test suite under simulated
protanopia, deuteranopia and tritanopia (Machado et al. 2009): text stays at
4.5:1 or better and the selection stays visible. Dracula keeps its canonical
red and selection, the one accepted exception. Theme files get the same check,
written to `settings-notices.txt` for you or your agent to read.

## Theme files

Drop a JSON file in the `themes` folder of the config folder, name a base
theme and the colors you want different, and it appears in the theme
picker. Corner radii are settings and the panel shadow is a theme role,
so a theme can go flat, and two settings make it square. The repository's
[`samples/themes`](../samples/themes) folder has three to start from: Forest, Night owl and
Paper. The format of every palette role is in the
[agent guide](agent-guide.md#theme-files).

## Compare

Not sure what you want? Say so to your agent. It writes two or three themes
and runs `ez-md --compare a.json b.json c.json`, and the window splits into
one column per theme on your own document, scrolling together. Click a
column, click it again to keep it (or press 1, 2 or 3), and it is copied
into your themes and set. Esc keeps what you had.

<p align="center">
  <img src="images/compare.webp" width="800" height="417" alt="A theme comparison: one document in three columns, in the Paper, Night owl and Forest sample themes, the first column marked as focused, its header saying how to keep it">
</p>

The same works for how the page is set; see
[profiles and comparing them](agent-guide.md#how-the-person-sets-it-up).

Back to the [docs](README.md).
