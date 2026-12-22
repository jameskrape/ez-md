# Research behind ez-md

Briefs that ground ez-md's design and features in published work on reading, vision, editing and
interface design, written on 2026-12-05. They are why the project can say what a design choice is
for and where that reason comes from, and where a choice is taste and no more. Rule codes (R-...)
and review, round and drive test numbers in the briefs refer to the design record, which is not
published.

## The briefs

Design briefs (how people read, see, edit and find controls):

| Brief | Topic | Strongest finding |
|---|---|---|
| [reading-typography.md](reading-typography.md) | Line length, text size, line height, serif or sans, headings, paragraph spacing, wide windows | Readers rated 55 characters per line easiest and read 100 fastest with comprehension unchanged ([Dyson and Kipping 1998](https://journals.uc.edu/index.php/vl/article/view/5671)), so the 70 default is the fast end of comfortable; with 104 readers, comprehension was better at 18 points and above ([Rello, Pielot and Marcos 2016](https://doi.org/10.1145/2858036.2858204)), which challenged the 16 point default (it is now 18). |
| [themes-and-contrast.md](themes-and-contrast.md) | Dark and light for reading and long sessions, WCAG and APCA thresholds, muted text, syntax colour, eye strain myths, the system theme | The advantage of dark text on light "linearly increased with decreasing character size" ([Piepenbrock, Mayr and Buchner 2014](https://doi.org/10.1177/0018720813515509)) and comes from luminance, not polarity ([Buchner, Mayr and Brandt 2009](https://doi.org/10.1080/00140130802641635)); fatigue does not differ, so the dark themes' small muted labels are the weak spot and "easier on the eyes" is not a claim to make. |
| [editing-modes.md](editing-modes.md) | Rendered editing against markup, live preview, hidden markers, mode switching, formatting shortcuts, writers and developers | 40 researchers wrote more text with fewer formatting errors in a word processor than in markup ([Knauff and Nejasmic 2014](https://doi.org/10.1371/journal.pone.0115069); analogue), and most of 251 experienced Word users rarely used shortcuts ([Lane et al. 2005](https://doi.org/10.1207/s15327590ijhc1802_1)): Read as a word processor is backed, and its formatting must be reachable by pointer. |
| [minimal-chrome.md](minimal-chrome.md) | Chrome-less windows, progressive disclosure, hidden and visible controls, the corner, the popup, tabs in the bar, spatial memory | Hidden navigation was used in 27% of desktop cases against 48% when visible, with tasks at least 39% slower ([Pernice and Budiu 2016](https://www.nngroup.com/articles/hamburger-menus/); analogue), while icon-only controls recover by the second session ([Wiedenbeck 1999](https://doi.org/10.1080/014492999119129)): the corner needs introducing once. |
| [apple-design.md](apple-design.md) | Apple's design intent (principles, deference, forgiveness) and the checkable rules it gives a Windows app: type, spacing, radii, depth, colour, motion, feedback, licensing | "Simplicity isn't minimalism" and "Recovering from the unexpected shouldn't cost people their time or work" ([Apple HIG, Design principles](https://developer.apple.com/design/human-interface-guidelines/design-principles)): the intent is purpose and forgiveness first, surface second. Mostly guideline, not experiment; whether polish improves usability is contested ([Tractinsky et al. 2000](https://doi.org/10.1016/S0953-5438(00)00031-X) against [Tuch et al. 2012](https://doi.org/10.1016/j.chb.2012.03.024)). |

Inclusive design and feature briefs:

| Brief | Topic | Strongest finding |
|---|---|---|
| [inclusive-reading.md](inclusive-reading.md) | Dyslexia fonts and spacing, colour vision deficiency with a computed audit of every palette, low vision and zoom, reduced motion, screen readers; settings, fonts and checks to add | Dyslexie read 7% faster than Arial only until Arial was given the same spacing ([Marinus et al. 2016](https://doi.org/10.1002/dys.1527)), and wider letters without wider word gaps slow reading ([Galliussi et al. 2020](https://doi.org/10.1007/s11881-020-00194-x)): ship spacing settings before any special font. Light and Dark keep every distinction under simulated colour vision deficiency; the Paper sample's selection does not. |
| [feature-evidence.md](feature-evidence.md) | Start time, tabs, find, copy as Markdown, recovery and atomic save, live reload, how many settings, configuration through an agent, side by side theme comparison, profiles, new built-in themes | One design shown alone is rated higher and criticised less than the same design among three ([Tohidi et al. 2006](https://doi.org/10.1145/1124772.1124960)), which backs comparing themes side by side; a night theme cannot claim better sleep, since 167 adults showed no difference with Night Shift ([Duraccio et al. 2021](https://doi.org/10.1016/j.sleh.2021.03.005)). |
| [onboarding.md](onboarding.md) | First-run setup, skipping, defaults, choice overload, live preview, agent-led setup (R-N1, R-N1b) | Users who skipped mobile tutorials succeeded at 94% against 91% for those who read them ([NN/g](https://www.nngroup.com/articles/mobile-tutorials/); analogue), while defaults are kept far more often than changed ([Johnson and Goldstein 2003](https://doi.org/10.1126/science.1091721)): keep setup optional, one click to skip, and make the defaults hold. |
| [feature-compare-whole-profiles-in-ez-md-compare-.md](feature-compare-whole-profiles-in-ez-md-compare-.md) | Comparing whole profiles (fonts, sizes, widths, spacing, theme) in `--compare`, a release `--render` to PNG for agents that read images, render routes and their cost (2026-12-07) | Reading speed "increased by 35% when comparing fastest and slowest fonts without affecting reading comprehension" ([Wallace et al. 2022](https://doi.org/10.1145/3502222)), and the fastest font differs per person, so fonts and sizes are worth comparing; the same paper's "preference does not predict speed" was read only in a search snippet (unverified), so a pick is never sold as faster. Vision models were "only 58.07% accurate on average" on simple visual judgements ([Rahmanzadehgervi et al. 2024](https://arxiv.org/abs/2407.06581); dated, numbers moved between revisions): a render lets an agent check and show, the person picks, and contrast stays computed. |

## How the research was done

- **Each brief was written by one agent with web search**, working to the owner's request to
  "back a lot of the key design elements ... in research" and to make sure features "will help my
  workflow and others' workflows too".
- **Sources are linked, by DOI where one was confirmed.** For the first four briefs (reading
  typography, themes and contrast, editing modes, minimal chrome), 52 DOIs were
  resolved through the Crossref API and each matched on title, authors and year. Quotes and
  figures come from abstracts read through Crossref, OpenAlex, PubMed or the publisher or
  university record, or from a direct fetch of the page (W3C, Nielsen Norman Group, product
  documentation). Each brief says how its own links were checked.
- **Full texts were mostly not read.** Where a detail is recalled from a paper whose abstract
  could not be retrieved, it is marked "unverified" in place and should be checked before anyone
  quotes it.
- **Weak evidence is flagged in place**: small samples, old studies, practitioner studies,
  guidelines with no study behind them and contested findings are marked "weak". Findings from a
  neighbouring setting (web navigation, word processors, code editors, charts) are marked
  "analogue".
- **Numbers about ez-md are computed, not estimated.** Contrast ratios and APCA values come from
  a script that reproduced the published APCA reference values; visual angles state their
  assumptions.
- **Each brief ends with an audit** of ez-md as it stood that day (keep, challenge, watch), a
  list of the places where evidence contradicts a current choice, and recommendations.
- **No study tests a Markdown viewer and editor directly.** No controlled comparison of Markdown
  source, live preview and hidden-marker editing was found. Most findings transfer from nearby
  settings, and the briefs say so.
