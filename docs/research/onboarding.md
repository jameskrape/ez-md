# Onboarding: first-run setup for a configurable reader and editor

Research notes for R-N1 (first-run onboarding with two paths) and R-N1b (the
in-app path as a scrolling page of side-by-side live examples). Gathered
2026-12-05. Links were confirmed by search results or by fetching the page.
"Weak" marks vendor, practitioner, descriptive or single-source evidence.
"Analogue" marks evidence from a different kind of product (mobile apps,
web forms, consumer choice) carried over by judgment.

## Most impactful for ez-md

1. **Most people never change defaults, so the defaults matter more than the
   setup** ([Johnson and Goldstein 2003](https://doi.org/10.1126/science.1091721);
   Spool 2011, weak). Skip must leave a good first screen, and the setup's
   pre-selected options are the defaults.
2. **Tutorials do not help, and users skip them** (NN/g, 70 users: 91% task
   success after a tutorial vs 94% after skipping it,
   [NN/g, mobile tutorials](https://www.nngroup.com/articles/mobile-tutorials/)). The
   setup sets choices; it must not teach. One click to leave, at every point.
3. **Seeing the result at once keeps the feeling of control** (feedback
   under 0.1 s reads as direct manipulation,
   [Nielsen 1993, 2014](https://www.nngroup.com/articles/response-times-3-important-limits/)).
   Show each option on the person's own first screen and apply a pick
   immediately, as R-N1b asks.
4. **Keep it short; the loss is steepest after the first two asks** (web
   forms, weak, analogue). Ask about five rows, each with a default already
   chosen, and let the person stop anywhere.

## Should there be onboarding at all?

- **NN/g advises avoiding app onboarding where possible,** and says
  "visual-design customization, such as selecting a color scheme, doesn't
  belong in onboarding"; content customization is more often appropriate,
  and when asking, "keep it brief"; tutorials should be "brief, optional"
  with "a highly visible Skip option" (Kendrick 2020,
  [NN/g](https://www.nngroup.com/articles/mobile-app-onboarding/)). Mobile
  apps; analogue for a desktop editor.
  - **Conflict, settled by precedence (R-L1):** the requirement is
    onboarding with an in-app path over the look of the app (R-N1, R-N1b).
    The requirement comes first. What the evidence still shapes is how:
    optional, one click to skip, applied live, never blocking a file the
    person opened, and reachable again later.
- **Skipping a tutorial cost nothing.** In NN/g's study of four mobile apps
  with deck-of-cards tutorials (70 users), the group that read the
  tutorials had 91% average task success, the group that skipped them 94%,
  and the skippers rated ease of use higher (
  [NN/g](https://www.nngroup.com/articles/mobile-tutorials/)). Analogue:
  this is about teaching, not choosing settings.
- **People start using software before reading anything** (the paradox of
  the active user: Carroll and Rosson 1987, in *Interfacing Thought*, MIT
  Press; summary at [NN/g](https://www.nngroup.com/articles/paradox-of-the-active-user/)).
  Original chapter not read. Implication: a person who opened a file wants
  the file; the setup must not stand between them and it.
- **Help works better when it arrives at the moment it is needed**
  ("pull revelations",
  [NN/g, onboarding tutorials](https://www.nngroup.com/articles/onboarding-tutorials/);
  progressive disclosure, [NN/g](https://www.nngroup.com/articles/progressive-disclosure/)).
  Implication: the setup covers a few choices; the rest stays in All
  settings, and the setup can be reopened from the popup.

## Defaults

- **Defaults stick.** Organ donor consent differs greatly between
  countries with opt-in and opt-out defaults (Johnson and Goldstein 2003,
  *Science* 302:1338, [doi](https://doi.org/10.1126/science.1091721); figures
  read from secondary summaries, full text not fetched). Policy, not
  software; analogue for the strength of a default.
- **Most users keep software defaults.** Jared Spool reported that of the
  Word users who sent in their settings files, fewer than 5% had changed any
  setting, and interviewees assumed the defaults were chosen for a reason
  ([UIE, 2011](https://archive.uie.com/brainsparks/2011/09/14/do-users-change-their-settings/);
  the 5% sentence is quoted by secondary sources, not seen on the fetched
  page). Weak: one informal sample, not a controlled study.
  Implication: a skip must leave a good, readable first screen (R-K3 system
  theme), and every row should open with its default selected and marked.

## How many choices and how many questions

- **Choice overload is real only sometimes.** A meta-analysis of 63
  conditions from 50 experiments (N = 5,036) found a mean effect near zero,
  with large variation between studies and no sufficient condition for
  overload (Scheibehenne, Greifeneder and Todd 2010, *J Consumer Research*
  37(3):409-425, [doi](https://doi.org/10.1086/651235)). The classic jam
  study found 30% of people bought from 6 options vs 3% from 24 (Iyengar
  and Lepper 2000, *JPSP* 79(6):995,
  [doi](https://doi.org/10.1037/0022-3514.79.6.995)). Implication: no
  evidence for an exact limit; two to four options per row, each shown
  rather than described, is the safe side.
- **Each extra ask loses people, steepest at the start** (weak, vendor
  data, forms that collect personal data, analogue). Over 404 landing pages,
  1 field converted 18.2%, 2 fields 13.0%, 4 fields 9.9%, 9 or more 4.2%
  ([Neil Patel](https://neilpatel.com/marketing-stats/conversion-rate-by-form-fields/));
  popup forms over 329 million views: 4.41%, 2.90%, 1.83% for 1, 2, 3
  fields ([Sleeknote](https://sleeknote.com/blog/input-fields)); counter
  example where cutting fields lowered conversion by 14%
  ([CXL](https://cxl.com/blog/reduce-form-fields/)). Choosing a look you can
  see is cheaper than typing data, so these numbers overstate the cost.
- **Real onboarding flows are long.** Mobbin counted 1,460 mobile flows
  from 986 apps: about 25 screens on average (3 to 187), and 23.4% of apps
  ask personalization questions
  ([Mobbin 2026](https://mobbin.com/blog/the-long-onboarding-a-study-of-1-460-flows)).
  Weak: descriptive, no completion data; it shows what is common, not what
  works. A short survey with a skip and a progress indicator (Fitplan) is
  NN/g's positive example.

## Live preview while choosing

- **Response under 0.1 s feels like acting on the thing itself; under 1 s
  keeps the train of thought** (Nielsen 1993, unchanged in 2014,
  [NN/g](https://www.nngroup.com/articles/response-times-3-important-limits/)).
  Implication: previews must not stall the frame (R-N1b's frame-time
  condition), and a pick applies the same frame.
- **Editors preview themes in place.** VS Code previews a color theme as you
  move through the picker
  ([VS Code docs](https://code.visualstudio.com/docs/configure/themes)).
  Analogue, no outcome data. ez-md's own R-T1 compare columns already show
  one document in several palettes side by side.
- No study was found comparing side-by-side previews with a single live
  preview for settings choices. The side-by-side row is a stated requirement
  (R-N1b); its benefit is untested.

## Setup through an AI agent

- **Analogues exist, outcomes are unmeasured.** Claude Code's `/init` reads
  a project and writes a starter CLAUDE.md
  ([Anthropic](https://claude.com/blog/using-claude-md-files)); reports say a
  newer version asks the person questions instead of only scanning
  ([Medium](https://medium.com/@AdithyaGiridharan/claude-codes-init-command-is-getting-a-brain-transplant-e0c389ec0c6b);
  weak, unofficial). No study was found on completion or satisfaction for
  agent-led configuration. The agent path is an untested idea and a stated
  requirement (R12, R-N1); the copied prompt and the guide's interview are its
  design.
- Implication: the agent path must say in one line what happens next (paste
  the prompt into your agent; it asks a few questions; the app changes as
  it writes), because the person leaves the app to do it.

## Not found

- Skip rates for desktop app setup screens (only mobile tutorial studies).
- Any measure of how many settings rows a person completes before leaving
  a setup page.
- Evidence on marking an option "Not recommended" (R-N1b's wording for
  Skip setup): taste and a stated requirement, not evidence. The default-effect
  evidence suggests the label will nudge people toward setup.
