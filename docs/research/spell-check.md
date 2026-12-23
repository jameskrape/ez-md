# Spell check

Should ez-md add spell check, and if so, what is the smallest good version? Spell check was
listed as out of scope, without research. This brief builds on
`editing-modes.md` (Read works as a word processor), `inclusive-reading.md` (dyslexia, colour
vision) and `onboarding.md` (defaults stick). Gathered 2026-12-23.

How it was checked: the DOIs and abstracts for the four studies were read through OpenAlex, and
each title, author list and year matched. Product behaviour comes from each vendor's own page,
fetched directly. Full texts were not read. Dictionary sizes, binary size and words per KB were
measured; the 100 KB timing is computed from a published benchmark. A second pass re-opened every
link and re-checked each quote and figure against its source on the same day.

## Most impactful for ez-md

1. Spell checkers help people fix surface errors without crowding out content revision, but they miss real-word errors and invite too much trust ([Figueredo and Varnhagen 2006](https://doi.org/10.1111/j.1467-8535.2006.00562.x); [MacArthur et al. 1996](https://doi.org/10.1177/002246699603000103)).
2. Windows has shipped a system spell checker since Windows 8, with the user's languages and word lists, behind a COM API ([Microsoft Learn](https://learn.microsoft.com/en-us/windows/win32/intl/about-the-spell-checker-api)), and ez-md already links the `windows` crate that binds it.
3. Decision: build a smaller version. Use the Windows checker for squiggles and right-click suggestions, skip code, links and front matter, leave it off by default, and build no autocorrect, no proofreading pass and no bundled dictionary.

## The evidence on helping and distracting

**Checkers help with surface errors and leave content revision alone.** Sixty-five students
revised rigged essays, once with checkers and once with a dictionary: "The checkers helped the
participants to revise text for surface features but did not affect the students' other
revisions" ([Figueredo and Varnhagen 2006](https://doi.org/10.1111/j.1467-8535.2006.00562.x)).
The task was revising, not drafting, so it is only an analogue.

**They help most the writers who struggle most, and they miss real words.** In a study of
students with learning disabilities, "Unaided, students in Study 2 corrected 9% of their errors,
with the spelling checker, they corrected 37% of their errors". The checkers "failed to identify
26% and 37% of errors in Studies 1 and 2, respectively, because the errors were other words
correctly spelled". When the right suggestion appeared, students picked it "82% of the time"
([MacArthur et al. 1996](https://doi.org/10.1177/002246699603000103)). The checkers are 1990s
products and the writers are children (analogue, dated). It still bears on R-L2: spell check is
an accessibility option for dyslexic writers, not decoration.

**People trust checkers too much.** Users "put too much trust and little effort in questioning
spell- and grammar-checking programs", and "often those most verbally armed" ([Galletta et
al. 2005](https://doi.org/10.1145/1070838.1070841); only the abstract was read). The sample size
and design were not confirmed from the full text, so treat this as weak until it is. This argues against autocorrect
and against any claim that ez-md "catches your errors".

**Readers judge the writer, not the tool.** Essays with non-homophone errors, the kind a checker
flags, lowered readers' views of the author, and readers "would be most likely to blame the
writer rather than the spell checker" ([Figueredo and Varnhagen
2005](https://doi.org/10.1080/02702710500400495)). This is why the feature is worth building.

**No study tests squiggles while drafting.** No experiment was found that turns real-time
spelling marks on and off and measures pauses or fluency. Whether squiggles distract while
drafting is untested, so the default below rests on fit and on what comparable products do, not
on evidence.

## What comparable editors do

- **Notepad (Windows 11).** "misspelled words are automatically underlined in red", suggestions come from the context menu or Shift+F10, and spell check is "off by default in log files and other file types typically associated with coding", with a global or per-file-type toggle ([Windows Insider blog, 2024](https://blogs.windows.com/windows-insider/2024/03/21/spellcheck-in-notepad-begins-rolling-out-to-windows-insiders/)). Notepad also added autocorrect.
- **Typora.** "Typora uses the system spellcheck on Windows ≥ 8 by default", with an optional built-in Hunspell module and downloadable dictionaries ([Typora support](https://support.typora.io/Spellcheck/)).
- **Obsidian.** The "Spell checker will now skip over things that shouldn't be spell checked, such as code blocks, links, and math blocks" ([changelog v0.13.7, 2021](https://obsidian.md/changelog/2021-12-03-desktop-v0.13.7/)). On macOS, "The native spellchecker automatically detects the language used by the OS" ([Obsidian help](https://obsidian.md/help/settings)).
- **iA Writer (Windows).** "iA Writer uses Hunspell dictionaries", ships five languages, and is turned on under Settings, Editor, Spellcheck ([iA support](https://ia.net/writer/support/windows/adding-dictionaries)).
- **VS Code.** It has no built-in checker. The Code Spell Checker extension showed "18,840,513 installs" on 2026-12-23 ([Marketplace](https://marketplace.visualstudio.com/items?itemName=streetsidesoftware.code-spell-checker)). By default it ignores `Urls`, `Email`, `CommitHash`, `CSSHexValue`, `UUID` and other patterns ([CSpell `DefaultSettings.ts`](https://github.com/streetsidesoftware/cspell/blob/main/packages/cspell-lib/src/lib/Settings/DefaultSettings.ts)).

The pattern: squiggles, context-menu suggestions, the OS checker where one exists, code and links
skipped. None of these pages says whether checking is on by default for Markdown.

## Windows' checker versus a bundled dictionary

**Windows ISpellChecker.** Available "beginning with the Windows 8", it is COM, and "Standard RPC
error codes may be returned by any of the API calls because they are out-of-proc". The user's
Added, Excluded and AutoCorrect lists are plain UTF-16 files under
`%AppData%\Microsoft\Spelling\<language tag>` ([Microsoft
Learn](https://learn.microsoft.com/en-us/windows/win32/intl/about-the-spell-checker-api)).
`ISpellChecker::Check` "Checks the spelling of the supplied text and returns a collection of
spelling errors" ([Check](https://learn.microsoft.com/en-us/windows/win32/api/spellcheck/nf-spellcheck-ispellchecker-check)),
so a whole paragraph goes in one call. Languages are the ones "supported by any of the registered
spell checkers" ([get_SupportedLanguages](https://learn.microsoft.com/en-us/windows/win32/api/spellcheck/nf-spellcheck-ispellcheckerfactory-get_supportedlanguages)).
No count of languages was found. In Rust, `ISpellChecker` lives in
`windows::Win32::Globalization` ([windows-rs docs](https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/Globalization/struct.ISpellChecker.html)).
ez-md's `Cargo.lock` already holds `windows` 0.62.2, pulled in through `accesskit_windows` by
eframe (`cargo tree -i windows@0.62.2`). No latency figure per call was found, and since each
call crosses a process boundary, it had to be measured before the feature shipped (see the end of this brief).

**Bundled Hunspell.** `spellbook` is a Rust, Hunspell-compatible checker under MPL-2.0 that
"should be considered to be in _alpha_" ([GitHub](https://github.com/helix-editor/spellbook)).
Its benchmark gives a check of "65.84 ns/iter" for one in-dictionary en_US word ("earth"), against
"212.30 ns/iter" for Hunspell, and "2,580,386 bytes" allocated in total over an example run that
checks "hello" (the page does not separate dictionary loading from the check) ([spellbook
compare.md](https://docs.rs/crate/spellbook/0.4.2/source/docs/compare.md)). The wooorm English
dictionary, licensed "(MIT AND BSD)" ([GitHub](https://github.com/wooorm/dictionaries/tree/main/dictionaries/en)),
measured 551,762 bytes for `index.dic` and 3,086 for `index.aff`, and about 191 KB for the
`.dic` under `gzip -9` (190,831 to 190,837 bytes across two runs, the gzip header varying). That covers one language only.

## Cost for ez-md

- **Binary.** The release exe is 8,879,616 bytes, about 1.1 MB under ez-md's 10 MB size target (read as 10,000,000 bytes; about 1.6 MB if the target means MiB). A raw English dictionary would use half of that headroom, and each further language would use more. The Windows route adds no dictionary bytes. What the `Win32_Globalization` bindings add is measured at the end of this brief.
- **CPU, computed.** `docs/interface.md` has 1,075 words in 6,348 bytes (`wc -w`, `wc -c`, measured), which scales to about 17,340 words per 100 KiB (a small sample of one file, so the rate is rough). At spellbook's 65.84 ns per word, a full recheck of a 100 KB file costs about 1.14 ms, against a 16.7 ms frame at 60 Hz. The benchmark covers one correctly spelled word, and misspellings and suggestions cost more (no figure). For the Windows route there is no figure at all, and a full recheck on every keystroke would mean hundreds of cross-process calls. So check only the paragraphs that changed and the ones on screen, off the UI thread, and cache the results by paragraph hash, the way `views::live::layouter` caches its parse by text hash.
- **Complexity.** A word mask from `markdown::spans`, a paragraph cache, one overlay painter, three menu rows and one setting. It also makes `windows` a direct dependency.

## Drawing squiggles in egui

egui has no error underline. `TextFormat::underline` draws "at the font box bottom, under the next
row" (a comment in `src/views/live.rs`), so ez-md already paints its own lines.
`Galley::pos_from_cursor` "Returns a 0-width Rect" for any character ([epaint
docs](https://docs.rs/epaint/latest/epaint/text/struct.Galley.html)), so a misspelled range maps
to the rect of each row it covers. Two painters already do this: `find::mark_editor` over ranges
in all three editors, and `views::read::paint_link_lines_cached` under glyphs near the baseline,
cached per galley. A squiggle is one more
overlay of the same kind, a short wave or dotted path near the baseline. It is shape as well as
colour, so it does not depend on hue (WCAG 1.4.1, see `inclusive-reading.md`).

## Audit of ez-md today

- **Change: spell check moves into scope**, in a small version. The evidence supports a bounded benefit (Figueredo and Varnhagen 2006; MacArthur et al. 1996), dyslexic writers gain most (R-L2), and readers blame the writer for flagged errors (Figueredo and Varnhagen 2005).
- **Change: README "What it leaves out".** Done: the README no longer lists spell check.
- **Keep: no network.** The Windows checker runs locally, in its own process (Microsoft Learn), so the no-network rule holds.
- **Keep: `text_menu` as the only place for suggestions (R-M2),** as Notepad does. No new pane or bar control.
- **Keep: `markdown::spans` style bits** (`code`, `code_block`, `marker`, `link`) as the skip mask. Obsidian and CSpell skip the same.
- **Keep: inert Read above `READ_EDIT_MAX` (256 KB) unmarked.** A page that cannot be edited cannot fix a misspelling, so squiggles there are noise.
- **Cut from any proposal: autocorrect** (Galletta et al. 2005 on overtrust; it changes text without asking, against the forgiveness rule in R-O1), **grammar checking**, **a modal proofreading pass**, **bundled dictionaries** and **an ez-md word list**. The Windows user dictionary is already a plain file an agent can edit.

## Principles for ez-md

1. **Off by default, one setting.** `spell_check: false`. Ask about it in the agent guide's onboarding interview and list it in All settings. Defaults stick (`onboarding.md`), and no evidence says squiggles help drafting. The default is a judgment call for the ruling. Applies in `config::meta::SETTINGS`, `docs/agent-guide.md` and the settings test.
2. **Use the system checker, and never ship a dictionary.** Windows uses `ISpellChecker` through the existing `windows` crate. Other platforms show the setting as unavailable until they have a native route. Test: the release exe grows by less than 100 KB (a budget to set in the ruling, not a measured figure).
3. **Follow the Windows language.** Use the user's default language when `IsSupported` accepts it. Otherwise leave checking off and show one status line. `spell_language` stays an agent-only setting.
4. **Check prose only.** Skip inline code, fenced and indented code, link and image destinations, autolinks, URLs, emails, HTML tags, YAML front matter, and words containing digits, `_` or interior capitals. Check link text, headings, lists, quotes and table cells. The prose rules come from Obsidian and CSpell. The identifier rule is an untested idea. Test: a fixture where none of the skipped kinds gets marked.
5. **Never mark the word being typed.** Mark a word only after the caret leaves it. This follows common practice (no study). Test: typing `teh` and stopping shows no mark until a space or a caret move.
6. **Same marks in Source, Live and editable Read,** from one cache keyed by document range. Test: the same misspelling is marked in all three views.
7. **The squiggle is a shape, not a colour.** Paint a wave or dotted path near the baseline as an overlay, never with `TextFormat::underline`, using a theme key `spell` that meets 3:1 against `page` in every built-in theme. Applies in `theme.rs` and the contrast tests.
8. **Never stall typing.** Check off the UI thread, and only the changed paragraphs and the ones on screen. Results that come back for old text are thrown away. Test: on a 100 KB file, typing stays at frame rate with spell check on.
9. **Suggestions live in the right-click menu.** At most five suggestions, then "Add to dictionary" (`ISpellChecker::Add`, shared with other Windows apps) and "Ignore" (this session only). Shift+F10 opens the same menu. Picking a suggestion is one undo step (R-M3).
10. **Never change text by itself.** No autocorrect, now or later, unless new evidence and a ruling allow it (Galletta et al. 2005).
11. **No accuracy claims.** The README and the guide say it flags words the dictionary does not know, and never that it catches errors. Checkers miss real-word errors (MacArthur et al. 1996).
12. **Agent-readable.** `docs/agent-guide.md` names the setting and the path to the Windows user dictionary, so an agent can add project terms.

Measured after the build (2026-12-23): the release exe grew 83,456 bytes, to 8,976,384; one
`Check` of a 330-byte paragraph on the worker thread took 5.2 ms cold and 0.56 ms warm, with the
checker opened in 10.1 ms.
