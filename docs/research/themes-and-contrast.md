# Themes and contrast

Research notes on Light, Dark and Dracula: which polarity reads better, what long sessions do,
which contrast thresholds to hold, how far to mute secondary text, what syntax colour is worth,
and whether to follow the system theme. Gathered 2026-12-05 for ruling R-L1.

How links were checked: every DOI was resolved through the Crossref API and matched on title,
authors and year; abstracts were read through Crossref, OpenAlex, PubMed or the university record
linked. W3C and APCA pages were fetched directly. Contrast figures for ez-md's palettes were
computed for this brief with the WCAG 2 formula and the published APCA constants (the script
reproduced the APCA reference values for black on white, Lc 106.0, and white on black, Lc 107.9).
"Weak" marks small, secondary or unreviewed evidence; "analogue" marks a neighbouring setting.

## Most impactful for ez-md

1. **Dark text on light reads better, and the gap grows as text shrinks.** In proofreading at 8
   to 14 points, "the positive polarity advantage linearly increased with decreasing character
   size" ([Piepenbrock, Mayr and Buchner 2014](https://doi.org/10.1177/0018720813515509)). The dark
   themes' weak spot is their smallest, most muted text: the 13 px bar and popup labels.
2. **The cause is luminance, not polarity itself, and fatigue does not differ.** With luminance
   matched "no positive polarity advantage was observed"
   ([Buchner, Mayr and Brandt 2009](https://doi.org/10.1080/00140130802641635)); eyestrain, headache
   and physiological strain did not differ between polarities
   ([Buchner and Baumgartner 2007](https://doi.org/10.1080/00140130701306413)). Dark is a
   preference to respect, not eye medicine, and not harm either.
3. **Which polarity helps is personal.** In 134 people the better polarity "varied by individual"
   and did not always match the one they preferred
   ([While and Sarvghad 2024](https://arxiv.org/abs/2409.10841); analogue: charts). Shipping both
   and making the switch trivial is the evidence-backed design.
4. **Syntax colour has thin evidence.** 390 novices showed "no evidence that syntax highlighting
   improves" comprehension ([Hannebauer, Hesenius and Gruhn 2018](https://doi.org/10.1007/s10664-017-9579-0)).
   Colour for markers and code is taste and convention; contrast is what is measurable.

## Dark, light and polarity for reading

- **Piepenbrock, Mayr, Mund and Buchner 2013**: acuity and proofreading in younger and older
  adults; "A positive polarity advantage was found for both age groups"
  ([Ergonomics 56](https://doi.org/10.1080/00140139.2013.790485)).
- **Piepenbrock, Mayr and Buchner 2014**: black on white against white on black at 8, 10, 12 and
  14 points (0.22° to 0.34°); the advantage grew as size fell; "Especially with small font sizes,
  negative polarity displays should be avoided"
  ([Human Factors 56](https://doi.org/10.1177/0018720813515509)).
- **Buchner, Mayr and Brandt 2009**: polarity and luminance varied independently; "Display
  polarity per se does not affect readability"; brighter displays read better, presumably through
  a smaller pupil and a sharper retinal image
  ([Ergonomics 52](https://doi.org/10.1080/00140130802641635)).
- **Buchner and Baumgartner 2007**: the advantage "was independent of ambient lighting (darkness
  vs. typical office illumination)" ([Ergonomics 50](https://doi.org/10.1080/00140130701306413)).
- **Dobres, Chahine and Reimer 2017** (glance reading, two sizes, two polarities, near-dark and
  daylight): white on black in the dark gave the worst legibility thresholds; dark on light in the
  dark, and everything in bright light, did better
  ([Applied Ergonomics 60](https://doi.org/10.1016/j.apergo.2016.11.001),
  [PubMed](https://pubmed.ncbi.nlm.nih.gov/28166901/)). Analogue: single words at a glance.
- **Low vision is the exception.** Readers with cloudy ocular media read faster with light text on
  dark ([Legge, Rubin, Pelli and Schleske 1985](https://doi.org/10.1016/0042-6989(85)90118-X);
  detail recalled from the paper, abstract not retrieved: unverified). The inclusive-design brief
  owns this topic.

## Long sessions and eye strain

- **No fatigue winner.** 30 tablet users, randomised crossover: "No statistically significant
  difference in visual fatigue was observed between the two modes"; flicker fusion and dry-eye
  scores differed, and both worsened after use in either mode
  ([Sengsoon and Intaruk 2025](https://doi.org/10.3390/ijerph22040609)). Small, all female, one
  session (weak).
- Buchner and Baumgartner 2007 found no difference in "eyestrain, headache, muscle strain", heart
  rate or skin conductance between polarities.
- **Productivity:** 16 people typing on an unfamiliar virtual keyboard showed no difference in
  speed or errors between dark and light
  ([Pedersen et al. 2020](https://doi.org/10.1007/978-3-030-49282-3_13); weak, small).
- **What drives digital eye strain** is reduced blinking, dry eye, uncorrected vision, glare, small
  text and poor contrast, not polarity
  ([Sheppard and Wolffsohn 2018](https://pubmed.ncbi.nlm.nih.gov/29963645/)).

## Claims to treat as myths or unproven

| Claim | Status |
|---|---|
| "Dark mode reduces eye strain" | Unproven. No fatigue difference in the controlled studies above |
| "Dark mode is easier to read at night" | Not for legibility: white on black in the dark was the worst condition in Dobres 2017, and the light advantage held in darkness in Buchner and Baumgartner 2007. Comfort and glare in a dark room are preference |
| "Light mode damages eyes" or "dark mode prevents myopia" | Unproven. One study found the choroid about 16 µm thinner after an hour of black on white and about 10 µm thicker after white on black ([Aleman, Wang and Schaeffel 2018](https://doi.org/10.1038/s41598-018-28904-x)); a short-term marker in a few young adults, not an outcome (weak) |
| "Blue light from screens strains eyes" | Not supported: blue-filtering lenses probably make no difference to eye strain, 17 trials ([Singh et al. 2023, Cochrane](https://pubmed.ncbi.nlm.nih.gov/37593770/)) |
| "Dark mode saves battery" | True only on OLED and mostly at high brightness: 3 to 9% at 30 to 50% brightness, 39 to 47% at full brightness ([Dash and Hu 2021](https://doi.org/10.1145/3458864.3467682), figures from the university's release). Nothing on LCD monitors |
| "Halation makes light text bloom for people with astigmatism" | Plausible optics, no controlled study found (weak) |
| "Pure black backgrounds are worse than dark grey" | Design-system practice; no controlled study found (weak) |

## Contrast thresholds

- **WCAG 2.2 SC 1.4.3 (AA)**: 4.5:1 for text, 3:1 for large text (about 24 px, or 18.7 px bold)
  ([W3C](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html)). **SC 1.4.6 (AAA)**:
  7:1 and 4.5:1 ([W3C](https://www.w3.org/WAI/WCAG22/Understanding/contrast-enhanced.html)).
  **SC 1.4.11 (AA)**: 3:1 for the parts of controls and graphics needed to understand them
  ([W3C](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html)).
- **APCA** scores lightness contrast (Lc) with polarity and size in mind. Its own guide gives Lc
  90 as "preferred level for fluent text", Lc 75 "the minimum level for columns of body text", Lc
  60 the minimum for "content text that is not body", Lc 45 for "larger, heavier text", Lc 30 "the
  absolute minimum for any text", and says WCAG 2 "overstates contrast for dark colors"
  ([APCA in a Nutshell](https://git.apcacontrast.com/documentation/APCA_in_a_Nutshell)). APCA is
  its author's candidate method, not part of any W3C recommendation; the
  [WCAG 3 draft](https://www.w3.org/TR/wcag-3.0/) is not final. Weak as a norm, useful as a second
  opinion exactly where WCAG 2 is known to be lenient: light text on dark.
- **Contrast and reading speed.** For 1° letters "reading rate decreased by less than a factor of
  two for a tenfold reduction in contrast", but "declined more rapidly for very small (<0.25°)"
  letters ([Legge, Rubin and Luebker 1987](https://doi.org/10.1016/0042-6989(87)90028-9),
  [record](https://experts.umn.edu/en/publications/psychophysics-of-reading-v-the-role-of-contrast-in-normal-vision/)).
  So muting large text costs little, and muting small text costs a lot. Size and contrast trade
  against each other; the combination to avoid is small and muted together.

## ez-md's palettes, measured

WCAG 2 ratio, then APCA Lc (absolute value; computed for this brief):

| Pair | Light | Dark | Dracula |
|---|---|---|---|
| Ink on page | 15.5:1, Lc 100 | 13.1:1, Lc 88 | 13.4:1, Lc 99 |
| Ink on code surface | 14.0:1, Lc 93 | 11.8:1, Lc 87 | 11.1:1, Lc 96 |
| Muted on page (R-J1) | 5.5:1, Lc 76 | 5.3:1, Lc 41 | 4.9:1, Lc 43 |
| Muted on bar (R-J1) | 4.9:1, Lc 68 | 5.7:1, Lc 42 | 5.5:1, Lc 44 |
| Accent on page | 6.1:1, Lc 78 | 7.0:1, Lc 53 | 5.9:1, Lc 51 |
| Markdown markers on page | 4.8:1, Lc 71 | 5.3:1, Lc 41 | 3.0:1, Lc 25 |

Dracula's syntax colours on its page: pink 6.0:1, orange 8.4:1, cyan 10.3:1, green 10.4:1, yellow
12.7:1; red `#FF5555` 4.5:1 on the page and 3.8:1 on the code surface. Inactive Dracula tabs
(R-F33, foreground at 65% over the bar) are 7.0:1, Lc 55.

Two readings of the same table. By WCAG 2 every text role passes 4.5:1 except Dracula's markers,
which R-J1 exempts on purpose. By APCA the light theme's muted text is fine (Lc 68 to 76) while the
dark themes' muted text (Lc 41 to 44) falls below the Lc 60 it asks of content text, and that
muted text is also the smallest on screen (13 px, about 0.16° at 60 cm). That is the same place
Piepenbrock 2014 says dark themes lose most.

## Syntax colour

- **Hannebauer, Hesenius and Gruhn 2018**: 390 undergraduates, small Java tasks, with and without
  highlighting: "no evidence that syntax highlighting improves novices' ability to comprehend
  source code" ([Empirical Software Engineering 23](https://doi.org/10.1007/s10664-017-9579-0)).
- **Sarkar 2015**: 10 participants, eye tracking: highlighting "significantly improves task
  completion time", an effect that "becomes weaker with an increase in programming experience"
  ([PPIG 2015](https://www.ppig.org/papers/2015-ppig-26th-sarkar1/)). Very small (weak).
- No study was found on colouring Markdown markers. What colour does do reliably is separate:
  colour variability adds to measured clutter, so a few roles beat many
  ([Rosenholtz, Li and Nakano 2007](https://doi.org/10.1167/7.2.17); analogue).
- Colour must not be the only carrier of meaning
  ([WCAG 2.2 SC 1.4.1](https://www.w3.org/WAI/WCAG22/Understanding/use-of-color.html)). In ez-md
  every coloured element also differs in shape or position (markers are characters, headings are
  larger, links are bracketed or underlined), so this holds.

## Following the system theme

- No study measures the effect of an app following the system's light or dark setting. The case
  is indirect: the better polarity is personal (While and Sarvghad 2024), people have already
  stated theirs at the system level, and the system setting is the convention on Windows
  ([Microsoft: Color in Windows](https://learn.microsoft.com/en-us/windows/apps/design/style/color)).
  Label: preference and convention, not performance.
- A large brightness jump between neighbouring windows makes the eye readapt; matching the
  desktop's polarity avoids it (long-standing lighting practice; unverified in this pass, weak).

## Audit of ez-md today

| Item | Now | Verdict | Why |
|---|---|---|---|
| Light, Dark and Dracula built in; themes as files (R-G7) | Yes | **Keep** | Personal variation is the best-supported finding |
| First start follows the system (R-K3) | Light or Dark once, then saved | **Keep; consider a lasting "System" choice** | Convention and stated preference; people who switch their system by time of day get no follow today (untested idea, fits the standing rule in R-K1h) |
| Ink on page | 13:1 to 15.5:1 | **Keep** | Above AAA; no evidence that high contrast harms |
| Light theme muted text (R-J1) | 4.9:1 to 5.5:1, Lc 68 to 76 | **Keep** | Passes both measures |
| Dark and Dracula muted text at 13 px (R-J1) | 4.9:1 to 5.7:1, Lc 41 to 44 | **Challenge** | Passes WCAG 2; small light-on-dark text is where the polarity cost is largest, and APCA puts it under its floor for content text |
| Dracula markers (R-J1 exemption) | `#6272A4`, 3.0:1, Lc 25 | **Challenge in Live and Source** | In Source the markers are part of what is read and edited; 3.0:1 fails 4.5:1 and sits under APCA's "absolute minimum for any text" |
| H6 and block quotes in muted ink | Muted | **Watch** | Body-size quotes are fine by Legge 1987; H6 at 0.9B is small and muted together |
| Dracula syntax colours | Canonical palette, 6.0:1 or better | **Keep, labelled taste** | Contrast is sound; no evidence that the hues aid comprehension |
| Close hover red in Dracula | `#FF5555`, 4.5:1 on page | **Keep** | A glyph, 3:1 applies |
| Page tones off pure white and pure black | `#FAFAF7`, `#1C1E22`, `#282A36` | **Keep, labelled taste** | No controlled evidence either way |
| Theme tests | Assert muted at 4.5:1 or more | **Keep; extend** | Add the pairs above so a new built-in theme (R-L2) cannot regress |

## Where the evidence contradicts a current choice

1. **R-J1 holds muted text to WCAG 4.5:1 in every theme and stops there.** The polarity research
   and APCA both say the same number is not enough for 13 px light text on dark: Dark and Dracula
   bar, popup and shortcut labels are the least legible text in the app.
2. **R-J1 keeps Dracula's markers at canonical Comment, 3.03:1.** That is below WCAG AA for text
   that Source mode exists to show.
3. **Any wording that sells Dark or Dracula as easier on the eyes** would contradict the evidence.
   The README and agent guide should offer them as preference.

Not a contradiction: defaulting to the system's choice, the off-white and off-black page tones,
and the Dracula hues are all preference or taste with no evidence against them.

## Recommendations

1. Lift muted text in Dark and Dracula toward Lc 60 (about 8:1 by WCAG 2 on these
   backgrounds), or raise the bar and popup text size in dark themes; put the choice to a ruling.
   For scale: `#A9B2D8` on the Dracula page computes to 6.8:1 and Lc 57, so full Lc 60 means
   muted text only a little dimmer than ink. A middle course is about 7:1 plus one more pixel of
   size.
2. Give Dracula a marker colour that reaches 4.5:1 in Source and Live (`#8791C0` computes to
   4.6:1 on the page and stays in the Comment hue), keeping canonical Comment for non-text marks
   (rules, box strokes) where 3:1 applies.
3. Hold new built-in themes (R-L2) to: ink 7:1 or more, every text role 4.5:1 or more, light
   text on dark under 16 px Lc 60 or more, non-text marks 3:1 or more.
4. Add a `"system"` theme value that follows the operating system while it runs, as a setting;
   keep R-K3's first-start behaviour as the default.
5. In the agent interview, ask about preference and room lighting, and never promise less eye
   strain from a theme. If someone reports strain, the evidenced levers are larger text, more
   contrast and breaks.
6. Keep syntax colour roles few; add none without a reason beyond looks.
