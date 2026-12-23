# Comparing whole profiles, and a headless render

Should `ez-md --compare` take whole profiles (fonts, sizes, widths, spacing, plus a theme), and
should ez-md render a document to PNG for agents that can read images? Written 2026-12-07 under
R-L1. It builds on [feature-evidence.md](feature-evidence.md) (joint evaluation, Hsee 1996;
three designs against one, Tohidi et al. 2006), [reading-typography.md](reading-typography.md)
and [onboarding.md](onboarding.md) (choice overload), and does not repeat them.

**How sources were checked.** DOIs and arXiv IDs confirmed by search or by opening the record;
quotes from abstracts or primary docs; crate facts from the crates.io API on the day. No study
tests a Markdown viewer or an agent choosing a reading profile: every study here is an analogue.

## Most impactful for ez-md

1. Reading speed varied 35% between a reader's fastest and slowest font, and "preference does
   not predict speed" ([Wallace et al. 2022](https://doi.org/10.1145/3502222)). Drives: compare
   fonts and sizes per person, but never present a pick as the faster choice.
2. The capture hook was kept out of release builds only because an ambient environment variable
   could make every launch close itself (review 03 S1). Drives:
   a release `--render` is an explicit command line flag on the existing off-screen capture path,
   not a new renderer.
3. Vision models are "only 58.07% accurate on average" on simple visual judgements
   ([Rahmanzadehgervi et al. 2024](https://arxiv.org/abs/2407.06581)). Drives: a render is for
   the agent to check that nothing is broken and to show the person; the person picks, and the
   facts (contrast, colour vision findings) stay computed.

## Fonts differ per person, and preference is not speed

**Strength: one large crowdsourced study (good) plus an older review (weak, secondary).**

- Wallace et al. (ACM TOCHI 2022, [doi:10.1145/3502222](https://doi.org/10.1145/3502222)):
  "Participants' reading speeds (measured in words-per-minute (WPM)) increased by 35% when
  comparing fastest and slowest fonts without affecting reading comprehension", and "preference
  does not predict speed even when font size is controlled". The first quote is the abstract
  (checked on the [Adobe Research page](https://research.adobe.com/publication/towards-individuated-reading-experiences-different-fonts-increase-reading-speed-for-different-individuals));
  the second is from the paper's body, confirmed only through a search snippet of the
  [author PDF](https://jeffhuang.com/papers/Readability_TOCHI22.pdf), not read in full
  (unverified wording). The abstract says the studies "normalize font size by human perception
  and use hundreds of crowdsourced participants"; the body calls the 35% "a potential 35%
  increase" for an individual (search snippet, unverified). The 35% is a within-person best
  against worst font, not an average gain. Exact sample size and the preference method were not
  read (unverified).
- Nielsen and Levy ([CACM 1994, doi:10.1145/175276.175282](https://doi.org/10.1145/175276.175282)),
  as summarised by Nielsen: across 113 pairwise interface comparisons, "a 0.44 correlation
  between users' measured performance and their stated preference"
  ([NN/g](https://www.nngroup.com/articles/first-rule-of-usability-dont-listen-to-users/)).
  Analogue (whole interfaces, not type) and weak (an author's summary, not the paper; the ACM
  page refused automated access, so the DOI is confirmed by search and
  [dblp](https://dblp.org/rec/journals/cacm/NielsenL94.html), CACM 37(4): 66-75).

Implication: the best font and size differ by person, which extends the R-T1 case from colour to
type. It is a preference tool; the agent guide must not say the pick reads faster.

## Comparable tools

**Strength: product documentation; no outcome data.**

- **kitty** themes kitten "allows you to pick a theme, with live previews of the colors", and a
  theme is "just a `.conf` file containing kitty settings"; picking "simply copies the `.conf`
  file to `~/.config/kitty/current-theme.conf`" and includes it
  ([kitty docs](https://sw.kovidgoyal.net/kitty/kittens/themes/)). A theme there is already a
  settings file, layered under the person's own. Close to a profile candidate.
- **Ghostty** `+list-themes`: "If this command is run from a TTY, a TUI preview of the themes will
  be shown"; it does not set a theme ([ghostty(1)](https://man.archlinux.org/man/ghostty.1)).
- **Freeze** (Charm) is a command line tool to "Generate images of code and terminal output" with
  `--theme`, font family, size and line height flags
  ([README](https://raw.githubusercontent.com/charmbracelet/freeze/main/README.md)): a headless
  render, with its own renderer.
- **Agents read images.** Codex CLI's `--image, -i` flag will "Attach one or more image files to
  the initial prompt" ([Codex CLI command line options](https://learn.chatgpt.com/docs/cli/reference.md));
  Claude Code's Read tool presents image files visually (its tool description; user reports of
  failures in some setups exist, weak).

None compares typography or whole profiles side by side: untested beyond joint evaluation.

## What an agent can judge from a picture

**Strength: benchmarks (analogue); results move between model versions.**

- BlindTest: "four state-of-the-art VLMs are only 58.07% accurate on average"; the best,
  "Claude 3.5 Sonnet performs the best at 77.84% accuracy, far from the human expected accuracy of
  100%" ([Rahmanzadehgervi et al. 2024, v6](https://arxiv.org/abs/2407.06581)). The numbers
  changed between revisions (v5 reported 58.57% and 74.94%): contested and dated.
- UICrit: 983 mobile UIs, 3,059 critiques from seven designers; "current LLM-based techniques do
  not yet match the performance of human evaluators", though few-shot and visual prompting with
  the data "achieve a 55% performance gain in LLM-generated UI feedback"
  ([Duan et al., UIST 2024](https://arxiv.org/abs/2407.08850)). Analogue: mobile UI critique, not
  reading typography.

Implication: a PNG lets an agent catch gross faults (clipping, a wrong font fallback) and lets a
chat client show the person something. It does not let the agent choose, and contrast stays a
computed number (R-J1, the colour vision check in `compare-result.json`).

## How to render without a window

**Strength: ez-md's own code and crate metadata; feasibility of A on machines without a GPU is
unverified.**

| Route | Cost | Fidelity | Verdict |
|---|---|---|---|
| A. `--render out.png` reusing `src/capture.rs` in release, off-screen and unfocused (`EZ_MD_BACKGROUND` already ships) | No new dependency; one argv branch | The real glow pixels | **Build.** Needs a desktop session with OpenGL; on a machine without one it fails with an exit code |
| B. Rasterise egui's tessellated meshes on the CPU into `image::RgbaImage` | No new dependency; a second renderer to keep matching glow (blending, text edges) | Close, not identical | Later, only if agents on display-less machines ask. `src/views/headless.rs` already runs the egui pass and tessellation with no window |
| C. `egui_kittest` with `wgpu` | Version 0.38.0 matches eframe 0.38, but the `wgpu` feature pulls `wgpu` ^30 and `egui-wgpu` ([crates.io](https://docs.rs/crate/egui_kittest/0.38.0)) | Real, different backend from the app | **Cut** for the shipped binary: a GPU stack beside glow, against "small and fast". Fine as a dev-dependency for tests, by ruling |
| D. `egui_software_backend` | 0.0.3 needs egui ^0.34 ([crates.io](https://docs.rs/crate/egui_software_backend/0.0.3)); ez-md is on 0.38 | n/a | **Cut**: incompatible, early (0.0.x) |

Review 03 S1 found the capture hook "is not a vulnerability" but "a trap": an ambient
`EZ_MD_CAPTURE` makes every launch close and overwrite a file. A command line flag has no ambient
form, so route A answers S1's reason directly.

## Columns when fonts or widths differ

**Computed for ez-md, assumption stated.** The first window is 980 by 720
(`config::groups::Startup`). Three columns give about 326 px each. At the default 18 px and 70
characters, with an assumed average advance of 0.5 em (9 px), the measure needs about 630 px. So
today's theme columns already show roughly half the real line length. For colours that is
harmless; for a comparison of width, size or font it shows the wrong thing.

Fonts are not the obstacle: `src/fonts.rs` registers named families, sizes are per `FontId`, and
`views::Env` takes `settings` per call, so each column can carry its own `Settings`.

## Audit of ez-md today

| Part | Call | Why | Evidence |
|---|---|---|---|
| `--compare` columns, 2 or 3 candidates, pick, Esc, `compare-result.json` (R-T1, R-T1a, R-T1b) | **Keep** | Joint evaluation and a stated requirement | feature-evidence.md, Hsee 1996, Tohidi 2006 |
| Candidate is a theme file or built-in name (`compare::resolve`) | **Change**: also accept a profile candidate (settings subset, R-G1 shape, with `name`) | Fonts differ per person | Wallace 2022 |
| Any notice loading a candidate is exit 2 | **Keep** and extend to profile keys | The agent fixes it before the person sees it | R-T1a |
| Pick sets `theme` in the active profile | **Keep the place, widen the content**: write the candidate's keys into the active profile (or base), record the old values | One file, same rule as in-app changes (R-G1); profiles stay agent-made (R-H2) | kitty layers a theme file; no outcome data |
| Columns squeeze the measure | **Change** for profile comparisons | Width and size are what is compared | Computed above |
| `EZ_MD_CAPTURE` debug only (R-B4) | **Keep**; add an explicit release `--render` | S1's reason was the ambient variable | Review 03 S1 |
| "No headless `--render` in v1" (R-T1) | **Revisit**: route A only | Agents read images; small cost | Codex docs; BlindTest limits its use |

## Principles for ez-md

1. **A profile candidate is a profile.** A `.json` candidate with any settings key is read with
   the R-G3 loader exactly as a profile in `settings.json`, plus `name`; one with palette roles or
   `base` is a theme file as today. Test in `compare::tests`. (Wallace 2022; kitty analogue)
2. **Only keys you can see are comparable.** Accepted keys: `theme`, `colors`, `body_font`,
   `reading_face`, `mono_font`, `base_size`, `line_width`, `typography.*`. Any other key (and
   `profile`, `profiles`, `session`, `window`) is an error, exit 2, so a pick never writes
   something the person did not see. (Joint evaluation only works on what is shown, Hsee 1996)
3. **Still two or three candidates.** `compare::MIN`/`MAX` unchanged. (Choice overload brief in
   onboarding.md; Tohidi 2006 used three)
4. **True scale or no columns.** Each column draws at its candidate's real size and measure. If
   the widest candidates' measures do not fit side by side, the comparison falls back to the
   R-T1 full-window flip (1, 2, 3 switch; Enter keeps; Esc cancels). Never scale a column down to
   fit. Test: a candidate with `line_width` 70 at 18 px in a 980 px window takes the flip. (Taste
   and the computed figure above; untested)
5. **Same document, same scroll position, per-column fonts.** Candidate fonts install under
   distinct family names in one context; a missing font is a load notice (exit 2), never a silent
   fallback. Applies in `src/compare.rs`, `src/fonts.rs`.
6. **The header names what differs.** Each column header lists only the keys where candidates
   differ (for example "Literata 18, 66 characters"), in the quiet bar-style text R-T1 set. (Put
   the facts in the comparison, feature-evidence.md recommendation 2)
7. **A pick merges into the active profile and can be undone.** The candidate's keys are written
   into the active profile (base when none); `compare-result.json` gains `written` and `before`
   (the replaced values) so the agent can revert in one write. The app never creates or names a
   profile (R-H2). Test: pick, then apply `before`, and settings equal the start.
8. **The comparison is never sold as speed.** The agent guide recipe says the pick is what reads
   best to the person, not what reads fastest. (Wallace 2022; Nielsen and Levy 1994, weak)
9. **`--render <out.png> [--theme <name|file>] [--profile <file>] [file.md]` is a release flag,
   not a variable.** It reuses `src/capture.rs`, opens off-screen, unfocused and off the taskbar,
   writes the PNG, exits 0; any notice or a missing document exits 2 with a reason on stderr and
   in a `render-result.json` beside the PNG. Test the argv parse in process. (Review 03 S1; the
   "Never" rules on focus)
10. **A render never touches the person's state.** It does not hand off to the running window,
    does not write `settings.json`, the session, recovery or `instance.port`. Test: config dir
    bytes unchanged after a render. (R-E2, R-H5)
11. **A render is the Read view's first screen, no bar or corner**, width from the profile's
    measure plus insets; `--compare` with `--render` writes the columns as one image.
12. **No new renderer and no GPU stack in the binary.** Routes C and D are cut; route B needs its
    own ruling and a pixel diff against route A before it ships. (Crate metadata above)
13. **Facts stay computed.** Contrast and the colour vision check go in the result JSON for every
    candidate and every render; the agent guide tells agents to trust those numbers over their
    reading of the PNG. (BlindTest; UICrit)
14. **Fail loudly to the agent, quietly to the person**: exit codes and result files; the
    person sees at most the existing toast. (R-T1, R-O1 rule 11)

## Risks

- **Confounded choices.** Changing font, size and width at once hides which mattered; the agent
  guide should vary one or two things per round. Untested idea.
- **Fidelity.** Fonts come from the machine (`fonts::Available::scan`): render on the person's
  machine only.
- **Route A may fail without OpenGL** (virtual machines, CI). Unverified; it must exit with a
  clear reason, not hang (the capture's 600-frame give-up stays).

## What I could not verify

Wallace et al. 2022's sample size, preference method and the exact body wording of the
preference quote (full text not read); whether glow starts without a GPU driver; Claude Code's
image reading on an official docs page; the Nielsen and Levy DOI on ACM's own page (blocked).
Verifier pass 2026-12-07: every other link opened and every other figure matched its source.
