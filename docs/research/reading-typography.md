# Reading typography

Research notes on the text column in Read and Live: line length, size, line height, typeface,
headings, paragraph spacing and what to do with a wide window. Gathered 2026-12-05 for ruling R-L1.

How links were checked: every DOI below was resolved through the Crossref API and its title,
authors and year matched; abstracts were read through Crossref, OpenAlex or the publisher or
university record named in the link. W3C pages were fetched directly. "Weak" marks evidence that is
small, old, secondary or practitioner advice. "Analogue" marks a finding from a neighbouring
setting. "Unverified" marks a detail recalled from the paper whose abstract could not be retrieved
in this pass. No study tests a Markdown editor directly; everything here transfers from reading
research on screens and print.

## Most impactful for ez-md

1. **The 70 character default sits inside the evidence, at its upper end.** Readers judged 55
   characters per line easiest, read 100 fastest with comprehension unchanged
   ([Dyson and Kipping 1998](https://journals.uc.edu/index.php/vl/article/view/5671)), and a
   literature review lands on "not exceed about 70"
   ([Nanavati and Bias 2005](https://journals.uc.edu/index.php/vl/article/view/5765)). Keep 70, keep
   it a setting, and never present it as the single right answer.
2. **16 is small for a reading default.** With 104 readers and eye tracking, comprehension and
   fixation measures were better at 18 points and above
   ([Rello, Pielot and Marcos 2016](https://doi.org/10.1145/2858036.2858204)), and at arm's length a
   16 px serif sits at the edge of the fluent range
   ([Legge and Bigelow 2011](https://doi.org/10.1167/11.5.8)). This challenges the default.
3. **No typeface wins for everyone, so the font picker is the evidence-backed feature.** Reading
   speed differed by 35% between a person's fastest and slowest font with no loss of comprehension
   ([Wallace et al. 2022](https://doi.org/10.1145/3502222)). Serif against sans is not where the
   difference lies.
4. **Heading levels are told apart by size, in steps of about 20%**
   ([Williams and Spyridakis 1992](https://doi.org/10.1109/47.144865)). H1 to H3 meet that; H3 to
   H6 step by 11 to 15% and H5 is the size of bold body text.

## Line length

- **Dyson and Kipping 1998** (two experiments, screen, 25 to 100 characters per line): "Long lines
  (100 characters) were found to be read faster than very short lines (25 characters), while
  comprehension remained constant." Readers rated long lines "least easy to read" and 55 characters
  per line "easiest to read"; their ratings "did not correlate with their performance"
  ([Visible Language 32(2)](https://journals.uc.edu/index.php/vl/article/view/5671)).
- **Dyson and Haselgrove 2001** ([IJHCS 54, 585 to 612](https://doi.org/10.1006/ijhc.2001.0458)):
  tested 25, 55 and 100 characters at normal and fast reading speeds and found comprehension best
  at 55 (unverified: recalled from the paper; the abstract was not retrievable in this pass).
- **Shaikh 2005** (20 students, news articles at 35, 55, 75 and 95 characters): fastest reading at
  95; no reported comprehension effect of line length
  ([record](https://portfolio.erau.edu/en/publications/the-effects-of-line-length-on-reading-performance-of-online-news-/)).
  Secondary summaries disagree about what readers preferred. Weak: small sample, practitioner
  newsletter.
- **Ling and van Schaik 2006** (two experiments on web pages): "there was little impact of font on
  task performance, although the effect of line length was significant": longer lines helped
  scanning, shorter lines scored better on subjective measures
  ([IJHCS 64, 395 to 404](https://doi.org/10.1016/j.ijhcs.2005.08.015)).
- **Dyson 2004** reviews the screen studies and names "the number of characters per line as the
  critical variable", not the physical width
  ([Behaviour and Information Technology 23](https://doi.org/10.1080/01449290410001715714)).
- **Nanavati and Bias 2005**, a literature review: "Research has led to recommendations that line
  length should not exceed about 70 characters per line"
  ([Visible Language 39(2)](https://journals.uc.edu/index.php/vl/article/view/5765)).
- **WCAG 2.2 SC 1.4.8 (AAA)**: "Width is no more than 80 characters or glyphs", and text "is not
  justified" ([W3C](https://www.w3.org/WAI/WCAG22/Understanding/visual-presentation.html)). The
  page cites no study for the 80 (weak as evidence; it is a ceiling people can rely on).

Reading the set together: speed keeps rising to about 95 or 100 characters, comfort peaks near 55,
and nothing shows comprehension improving past 70. A default between 55 and 75 is a comfort
choice that costs a little speed; 70 is at the fast end of the comfortable band. R-J2 counts in
average characters of the reading font, which is the unit Dyson names as critical.

## Measure on wide screens

- The same studies answer this: filling a wide window with text (well over 100 characters) is the
  one layout nobody rated easy, even where it was read fastest. A capped, centred column is backed.
- Scanning and search (finding a line, not reading it) do better with longer lines (Ling and van
  Schaik above). That fits Source being uncapped (R10) and Live widening to 100 for hard-wrapped
  files (R-J3, R-K1b): those are files people scan and edit line by line.
- No study was found on where the column sits in the window (centred against left). Centring is
  taste.

## Font size

- **Rello, Pielot and Marcos 2016**: 104 participants read Wikipedia articles in Arial at 10 to 26
  points with line spacing 0.8 to 1.8. Readability "increased significantly with font size";
  "comprehension questions had significantly more correct responses for font sizes 18 and 26". The
  authors recommend "fonts of size 18 or larger"
  ([CHI 2016](https://doi.org/10.1145/2858036.2858204)). One typeface, one site, browser points.
- **Legge and Bigelow 2011**: the fluent range, "the range over which text can be read at maximum
  speed", "extends over a factor of 10 in angular print size (x-height) from approximately 0.2° to
  2°" ([Journal of Vision](https://doi.org/10.1167/11.5.8)). Below about 0.2° reading slows.
- **Bernard et al. 2003** (Times New Roman and Arial at 10 and 12 points): 12 point was preferred;
  speed differences were small
  ([IJHCS 59, 823 to 835](https://doi.org/10.1016/S1071-5819(03)00121-6); details from the
  [author record](https://works.bepress.com/barbara-chaparro/47) and secondary summaries; weak).

Angular x-height for ez-md's body text, assuming a 96 dpi logical pixel and a serif x-height of
0.48 em (Georgia class):

| Text size | at 50 cm | at 60 cm | at 70 cm |
|---|---|---|---|
| 16 | 0.23° | 0.19° | 0.17° |
| 18 | 0.26° | 0.22° | 0.19° |
| 20 | 0.29° | 0.24° | 0.21° |
| 13 (bar text) | 0.20° | 0.16° | 0.14° |

At a normal desktop distance of 60 to 70 cm the 16 default is at or just under the 0.2° floor, 18
clears it at 60 cm, and 20 clears it at 70 cm. High-density displays do not change this: the
logical pixel keeps its angular size.

## Line height

- Rello et al. 2016: only "marginal effects"; "the two tested extremes (0.8 and 1.8) impair
  readability", and the authors advise "default line spacing".
- WCAG 2.2 SC 1.4.8 (AAA) asks for line spacing of "at least space-and-a-half within paragraphs";
  SC 1.4.12 (AA) asks that nothing breaks when a reader sets line height to 1.5
  ([W3C](https://www.w3.org/WAI/WCAG22/Understanding/text-spacing.html)).
- Ling and van Schaik 2007 tested line spacing and alignment for visual search on web pages
  ([Displays 28, 60 to 67](https://doi.org/10.1016/j.displa.2007.04.003)); the abstract was not
  retrievable, so no figure is quoted (unverified).

Body 1.55 meets the WCAG figure and sits inside the range with no measured harm.

## Serif or sans on screen

- **Arditi and Cho 2005** built typefaces that differ only in serifs and measured legibility and
  reading speed: no effect of serifs on speed, and a tiny benefit at very small sizes that they
  attribute to the extra letter spacing serifs bring
  ([Vision Research 45, 2926 to 2933](https://doi.org/10.1016/j.visres.2005.06.013)). Weak: four
  normally sighted readers, as a later review points out.
- **Ling and van Schaik 2006** (above): "little impact of font on task performance".
- **Boyarski et al. 1998**: fonts designed for the screen (Georgia, Verdana) "performed well" in
  readability and preference against print designs
  ([CHI 1998](https://doi.org/10.1145/274644.274658)). From the era of 1-bit rendering (weak today).
- **Wallace et al. 2022**: hundreds of crowdsourced readers, sizes normalised by perception:
  reading speeds "increased by 35% when comparing fastest and slowest fonts without affecting
  reading comprehension"; "one font does not fit all"
  ([ACM TOCHI 29](https://doi.org/10.1145/3502222)).

So the serif default is taste, and a harmless one; the claim "serifs read better" or "sans reads
better on screens" is a myth in both directions. What the evidence backs is letting each person
pick, and making a trial cheap.

## Heading scale and hierarchy

- **Williams and Spyridakis 1992**: "visual discriminations among headings are easier for a reader
  to make when headings vary on fewer rather than more formatting and typographical dimensions";
  "size is the most powerful visual cue to a heading's hierarchical position"; "relative size
  differences among different levels of headings of about 20% are more discriminable"
  ([IEEE Trans. Professional Communication 35](https://doi.org/10.1109/47.144865)). Print, 1992
  (weak for screens, but the only direct test found).
- **Hyönä and Lorch 2004** (eye tracking, expository text with and without headings): headings
  "facilitated the processing of topic sentences and increased the number of topics mentioned in
  the text summaries" ([Learning and Instruction 14](https://doi.org/10.1016/j.learninstruc.2004.01.001)).
- Signals such as headings direct attention to structure and improve memory for it (review:
  [Lorch 1989](https://doi.org/10.1007/BF01320135); theory:
  [Lemarié et al. 2008](https://doi.org/10.1080/00461520701756321)).

This is the research case for the owner's first requirement of Live ("a h1 header looks like an
h1 header"): rendered headings are not decoration, they change what readers take from the text.

ez-md's default ratios step as follows: H1 to H2 1.25, H2 to H3 1.23, H3 to H4 1.13, H4 to H5
1.15, H5 to H6 1.11. A scale that holds 20% across six levels from 0.9 would need H1 at 2.24.

## Paragraph spacing

- No controlled study of paragraph spacing on screens was found. The figures in use are
  guidelines: WCAG 2.2 SC 1.4.8 (AAA) asks that "paragraph spacing is at least 1.5 times larger
  than the line spacing", and SC 1.4.12 (AA) that content survives a reader setting paragraph
  spacing to 2 times the font size. Neither page cites a study (weak).
- What is evidenced is the function: a visible break is a structural signal like a heading (Lorch
  1989). Block gaps are separation by spacing, with no rules or boxes needed.

## Audit of ez-md today

| Item | Now | Verdict | Why |
|---|---|---|---|
| Line width (R-J2) | 70 average characters, a setting, step 5 | **Keep** | Inside 55 to 75; counted in the unit Dyson 2004 calls critical; under the WCAG 80 |
| Live and editable Read widen to 100 for hard-wrapped files (R-J3, R-K1b) | Up to 100 | **Keep** | 100 is read no worse and scanned better; the file's own lines are kept |
| Source uncapped (R10) | Fills the window | **Keep, with a note** | Scanning favours long lines; with wrap on and a very wide window, prose in Source can pass 150 characters, which nobody rated easy. A Source cap could be an optional setting (untested idea) |
| Text size default | 16 | **Challenge** | Rello 2016 backs 18 or more; 0.19° at 60 cm is at the fluent floor. Candidate default 18, or ask size in the agent interview first |
| Bar text (R-F13) | 13 px, muted | **Watch** | 0.16° at 60 cm: under the fluent floor. It is glanced at, not read, but see [themes-and-contrast.md](themes-and-contrast.md) for the dark themes |
| H6 | 0.9B in muted ink | **Challenge** | Smaller than body and lower contrast at once: two cues, both making it harder to read; Williams and Spyridakis favour fewer cues |
| Heading scale (R-J4) | 2.0, 1.6, 1.3, 1.15, 1.0, 0.9 | **Challenge for H4 to H6** | Steps of 11 to 15% against the 20% finding; H5 equals bold body text. H1 to H3 are sound. Deep levels are rare in notes, so this is low priority |
| Body line height | 1.55 | **Keep** | Meets WCAG 1.5; inside the no-harm range |
| Heading line height | 1.2 | **Keep** | No evidence against; headings are short (taste) |
| Paragraph spacing | 0.85 of text size | **Keep, labelled taste** | Below both WCAG figures, which are themselves unevidenced; it is a setting. An accessibility profile could raise it |
| Left aligned, ragged right | Yes | **Keep** | WCAG 1.4.8 asks for no justification |
| Serif reading font by default (R-F6) | Constantia, Georgia, Charter class | **Keep, labelled taste** | No serif effect either way |
| Font picker for every installed family (R-D2) | Yes | **Keep; make more of it** | Wallace 2022: the gain is personal and large |
| Column centred in the window | Yes | **Keep, labelled taste** | No evidence found either way |

## Where the evidence contradicts a current choice

1. **Default text size 16** against Rello 2016 (18 or larger) and the 0.2° floor at desktop
   distances.
2. **H4, H5 and H6 ratios** against the 20% discriminability finding; H5 at 1.0B is not
   distinguishable from a bold line by size.
3. **H6 smaller and muted** against "fewer dimensions" and against small low-contrast text.
4. **Paragraph spacing 0.85B** against the WCAG 1.4.8 figure (weak: the figure has no study behind
   it).

None of these touches the owner's own words, so under R-L1 they are precedence level 2 (reading
performance) against earlier design rulings, and each needs a ruling before a default changes.

## Recommendations

1. Keep "Line width: 70 characters" and say in the README that it is the fast end of the
   comfortable range, with the setting for people who read faster on longer lines.
2. Put the default text size to a ruling: 18 against 16. Whatever is ruled, the agent interview
   should ask viewing distance and comfort before fonts and colours, since size has the strongest
   evidence of anything in this brief.
3. Offer a quick way to try reading fonts side by side (the `--compare` format is already meant
   to grow to fonts and sizes, R-T1). Wallace 2022 is the case for building it.
4. Revisit H4 to H6: either widen the steps or accept the present scale and record it as taste.
   A cheap fix that needs no size change is not on offer: weight is already bold for all levels
   (R-F7).
5. Do not claim that the serif face, the 1.55 line height or the paragraph gap are
   evidence-based. They are sound and unharmful; the evidence does not pick them.
6. An accessibility profile (R-L2) can set WCAG 1.4.8 values in one step: line height 1.5 or
   more, wider paragraph spacing, line width 80 or less, size 18 or more.

## Figures in tables (R-Q11, 2026-12-08)

The default reading faces (Constantia, Georgia) draw old-style figures: 3, 4, 5, 7 and 9 drop
below the baseline and 1 is the height of a lowercase letter, so "11 ms" in a table read "ıı ms".
egui 0.38 cannot ask a font for its lining figures (the OpenType `lnum` feature), so a Read
table column of numbers is drawn in the interface face, which has lining figures, when the
reading face's "3" measures below the line (`fonts::old_style_figures`).

Basis: a direct capture of `samples/tour.md` in Read (drive test R11(a), and the owner's "the
table in this view looks weird"), and the typographic convention that figures in tables are
lining. The convention is uncited here; no controlled study of reading speed or accuracy with
old-style against lining figures in tables was found or run, so the evidence is weak. The
interface face is drawn at 0.95 of the reading size so its larger x-height does not outweigh the
serif beside it: taste, judged on Dark and Light captures, untested. `typography.table_figures:
"body"` turns the switch off.

Placeholders (R-Q18): a cell of only n/a, a dash, ?, TBD or none counts as blank when a column is
classed as numbers, as an empty cell already did. Basis: consistency with R-Q11's own handling of
blanks and taste; no study was found or run.

## Alignment of numbers in tables (R-Q16, 2026-12-08)

A Read table column of numbers (R-Q11's class) whose delimiter row sets no alignment (`---`) is
right-aligned, header included, so units and place values line up on the side figures are compared
on; a written `:---`, `:---:` or `---:` always wins. Basis: the typographic convention that
numbers in tables align right (uncited here) and taste. Analogues, not evidence: Apple Numbers
right-aligns numbers in a cell with automatic alignment, and GitHub renders a `---` column left,
following the Markdown. No controlled study of reading or comparison speed with right against
left-aligned number columns was found or run, so the evidence is weak. The interface face's "1" is
narrower than its other figures (proportional, not tabular), so a column of "11" against "52"
still steps by a few pixels; egui 0.38 cannot select `tnum`. `typography.table_number_align:
"markdown"` turns it off.
