# Apple design: the intent, and the rules it gives ez-md

What Apple's first-party design is for, and the checkable rules that follow for a small native
Markdown editor on Windows. Gathered 2026-12-05 for ruling R-O1, to find the intention behind
Apple's design.

How links were checked: HIG pages read through their `.md` exports, WWDC transcripts and Microsoft
Learn pages fetched directly, DOIs resolved through Crossref. Most of this is guideline, not
experiment, and is labelled so. Builds on [minimal-chrome.md](minimal-chrome.md),
[themes-and-contrast.md](themes-and-contrast.md) and [inclusive-reading.md](inclusive-reading.md)
without repeating them.

## Most impactful for ez-md

1. **Simple is not minimal.** "If you bury all your functionality inside a single place, that might make your interface look more minimal, but it doesn't make it simple" ([Apple, WWDC26 "Principles of great design"](https://developer.apple.com/videos/play/wwdc2026/250/)): the corner stays the one bold element, never the only route.
2. **Controls are a separate layer that defers to content.** "Instead of relying on decoration, hierarchy should be expressed through layout and grouping" ([Apple, WWDC25 356](https://developer.apple.com/videos/play/wwdc2025/356/)): chrome gets its own sans system face and one elevation, the page stays flat.
3. **Forgiveness is the intent behind the polish.** "Recovering from the unexpected shouldn't cost people their time or work" ([HIG, Design principles](https://developer.apple.com/design/human-interface-guidelines/design-principles)): undo, recovery and honest feedback outrank any visual rule.

## The intent: Apple's own principles

- **The current list** (HIG, "Reintroduced design principles", June 8, 2026): Purpose, Agency,
  Responsibility, Familiarity, Flexibility, Simplicity, Craft, Delight. Key lines: "Simplicity
  isn't minimalism"; "A well-designed experience removes the unnecessary, with every element
  earning its place"; "Once you establish a behavior or appearance for an element, apply it
  throughout your design"; "Treat accessibility as a priority from the start"; "Don't mistake
  delight for decoration" ([HIG](https://developer.apple.com/design/human-interface-guidelines/design-principles)).
  The WWDC26 talk adds "things that look the same should behave the same"
  ([WWDC26 250](https://developer.apple.com/videos/play/wwdc2026/250/)).
- **Clarity, deference, depth** were the three themes of the iOS 7 HIG (2013). Apple's archive URL
  now redirects to the current "Designing for iOS", so no live primary copy could be opened; treat
  the old wording as unverified. The idea survives in Apple's words: Liquid Glass's "primary goal
  is to remain visually clear, deferring to the content underneath"
  ([WWDC25 219](https://developer.apple.com/videos/play/wwdc2025/219/)).
- **Hierarchy, harmony, consistency** is a third-party label
  ([Create with Swift](https://www.createwithswift.com/liquid-glass-redefining-design-through-hierarchy-harmony-and-consistency/));
  Apple's own words: "dynamic, harmonious, and consistent" and "Components should always support
  the same set of core interactions" ([WWDC25 356](https://developer.apple.com/videos/play/wwdc2025/356/)).
- **Lineage, not evidence**: Dieter Rams, "Less, but better" and "neutral and restrained, to leave
  room for the user's self-expression" ([Vitsoe](https://www.vitsoe.com/us/about/good-design));
  Jony Ive wrote the foreword to the Rams monograph
  ([Phaidon](https://www.phaidon.com/products/dieter-rams-as-little-design-as-possible)). Taste.

## Type

- macOS Body is 13 pt with a 10 pt minimum; "macOS doesn't support Dynamic Type"
  ([HIG Typography](https://developer.apple.com/design/human-interface-guidelines/typography),
  [Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility)).
  Windows sets minimums of "14px Semibold, 12px Regular" and recommends "one font throughout your
  app's UI", Segoe UI Variable ([Microsoft](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/typography)). Guidelines.
- So 13 px bar text is the Mac's own body size: the size is not the problem. The tell is the face:
  ez-md draws its chrome in the serif reading font (R-C8; serif "Copy" in `docs/images/find.webp`).
  Apple sets chrome in its system sans.

## Spacing and corners

- **No Apple grid is published.** The HIG gives no 8 pt grid; it asks for "about 12 points of
  padding around elements that include a bezel" and "about 24 points" without one
  ([Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility)).
  Windows publishes 8 epx between buttons (and between a control and its header), 12 epx between
  content areas, and 16 epx "between surface and edge text"
  ([Microsoft](https://learn.microsoft.com/en-us/windows/apps/design/basics/content-basics); that
  page's own image caption for the 16 says "12 pixel gutters", so the edge figure is ambiguous).
  A 4-unit step scale is the honest synthesis; taste.
- **Concentric radii.** "Concentric shapes calculate their radius by subtracting padding from the
  parent's"; watch for corners that feel "too pinched" or "flared"
  ([WWDC25 356](https://developer.apple.com/videos/play/wwdc2025/356/)). Windows: 8 px for
  windows, flyouts and dialogs, 4 px for in-page controls, 0 px for "a flyout UI element ...
  connected to a UI that invokes the flyout on one side"
  ([Microsoft](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/geometry)).
- **Continuous curves** are an API (`CALayerCornerCurve.continuous`, since iOS 13 and macOS 10.15,
  [Apple](https://developer.apple.com/documentation/quartzcore/calayercornercurve/continuous)); Apple
  publishes no formula. egui 0.38 draws every rounded rect from circular quadrants
  (`epaint` tessellator, `add_circle_quadrant`). People liked curved objects more than sharp-angled
  ones; the authors "hypothesized that sharp transitions in contour might convey a sense of threat"
  ([Bar and Neta 2006](https://doi.org/10.1111/j.1467-9280.2006.01759.x); analogue: everyday
  objects, not UI; contested: "the threat association hypothesis cannot fully explain the curvature
  effect", [Bertamini et al. 2016](https://pmc.ncbi.nlm.nih.gov/articles/PMC4975689)). Continuous arcs at
  8 px: taste.

## Materials and depth

- Glass is for the controls layer: "Don't use Liquid Glass in the content layer", "Use Liquid
  Glass effects sparingly" ([HIG Materials](https://developer.apple.com/design/human-interface-guidelines/materials)),
  "always avoid glass on glass" ([WWDC25 219](https://developer.apple.com/videos/play/wwdc2025/219/)).
- Contested: "Liquid Glass makes UI elements translucent and bubbly. The result is light, airy, and
  often invisible" (dash in the original replaced by a comma; [Budiu, NN/g 2025](https://www.nngroup.com/articles/liquid-glass/); weak:
  expert review, no participants). ez-md should take the layering, not the translucency.

## Colour

- "Avoid using the same color to mean different things"; "Avoid relying solely on color";
  "When every element is tinted, nothing stands out"
  ([HIG Color](https://developer.apple.com/design/human-interface-guidelines/color),
  [WWDC25 219](https://developer.apple.com/videos/play/wwdc2025/219/)). Dynamic colours are
  "semantically defined by its purpose, rather than its appearance". ez-md's palette roles
  already work this way.

## Motion

- "Add motion purposefully", "Make motion optional", "Aim for brevity and precision", "avoid
  adding motion to UI interactions that occur frequently", "Let people cancel motion"
  ([HIG Motion](https://developer.apple.com/design/human-interface-guidelines/motion)). Under Reduce
  Motion: replace "transitions in x-, y-, and z-axes with fades"
  ([Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility)).
- Springs: "use a spring with bounce 0" when unsure
  ([WWDC23 10158](https://developer.apple.com/videos/play/wwdc2023/10158/)); SwiftUI's default is
  `duration: TimeInterval = 0.5, bounce: Double = 0.0`
  ([Apple](https://developer.apple.com/documentation/swiftui/animation/spring(duration:bounce:blendduration:))).
  No study sets a best duration; ez-md's 120 ms unfold is taste.

## Feedback, forgiveness, defaults

- Feedback should "match the significance of the information to the way it's delivered"; warn only
  about "data loss that's unexpected and irreversible"
  ([HIG Feedback](https://developer.apple.com/design/human-interface-guidelines/feedback)).
  "Minimize use of time-boxed interface elements"
  ([Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility)).
- "Let people undo multiple times", "Show the results of an undo"; "Provide undo and redo buttons
  only when necessary" ([HIG Undo](https://developer.apple.com/design/human-interface-guidelines/undo-and-redo)).
  "Avoid making people take an explicit action to save their work"
  ([HIG File management](https://developer.apple.com/design/human-interface-guidelines/file-management)).
  "As much as possible, actions should be reversible"
  ([Shneiderman](https://www.cs.umd.edu/users/ben/goldenrules.html); guideline).
- "0.1 second is about the limit for having the user feel that the system is reacting
  instantaneously" ([Nielsen 1993](https://www.nngroup.com/articles/response-times-3-important-limits/), after
  [Miller 1968](https://doi.org/10.1145/1476589.1476628)).
- Alert default buttons: "Always place the default button on the trailing side of a row", and
  Return presses it. macOS draws that button in the accent colour (observed platform behaviour,
  not a HIG sentence). Apple also
  advises against making Cancel the default and against defaulting to a destructive answer
  ([HIG Alerts](https://developer.apple.com/design/human-interface-guidelines/alerts); guideline
  strength, platform convention, no usability figures). ez-md fills only a dialog's default with
  the accent (R-Q21). With keyboard navigation on, macOS presses the focused button with Space
  while Return still presses the default (observed platform behaviour, not a HIG sentence);
  ez-md does the same (R-Q22). The Windows convention, where the default follows the focused
  push button, is the analogue not followed.
- macOS: "Avoid placing controls or critical information at the bottom of a window"
  ([HIG Layout](https://developer.apple.com/design/human-interface-guidelines/layout)). The bottom bar is a stated requirement; it stays (R-L1).

## Accessibility and sound

- WCAG AA contrast (4.5:1 up to 17 pt), text enlargeable "by at least 200 percent", macOS controls
  28x28 pt default, 20x20 minimum ([HIG Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility)).
  Windows' Dynamic Type analogue is "Make text bigger", 100% to 225%, signalled by the
  `UISettings.TextScaleFactorChanged` event ([Microsoft](https://learn.microsoft.com/en-us/windows/apps/develop/input/text-scaling)).
- Silent mode silences "keyboard clicks, sound effects ... and other audible feedback"
  ([HIG Playing audio](https://developer.apple.com/design/human-interface-guidelines/playing-audio);
  analogue, iPhone). ez-md plays no sound; keep it so.

## Does the look improve usability?

- Perceived aesthetics and usability correlate before use, and "the degree of system's aesthetics
  affected the post-use perceptions of both aesthetics and usability, whereas the degree of actual
  usability had no such effect"
  ([Tractinsky, Katz and Ikar 2000](https://doi.org/10.1016/S0953-5438(00)00031-X); simulated ATM,
  one study, abstract read but not full text; later replications are mixed).
- Contested: in a lab study of 80 participants using online shops, aesthetics did not affect
  perceived usability, while poor usability lowered post-use aesthetic ratings
  ([Tuch et al. 2012](https://doi.org/10.1016/j.chb.2012.03.024); paraphrase: the publisher
  abstract could not be opened, so its exact wording is unverified; the 80 and "aesthetics does not
  affect perceived usability" are confirmed in
  [InfoQ's summary](https://www.infoq.com/news/2012/05/Aesthetics-Usability)). Polish cannot rescue
  a frustrating app.
- First impressions of visual appeal form fast
  ([Lindgaard et al. 2006](https://doi.org/10.1080/01449290500330448), "You have 50 milliseconds";
  analogue, web pages). Backs craft at first launch, not task speed.
- No study tests the Apple look itself (radii, springs, glass): brand and taste.

## Licensing

- San Francisco may be used "solely for creating mock-ups of user interfaces" for Apple platforms
  ([Apple Fonts](https://developer.apple.com/fonts/)); SF Symbols terms prohibit symbols, or images
  that are "confusingly similar", in "app icons, logos, or any other trademarked use"
  ([HIG SF Symbols](https://developer.apple.com/design/human-interface-guidelines/sf-symbols)).
- Stand-ins: **Segoe UI Variable**, the Windows system font with an automatic optical size axis
  ([Microsoft](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/typography)),
  costs nothing under R1 (no bundling) and is what Apple's intent means on Windows: the platform's
  own face. Elsewhere, **Inter** (SIL OFL 1.1, text and display optical sizes,
  [rsms.me](https://rsms.me/inter/)) if installed, or **Selawik** ("metrically compatible with
  Segoe UI" per [Microsoft](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/typography);
  "an open source replacement for Segoe UI" whose README still lists missing kerning,
  [GitHub](https://github.com/Microsoft/Selawik)). Icons: ez-md draws its own.

## Audit of ez-md today

| Area | Verdict | Why |
|---|---|---|
| No title bar, content first, flat page, one bold corner | Keep | Deference; "every element earning its place" |
| Palette roles, contrast tests (R-J1, R-Q2) | Keep | Semantic colour |
| Undo history, recovery files, context menu, sentence case | Keep | Agency, forgiveness, familiarity |
| No sound | Keep | Restraint |
| Bar at bottom, Undo/Redo words (R-M3) | Keep, conflict answered | The stated requirement outranks HIG Layout and Undo (R-Q5, R-Q6) |
| Chrome in the serif reading font (R-C8) | Change, 1st | Familiarity: system sans for chrome |
| `animations` never reads the OS; no OS text scale | Change, 2nd | Accessibility built in; the design promises "none when reduced motion is preferred" |
| Radii 4, 5, 6, 8 mixed; find bar square at one corner | Change, 3rd | Concentric scale; square only where a panel touches its invoker |
| No shadow on floating layers | Change, 4th | Depth carries hierarchy (popup, find, menus, toasts only) |
| Margins 10, 6, 3 off any step | Change, 5th | 4-unit steps; taste |
| Error toasts auto-dismiss (at least 4 s) | Change, 6th | "Minimize use of time-boxed interface elements" |
| Explicit save with prompts | Keep, opt-in autosave | HIG prefers autosave; a git user's README may not want silent writes (R-Q7) |
| Mode name flash (R-C1) | Cut candidate | The content change is the feedback; time-boxed; awaits a ruling |

## Principles for ez-md

1. **One job per element.** Every visible control does one thing and is reachable a second way
   (shortcut, context menu or bar). Applies: bar, corner, popup. Test: each popup action has a
   chord or bar route.
2. **Chrome in the system sans, content in the reading font.** Bar, popup, find, menus, toasts use
   Segoe UI Variable, then Inter, then Selawik, then egui's sans. Never a serif. Amends R-C8.
3. **Chrome text 13 px regular minimum, 12 px floor for captions,** muted text at least 4.5:1 on
   its surface. (HIG macOS Body; Windows minimum)
4. **Radii from one scale: 8 for floating panels, 4 for controls inside them, 0 where a panel
   touches its invoker or a straight edge.** Inner radius equals outer minus padding, floored at 4.
   The popup keeps its square fold corner; the find bar rounds all four. Unit-tested constants. (WWDC25 356; Fluent geometry)
5. **Spacing in 4 px steps** (4, 8, 12, 16, 24); text 16 px from a panel edge. (Taste)
6. **The page is flat; only floating layers cast one soft shadow.** No translucency, blur or
   gradients anywhere. Amends "no shadows". (HIG Materials)
7. **Accent only for the mode triangle, focus, selection, links and the active tab.** No colour is
   the only carrier of a state. (HIG Color)
8. **Motion only answers an action,** under 200 ms, no bounce, cancellable by the next input,
   never on typing, scrolling or tab switches; with the OS animation setting off (Windows
   `SPI_GETCLIENTAREAANIMATION`, via the `windows-sys` already used by R-C5), motion becomes an
   instant change or a fade. (HIG Motion; the 200 ms ceiling is taste, no source sets it)
9. **Text follows the OS text scale** as well as ez-md's own size and zoom, to at least 200%,
   without clipping the bar. (HIG; Windows text scaling)
10. **Every action is undoable or asked about once.** Multiple undo, undo shows its result (scroll
    to it), and only unexpected irreversible loss gets a dialog. (HIG Undo, Feedback)
11. **Feedback matches significance:** status sits where it applies; errors stay until dismissed;
    nothing important lives only in a timed message. (HIG Feedback, Accessibility)
12. **Same look, same behaviour.** One button, field, toggle and segmented style across popup,
    All settings, find, menus and onboarding; a lint lists every `corner_radius` and `Frame` call.
    (HIG Familiarity)
13. **Respond within 0.1 s;** anything longer shows progress. (Nielsen 1993)
14. **No Apple assets:** no SF fonts, SF Symbols or look-alike glyphs; the check script greps for
    "SF Pro" and "SF Symbols" in `assets/`. (Apple licences)

Not verified: a live Apple copy of the 2013 themes; full texts of the papers (Bar and Neta read in
full; Tractinsky abstract only; Tuch abstract not opened); the Phaidon page (rate-limited; the Ive
foreword is confirmed by Phaidon search listings only); whether Windows
rounds the borderless window (DWM could clip the corner triangle, see [Microsoft](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-rounded-corners)),
which needs a human check.
