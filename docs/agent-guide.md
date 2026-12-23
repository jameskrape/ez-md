# ez-md: configuration guide for coding agents

You are reading this because the person you work with clicked "Talk to
your AI to set up" (on first start) or "Ask your agent" (in settings) in
ez-md, a small Markdown viewer and editor, and pasted a prompt asking you to
follow this file. The window is usually open beside you, so each change you
make shows at once. The copy in the config dir ends with a reference the app
writes (every setting, palette role and shortcut, with defaults); "the end of
this file" means that reference. It works the same for Claude Code, Codex or
any other agent that can read and write files.

## Your job

1. **Interview the person** about how they read and write, a few questions at
   a time, offering a sensible default with every question.
2. **Configure ez-md for them** by editing files in its config folder, and
   nothing else.
3. **Check your work** and tell them what you changed and how to undo it.

Rules that hold for the whole session:

- **Edit only files inside the ez-md config folder** (paths below). Do not
  touch the person's documents, the app's install folder, the registry,
  shell profiles or anything else.
- **Back up first.** Before your first edit, copy `settings.json` to
  `settings.backup-<date>-<time>.json` in the same folder (skip this if the
  file does not exist yet). Say where the backup is.
- **The app reloads live.** It rereads `settings.json` and the theme files
  when they change on disk: within about a second while its window is on
  screen (never while it is minimized), and again when the person clicks
  into it. No restart. If `files.live_reload` is `false`, or before a large
  rewrite, ask the person to close ez-md first and reopen it after.
- **Change only what the person asked for.** Every key in `settings.json` is
  optional; a missing key means "the default". Prefer adding or changing a
  few keys over rewriting the file.
- **The app writes this file too.** Whenever a setting, the open tabs or the
  window place change, it rewrites `settings.json` in its own formatting,
  with only the keys that differ from the defaults. So read the file again
  immediately before each write, change keys in place, and expect your
  formatting to be replaced. If the file changed on disk, the app reads it
  before it saves, so your edit wins.
- **Never edit** `session` or `window` (the app keeps them), `AGENT_GUIDE.md`
  or `settings.schema.json` (the app rewrites both on start), or the
  `recovery` and `instance` folders and `instance.lock` (crash recovery and
  single instance; on Windows they live in `%LOCALAPPDATA%\ez-md`, not with
  the settings, so a roaming profile never carries unsaved work).
- **Ask before deleting** anything the person made, such as a theme file.

## Where the files are

The prompt you were given names the exact folder, and the reference at the
end of this file repeats it. In general:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\ez-md` (for example `C:\Users\<name>\AppData\Roaming\ez-md`) |
| macOS | `~/.config/ez-md` (or `$XDG_CONFIG_HOME/ez-md` when that is set) |
| Linux | `$XDG_CONFIG_HOME/ez-md`, usually `~/.config/ez-md` |

If the environment variable `EZ_MD_CONFIG_DIR` is set, that folder is used
instead.

What lives there:

| File | What it is | Who edits it |
|---|---|---|
| `settings.json` | All settings, profiles and color overrides | You and the app |
| `settings.schema.json` | JSON Schema for `settings.json`; theme files follow `$defs/theme` | The app |
| `themes/*.json` | One theme per file | You |
| `settings-notices.txt` | Values the app could not use, one per line, then lines with `colour check:` for theme files that fail the colour vision check (advice: the theme still works); absent when all is well | The app |
| `settings.bad.json` | A `settings.json` that was not valid JSON, set aside | Nobody; read it to recover |
| `AGENT_GUIDE.md` | This file | The app |
| `compare-result.json` | The outcome of the last `--compare` (see Propose themes and profiles) | The app; you read it |

## The interview

Hold a conversation, not a form. Ask two or three related questions at a
time, offer the default in each, and accept "skip" or "you pick" as answers.
Keep notes of the answers; change files only after the summary in the last
step is confirmed. If the person already said what they want, skip the
questions that are answered.

**1. What the app is for.**
- "What do you mostly open in ez-md: your own notes, READMEs and docs from
  projects, plans and specs from agents, or something else?"
- "When you open a file, do you mostly read it or edit it?" ez-md has three
  view modes: **Source** (plain Markdown in a monospace font), **Live** (you
  edit, and headings, bold, code and links are styled as you type) and
  **Read** (fully rendered, and you edit it like a word processor: the
  Markdown markers stay hidden, and Ctrl+B, the Format word or the bubble
  format the text; a click on a table cell edits it in place, Tab and Enter
  move between cells, and Escape cancels the typing in that cell, which
  Ctrl+Z brings back). Default for new tabs: Read.
- If they write in ez-md: "Would you like spell check?" It is off by
  default (`spell_check`). On Windows it puts a wavy line under words the
  Windows dictionary does not know, in prose only (never code, links or
  front matter); it does not catch every mistake.

**2. Size and eyesight.**
- Ask this before fonts and colours: size has the strongest evidence of any
  setting. "How far are you from the screen, roughly? And how does the text
  size feel?" The default is 18 points, which clears the legibility floor at
  about 60 cm; at 70 cm or more, offer 20. Zoom scales everything, the bar
  included (100% by default, up to 400%; past what the window can show, the
  rest goes into the text); text size changes only the document.
- "Do you like a narrow column (easier to read) or a wide one (more on
  screen)?" The line width is counted in average characters; see the
  default in the reference. Source mode is never capped.
- "Serif or sans for reading?" `reading_face` is `"serif"` (default) or
  `"sans"` (Verdana, Arial, Helvetica, DejaVu, Liberation or Noto Sans,
  whichever is installed first). A named `body_font` wins over it. Neither
  is better for most readers; some readers with dyslexia prefer sans.
- If italic text is hard to read for them (some readers with dyslexia find
  it so), set `typography.italics` to `false`: emphasis becomes upright and
  bold, and quotes upright.
- Numbers in Read tables: with a reading font whose figures dip below the
  line (old-style, as the default serifs), a column of numbers is drawn in
  the interface font so its figures line up (`typography.table_figures`,
  `"auto"`). If they want every cell in the reading font, set it to
  `"body"`.
- A Read table column of numbers whose delimiter row is plain `---` lines
  up on the right, header too (`typography.table_number_align`, `"auto"`).
  Colons written in the file (`:---`, `:---:`, `---:`) always win, and the
  file is never changed. To align only as the Markdown says, set it to
  `"markdown"`. A column counts as numbers when most of its filled cells
  are; empty cells and the placeholders n/a, -, ?, TBD and none count as
  blank.
- "Does text feel crowded?" `typography.letter_spacing` widens letters and,
  following it, words (0.12 is the WCAG value; the popup steps by 0.06).
  Leave `typography.word_spacing` null unless they ask: set under letter
  spacing it slows reading, and a notice says so. Tabs over 64 KB draw
  without spacing, and say so.
- "More space between lines, or tighter?" (`typography.body_line_height`,
  default 1.55).

**3. Light, dark and color.**
- "Light, dark, or something else?" Built in: Light, Dark, Sepia (a warm
  page some readers find easier), Dracula, and High contrast (white on black,
  every text at 7:1 or more, for low vision). "System" follows the
  computer's light or dark setting as it changes; write it only if the person
  asks for that. Dark and Dracula are a preference: never say they are easier
  on the eyes.
- If the person is colour blind ("I am red-green colour blind, check my
  theme"): every built-in except Dracula keeps every distinction under
  simulated protanopia, deuteranopia and tritanopia, so no special theme is
  needed. For a theme file, read its `colour check:` lines in
  `settings-notices.txt` and fix them. Dracula keeps its canonical red and
  selection, which are weaker for protanopia; say so if they pick it.
- "Do you switch between light and dark by time of day?" The app has no
  clock-based switching; offer two profiles ("Day" and "Night") the person
  can switch between in one click instead. Only one profile is active at a
  time and profiles do not stack, so a night look and a writing setup are
  either one profile ("Writing (night)") or the night look goes in the base
  settings.
- "Any colors you love or cannot stand? A favorite editor theme?" If yes,
  offer a custom theme file built on the closest built-in (recipe below).
  Keep text contrast readable: aim for at least 4.5 to 1 between `ink` and
  `page`, and between `muted` and both `page` and `bar`.

**4. Fonts.**
- "Do you have a favorite reading font and a favorite code font?" ez-md uses
  fonts installed on the computer; it bundles no reading or code font. By default it picks a
  serif for reading (Constantia, Georgia, Charter and others, first found)
  and a monospace font for code (Consolas, Cascadia Mono, JetBrains Mono,
  Menlo and others).
- Offer to list the installed families. On Windows look in
  `C:\Windows\Fonts` and `%LOCALAPPDATA%\Microsoft\Windows\Fonts`, on macOS
  in `/System/Library/Fonts`, `/Library/Fonts` and `~/Library/Fonts`, on
  Linux run `fc-list : family`. Settings take the **family name** ("Georgia",
  "JetBrains Mono"), not a file name. A family with no bold file shows
  headings by size only.

**5. Layout and motion.**
- "Bar at the bottom (default) or the top?" The bar holds the tabs, the
  window buttons and the corner, and drags the window.
- "Should a click on the mode tab in the corner list the three modes
  (default), go straight to the next one, or show three icons, one per
  mode?" (`corner.click`: `"menu"`, `"cycle"` or `"icons"`; the popup's
  Mode button row sets it too; Ctrl+Shift+E cycles either way).
- "Should motion follow the Windows animation setting (default), always
  play, or never?" (`animations`: `system`, `on` or `off`).
- "Reopen the files you had open last time when the app starts?" (default
  yes).

**6. Keyboard.**
- "Which shortcuts do you use most, and is there any you would change or
  that clashes with something else you use?" Show the current ones from the
  reference (section Shortcuts). Each action takes a list of chords, so an
  action can have two. Alt chords are not allowed (they collide with AltGr
  on many keyboards).

**7. Kinds of work, for profiles.**
- "Do you do different kinds of work that want different setups, like
  writing, reading code notes, or presenting on a shared screen?" Each kind
  can be a profile: a named set of changes the person switches to from the
  settings popup. Offer the three examples below as a starting point, tuned
  to the answers so far. Profiles are optional.

**8. Summary.** List every change you plan, in plain words ("text size 18,
Dark theme, a Writing profile with a narrower column"), and ask for a yes.
Then back up, edit, verify (below), and report.

## settings.json

A JSON object. Every key is optional; a missing key uses its default, and
the app keeps keys it does not know. A full example of a configured file
(JSON has no comments; the notes follow it):

```json
{
  "theme": "Dark",
  "body_font": "Georgia",
  "mono_font": "Cascadia Mono",
  "base_size": 18,
  "zoom": 1.0,
  "default_mode": "Read",
  "bar_position": "Bottom",
  "copy_button": "bar",
  "undo_buttons": "bar",
  "line_width": 68,
  "tab_width": 4,
  "word_wrap": true,
  "line_numbers": false,
  "reopen_session": true,
  "animations": "system",
  "typography": {
    "body_line_height": 1.65,
    "heading_scale": [2.0, 1.6, 1.3, 1.15, 1.0, 0.9]
  },
  "bar": { "height": 32, "text_size": 13 },
  "timing": { "message_seconds": 2.5 },
  "shortcuts": {
    "cycle_mode": ["Ctrl+Shift+E", "F5"],
    "quit": []
  },
  "colors": {
    "accent": "#E0A458",
    "syntax": { "link": "#E0A458" }
  },
  "profile": null,
  "profiles": {
    "Writing": { "default_mode": "Live", "line_width": 62 }
  }
}
```

Notes on that example:

- `theme` names a built-in theme (`Light`, `Dark`, `Sepia`, `Dracula`,
  `High contrast`), `System` (Light or Dark as the system is set,
  following it live), or a theme file's name. Case does not matter. With no
  `theme` saved, the app starts in `Light` or `Dark` to match the system and
  writes nothing.
- `body_font` and `mono_font` are family names; `null` or a missing key picks
  automatically.
- `base_size` is points; `zoom` is a factor (1.0 is 100%). With
  `follow_os_text_scale` on (default), the Windows text size multiplies it.
- `default_mode` is `Source`, `Live` or `Read`; `bar_position` is `Bottom`
  or `Top`. `copy_button` is `bar`, `page` or `hidden` (Ctrl+Shift+C copies
  either way); `undo_buttons` is `bar` or `hidden` (Ctrl+Z and Ctrl+Y work
  either way). `animations` is `system` (follows Windows), `on` or `off`; an
  older `true` reads as `system` and `false` as `off`.
- Groups (`typography`, `bar`, `corner`, `tabs`, `layout`, `frame`,
  `startup`, `timing`, `files`, `shortcuts`) take only the keys you change.
  Here `typography` changes the line height and restates the heading scale
  (H1 to H6, multiples of the text size: `2.0`, never a percentage like
  `200`; each is kept between 0.3 and 6).
- Whole-number settings (`line_width`, `bar.height` and the like) are best
  written without a decimal point: `62`.
- `shortcuts.cycle_mode` binds two chords; `"quit": []` turns Ctrl+Q off.
- `colors` lays palette roles over the chosen theme, in the same shape as a
  theme file. Remove a key to go back to the theme's color.
- `profile` is the active profile's name, or `null` for none.
- `profiles` maps a name to a partial settings object.
- `spell_check` (default `false`) marks words the Windows dictionary does
  not know, in Source, Live and editable Read; a right-click on one offers
  up to five suggestions, Add to dictionary and Ignore (this session only).
  It uses the Windows language; `spell_language` (default `null`) names
  another tag, such as `"en-GB"`, if Windows has its dictionary. Words added
  go to the Windows user dictionary, a plain UTF-16 word list per language
  at `%AppData%\Microsoft\Spelling\<language>\default.dic` (for example
  `en-US`), shared with other Windows apps; add project terms there one per
  line. Off Windows the setting is accepted and does nothing.
- `onboarding` (default `true`) offers setup when the app starts with no
  `settings.json`. Writing any setting creates the file, so setup does not
  come back; the person can still run it from the settings popup.

The schema beside the file, `settings.schema.json`, lists every key with its
type, range and default; validate against it when you can. A
`"$schema": "./settings.schema.json"` key is allowed (in theme files too)
and ignored by the app. The reference at
the end of this file lists the same keys with plain descriptions.

### What happens to a bad value

The app never throws a file away because of one mistake. Each value is
checked on its own: a value of the wrong type, an unknown theme role, a
chord it cannot read, keeps that one setting at its default, and a number
outside its range is clamped. A value the app could not use stays in
`settings.json` as written when the app saves, until that setting is
changed in the app. Each such value is written as one line to
`settings-notices.txt`, shown at the top of "All settings" in the app, and
announced once with a short message. A theme name that matches no theme
draws as Light, with a notice, until the file appears. A profile that is
not an object is dropped alone, with a notice. If `settings.json` is not
valid JSON while the app runs, the app keeps its current settings, leaves
the file where it is, saves nothing, and reads it again once it parses. If
it is not valid JSON when the app starts, it is renamed `settings.bad.json`
and the app starts from defaults; recover from it or from your backup.

## Profiles

A profile is a named, partial `settings.json` stored under `profiles`. While
it is active, its keys override the base settings; everything else stays as
in the base. The person switches profiles in the settings popup (the three dots
by the corner, or Ctrl+,) under "Profile", and the choice is remembered.
The picker always lists the built-in "Wide spacing" profile, so do not give
a new profile that name. A profile cannot set
`profile`, `profiles`, `session` or `window`. A change the person makes in
the app while a profile is active is saved into that profile. Only one
profile is active at a time; profiles do not stack. A `colors` object in a
profile replaces the base `colors` whole rather than merging with it, so
repeat any base colors the profile should keep.

Three examples to offer, then tune:

```json
{
  "profiles": {
    "Writing": {
      "default_mode": "Live",
      "base_size": 18,
      "line_width": 62,
      "typography": { "body_line_height": 1.7 }
    },
    "Code notes": {
      "default_mode": "Source",
      "theme": "Dark",
      "word_wrap": false,
      "typography": { "code_size": 0.95 }
    },
    "Presenting": {
      "default_mode": "Read",
      "theme": "Light",
      "zoom": 1.5,
      "animations": "off",
      "bar_position": "Top"
    }
  }
}
```

## Theme files

One JSON object per file in the `themes` folder (create the folder if it is
not there), for example `themes/harbor.json`:

```json
{
  "name": "Harbor",
  "base": "Dark",
  "page": "#16232E",
  "bar": "#101A22",
  "ink": "#E3E8EC",
  "muted": "#93A4B3",
  "accent": "#5FB3B3",
  "code_bg": "#1D2D3A",
  "shadow": "#00000080",
  "syntax": {
    "heading": "#E3E8EC",
    "link": "#5FB3B3",
    "code": "#C5E1A5"
  }
}
```

- `name` is what the theme picker shows; it defaults to the file name.
- `base` is the theme it starts from: `Light`, `Dark`, `Sepia`, `Dracula`,
  `High contrast` or another theme file's name. Every role left out comes
  from the base.
- Set `dark` to `true` for a dark theme on a light base (it switches the
  app's own widget style), and the reverse.
- The roles are listed at the end of this file. Colors are `"#RRGGBB"`;
  `shadow` is `"#RRGGBBAA"` or `"none"`.
- The new theme shows in the settings popup's theme row and in "All
  settings". Select it by setting `"theme": "Harbor"`.

## Recipes

**Flat panels.** Add `"shadow": "none"` to a theme file or to `colors`.
Square or rounder corners: set `layout.panel_radius` and
`layout.control_radius` (0 to 16). Spacing is a fixed 4 px scale in the app
and is not a setting.

**Make a profile.** Add an entry under `profiles` with only the keys that
differ. To switch to it right away, also set `"profile": "<name>"`.

**Switch profile from a file.** Set `"profile"` to the name, or to `null` for
none.

**Make a theme from a base.** Create `themes/<name>.json` with `name`,
`base` and the roles to change. Write the theme file first, then set
`"theme": "<name>"` in `settings.json` (or in a profile, so the theme comes
with the profile); the other order shows the person an error for a moment.

**Propose themes and profiles.** When the person is unsure what they want
("something calmer", "a dark theme that is not so blue", "a roomier page",
"a different font"), show them two or three options side by side and let
them pick in the app. A candidate is a theme or a profile.

1. Write two or three candidate theme files (same shape as above) in a
   scratch folder of your own, **not** in `themes`, for example
   `<temp>/ez-md-candidates/calm-paper.json`. Make them genuinely different
   from each other (light against dark, warm against cool), give each a
   `name`, and keep the contrast rules from the interview. A built-in name
   (`Light`, `Dark`, `Sepia`, `Dracula`, `High contrast`) or an installed
   theme's name also works as a candidate.

   A profile candidate is a `.json` holding `name` and any of: `theme`,
   `colors`, `body_font`, `reading_face`, `mono_font`, `base_size`,
   `line_width`, `typography`. For example:

   ```json
   {
     "name": "Roomy",
     "reading_face": "sans",
     "base_size": 20,
     "line_width": 60,
     "typography": { "body_line_height": 1.7 }
   }
   ```

   A file with palette roles or `base` is a theme file. Candidates may mix
   (a theme, a profile, a built-in name). Any other key, a font that is not
   installed, or a value the app would have to correct is exit code 2 with
   `reasons`. A `theme` in a profile candidate must be built in or already in
   `themes` (not `System`). Vary one or two things per round (the font, then
   the size), so the person can tell what made the difference.
   The app never creates a profile: for a new named one, add
   it under `profiles`, set `profile` to it, then run the comparison, and
   the pick lands in it.
2. Run, with absolute paths or from the scratch folder:

   ```
   ez-md --compare calm-paper.json night.json Dracula
   ```

   Add a Markdown file as the last argument to compare on it; otherwise the
   person's active tab is used. If ez-md is already open, the request goes
   to that window: it does not jump to the front, so tell the person to
   click into it. Otherwise a new window opens.
3. If the command exits with code 2, nothing opened: read the `reasons` in
   `compare-result.json` in the config folder, fix the files and run it
   again. Otherwise the file says `"state": "pending"`. If it also has
   `colour_checks`, those candidates fail the colour vision check (text under
   4.5:1, or a selection too close to the page, for normal vision or simulated
   protanopia, deuteranopia or tritanopia). Fix your own files and run again;
   a built-in such as Dracula keeps its canonical colours on purpose. Each
   column also says how many findings it has.
4. Tell the person what they are looking at: one column per candidate,
   numbered, each at its real font, size and line width, the header naming
   what differs; click a column to focus it and click it again to keep it,
   or press 1, 2 or 3 to keep one at once; Enter keeps the focused one
   (Left, Right or Tab move the focus); Esc keeps what they have. When
   profile candidates cannot fit side by side at their real size, the window
   shows one at a time: 1, 2, 3 switch, Enter keeps the one shown, Esc keeps
   what they have; clicking a name at the top shows it, clicking it again
   keeps it. A pick is what the person likes the look of. Never tell them it
   reads faster: preference does not predict reading speed.
5. Poll `compare-result.json` every second or two until `state` is no longer
   `pending`. It is a small JSON object:
   `{"state": "picked", "picked": "Calm paper", "candidates": [...]}`.
   - `picked`: the app has copied that file into `themes` (adding ` 2` to the
     name, and `-2` to the file name, if a different theme already had them)
     and set `theme` to `picked` in the active profile, or in the base
     settings when no profile is active. Nothing else to do.
   - `picked` for a profile candidate: its keys are saved into the active
     profile, or the base settings when no profile is active. `picked` is
     the candidate's name. `written` is what was saved, `before` what those
     keys were, `profile` where (missing means the base), and `absent` the
     keys of `written` that profile did not hold before. To go back, merge
     `before` into that same place in `settings.json`; for an exact restore
     delete the `absent` keys instead of setting them. A theme pick carries
     the same fields.
   - `cancelled`: nothing changed (closing the window also cancels).
6. Clean up: delete your scratch folder. The app never deletes candidates,
   and it already has its own copy of the one that was kept.

If `ez-md` is not on the PATH, use the full path to the program. If you
cannot run it at all, flip through the candidates instead: write them into
`themes`, set `"theme"` in `settings.json` to the first, ask the person to
look (the app reloads within a second), then the next, and so on. Keep the
one they choose and, with their yes, delete the other files you wrote.

**Look at a page before you show it.** If you can read images, ask for a
picture of a page in a candidate first:

```
ez-md --render <out.png> <candidate> [file.md]
```

The candidate has the same shape as for `--compare`: a theme file, a theme
name or a profile file. Without a Markdown file it draws the welcome page.
It draws the Read view's first screen at the person's startup window size
and 100% zoom, in a window that stays off screen; it never opens in the
person's ez-md window and writes nothing in the config folder. It needs a
desktop session with OpenGL on the person's own computer. A theme of
`System` draws as the system is set, like the app. Beside the image it
writes `<out.png>.json`, `pending` first; poll it until `state` is not
`pending`. The folder for `<out.png>` must exist: if it does not, there is
no result file, only exit code 2.
`rendered` (exit code 0) gives `pixels`, `contrast` (each text colour on its
surface, normal vision) and `colour_checks`; `error` (exit code 2) and
`gave_up` (exit code 3, no picture after 600 frames or 60 seconds) give
`reasons`. A notice in the person's own `settings.json` also refuses a
render: fix that first. Use the image to catch something broken (clipped
text, a wrong font). Trust `contrast` and `colour_checks` over your reading
of the image, and leave the choice to the person: show them with
`--compare`.

**Change one color without a theme file.** Add it under `colors`, for
example `"colors": { "accent": "#C2410C" }`.

**Rebind a shortcut.** Set the action's list under `shortcuts`, for example
`"shortcuts": { "find": ["Ctrl+F", "F3"] }`. A chord is modifiers and a key
joined by `+`: `Ctrl+Shift+S`, `Ctrl+,` (or `Ctrl+Comma`), `Ctrl+0`, `F5`,
`Escape`. `Ctrl` means Command on macOS; `Control` means the Control key on
every system. Keys use their names: letters, digits, `F1` to `F35`, `Tab`,
`Enter`, `Space`, `PageUp`, `PageDown`, `Home`, `End`, arrows (`Up`,
`Down`, `Left`, `Right`), and symbols such as `Comma`, `Period`, `Minus`,
`Plus`, `Equals`, `Slash`. A chord needs `Ctrl` or `Control` unless its key
is `F1` to `F35` or `Escape`: a bare `Space`, `Enter` or `Shift+A` would
take the key away from typing, so the app refuses it. `Alt` is not allowed.
Do not give two actions the same chord; the app keeps it for the first and
lists the clash in the notices.

**Turn a shortcut off.** Set its list to `[]`.

**Put Ctrl+E back on modes.** Ctrl+E is inline code and Ctrl+Shift+E cycles
Source, Live and Read. For the old binding, set
`"shortcuts": { "cycle_mode": ["Ctrl+E"], "inline_code": ["Ctrl+Shift+E"] }`
(or `"inline_code": []`). `mode_source`, `mode_live` and `mode_read` switch
straight to one mode; they have no chord until you give them one.

**Keys that are not shortcuts.** In the editor, Tab and Shift+Tab nest and
lift a list item (over a selection they indent and outdent its lines;
elsewhere Tab writes `tab_width` spaces), so they do not
move the keyboard focus. To leave the editor by keyboard, press Escape, then
Tab: the focus goes to the first control in the bar. These two cannot be
rebound.

**Reset one setting.** Delete its key (inside its group, if it has one). The
default comes back.

**Reset everything.** With the person's yes, rename `settings.json` to
`settings.old-<date>.json`. The app starts from defaults (profiles and color
overrides go with it; theme files stay).

## Check your work

1. Make sure every file you wrote is valid JSON: for example
   `python -m json.tool settings.json`, `node -e "JSON.parse(require('fs').readFileSync('settings.json','utf8'))"`,
   or in PowerShell `Get-Content settings.json -Raw | ConvertFrom-Json`.
2. Ask the person to click into the ez-md window (or wait a second if it is
   on screen). The changes apply at once.
3. After the person has seen the change, read `settings-notices.txt`. Only
   a running app writes it, after it has read your files, so while ez-md is
   closed or minimized the file is stale. If it does not exist once the app
   has reloaded, every value was used, inactive profiles included. If it
   does, each line names the file and the key that was not used and why;
   fix those and check again. A `settings.json` that is not valid JSON is
   not applied at all (the app keeps what it had) until you fix it.
4. Tell the person what changed, where the backup is, and how to switch
   profiles.

## Undo

Copy the backup over `settings.json` (or delete the keys you added). Delete
any theme file you created. The app picks up the change the same way.

## When the app is not installed or never ran

If the folder does not exist yet, the app has never started on this
computer. You can still create the folder and `settings.json`; the app reads
it on its first start and writes the schema and this guide beside it.

## How the person sets it up

This section is what the person sees in ez-md, so you can talk them
through it.

**Two ways in.** The first time ez-md starts, it offers two ways to set it
up:

- **Talk to your AI to set up** copies a prompt for you, the same prompt as
  the popup's "Ask your agent". You ask what they like and write their
  settings, and the window changes as you do. This file is that path.
- **Set up in the app** opens one page of live examples: their own document
  drawn in each theme, text size, reading font, view mode and bar position.
  They click the one they like and it applies at once.

They can skip it. **Run setup again**, at the bottom of the settings popup,
brings it back any time.

**A session goes something like this:**

> **Agent:** What do you mostly open in ez-md: your own notes, READMEs from
> projects, or plans and specs from agents? And do you mostly read them or
> edit them?
>
> **Person:** Plans from agents, mostly. I read far more than I edit.
>
> **Agent:** How far are you from the screen, and how does the text size
> feel? The default is 18 points; at 70 cm or more, 20 reads better. And
> light, dark or Dracula?
>
> **Person:** About 75 cm, so bigger. And dark, I do this in the evening.
>
> **Agent:** Here is the plan: Dark theme, and a "Reviewing" profile that
> opens files in Read at 20 points with a 66 character column. Backing up
> your settings first. Go ahead?

The result is a few lines in `settings.json`, and the open window picks
them up on its own, with no restart:

```
{
  "theme": "Dark",
  "profile": "Reviewing",
  "profiles": {
    "Reviewing": { "default_mode": "Read", "base_size": 20, "line_width": 66 }
  }
}
```

**Comparing profiles.** Comparing works for how the page is set as well as
for colours. When the person asks for a roomier page or a different font,
compare two or three profiles: font, size, line width and spacing, each
drawn at its real size. If they cannot fit side by side at that size, the
window shows one at a time and 1, 2, 3 switch. Keeping one saves it to the
active profile, and you can put back what they had. If you read images,
`ez-md --render page.png roomy.json notes.md` draws the page off screen and
writes the contrast figures beside it. The steps for both are under
"Propose themes and profiles" in Recipes above.

![A profile comparison: one document in two columns, each at its own font, size and line width, the header naming what differs](https://raw.githubusercontent.com/jameskrape/ez-md/main/docs/images/compare-profiles.webp)
