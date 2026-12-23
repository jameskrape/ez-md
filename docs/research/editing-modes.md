# Editing modes

Research notes on Source, Live and Read: what is known about editing rendered text against
editing markup, what switching modes costs, what hiding the markers does, which keyboard
conventions people bring with them, and what helps writers and developers. Gathered 2026-12-05 for
ruling R-L1.

How links were checked: every DOI was resolved through the Crossref API and matched on title,
authors and year; abstracts were read through Crossref, OpenAlex or the publisher page. Product
documentation (Obsidian, Typora, GitHub) was fetched directly on the day. "Weak" marks small or
contested evidence; "analogue" marks a neighbouring setting; "unverified" marks a detail recalled
from a paper whose abstract could not be retrieved in this pass.

**The main caveat first.** A search for a controlled study that compares Markdown source editing,
live preview and hidden-marker editing found none. Everything below is an analogue (LaTeX against
Word, vi against emacs, projectional code editors, instructional design) or product convention.
The brief says so line by line; ez-md's three modes are a reasoned design, not a tested one.

## Most impactful for ez-md

1. **For prose, editing the rendered page was faster and cleaner than editing markup.** 40
   researchers reproduced a text in 30 minutes: "LaTeX users were slower than Word users, wrote
   less text in the same amount of time, and produced more typesetting, orthographical,
   grammatical, and formatting errors", though they "more often report enjoying" their tool
   ([Knauff and Nejasmic 2014](https://doi.org/10.1371/journal.pone.0115069); analogue). This backs
   the Word-like Read (R-K1f) for writing, and backs keeping Source for people who like it.
2. **Most people never move to shortcuts.** Of 251 experienced Word users, "most ... rarely used
   the efficient keyboard shortcuts, favoring the use of icon toolbars"
   ([Lane et al. 2005](https://doi.org/10.1207/s15327590ijhc1802_1)). Once Read hides the markers,
   formatting that is reachable only by Ctrl+B and friends is out of reach for most people, so the
   pointer route in R-K1f is a requirement, not a nicety.
3. **Modes cost little when every mode accepts the same typing.** Experienced users of a moded
   editor "made few mode errors, and those few were rapidly and easily corrected"
   ([Poller and Garter 1984](https://doi.org/10.1177/001872088402600408)); feedback about the
   current mode reduces what errors remain
   ([Sellen, Kurtenbach and Buxton 1992](https://doi.org/10.1207/s15327051hci0702_1)). Making Read
   editable (R-K1) removed ez-md's one true mode error: typing into a view that ignores it.
4. **One view beats two side by side.** Learners who had to integrate two separated sources did
   worse than those given one integrated source
   ([Chandler and Sweller 1992](https://doi.org/10.1111/j.2044-8279.1992.tb01017.x); analogue).
   Live and Read render in place; a split source-and-preview pane is the layout this argues against.

## Rendered editing against markup

- **Knauff and Nejasmic 2014**: four groups of ten (Word and LaTeX, novice and expert), three
  probe texts. Word users wrote more continuous text and more table text and made fewer formatting
  errors on both; LaTeX users wrote more of the equation text. "On most measures, expert LaTeX
  users performed even worse than novice Word users." LaTeX users rated their work less tiresome
  and more enjoyable ([PLOS ONE 9(12)](https://doi.org/10.1371/journal.pone.0115069)). Limits: a
  copying task, not composition; LaTeX is far heavier markup than Markdown. Analogue.
- **Direct manipulation**: the classic argument is that acting on a visible object, with
  immediate and reversible results, shortens the gap between intent and outcome
  ([Shneiderman 1983](https://doi.org/10.1109/MC.1983.1654471);
  [Hutchins, Hollan and Norman 1985](https://doi.org/10.1207/s15327051hci0104_2)). Theory, widely
  accepted; the second paper also sets out the cost: what the display hides, the user cannot act
  on directly.
- **Projectional editors** (the code analogue of hidden-marker editing: the user edits a rendered
  structure, never the text): 19 developers and students; "editing is efficient for basic-editing
  tasks", but "more complex tasks require substantial experience and a better understanding of the
  abstract-syntax-tree structure", with "a tradeoff between fewer typing mistakes and an increased
  complexity of code editing" ([Berger et al. 2016](https://doi.org/10.1145/2950290.2950315);
  analogue, small). The Markdown reading: with markers hidden, simple typing is easy, and the hard
  cases are structural: leaving bold, changing a heading's level, getting out of a list or a
  quote, editing a link's address.

## Live preview and hidden markers in current products

- **Obsidian** has a reading view that "shows your note without Markdown syntax" and an editing
  view with two modes. Live Preview "shows formatted text inline while hiding most Markdown
  syntax", and "when your cursor enters formatted content, the underlying syntax becomes visible
  for editing". Source mode "displays all Markdown syntax exactly as written". "By default,
  editing view is set to Live Preview" ([Obsidian help](https://obsidian.md/help/edit-and-read)).
- **Typora** renders as you type: inline markers are "hidden or displayed smartly" and block
  markers such as `###` are "hidden once the block is rendered"
  ([Typora quick start](https://support.typora.io/Quick-Start/)).
- These are conventions and market evidence, not experiments (weak). They do show that the three
  designs ez-md offers map onto what people already know: Source (all markers), ez-md's Live
  (markers shown, dimmed; closest to a styled source view), Read with `read_markers:
  "caret_block"` (Obsidian's Live Preview) and Read with `"never"` (Typora, Word).

Naming note: ez-md's "Live" keeps every marker visible, while Obsidian's "Live Preview" hides
them away from the cursor. A person arriving from Obsidian will expect ez-md's Live to behave like
ez-md's Read. That is a labelling cost to weigh (untested).

## Mode switching costs

- **Mode errors** are a classic slip: the right action in the wrong mode
  ([Norman 1981](https://doi.org/10.1037/0033-295X.88.1.1)).
- **Sellen, Kurtenbach and Buxton 1992**: "both kinesthetic and visual feedback" reduced mode
  errors, kinesthetic more; "user-maintained mode states prevent mode errors more effectively than
  system-maintained mode states" ([Human-Computer Interaction 7](https://doi.org/10.1207/s15327051hci0702_1)).
  ez-md's modes are system-maintained (a latch), so visible feedback is what it has.
- **Monk 1986** proposed and tested sound tied to the mode as a preventative
  ([IJMMS 24](https://doi.org/10.1016/S0020-7373(86)80049-9); abstract not retrieved, no figure
  quoted: unverified).
- **Poller and Garter 1984**: experienced vi and emacs users on editing and composing tasks;
  moded editing (vi) may be preferable for fixed editing tasks and modeless editing (emacs) "may
  have some advantages during composing"; composing time and style were similar
  ([Human Factors 26](https://doi.org/10.1177/001872088402600408)). Small and old (weak), and
  it measures command modes, which are harsher than ez-md's view modes.
- **Switching tasks has a measurable cost** each time, even when the switch is expected
  ([Monsell 2003](https://doi.org/10.1016/S1364-6613(03)00028-7); analogue from laboratory tasks).
  A mode switch that also moves the text adds a search for one's place on top. Location memory is
  strong and is destroyed when things move
  ([Scarr, Cockburn and Gutwin 2013](https://doi.org/10.1561/1100000046)).

What this means for a three-mode viewer: the cost of a mode is (a) acting on a wrong belief about
which mode is current and (b) re-finding your place after the switch. ez-md cuts (a) by making all
three modes take the same typing, undo and shortcuts (R-K1, R-F26) and by showing the mode in the
corner glyph plus a 900 ms name (R-F15); it cuts (b) with the character scroll anchor (R-A3).

## Keyboard formatting conventions

- **Shortcuts are faster and rarely adopted.** Lane et al. 2005 confirmed with six participants
  that shortcuts beat menus and toolbars for common commands, and found most of 251 experienced
  users did not use them. The keystroke-level model gives the reason shortcuts are faster: a
  keystroke is about 0.2 s for a skilled typist, pointing with a mouse about 1.1 s and moving a
  hand between keyboard and mouse about 0.4 s
  ([Card, Moran and Newell 1980](https://doi.org/10.1145/358886.358895); operator times recalled
  from the paper, not re-read in this pass).
- **Showing the shortcut where the command is used speeds learning**: menu designs that expose or
  nudge toward the hotkey gave significantly faster hotkey learning
  ([Grossman, Dragicevic and Balakrishnan 2007](https://doi.org/10.1145/1240624.1240865)).
- **The conventions people bring.** GitHub's editor: Ctrl+B bold, Ctrl+I italic, Ctrl+E inline
  code, Ctrl+K link, Ctrl+Shift+7 ordered list, Ctrl+Shift+8 unordered list, Ctrl+Shift+. quote
  ([GitHub keyboard shortcuts](https://docs.github.com/en/get-started/accessibility/keyboard-shortcuts)).
  Obsidian: "Ctrl+E" switches between reading and editing views (help page above). Markdown's own
  typed forms (`# `, `- `, `1. `, `> `, fences) are defined by
  [CommonMark](https://spec.commonmark.org/).
- **Keyboard access.** A person using only the keyboard must be able to leave any component
  ([WCAG 2.2 SC 2.1.2, No Keyboard Trap](https://www.w3.org/WAI/WCAG22/Understanding/no-keyboard-trap.html)).
  An editor that takes Tab for indenting meets this only if another documented key moves focus out.

## What helps writers and what helps developers

- **Writers** (prose, notes, plans): the Word-against-LaTeX result, direct manipulation and the
  shortcut finding all point the same way: rendered text, formatting applied to a selection, a
  visible way to format, no syntax to remember. That is Read under R-K1f.
- **Developers** (READMEs, docs beside code): the file's exact bytes matter because of diffs,
  reviews and other tools. Nothing found measures this, but it is why Source exists, why Live keeps
  the markers ("the file is exactly what you typed"), and why hard-wrapped files keep their own
  line breaks (R-J3). Label: reasoned, untested.
- **Both** read more than they write. Rendered headings help readers find and recall topics (see
  [reading-typography.md](reading-typography.md)), which backs opening a file in a rendered mode
  and not in Source.
- No evidence was found that "distraction-free" or markup-only writing improves the writing
  itself. Claims of that kind are taste.

## Audit of ez-md today

| Item | Now | Verdict | Why |
|---|---|---|---|
| Three modes, one editor underneath (R-K1a, R-F26) | Same text, undo, find and save in all | **Keep** | Removes the classic mode error; modes differ only in how text looks |
| Read is editable (R-K1) | Yes | **Keep** | The old read-only Read was a mode trap (R-F17's hint was the patch); direct manipulation |
| Read never shows markers (R-K1f), with `read_markers` as a setting (R-K1h) | Default `"never"` | **Keep** | Knauff 2014 for prose; the reveal option covers the structural cases Berger 2016 warns about |
| Formatting in Read by shortcut and by a pointer surface (R-K1f, design pending in R-K1g) | Planned | **Keep; the pointer surface must be findable without a shortcut** | Lane 2005: most experienced users never adopt shortcuts. A surface that appears only on a key press fails them |
| Typed Markdown still works in Read (R-K1e) | `- `, `# `, `> ` and so on | **Keep** | The convention Typora and Obsidian users bring; costs writers nothing |
| Live renders in place with dimmed markers | Yes | **Keep** | One integrated view (Chandler and Sweller); no split pane |
| No side-by-side source and preview | None | **Keep** | Same finding; also halves the column |
| Default mode for new tabs (R-F16) | Live | **Challenge** | The analogue evidence favours a rendered, marker-free view for prose, and readers gain from rendered headings either way. Live is the developer's default. Either is defensible; the choice is unevidenced and should say so, or be asked in the agent interview |
| Mode named "Live" | Markers visible | **Watch** | Collides with Obsidian's "Live Preview", which hides them (untested) |
| Ctrl+E cycles Source, Live, Read (req. 12) | One chord, three states | **Challenge** | Matches Obsidian's chord, but collides with GitHub's Ctrl+E for inline code, which R-K1f now needs a chord for; and a three-state cycle means the previous mode is two presses away |
| Mode feedback (R-F15, R-C1) | Corner glyph, 900 ms name in the bar, tooltip | **Keep** | Visible feedback reduces mode errors (Sellen 1992); the name fades, the glyph stays |
| Scroll anchor on switch (R-A3) | Top visible character kept | **Keep** | Protects place memory across the switch |
| Enter, lists and Tab behave like an editor (R-K1c, R-K1d) | Yes | **Keep** | Matches word-processor habits (convention; no study) |
| Tab never leaves the editor (R-K1d) | Tab indents or inserts | **Check** | WCAG 2.1.2 needs a documented keyboard way out of the editor (Escape then Tab, or a chord); confirm one exists and name it in the keyboard table |
| Shortcuts shown beside popup actions | Yes (New Ctrl+N and so on) | **Keep; extend to the formatting surface** | Grossman 2007 |
| Styling stops above 300 KB (R-A1, R-A6) | Falls back with a quiet line | **Keep** | A stated limit beats a slow editor; no research needed |

## Where the evidence contradicts a current choice

1. **Ctrl+E for mode cycling** conflicts with the most widespread Markdown formatting convention
   for inline code (GitHub), at the moment R-K1f needs to assign formatting chords. Evidence type:
   convention, not experiment.
2. **Live as the default mode** is not what the prose analogue (Knauff 2014) or the Word-like
   direction in R-K1f points to; a marker-free Read default would be. Evidence type: analogue;
   the requirements name both views and do not settle the default.
3. **A formatting surface reached mainly by shortcut**, if R-K1g goes that way, would contradict
   Lane 2005. Not yet built, so this is a constraint on the design, not a fault today.
4. **Tab capture without a stated way out** would contradict WCAG 2.1.2. To be checked, not
   assumed.

The stated requirements outrank all four under R-L1 (precedence 1): Read as a word processor, edits in
Read, Tab nesting and "a million settings" stand. The points above are about defaults, chords and
discoverability inside those requirements.

## Recommendations

1. Give R-K1g this brief as input: the formatting surface is visible to the pointer (for example
   on selection), lists each command's shortcut beside it, and never depends on knowing a key.
2. Put the mode chord to a ruling before the formatting chords ship: keep Ctrl+E for modes and
   pick another for inline code, or adopt GitHub's set and move mode cycling. Either way add a
   reverse or direct chord so any mode is one press away (untested idea).
3. Put the default mode to a ruling with both audiences named, or have the agent interview set it
   from "mostly writing" against "mostly files in a repository". Record whichever is chosen as a
   reasoned default, not an evidenced one.
4. Keep `read_markers` and document it as the answer to the structural cases: when it is unclear
   where bold ends or how to leave a quote, the caret-block reveal shows the truth.
5. Confirm and document the keyboard way out of the editor.
6. If the app ever measures itself, the cheapest real test of this brief is a timed copy task
   (one page with headings, a list, a link and a table) in each mode: the Knauff design, scaled
   down.
