# Minimal chrome

Research notes on the borderless window: what hiding controls costs, when progressive disclosure
works, how the corner, the popup and the tabs in the bar fare on discoverability, and what spatial
memory asks of a small bar. Gathered 2026-12-05 for ruling R-L1.

How links were checked: every DOI was resolved through the Crossref API and matched on title,
authors and year; abstracts were read through Crossref or OpenAlex. Nielsen Norman Group and W3C
pages were fetched directly. "Weak" marks small, secondary or practitioner evidence; "analogue"
marks a neighbouring setting (mostly web navigation and office software); "unverified" marks a
detail not re-read in this pass. No study tests a chrome-less document editor; the transfer is
stated each time.

## Most impactful for ez-md

1. **Hidden controls are used less and cost time.** On desktop sites, people used hidden
   navigation in 27% of cases against 48% when it was visible, and were "at least 39% slower" on
   tasks ([Pernice and Budiu 2016](https://www.nngroup.com/articles/hamburger-menus/); 179
   participants; analogue, practitioner study). ez-md hides every command and setting behind one
   unlabelled triangle, so everything frequent needs a second, visible or conventional route.
2. **Unlabelled icons cost the first session, then recover.** With icon-only buttons, performance
   "was much poorer in session 1 ... but improved in session 2 to the point where it approached"
   labelled buttons ([Wiedenbeck 1999](https://doi.org/10.1080/014492999119129)). The corner needs
   help once, at first use; after that it can be as quiet as you like.
3. **Things that stay put are found without looking.** Location memory is learned incidentally
   and broken by "moving or re-arranging items"
   ([Scarr, Cockburn and Gutwin 2013](https://doi.org/10.1561/1100000046)); a static menu was
   faster than one that adapts ([Findlater and McGrenere 2004](https://doi.org/10.1145/985692.985704)).
   Fixed slots in the bar are backed; a scrolling tab row is the one place ez-md moves things.
4. **Most people never customise, so defaults carry the product.** Over four months with 51
   users, "many people do not take advantage of the customization features at all", because "time
   spent customizing is time spent not working"
   ([Mackay 1991](https://doi.org/10.1145/108844.108867)). The "ask your agent" route attacks
   exactly that barrier; whether it works is untested.

## Hidden against visible controls

- **Pernice and Budiu 2016**: 179 participants, six sites, desktop and phone. Navigation use on
  desktop: hidden 27%, visible 48%, combination 50%. Content discoverability fell "more than 20%"
  with hidden navigation; task difficulty ratings rose from 2.1 (visible) to 2.6 (hidden) on a 7
  point scale; desktop tasks were "at least 39% slower"
  ([Nielsen Norman Group](https://www.nngroup.com/articles/hamburger-menus/)). Not peer reviewed,
  and about site navigation that people must discover to finish a task; in an editor the document
  is the task and the controls are secondary. Analogue.
- **Wiedenbeck 1999**: text labels, icons or both, novice users, two sessions. "Performance was
  best on the label-only and icon-label interfaces"; icon-only was much poorer at first and
  caught up by the second session
  ([Behaviour and Information Technology 18](https://doi.org/10.1080/014492999119129)).
- **Gestures without signifiers** (right-click, double-click, drag on an unmarked area) are
  invisible until someone is told: "a step backward in usability" unless paired with visible
  routes ([Norman and Nielsen 2010](https://doi.org/10.1145/1836216.1836228); argued position, not
  an experiment).
- **Clutter has a cost too.** Measured clutter (feature congestion, edge density) tracks slower
  visual search ([Rosenholtz, Li and Nakano 2007](https://doi.org/10.1167/7.2.17)). That is the
  case for few elements in the bar; it is evidence about finding things on screen, not about
  writing or reading better. No study was found showing that a chrome-less window improves
  reading or writing. "The document is the interface" is a design position: taste.

## Progressive disclosure

- **Definition and conditions.** Progressive disclosure "defers advanced or rarely used features
  to a secondary screen". It works when two things hold: "You must get the right split between
  initial and secondary features", and "It must be obvious how users progress from the primary to
  the secondary disclosure levels"
  ([Nielsen 2006](https://www.nngroup.com/articles/progressive-disclosure/); practitioner guidance).
- **Fewer functions up front help learning.** A word processor with advanced states blocked off
  gave "substantially faster learning coupled with better learning achievement"; the control
  group "spent almost a quarter of their time recovering from the error states" it blocked
  ([Carroll and Carrithers 1984](https://doi.org/10.1145/358198.358218)).
- **Most functions go unused by most people.** Of 265 first-level functions in a 1997 word
  processor, 42 were used by none of 53 participants and only 12 were used regularly (McGrenere
  and Moore 2000, Graphics Interface, figures as reported in the group's
  [companion paper](https://www.cs.ubc.ca/labs/edapt/papers/baecker2000.pdf); read through a search
  summary, weak). A reduced personal interface that could be toggled with the full one was easier
  to navigate and learn
  ([McGrenere, Baecker and Booth 2002](https://doi.org/10.1145/503376.503406)).
- **Customisation is rare.** Mackay 1991 above. People customise at trigger moments (something
  breaks, a colleague shows them) and otherwise live with defaults.

## Spatial memory and stable positions

- **Scarr, Cockburn and Gutwin 2013**: with stable layouts people "learn the locations of items
  over time and retrieve them with little effort"; "many modern interfaces break the user's
  ability to remember spatial locations, by moving or re-arranging items"
  ([Foundations and Trends in HCI 6](https://doi.org/10.1561/1100000046)).
- **Findlater and McGrenere 2004** (27 people): "The static menu was found to be significantly
  faster than the adaptive menu" ([CHI 2004](https://doi.org/10.1145/985692.985704)).
- **Experts do not appear by themselves.** "Many expert interface components are seldom used" and
  users "persistently fail to adopt faster methods"
  ([Cockburn et al. 2014](https://doi.org/10.1145/2659796)). An accelerator that is never shown
  stays unused.

## Pointing: the corner and the bar

- **Edges and corners of the screen are easy targets**, because the cursor stops there: edge
  pointing gains were "up to 44%" over ordinary pointing
  ([Appert, Chapuis and Beaudouin-Lafon 2008](https://doi.org/10.1145/1385569.1385590)), building
  on [Fitts 1954](https://doi.org/10.1037/h0055392). This holds only where the control touches a
  real screen edge.
- **Shape matters, not only the bounding box.** Pointing time at non-rectangular targets is
  predicted from the target's actual shape
  ([Grossman, Kong and Balakrishnan 2007](https://doi.org/10.1145/1240624.1240700)).
- **Minimum size.** WCAG 2.2 SC 2.5.8 (AA): "The size of the target for pointer inputs is at
  least 24 by 24 CSS pixels", unless an undersized target is spaced so that 24 px circles centred
  on each target's bounding box do not intersect, or an equivalent control exists
  ([W3C](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html)). A web standard,
  applied here as an analogue.

Geometry of ez-md's corner, from the brief: a 32 px square cut on the diagonal gives two right
triangles with 32 px legs. The largest axis-aligned square that fits inside one is 16 px; the
largest circle is about 18.7 px across. Both triangles share one bounding box, so the spacing
exception cannot apply. When the window is not maximised the outer triangle also loses a 6 px
resize strip on each outer side (R-C6), leaving legs of about 20 px. R-F9's "24 px floor"
measures something other than what SC 2.5.8 measures.

## Tabs in the bar

- **People prefer tabs and switch them constantly.** In logs from 21 people, tab switching was
  "the second most important navigation mechanism in the browser, after link clicking"
  ([Dubroy and Balakrishnan 2010](https://doi.org/10.1145/1753326.1753426); analogue: browsers).
- **Tabs pile up.** Interviews with 10 people and a survey of 103 found pressure to keep tabs open
  against "limited attention and resources"
  ([Chang et al. 2021](https://doi.org/10.1145/3411764.3445585); analogue).
- For overflow, the spatial-memory work favours positions that hold (shrink, then wrap or list)
  over a row that scrolls, since scrolling moves every tab. No direct test of tab overflow designs
  was found (inference, weak).

## Audit of ez-md today

| Item | Now | Verdict | Why |
|---|---|---|---|
| No title bar, no menu bar (req. 2) | Borderless, one 32 px bar | **Keep; stated requirement** | Less clutter is backed for search; the rest is taste, and it is a stated requirement |
| Minimise, maximise, close always visible in the bar (R-F2) | Yes | **Keep** | The frequent window actions are not hidden |
| Copy as the word "Copy" in a fixed slot (R-K4) | Yes; "Copied" in a slot sized for it | **Keep** | Label beats icon at first use; nothing shifts |
| The corner: two unlabelled triangles (req. 6) | Mode glyph has no letters; settings triangle has no mark | **Keep; help it once** | Icon-only costs the first session (Wiedenbeck); tooltip and the 900 ms mode name already help after a hover or click, but nothing points to the corner before that |
| Everything a menu bar would hold lives behind the inner triangle | New, Open, Save, Find, settings | **Keep, with visible second routes** | Hidden navigation is used about half as often; mitigations today: standard chords, drag and drop, shortcuts listed in the popup |
| Empty state line (R-F18) | "Drop a Markdown file here, or press Ctrl+O" | **Extend** | The one moment with free space says nothing about the corner or Ctrl+, |
| Corner target size (R-F9, R-C6) | 32 px square, two triangles | **Challenge** | Each triangle holds a 16 px square at most; under 24 by 24, and smaller still beside the resize zone |
| Corner at the window's corner | Bottom right by default | **Mixed** | A screen-corner target only when maximised with the bar on a true screen edge. With the bar at the bottom the taskbar usually lies beyond it, so the Fitts gain applies mainly to the top position or an auto-hidden taskbar (inference from Appert 2008, untested) |
| Right-click the corner to pick a mode; double-click the bar to maximise; middle-click a tab to close; drag the page margins (R-K2) | No signifier for any | **Keep as accelerators** | Each has a visible or standard route (cycle, maximise glyph, close glyph, the bar). Keep it that way: never let a gesture be the only route |
| Tab close control appears on hover (req. 5) | Hidden until hover | **Watch** | Common convention; Ctrl+W and middle-click exist |
| Popup: small main page, "More settings", "Ask your agent" pinned as a footer (R-J5, R-G5) | Three levels | **Keep** | Matches both of Nielsen's conditions: a small first level and an always-visible way onward |
| Main popup mixes file actions and settings | One scrolling list | **Watch** | The split is right only if what is frequent is on top; at 720 px tall the list scrolls. No evidence of harm; check the order against real use |
| Shortcuts printed beside popup actions | Yes | **Keep** | Exposes accelerators where the command is used |
| Settings saved at once, live reload | Yes | **Keep** | Immediate, reversible results (direct manipulation) |
| "Everything is configurable" (req. 15) | Every value a setting, agent-driven | **Keep; do not lean on it** | Mackay 1991: most people never customise. Each default has to be right for someone who never opens the popup |
| Tabs always visible in the bar (req. 5) | Yes | **Keep** | Tabs are a primary navigation tool |
| Tab overflow scrolls sideways with a fade (R-C4) | Scrolls; active tab brought into view | **Challenge (weak)** | Scrolling moves every tab and hides some; position memory prefers shrinking first. The fade is a good signifier that more exist |
| Tabs share the bar with Copy, the flash, window controls and the corner | Tabs give way first (R-K4) | **Watch** | In a narrow window few tabs stay visible; a count or list of open tabs would restore reach (untested idea) |
| Bar position is a setting; everything moves together (req. 4) | Bottom default | **Keep, labelled taste** | No evidence on bottom against top for a document window; bottom is the stated choice |
| Controls keep their slots (R-F14, R-K4) | Yes | **Keep** | Stable locations |

## Where the evidence contradicts a current choice

1. **The corner triangles are below the 24 by 24 px minimum target** (WCAG 2.5.8, analogue), and
   R-F9 and R-C6 describe them as meeting a 24 px floor. The keyboard chords are the fallback
   today.
2. **The corner is unlabelled and nothing introduces it**, against the icon-only and hidden
   navigation findings. The cost is concentrated in the first session.
3. **Tab overflow by scrolling** moves items, against the spatial-memory findings (inference;
   weak).
4. **Leaning on customisation**: the positioning says a person "makes literally everything
   yours"; Mackay 1991 says most will not. Not a fault in the app, a caution for defaults and for
   how the README frames it. The agent route is a new way round the barrier and is untested.

The stated requirements outrank these under R-L1 (precedence 1): no title bar, the bottom bar, the
triangle corner and tabs in the bar stand. The points above are about size, first-run help and
overflow inside those requirements.

## Recommendations

1. Introduce the corner once. Candidates, all quiet: a second line in the empty state ("Settings
   and modes are in the corner"), or a one-time label beside the corner on first start that goes
   away after the first click. Untested idea; measure by whether a new person finds settings
   without being told.
2. Put the corner's target size to a ruling: grow the bar and corner (40 px gives 20 px squares
   inside each triangle), let each triangle's hit area extend past the drawn shape, or record
   the present size as an accepted exception with the keyboard routes named.
3. Keep every pointer gesture paired with a visible or standard route, and list the gestures in
   the README keyboard table so they can be learned.
4. For tab overflow, try shrinking tabs to a minimum width before scrolling, and consider a
   tab list reachable from the bar when tabs are hidden (untested idea).
   Built as R-Q13 (2026-12-08): a floor of the dot and about 8 characters, then a chevron
   menu of every tab. It remains an untested inference: weak evidence (the position-memory
   argument above) plus an Apple analogue (tabs that shrink, then an overflow list), with
   no study of tab overflow in an editor this size.
5. Treat each default as the product for the person who never customises; when a brief in this
   folder challenges a default, fix the default and keep the setting.
6. Keep the popup's first level short and ordered by frequency; anything added goes to "More
   settings" unless it displaces something less used.
7. In the README, say plainly that the chrome-less window is a design position, and
   reserve "research-backed" for the parts that are: stable slots, labelled Copy, visible window
   controls, progressive disclosure.
