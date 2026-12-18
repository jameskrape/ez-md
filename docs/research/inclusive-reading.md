# Inclusive reading: dyslexia, colour vision, low vision, motion, screen readers

Research notes for R-L2 (accessibility options and more built-in themes). Gathered 2026-12-05.
Line length, font size and serif against sans for typical readers are in
[reading-typography.md](reading-typography.md); light against dark is in
[themes-and-contrast.md](themes-and-contrast.md). This brief covers readers those two leave out.

**How sources were checked.** Every DOI below was looked up in the Crossref API and its title,
authors and year matched. Figures come from the abstract (PubMed, Crossref or OpenAlex) or from the
paper's PDF where one was open; anything taken from a search summary, press report or secondary
copy says so. Web links returned HTTP 200 on the day unless noted. "Weak" marks small, vendor,
unpublished or practitioner evidence. "Analogue" marks a study of something near, not the thing.
The colour simulation is computed, not user-tested; the method is under the audit.

## Most impactful for ez-md

1. **Dyslexia fonts do not help; spacing sometimes does.** Dyslexie read 7% faster than Arial
   for 39 low-progress readers, and the gain vanished once Arial was given the same spacing
   ([Marinus et al. 2016](https://doi.org/10.1002/dys.1527)). 170 children with dyslexia read no
   faster or more accurately in Dyslexie ([Kuster et al. 2018](https://doi.org/10.1007/s11881-017-0154-6)),
   and OpenDyslexic gave "no improvement in reading rate or accuracy"
   ([Wery and Diliberto 2017](https://doi.org/10.1007/s11881-016-0127-1)). Ship letter and word
   spacing settings first; treat a special font as a preference, and say so.
2. **Letter spacing must come with word spacing.** With 64 children with dyslexia and 64 without,
   wider letters with default word gaps made reading slower
   ([Galliussi et al. 2020](https://doi.org/10.1007/s11881-020-00194-x)). One control should move
   both.
3. **ez-md's default reading face is always a serif.** Every body candidate in `src/fonts.rs` is
   a serif. For 48 readers with dyslexia, sans serif, monospaced and upright faces beat serif,
   proportional and italic ones ([Rello and Baeza-Yates 2013](https://doi.org/10.1145/2513383.2513447)).
   A sans choice costs nothing: the system already has one.
4. **Light and Dark survive every simulated colour vision deficiency; the coloured themes do
   not.** In Dracula, bold, italic and code colours fall to a CIEDE2000 distance of 3 to 12 under
   red-green deficiency; in the Paper sample the selection highlight falls to 5 against the page
   (audit below). About 8% of European men are affected
   ([Birch 2012](https://doi.org/10.1364/JOSAA.29.000313)). A palette check is worth more than a
   "colour-blind theme".
5. **Half of low-vision users use a high contrast mode, and most of them want light on dark.**
   51.4% of 248 respondents, 71.2% of those light text on dark
   ([WebAIM 2018](https://webaim.org/projects/lowvisionsurvey2)). ez-md has no high contrast theme.
6. **Screen reader users move by headings.** 71.6% of 1,539 respondents go to headings first on a
   long page ([WebAIM 2024](https://webaim.org/projects/screenreadersurvey10/)). ez-md exposes the
   Markdown source, so `#` marks are read aloud but there are no headings to jump between.

## Dyslexia

### Special fonts

- **OpenDyslexic.** Single-subject alternating treatment against Arial and Times New Roman, in
  letter naming, word reading and nonsense word reading, with primary pupils with dyslexia:
  "no improvement in reading rate or accuracy for individual students with dyslexia, as well as the
  group as a whole", and none preferred it
  ([Wery and Diliberto 2017, *Annals of Dyslexia*](https://doi.org/10.1007/s11881-016-0127-1)).
  Small sample by design. In the eye-tracking study below it was not among the faces that helped.
- **Dyslexie.** Two results that agree. 39 low-progress readers read 7% more words a minute in
  Dyslexie than in normally spaced Arial; with Arial's letter and word spacing matched, the
  difference was no longer significant, so "the efficacy of Dyslexie font is not because of its
  specially designed letter shapes, but because of its particular spacing settings"
  ([Marinus et al. 2016, *Dyslexia*](https://doi.org/10.1002/dys.1527)). 170 children with
  dyslexia did not read Dyslexie text faster or more accurately than Arial; in a second experiment
  (102 with dyslexia, 45 without) the font "neither benefits nor impedes" and most children
  preferred Arial ([Kuster et al. 2018, *Annals of Dyslexia*](https://doi.org/10.1007/s11881-017-0154-6);
  sample sizes from the abstract via search).
- **EasyReading letterforms.** 64 children with dyslexia and 64 without read eight texts: "the
  data collected failed to show any effect from the letterform"
  ([Galliussi et al. 2020](https://doi.org/10.1007/s11881-020-00194-x)).
- **Lexend.** Google Fonts describes it as shown to improve reading proficiency. The support I
  could find is one unpublished test with about 20 third-grade pupils, reported in a
  [type designers' forum thread](https://typedrawers.com/discussion/comment/43385) that also
  criticises its controls (from search, thread not read in full). No peer-reviewed trial found.
  Weak.
- **Atkinson Hyperlegible.** Made by the Braille Institute for low vision: letter pairs that are
  easily confused are drawn apart. I found the design rationale and the Institute's own testing,
  but no published controlled reading trial
  ([project page](https://github.com/googlefonts/atkinson-hyperlegible)). Weak, and it is a low
  vision face, not a dyslexia face.
- **No face wins for everyone.** Across hundreds of adult readers, reading speed differed by 35%
  between each person's fastest and slowest font with no loss of comprehension, and the fastest
  font differed from person to person
  ([Wallace et al. 2022, *ACM TOCHI*](https://doi.org/10.1145/3502222)). This supports a font
  picker, which ez-md has.

### Sans or serif, upright or italic

- 48 readers with dyslexia read 12 texts in 12 fonts under eye tracking: "sans serif, monospaced
  and roman font styles significantly improved the reading performance over serif, proportional
  and italic fonts" ([Rello and Baeza-Yates 2013, ASSETS](https://doi.org/10.1145/2513383.2513447)).
  The journal version adds 49 readers without dyslexia (97 in all) and finds the same direction
  for both groups ([Rello and Baeza-Yates 2016, *ACM TACCESS*](https://doi.org/10.1145/2897736)).
  The faces they recommend are Helvetica, Courier, Arial, Verdana and Computer Modern (list from
  search summaries of the paper).
- For typical readers, faces that differ only in serifs showed "no difference in legibility"
  ([Arditi and Cho 2005, *Vision Research*](https://doi.org/10.1016/j.visres.2005.06.013)). So a
  sans default would not cost typical readers anything measurable.
- Italic: the Rello result above is the only controlled figure I found. The British Dyslexia
  Association says "avoid underlining and italics: these tend to make the text appear to run
  together. Use bold instead" (BDA Dyslexia Style Guide, older edition, read from a
  [council-hosted copy](https://www.wigan.gov.uk/Docs/PDF/Business/Professionals/SEN/HEFA/Dyslexia-Style-Guide.pdf);
  the BDA's own page for the 2023 edition returned 404 to my fetch). Guidance, not a study.

### Letter, word and line spacing

- **The positive result.** 74 Italian and French children with dyslexia, aged 8 to 14, read text
  with extra-large letter spacing "substantially" better "on the fly (without any training)"
  ([Zorzi et al. 2012, *PNAS*](https://doi.org/10.1073/pnas.1205566109)). Reported details that I
  could not read in the paper itself (PubMed Central blocked the fetch; these come from press
  coverage and the authors' lecture slides via search): 14 point Times with 2.5 points added
  between letters, word and line gaps widened in proportion, speed up about 20%, errors about
  halved, no gain for typical readers.
- **Partial replications.** 30 children with dyslexia and 30 controls, then 189 unselected
  readers: wider letter spacing gave "fewer errors, not faster reading rates", and the effect was
  not specific to poor readers
  ([Hakvoort et al. 2017, *J Exp Child Psychol*](https://doi.org/10.1016/j.jecp.2017.07.010)).
  32 adolescents with dyslexia and 27 without: extra-large spacing improved reading speed, more
  for the dyslexia group, and cut missed words
  ([Stagg and Kiss 2021](https://doi.org/10.1016/j.ridd.2021.104065)).
- **Who benefits.** Among adults with dyslexia, the ones who read faster with wider letter, word
  and line spacing were the sub-group with measurably elevated visual crowding
  ([Joo et al. 2018, *Cortex*](https://doi.org/10.1016/j.cortex.2018.03.013)). It helps some
  people a lot and others not at all, which is the case for a setting and against a default.
- **The trap.** "Reading speed is impaired by an increase in inter-letter spacing not combined
  with an adequate increase in inter-word spacing"
  ([Galliussi et al. 2020](https://doi.org/10.1007/s11881-020-00194-x); effect size d = 0.59 in
  the full text).
- **The standard.** Content must survive the user setting line height to 1.5 times the font size,
  paragraph spacing to 2 times, letter spacing to 0.12 times and word spacing to 0.16 times
  ([WCAG 2.2, SC 1.4.12, AA](https://www.w3.org/WAI/WCAG22/Understanding/text-spacing.html)).
  These are the values a user must be able to reach, not values shown to be best.
- **Line spacing.** With 104 readers the two extremes tested, 0.8 and 1.8, impaired readability
  ([Rello, Pielot and Marcos 2016, CHI](https://doi.org/10.1145/2858036.2858204)). The BDA guide
  asks for 1.5. ez-md's 1.55 sits between.

### Line length and justified text

- 103 secondary pupils with dyslexia read on paper (about 14 words a line) and on a small e-reader
  showing a few words a line. Those who struggled most with decoding read faster on the device,
  and those with a narrow visual attention span understood more; the authors attribute it to the
  short lines ([Schneps et al. 2013, *PLoS ONE*](https://doi.org/10.1371/journal.pone.0075634)).
  The device and the line length were not separated in this study (analogue for a desktop app).
- The BDA guide asks for 60 to 70 characters, left aligned with a ragged right edge. WCAG asks
  for no more than 80 characters and no justified text
  ([SC 1.4.8, AAA](https://www.w3.org/WAI/WCAG22/Understanding/visual-presentation.html)). I found
  no controlled trial of justified text with dyslexic readers; this is guidance.

### Background tint

- 341 people (89 with dyslexia) read on ten background colours with black text: "warm background
  colors, Peach, Orange and Yellow, significantly improved reading performance over cool
  background colors, Blue, Blue Grey and Green", for both groups
  ([Rello and Bigham 2017, ASSETS](https://doi.org/10.1145/3132525.3132546);
  [PDF](https://www.changedyslexia.org/publications/pdfs/2017-ASSETS-Good%20Background%20Colors.pdf)).
  Peach was `#EDD1B0`. One online study; reading time and mouse travel, not comprehension.
- Coloured overlays as a treatment are not supported. A systematic review of 51 published items
  found most at high or uncertain risk of bias, with effects "generally small and/or similar to
  the improvement found with a placebo condition"
  ([Griffiths et al. 2016](https://doi.org/10.1111/opo.12316)), and overlays "did not
  significantly impact reading speed or the reduction of errors" in Stagg and Kiss 2021.
- Reading together: a warm paper theme is a reasonable comfort option. It must not be described
  as a dyslexia aid.
- Gap: every spacing study cited here tested running body text. None tested spacing on
  headings, so how much a heading gets is taste (R-Q4j).

## Colour vision deficiency

- **Prevalence.** Red-green deficiency affects "about 8% in men and about 0.4% in women" of
  European descent and 4 to 6.5% of men of Chinese and Japanese ethnicity
  ([Birch 2012, *JOSA A*](https://doi.org/10.1364/JOSAA.29.000313)). Blue-yellow (tritan)
  deficiency is far rarer; no figure is given here because I did not verify one.
- **Simulation.** [Machado, Oliveira and Fernandes 2009, *IEEE TVCG*](https://doi.org/10.1109/TVCG.2009.113).
- **Rule.** Colour must not be the only way information is shown
  ([SC 1.4.1, A](https://www.w3.org/WAI/WCAG22/Understanding/use-of-color.html)). A link marked
  by colour alone needs 3:1 against the surrounding text
  ([technique G183](https://www.w3.org/WAI/WCAG22/Techniques/general/G183)).

### Audit: ez-md's palettes under simulated deficiency

Method: each colour converted to linear sRGB, multiplied by the Machado 2009 matrix for
protanopia, deuteranopia or tritanopia at severity 1.0, clipped, then compared. Two measures:
WCAG contrast ratio of a text role on its surface, and CIEDE2000 distance between two roles that
a reader must tell apart. Rough guide for the distance: under 10 is hard to tell apart at text
sizes, under 5 is a collision. The script checked itself against the published CIEDE2000 test
pairs and against black on white (21:1). It stays out of the repo. A simulation, not a user test;
full dichromacy is the worst case, and most affected people have a milder form.

Palettes: Light, Dark and Dracula from `src/theme.rs`; Forest, Night owl and Paper from
`samples/themes/`, laid over their base as the app does. Values are the code as measured. R-Q2 (ruled the
same day, not yet in the code) raises muted text in Dark and Dracula and Dracula's marker; rows
that involve `muted` should be run again once it lands. Nothing in R-Q2 touches the failing
pairs below except Dracula accent against muted.

**Role pairs that collide (CIEDE2000; normal / protan / deutan / tritan)**

| Theme | Pair | Normal | Protan | Deutan | Tritan | Second cue today |
|---|---|---|---|---|---|---|
| Dracula | bold `#FFB86C` vs code `#50FA7B` | 44 | 10 | **3** | 57 | weight; code has a surface and fixed pitch |
| Dracula | italic `#F1FA8C` vs code `#50FA7B` | 20 | **4** | 7 | 30 | slant; code surface |
| Dracula | bold `#FFB86C` vs italic `#F1FA8C` | 26 | 12 | 9 | 23 | weight and slant |
| Dracula | code `#50FA7B` vs link `#8BE9FD` | 36 | 39 | 40 | 7 | code surface; faint underline in Read |
| Dracula | italic and quote `#F1FA8C` vs text `#F8F8F2` | 23 | 23 | 22 | 7 | slant |
| Dracula | accent `#BD93F9` vs muted `#8B96C4` | 13 | 9 | 9 | 24 | 2 px stroke on the active tab |
| Night owl | link `#7FDBCA` vs text `#D6DEEB` | 23 | 11 | 7 | 19 | brackets in Live; faint underline in Read |
| Forest | danger `#F28B82` vs link `#8FC9A0` | 49 | 11 | 8 | 51 | none needed: never side by side |
| Forest | danger `#F28B82` vs accent `#D9A94E` | 29 | 16 | 10 | 9 | error toast has its own dot |
| Forest | heading `#CFE3C4` vs text `#E2E6DA` | 9 | 6 | **5** | 7 | size and weight |
| Forest | code `#B9D8A6` vs link `#8FC9A0` | 8 | **5** | 7 | 10 | code surface |
| Paper | selection `#EACDD0` vs page `#F0EEE8` | 14 | 7 | **5** | 13 | **none** |
| Paper | selection `#EACDD0` vs code surface `#E6E3DC` | 13 | **5** | **3** | 12 | **none** |
| Paper | accent `#8C2F39` vs inactive tab `#5B5852` | 25 | 7 | 10 | 24 | 2 px stroke on the active tab |
| Paper | link `#8C2F39` vs text `#24221F` | 28 | 11 | 21 | 28 | brackets in Live; faint underline in Read |

Light and Dark have no pair under 15 in any simulation, apart from pairs that are meant to match
(bar, code surface and page are neighbours by design, and muted and marker are near twins in
Light). Their only hue-carrying roles are a blue accent and link, which every type keeps apart
from grey text (27 to 32).

**Text contrast that drops below 4.5:1 (normal / protan / deutan / tritan)**

| Theme | Text on surface | Normal | Protan | Deutan | Tritan |
|---|---|---|---|---|---|
| Light | danger `#C4314B` on page | 5.17 | 6.96 | **4.41** | 5.08 |
| Light | danger on bar `#EDEDE8` | 4.60 | 6.19 | **3.93** | 4.52 |
| Light | link `#2B59C3` on selection `#C9D6F2` | **4.33** | **3.91** | **4.44** | **3.81** |
| Dark | link `#7FA7F5` on selection `#34466B` | **3.92** | **4.02** | **3.84** | **3.95** |
| Dracula | danger `#FF5555` on page | 4.53 | **3.29** | 5.36 | **3.83** |
| Dracula | danger on bar `#21222C` | 5.03 | **3.66** | 5.93 | **4.25** |
| Night owl | danger `#EF5350` on page | 5.26 | **3.84** | 6.22 | 4.92 |
| Paper | danger `#C4314B` on page | 4.66 | 6.25 | **3.98** | 4.58 |
| Paper | danger on bar `#E2DFD7` | **4.06** | 5.44 | **3.48** | **3.99** |

Body text, muted text, headings and code keep their normal contrast within about 0.2 in every
simulation and every theme, because they differ from the page in lightness, not hue.

**Two findings that hold for normal vision too**

- **Links against the text around them.** Link colour against body text is 2.56:1 in Light,
  1.88:1 in Dark, 1.30:1 in Dracula and 1.20:1 in Night owl, all under the 3:1 that a
  colour-only link needs. Live shows the brackets, which is a real second cue. Read underlines,
  but at 40% of the link colour, which comes to roughly 1.9:1 against the page in Light and 2.2:1
  in Dark (my estimate of the blend), under the 3:1 for marks that carry meaning
  ([SC 1.4.11](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html)).
- **A selected link** in Light and Dark is under 4.5:1 with normal vision (first table).

**What this means**

- The built-in Light and Dark are already safe. No separate "colour-blind mode" is needed for
  them, and the documentation can say so with this table behind it.
- Dracula's syntax colours carry no information for red-green deficient readers, and lose nothing
  either: weight, slant and the code surface carry it. It is a canonical palette (R-F31); leave it.
- The real failures are the ones with no second cue: Paper's selection highlight, and red error
  text on the bar. Both are fixable by lightness: darken the selection, and make danger differ
  from its surface in lightness enough to hold 4.5:1 for all three types.
- The owner's guess that colour options make this moot is half right. Anyone can fix a palette,
  but nobody can see their own collisions. The useful feature is a check, not a theme.

## Low vision and zoom

- Text must resize to 200% without loss
  ([SC 1.4.4, AA](https://www.w3.org/WAI/WCAG22/Understanding/resize-text.html)) and reflow
  without two-way scrolling at 400%
  ([SC 1.4.10, AA](https://www.w3.org/WAI/WCAG22/Understanding/reflow.html)).
- Among 248 low-vision respondents: 48.4% use screen magnification, 44.0% browser zoom, 17.9%
  enlarge to 400% or more, 51.4% use a high contrast mode (71.2% of those light on dark, 25.6%
  dark on light), and 53.5% prefer sans serif body text against 12.0% serif
  ([WebAIM 2018](https://webaim.org/projects/lowvisionsurvey2); self-selected sample).
- Reading is fluent over about a tenfold range of print size, from 0.2 to 2 degrees of x-height,
  and falls off below it ([Legge and Bigelow 2011, *J Vision*](https://doi.org/10.1167/11.5.8)).
  Most low-vision readers need magnification to reach their best size, and those with cloudy
  ocular media were one of two groups that explained most of the variation among 16 observers
  ([Legge et al. 1985, *Vision Research*](https://doi.org/10.1016/0042-6989(85)90118-X)).
- Enhanced contrast is 7:1 for body text
  ([SC 1.4.6, AAA](https://www.w3.org/WAI/WCAG22/Understanding/contrast-enhanced.html)).

## Reduced motion

- Motion started by an action should be switchable off unless essential; scaling and panning are
  the usual triggers of dizziness and nausea
  ([SC 2.3.3, AAA](https://www.w3.org/WAI/WCAG22/Understanding/animation-from-interactions.html)).
- 35.4% of US adults aged 40 and over had vestibular dysfunction on a balance test in a survey of
  5,086 ([Agrawal et al. 2009](https://doi.org/10.1001/archinternmed.2009.66)). Analogue: that is
  a measure of balance, not of sensitivity to screen motion.

## Keyboard focus

- "Any keyboard operable user interface has a mode of operation where the keyboard focus
  indicator is visible"
  ([SC 2.4.7 Focus Visible, AA](https://www.w3.org/WAI/WCAG22/Understanding/focus-visible.html)).
  It asks only that focus be visible; it sets no weight, colour or shape. Those are a design
  choice (in ez-md, taste: R-T2's one 1.5 px accent stroke at the control radius).

## Screen readers

- 1,539 respondents: JAWS 40.5%, NVDA 37.7%, VoiceOver 9.7%, Narrator 0.7% as the main desktop
  screen reader; 71.6% navigate a long page by headings first; 88.8% find heading levels very or
  somewhat useful ([WebAIM 2024](https://webaim.org/projects/screenreadersurvey10/)).
- ez-md is built on egui with AccessKit switched on, which gives screen readers a tree of the
  window. How well a long text editor reads through it is not something I could test here; one
  egui-based editor has an open report of its text area being unreadable in NVDA
  ([issue](https://codeberg.org/ByteOfBrie/cheese-paper/issues/321); from search, weak).

## Audit of ez-md today

| Need | Today | Verdict |
|---|---|---|
| Sans reading face | Body candidates are Constantia, Georgia, Noto Serif, DejaVu Serif, Liberation Serif. Any installed family can be picked by name | Works, but a reader has to know to change it. No sans is ever the automatic pick |
| Special dyslexia font | Selectable if installed (OpenDyslexic, Lexend, Atkinson) | Enough, given the evidence |
| Letter spacing | No setting. The text layer has a per-run extra letter spacing field | Gap |
| Word spacing | No setting, and I found no word spacing field in the text layer | Gap; needs a build spike |
| Line spacing | `typography.body_line_height` 1.55, range 1 to 3 | Meets the 1.5 floor |
| Paragraph spacing | `typography.paragraph_spacing` 0.85, range 0 to 5 | Reaches the WCAG 2.0 value by setting |
| Line length | `line_width` 70, range 30 to 400 | Inside BDA's 60 to 70 and under WCAG's 80 |
| Italics | Emphasis is italic; Dracula sets quotes in italic | No way to turn slant off |
| Justified text | Never justified | Keep it that way; do not add the option |
| Background tint | `colors` overlay and theme files; Paper sample is a warm page | Works; no built-in warm theme |
| Text size | `base_size` 8 to 48 and `zoom` 0.5 to 3.0, applied to the whole window | Passes 200%. 3.0 times 16 is short of 400% unless `base_size` also rises |
| High contrast | None built in. The system's contrast theme is not followed | Gap |
| Colour-only cues | Active tab has a stroke; error toast has a dot; links have brackets (Live) or a faint underline (Read) | Good, except the faint underline and Paper's selection |
| Motion | One 120 ms unfold and a short fade; `animations` switch, default on, never reads the system | Small. The design brief says "none when reduced motion is preferred"; the code does not ask |
| Screen reader | Controls carry names and roles. The document is exposed as its Markdown source in every mode (R-K1) | Untested with a real screen reader. No heading navigation |

## Recommendations

Precedence follows R-L1: the owner's words, then reading performance and accessibility, then
comfort, then visual detail. Strength of the evidence is given for each.

### Settings to add

| Setting | Default | Range | Evidence |
|---|---|---|---|
| `typography.letter_spacing` | 0 | 0 to 0.35, in multiples of the text size | Good for some readers (Zorzi, Stagg, Joo), accuracy only in others (Hakvoort). 0.12 is the WCAG value; Zorzi's reported value is about 0.18 |
| `typography.word_spacing` | null: follows letter spacing at 1.33 times it | 0 to 0.6 | Galliussi: never widen letters alone. The 1.33 is the WCAG ratio (0.16 to 0.12), a convention, untested |
| `typography.italics` | true | bool | Moderate (Rello: italic slower for dyslexic readers; BDA guidance). When false, emphasis and quotes are upright. Needs a design ruling on what marks emphasis instead, since Light and Dark give it no colour |
| `links.underline` (or a palette flag) | solid | solid, faint, none | WCAG 1.4.1 and 1.4.11. Makes the Read underline full strength. Changes a visual detail for an accessibility gain, so R-L1 precedence favours it |
| `animations` first-run default | follows the system's animation setting | | WCAG 2.3.3; mirrors how the theme follows the system (R-K3). Low priority: the motion is small. Needs a platform call; I found no such query in egui 0.38 |

Defaults stay at zero spacing because the benefit is confined to some readers and typical
readers gained nothing in Zorzi's controls. Do not add a justify option or a tinted overlay.

### One built-in profile, not a mode

Profiles already exist (R-G1). Ship one ready-made profile, named for what it does ("Wide
spacing", not "Dyslexia mode"): a sans face, letter spacing 0.12, word spacing following, line
height 1.6, line width 60, italics off. Each value traces to a row above. The honest description:
"wider spacing and an upright sans face; this helps some readers with dyslexia and not others".

### Fonts

| Font | Licence | Files | Size | Evidence | Verdict |
|---|---|---|---|---|---|
| System sans (Verdana, Arial, Helvetica, Segoe UI, DejaVu Sans, Liberation Sans) | already installed | 0 | 0 KB | Best available: sans beat serif for dyslexic readers; Verdana, Arial and Helvetica are on Rello's list | **Do first**: add a sans candidate list and a Serif or Sans choice beside the font picker |
| Atkinson Hyperlegible (2019 statics) | SIL OFL 1.1 | 4 TTF: regular, bold, italic, bold italic | 215 KB (53 + 54 + 54 + 54) | Weak: design rationale, no controlled trial found | **Bundle if any**: the four files match the four font slots, and it gives every system the same sans. 2.8% on a 7.4 MB binary |
| Atkinson Hyperlegible Next | SIL OFL 1.1 | 2 variable TTF | 233 KB (112 + 121) | Same | Only if the font loader can take a weight axis; not checked |
| Lexend | SIL OFL 1.1 | 1 variable TTF, no italic | 172 KB | Weak: one small unpublished test | Do not bundle |
| OpenDyslexic | SIL OFL | 4 OTF | 768 KB (172 + 180 + 186 + 230) | Against: no benefit in two controlled studies | Do not bundle. Say in the docs that it works if installed, and that spacing is the part with evidence |

Sizes are the file sizes listed by the GitHub API on 2026-12-05 for
[google/fonts](https://github.com/google/fonts/tree/main/ofl) and
[antijingoist/opendyslexic](https://github.com/antijingoist/opendyslexic), in KiB. Licences are
as stated in those repositories; read the licence file again before bundling.

### Colour vision

1. **Add a palette check, not a colour-blind theme.** A test in `theme::tests` that runs the
   three Machado matrices over every built-in theme and fails when (a) any text role drops under
   4.5:1 on its surface, or (b) selection against page or code surface drops under a CIEDE2000
   distance of 10. Twenty-seven constants and one distance function.
2. **Offer the same check to theme authors.** When a theme file is compared (R-T1) or loaded,
   list failing pairs in the notices file, as bad values already are. Agents writing themes can
   read it; the agent guide should tell them to.
3. **Fix what the audit found.** Light: darken `danger` until it holds 4.5:1 on the bar under
   deuteranopia (today 3.93). Dracula: `danger` is canonical; where it is text, draw it on the
   page, not the bar, or accept and record it. Paper sample: move `selection` away from the page
   in lightness. Light and Dark: darken or lighten `selection` so a selected link holds 4.5:1.
4. **Say it.** The README can state that Light and Dark keep every distinction under simulated
   protanopia, deuteranopia and tritanopia, citing this audit. That is the "colour-blind option",
   and it is the default.

### Low vision and screen readers

1. **A high contrast theme, dark first**, with every text role at 7:1 or better. Details and a
   checked starting palette are in [feature-evidence.md](feature-evidence.md).
2. **Follow the system's contrast setting on first run**, as the theme follows light or dark.
   Untested idea; depends on what the windowing layer reports.
3. **Raise the zoom ceiling to 4.0** so 400% is reachable from the keyboard alone. Cheap; WCAG
   1.4.10 names the figure, and 17.9% of the WebAIM sample use it.
4. **Test with NVDA and Narrator before claiming anything.** Then the gap most worth closing is
   headings: expose Read's blocks with a heading role and level so the screen reader's heading
   key works. 71.6% of screen reader users look for headings first.

## What I could not verify

- Zorzi's exact spacing, speed and error figures (press and slides, not the paper).
- The current (2023) BDA style guide; the quotes are from an older edition on a council site.
- Any controlled trial of justified text, of Atkinson Hyperlegible or of Lexend.
- How ez-md actually sounds in a screen reader, and whether word spacing can be drawn.
- The Read underline contrast is my estimate of a 40% blend, not a measurement of pixels.
