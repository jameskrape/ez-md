# Evidence for the features

What published research says about ez-md's features and the ones proposed under R-L2: one small
fast app, tabs, find, copy as Markdown, recovery and atomic save, live reload of settings,
configuration by talking to an agent, side by side theme comparison, profiles, and which new
built-in themes would help. Gathered 2026-12-05.

**How sources were checked.** Every DOI was looked up in the Crossref API and its title, authors
and year matched. Figures are quoted from the abstract (PubMed, Crossref or OpenAlex) or from the
paper's own text where it was open; anything from a search summary or a secondary source says so.
Web links returned HTTP 200 on the day unless noted. Almost nothing here studies a Markdown
editor, so most ratings are "analogue": a study of something near. "Weak" marks small,
unpublished or vendor evidence. Where nothing was found, the feature is labelled an untested idea
or taste, as R-L1 requires.

## Most impactful for ez-md

1. **Comparing options side by side changes what people notice, and leaves them happier with the
   pick.** People shown one design rate it higher and criticise it less than the same design
   shown among three ([Tohidi et al., CHI 2006](https://doi.org/10.1145/1124772.1124960)); options
   seen one at a time leave choosers less satisfied and less committed than options seen together
   ([Mogilner, Shiv and Iyengar 2013](https://doi.org/10.1086/668534)). Supports: **theme
   comparison**.
2. **Crash-safe saving is hard enough that well-known software gets it wrong.** Eleven widely
   used applications had 60 crash vulnerabilities between them, and seven could lose data
   ([Pillai et al., OSDI 2014](https://www.usenix.org/conference/osdi14/technical-sessions/presentation/pillai)).
   Supports: **atomic save and recovery copies**.
3. **Most people customise when it is cheap, and few change how things look.** 92% of 101 word
   processor users customised something in 28 days, but fewer than 15% changed the visual
   appearance ([Page et al., CHI 1996](https://chi1996.acm.org/proceedings/papers/Page/srp_txt.html)).
   Lack of time is the usual barrier
   ([Mackay, CHI 1991](https://doi.org/10.1145/108844.108867)). Supports: **good defaults, a few
   built-in themes, and an agent that does the editing**.
4. **A night theme cannot honestly promise better sleep.** 167 adults randomised to a phone with
   Night Shift, without it, or no phone showed "no significant differences in sleep outcomes"
   ([Duraccio et al. 2021](https://doi.org/10.1016/j.sleh.2021.03.005)). Build it as a dim, warm
   comfort theme and say only that.
5. **A high contrast theme has the clearest user need of the three proposed.** 51.4% of 248
   low-vision respondents use a high contrast mode
   ([WebAIM 2018](https://webaim.org/projects/lowvisionsurvey2)).

## One small, fast app and startup time

**Strength: analogue (good).** No study of editor start time was found. The general limits are
old and stable: about 0.1 second feels instant, about 1 second keeps a train of thought unbroken,
about 10 seconds is the limit of attention on one task
([Nielsen, "Response Times: The 3 Important Limits"](https://www.nngroup.com/articles/response-times-3-important-limits/),
summarising Miller 1968 and Card et al. 1991).

ez-md's target of a painted document within 200 ms of a cold start sits between the first two
limits: not instant, but well inside "no break in thought". The evidence supports the target; it
does not show that 200 ms is better than 500 ms. Binary size has no user evidence that I could
find; small size is taste, and a proxy for start time.

## Tabs

**Strength: analogue (browsers).**

- 21 Firefox users logged for 13 to 21 days each "had a strong preference for the use of tabs
  rather than multiple windows", and most "switched tabs more often than they used the back
  button", which makes switching tabs the second most used way to move after clicking a link.
  10 used tabs to compare two pages and 13 to flip back and forth between pages
  ([Dubroy and Balakrishnan, CHI 2010](https://doi.org/10.1145/1753326.1753426);
  [PDF](https://www.dgp.toronto.edu/public_user/ravin/papers/chi2010_tabbedbrowsing.pdf)).
  Skewed to heavy users, as the authors say.
- Tabs also pile up. Interviews with ten information workers and a survey of 103 found competing
  pressures to keep tabs open and to close them, including limited attention
  ([Chang et al., CHI 2021](https://doi.org/10.1145/3411764.3445585)).

For ez-md: tabs in one window are supported; comparing and flipping between documents is the use
the data shows. Reopening the last session (the default) is consistent with tabs as "things to
come back to". Nothing here argues for tab groups, pinning or a tab search in an app this size.

## Find

**Strength: weak for the popular claim, good for the need.**

- The claim that 90% of people do not know Ctrl+F comes from an interview with a Google search
  researcher in 2011 and was never published as a study; Mozilla's own test data from that year
  reportedly showed about 81% of its test users not using it during the study (both from search
  summaries; [Mozilla's post](https://blog.mozilla.org/metrics/2011/08/25/do-90-of-people-not-use-ctrlf/)
  refused my link check). Weak.
- Among 1,539 screen reader users, Find is the second most common way to locate something on a
  long page (13.6%), after headings (71.6%)
  ([WebAIM 2024](https://webaim.org/projects/screenreadersurvey10/)).

For ez-md: find is expected and already present. The weak claim, if even half true, argues that
find must be reachable without knowing the shortcut; it is, from the bar.

## Copy as Markdown

**Strength: none found. An untested idea that follows the author's workflow.**

No study measures copying a document's source. The nearest fact is popularity: the 2024 Stack
Overflow survey summary says "Rust and Markdown remain most admired"
([Stack Overflow blog](https://stackoverflow.blog/2025/01/01/developers-want-more-more-more-the-2024-results-from-stack-overflow-s-annual-developer-survey/);
no figure was retrievable). That shows people like the format, not that a copy control saves
time. Keep it because it is a stated requirement (R-K4), and do not describe it as evidence-based.

## Auto-recovery and atomic save

**Strength: good for atomic save (systems research), analogue for recovery.**

- Eleven widely used applications (databases, key-value stores, version control, virtualisation)
  were tested for what a crash mid-write leaves behind: "60 vulnerabilities in total, with 5
  resulting in silent failures, 12 in loss of durability, 25 leading to inaccessible
  applications, and 17 returning errors while accessing certain data". Seven applications could
  lose data. Correctness depended on file system behaviour that differs between file systems
  ([Pillai et al., OSDI 2014](https://www.usenix.org/conference/osdi14/technical-sessions/presentation/pillai);
  figures from the paper's text).
- Users care about the backup interval enough to change it: 37% of 101 word processor users
  changed "Minutes Between Backups" within 28 days, the most changed general preference in that
  study ([Page et al., CHI 1996](https://chi1996.acm.org/proceedings/papers/Page/srp_txt.html)).

For ez-md: writing to a temporary file and renaming it over the original is the pattern the
OSDI paper examines, and its lesson is that the details (flushing the file, and the folder)
matter. A test that interrupts a save is worth more than a claim. The recovery interval is
already a setting (`timing.recovery_delay`), which the 37% supports.

## Live reload of settings

**Strength: weak (no direct study). The safety net around it has good support.**

I found no study of live reloading of settings. The supported part is what happens when a
setting is wrong. Misconfigurations often show up as "crashes, hangs, silent failures" that leave
users "clueless"; a tool run over one commercial and six open-source servers found 743 such
weak spots, and the authors argue it is the developer's job to react well
([Xu et al., SOSP 2013](https://doi.org/10.1145/2517349.2522727);
[PDF](https://www.eecg.utoronto.ca/~yuan/papers/sosp13-misconfig.pdf)).

ez-md already does what that paper asks: a bad value falls back to its default alone and is
listed in a notices file. Live reload makes that loop fast: change, see, fix. That last sentence
is reasoning, not evidence.

## How many settings

**Strength: analogue (server software and a word processor).**

- Across thousands of customers of a storage system and hundreds of users of two open-source
  systems, most settings go unused; the authors' guidelines would "remove 51.9% of its
  parameters and simplify 19.7% of the remaining ones with little impact on existing users"
  ([Xu et al., ESEC/FSE 2015](https://doi.org/10.1145/2786805.2786852)). A summary of the paper
  adds that up to 54.1% of parameters are rarely set by any user (from search, not the abstract).
- 51 Unix users over four months: "since time spent customizing is time spent not working, many
  people do not take advantage of the customization features at all"
  ([Mackay, CHI 1991](https://doi.org/10.1145/108844.108867)).
- 101 WordPerfect users over 28 days: 92% customised something; 86% changed a general
  preference, 77% the interface, 63% used macros, fewer than 15% changed visual appearance; the
  heaviest users customised most
  ([Page et al., CHI 1996](https://chi1996.acm.org/proceedings/papers/Page/srp_txt.html)).

For ez-md: about 75 keys is a lot by this evidence, and the split it already has is the right
answer to it: a handful in the popup, the rest on "More settings" and in the file. New
accessibility settings should enter the popup only if they are ones many people will touch
(text spacing, sans or serif); the rest belong in the long list. The under-15% figure is a
caution against expecting most users to build themes, and a reason for a few good built-in ones.

## Configuration by talking to an agent

**Strength: analogue (thin). Promising, not proven.**

- **The nearest study.** A calendar app whose interface could be changed by typed requests to a
  language model: 18 participants completed the changes and rated it a usability score of 68,
  "acceptable"; they wanted more guidance and examples for phrasing requests
  ([Calò, Sillano and De Russis, *IJHCS* 2026](https://doi.org/10.1016/j.ijhcs.2025.103695);
  figures from a search summary, paper not read). Small.
- **People without training prompt badly.** Non-experts explored prompts "opportunistically, not
  systematically" and over-generalised from single tries
  ([Zamfirescu-Pereira et al., CHI 2023](https://doi.org/10.1145/3544548.3581388)).
- **Models can check configuration, with gaps.** A framework using language models as
  configuration validators across ten open-source systems "confirms the potential" and reports
  "ineffectiveness in detecting certain types of misconfigurations"
  ([Lian et al. 2023, arXiv preprint](https://arxiv.org/abs/2310.09690)). Preprint.
- **The old human version of this.** In two organisations a few people "acted as translators",
  writing customisation files for colleagues who would never have made their own; the author
  asks designers to "provide well-tested examples of customization files" and support sharing
  ([Mackay, CSCW 1990](https://doi.org/10.1145/99332.99356)).

For ez-md: the agent plays Mackay's translator, and removes the time barrier her 1991 study
found. The three cautions map onto things ez-md already has and should keep: a written prompt and
guide so nobody composes a prompt cold (Zamfirescu-Pereira), the app's own schema and notices as
the judge of validity instead of the model's word (Lian), and sample theme files (Mackay). One
addition the calendar study suggests: the guide's interview should offer examples of what can be
asked for, including the accessibility settings, since people do not know what to ask.

## Theme comparison side by side

**Strength: analogue (good; decision research and one design study).**

- **Joint against separate evaluation.** Attributes that are hard to judge alone get weight only
  when options are seen together. In the classic case, a used dictionary with 10,000 entries and
  a perfect cover was valued above one with 20,000 entries and a torn cover when each was seen
  alone, and below it when seen together
  ([Hsee 1996, *OBHDP*](https://doi.org/10.1006/obhd.1996.0077); the reported prices, 24 and 20
  dollars apart against 19 and 27 together, are from a secondary review). The general theory is
  in [Hsee and Zhang 2010](https://doi.org/10.1177/1745691610374586).
- **Seeing alternatives makes judgement more honest.** Shown one interface, users "give
  significantly higher ratings and were more reluctant to criticize than when presented with the
  same design in a group of three"
  ([Tohidi, Buxton, Baecker and Sellen, CHI 2006](https://doi.org/10.1145/1124772.1124960)).
- **Simultaneous beats sequential for satisfaction.** Across laboratory and field experiments,
  presenting options one at a time lowered "satisfaction with and commitment to" the chosen
  option, because sequential choosers keep hoping for a better one
  ([Mogilner, Shiv and Iyengar 2013, *J Consumer Research*](https://doi.org/10.1086/668534)).
- **How many options.** People bought more often from 6 options than from 24 or 30
  ([Iyengar and Lepper 2000](https://doi.org/10.1037/0022-3514.79.6.995)), but a meta-analysis
  of 50 experiments (N = 5,036) found "a mean effect size of virtually zero"
  ([Scheibehenne, Greifeneder and Todd 2010](https://doi.org/10.1086/651235); quote from the
  abstract via search). So there is no evidence-based cap on the number of themes.

For ez-md: contrast, warmth and syntax colour are exactly the hard-to-judge-alone attributes
Hsee describes. Showing the user's own document in two themes at once is supported; cycling
through themes one at a time is the weaker design. The same reasoning says the comparison should
also show accessibility facts that cannot be judged by eye, such as the colour vision check in
[inclusive-reading.md](inclusive-reading.md). None of these studies used themes or editors.

## Profiles for different kinds of work

**Strength: weak (no direct study). An untested idea with a plausible basis.**

- The best font differs from person to person: reading speed varied 35% between a reader's
  fastest and slowest font ([Wallace et al. 2022](https://doi.org/10.1145/3502222)). That
  supports per-person settings, not per-task ones.
- Information workers switch among many tasks and find returning to them hard
  ([Czerwinski, Horvitz and Wilhite, CHI 2004](https://doi.org/10.1145/985692.985715)). That
  shows task switching is real, not that a settings profile eases it.

Keep profiles as a requested feature (R-G1). Their best evidenced use is accessibility: a
ready-made wide-spacing profile lets a reader try a bundle of changes at once and drop it at
once, which a list of separate settings does not.

## Which new built-in themes

R-L2 asks for "a couple of other default themes". Three candidates, with what the evidence says
about each. Light against dark in general is in [themes-and-contrast.md](themes-and-contrast.md).

### High contrast

**Strength: good (user need), from a self-selected survey.** 51.4% of 248 low-vision respondents
use a high contrast mode; 71.2% of those use light text on dark, 25.6% dark on light
([WebAIM 2018](https://webaim.org/projects/lowvisionsurvey2)). The enhanced contrast level is
7:1 ([WCAG SC 1.4.6](https://www.w3.org/WAI/WCAG22/Understanding/contrast-enhanced.html)).
For readers with typical vision, dark on light gave better acuity and proofreading in younger
and older adults alike
([Piepenbrock et al. 2013](https://doi.org/10.1080/00140139.2013.790485)), so this is a theme
for those who need it, not a new default. Build the dark one first; a light twin is the second
most wanted.

### Sepia or paper

**Strength: moderate, one large online study.** Warm backgrounds (peach, orange, yellow) gave
faster reading than cool ones for 341 people with and without dyslexia
([Rello and Bigham 2017](https://doi.org/10.1145/3132525.3132546)). Coloured overlays as a
treatment are not supported ([Griffiths et al. 2016](https://doi.org/10.1111/opo.12316)). Honest
wording: "a warm page some readers find easier", nothing about dyslexia or eye strain. The Paper
sample already exists; promoting a corrected version costs little.

### Low-blue night theme

**Strength: against the usual claim.** Reading a light-emitting screen before bed, compared with
a printed book, made 12 adults take longer to fall asleep, with "reduced melatonin secretion"
and a later body clock ([Chang et al. 2015, *PNAS*](https://doi.org/10.1073/pnas.1418490112);
sample size from the university's summary via search). But the fix sold for it does not work in
the one randomised trial: 167 adults using a phone with Night Shift, without it, or not at all
for an hour before bed showed "no significant differences in sleep outcomes"
([Duraccio et al. 2021, *Sleep Health*](https://doi.org/10.1016/j.sleh.2021.03.005)). For eye
strain, a Cochrane review of 17 trials found blue-filtering lenses "may not attenuate symptoms of
eye strain with computer use" and effects on sleep "indeterminate"
([Singh et al. 2023](https://doi.org/10.1002/14651858.CD013244.pub2); lenses, so an analogue).
A warm, dim theme is a comfort choice. It must not be named or described as helping sleep or
eyes. Lowest priority of the three.

### Starting palettes, checked

Starting points only, for the build to refine through the usual design review. Each was run
through the same check as the audit in [inclusive-reading.md](inclusive-reading.md): WCAG
contrast of every text role on its surface, and CIEDE2000 distance between roles, under normal
vision and simulated protanopia, deuteranopia and tritanopia (Machado 2009, severity 1.0).
Simulated, not user-tested, and never seen on a screen.

| Role | High contrast | Sepia | Night |
|---|---|---|---|
| `dark` | true | false | true |
| `page` | `#000000` | `#F4ECD8` | `#1B1714` |
| `bar` | `#1C1C1C` | `#E9DFC6` | `#141110` |
| `ink` | `#FFFFFF` | `#2A2118` | `#E6D5B8` |
| `muted`, `tab_inactive` | `#C4C4C4` | `#62564A` | `#A39480` |
| `accent` | `#FFD60A` | `#1D4F91` | `#E3A857` |
| `code_bg` | `#1C1C1C` | `#ECE2C9` | `#241F1B` |
| `selection` | `#1F4FA3` | `#BFD0E8` | `#4A3A22` |
| `danger` | `#FF9B8F` | `#A3241B` | `#F0907A` |
| `syntax.link` | `#8CC8FF` | `#1D4F91` | `#E3A857` |
| `syntax.marker` | `#A8A8A8` | `#6E6255` | `#A39480` |
| Other syntax roles | ink | ink | ink |

| Result | High contrast | Sepia | Night |
|---|---|---|---|
| Body text on page | 21.0 | 13.4 | 12.4 |
| Lowest text role on page or bar, normal vision | 8.4 (danger on bar) | 5.0 (marker) | 6.0 (muted) |
| Lowest text role, any simulated type | 7.3 (danger on bar, protan) | 4.9 (danger on bar, deutan) | 5.9 (muted, protan) |
| Selection against page, lowest distance | 32 | 21 | 15 |
| Link against body text, lowest distance | 21 | 34 | 16 |
| Known weak spot | Link on selection is 4.4 (3.9 tritan): darken the selection | Muted and marker are twins by intent | Danger and accent fall to 6 to 7 under deutan and tritan: an all-warm palette has no room for a separate error hue, so errors must carry a mark |

High contrast holds 7:1 for every text role under every simulated type. Sepia uses a blue accent
on purpose: the Paper sample's maroon link falls to a distance of 11 from body text under
protanopia, and blue does not.

## Recommendations

1. **Themes to add, in order:** High contrast (dark), then Sepia, then Night only if a third is
   wanted. Each passes R-J1 and the colour vision check before it ships, and none is described
   with a health claim.
2. **Put the facts in the comparison.** When two themes are compared, show body contrast and any
   failing colour vision pairs beside them. Supported by the evaluability work; cheap once the
   check exists.
3. **Keep the popup short.** Add text spacing and the sans choice where people will find them;
   put every other new key on "More settings". Supported by Xu 2015 and Page 1996.
4. **Teach the agent guide the accessibility settings and themes**, with example requests
   ("make the text easier to read for dyslexia", "I am red-green colour blind, check my theme").
   Supported, thinly, by the calendar study and by Mackay's translators.
5. **Test the save path under interruption.** One test that kills a save part way and checks the
   original is intact. Supported by Pillai 2014.
6. **Do not claim evidence for** copy as Markdown, live reload, profiles for kinds of work, or
   binary size. They are design choices and taste, and the brief says so.

## What I could not verify

- The Hsee prices, the Scheibehenne quote, the calendar study's figures, the 54.1% in Xu 2015
  and the eReader sample size come from search summaries or secondary sources, as marked.
- The Mozilla Ctrl+F post refused an automated link check; Mackay's 1991 paper is cited by DOI
  because the author's PDF copy was down.
- No study of Markdown editors, of editor start time, or of settings profiles was found.
