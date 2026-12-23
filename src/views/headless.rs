//! The R-F3 spike: frame time while typing in the middle of a large file, headless
//! (no window, no GPU): egui pass plus tessellation, the CPU side of a frame.
//! Run with `bash scripts/bench-live.sh`.

use super::{Env, show};
use crate::doc::{Document, Mode};
use crate::fonts::{self, Available};
use crate::settings::Settings;
use crate::toast::Toast;
use eframe::egui;
use std::time::{Duration, Instant};

/// A mixed Markdown file of `lines` lines.
pub fn sample(lines: usize) -> String {
    // About 42 bytes a line: 5,000 lines is about 212 KB, and 300 KiB (the
    // Live cap) is about 7,250 lines.
    let blocks = [
        "## Section heading with `code` in it\n",
        "A paragraph line with **bold text**, *italic text* and a [link](https://example.com) to read.\n",
        "Another line of plain prose that runs long enough to wrap in a narrow column, as notes do.\n",
        "- a list item with ~~struck~~ words and a few more words to fill out the line\n",
        "- another item, `inline code`, and then more ordinary words after it\n\n",
        "> a block quote line with *emphasis* that carries on for a while longer\n\n",
        "```rust\nfn main() { println!(\"hello, world, from a fenced code block\"); }\n```\n\n",
    ];
    let mut s = String::new();
    let mut n = 0;
    for b in blocks.iter().cycle() {
        if n >= lines {
            break;
        }
        n += b.matches('\n').count();
        s.push_str(b);
    }
    s
}

/// Frame times of typing `keys`, one event a frame, with the cursor at char
/// `at` of `text`, through egui's own input path as a person types. Prints
/// the idle frame median after.
pub fn measure(text: &str, mode: Mode, at: usize, keys: &[egui::Event]) -> Vec<Duration> {
    measure_with(Settings::default(), text, mode, at, keys)
}

/// [`measure`] with the given settings.
pub fn measure_with(
    settings: Settings,
    text: &str,
    mode: Mode,
    at: usize,
    keys: &[egui::Event],
) -> Vec<Duration> {
    let ctx = egui::Context::default();
    let fonts = Available::scan();
    fonts::install(
        &ctx,
        fonts::pick(&fonts.body, None),
        fonts::pick(&fonts.mono, None),
    );
    let pal = crate::theme::builtin(&settings.theme);
    let mut toast = Toast::default();
    let mut doc = Document::new_untitled(mode);
    doc.text = text.to_owned();
    let id = super::editor_id(&doc);
    let mut frame = |events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1100.0, 900.0),
            )),
            events,
            ..Default::default()
        };
        let t = Instant::now();
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let mut env = Env {
                    pal: &pal,
                    settings: &settings,
                    toast: &mut toast,
                    find_highlight: None,
                    find_scroll: false,
                };
                show(ui, &mut doc, &mut env);
            });
        });
        out.textures_delta.clear();
        ctx.tessellate(out.shapes, out.pixels_per_point);
        t.elapsed()
    };
    // Load fonts and fill caches, then put the cursor in place with focus.
    frame(vec![]);
    let mut st = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    st.cursor.set_char_range(Some(egui::text::CCursorRange::one(
        egui::text::CCursor::new(at),
    )));
    st.store(&ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
    frame(vec![]);
    let times = keys.iter().map(|k| frame(vec![k.clone()])).collect();
    let mut idle: Vec<_> = (0..20).map(|_| frame(vec![])).collect();
    idle.sort();
    eprintln!("  idle frame median {:.2} ms", idle[10].as_secs_f64() * 1e3);
    drop(frame);
    assert!(doc.text.len() > text.len(), "the keystrokes did not land");
    times
}

/// Review 03 S9: Read's fallback renderer (above the editable cap) on about
/// 1 MB, as mixed blocks and as one long list: the first frame (parse and
/// layout), then idle and scrolling frame medians.
#[test]
#[ignore = "benchmark; run scripts/bench-live.sh (release)"]
fn bench_read_fallback() {
    let mixed = sample(25_000);
    let list: String = (1..=14_000)
        .map(|i| format!("{i}. a list item with **bold** and a [link](https://example.com) {i}\n"))
        .collect();
    for (name, text) in [("mixed", mixed), ("one list", list)] {
        let ctx = egui::Context::default();
        fonts::install(&ctx, None, None);
        let settings = Settings::default();
        let pal = crate::theme::builtin(&settings.theme);
        let mut toast = Toast::default();
        let mut doc = Document::new_untitled(Mode::Read);
        doc.text = text;
        assert!(!super::read::editable(&doc), "not the fallback");
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1100.0, 900.0),
                )),
                events,
                ..Default::default()
            };
            let t = Instant::now();
            let mut out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let mut env = Env {
                        pal: &pal,
                        settings: &settings,
                        toast: &mut toast,
                        find_highlight: None,
                        find_scroll: false,
                    };
                    show(ui, &mut doc, &mut env);
                });
            });
            out.textures_delta.clear();
            ctx.tessellate(out.shapes, out.pixels_per_point);
            t.elapsed()
        };
        let first = frame(vec![]);
        let median = |mut v: Vec<Duration>| {
            v.sort();
            v[v.len() / 2].as_secs_f64() * 1e3
        };
        let idle = median((0..20).map(|_| frame(vec![])).collect());
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -400.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(egui::pos2(500.0, 400.0))]);
        let scroll = median((0..40).map(|_| frame(vec![wheel.clone()])).collect());
        eprintln!(
            "  read fallback, {name}, {} KB: first {:.1} ms, idle {idle:.2} ms, scroll {scroll:.2} ms",
            doc.text.len() / 1024,
            first.as_secs_f64() * 1e3
        );
    }
}

/// R-K1g (8): Read at its cap with a pointer selection and the bubble up:
/// idle frames, Shift+Right extending the selection, and Bold toggled.
#[test]
#[ignore = "benchmark; run scripts/bench-live.sh (release)"]
fn bench_live_bubble() {
    let text = cut(sample(8_000), super::READ_EDIT_MAX - 1024);
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.clone();
    let at = text[..400]
        .rfind(' ')
        .map_or(0, |b| text[..b].chars().count() + 2);
    w.caret(&mut d, at);
    let p = read_char_pos(&w, &d, at);
    let time = |w: &mut Win, d: &mut Document, e: Vec<egui::Event>| {
        let t = Instant::now();
        let shapes = w.run(d, e);
        w.ctx.tessellate(shapes, 1.0);
        t.elapsed()
    };
    let report = |name: &str, mut t: Vec<Duration>| {
        t.sort();
        println!(
            "Read bubble {name}, {} KB: median {:.2} ms, worst {:.2} ms",
            text.len() / 1024,
            ms(t[t.len() / 2]),
            ms(*t.last().unwrap())
        );
    };
    let caret_idle = (0..20).map(|_| time(&mut w, &mut d, vec![])).collect();
    report("caret only, idle", caret_idle);
    w.run(&mut d, vec![egui::Event::PointerMoved(p)]);
    let [down, up] = click_at(p);
    for e in [down.clone(), up.clone(), down, up] {
        w.run(&mut d, vec![e]);
    }
    w.run(&mut d, vec![]);
    assert!(super::format::bubble_rect(&w.ctx).is_some(), "no bubble");
    let idle = (0..20).map(|_| time(&mut w, &mut d, vec![])).collect();
    report("idle", idle);
    assert!(
        super::format::bubble_rect(&w.ctx).is_some(),
        "the bubble went"
    );
    let shift = (0..10)
        .map(|_| {
            time(
                &mut w,
                &mut d,
                vec![key(egui::Key::ArrowRight, egui::Modifiers::SHIFT)],
            )
        })
        .collect();
    report("Shift+Right", shift);
    let before = d.text.len();
    let t0 = Instant::now();
    let cmd = crate::markdown::format::Command::Inline(crate::markdown::format::Inline::Bold);
    let _ = super::format::run(&w.ctx, &mut d, cmd, crate::settings::ReadMarkers::Never);
    let cmd_t = t0.elapsed();
    let frame_t = time(&mut w, &mut d, vec![]);
    println!(
        "Read bubble Bold command {:.2} ms, its frame {:.2} ms",
        ms(cmd_t),
        ms(frame_t)
    );
    let mut t = vec![cmd_t + frame_t];
    t.extend((0..5).map(|_| time(&mut w, &mut d, vec![])));
    report("Bold and after", t);
    assert_ne!(d.text.len(), before, "Bold did not land");
}

/// A sentence with markers, typed a char at a time: most keys restyle only
/// their own paragraph.
fn typing_mix(n: usize) -> Vec<egui::Event> {
    "Then **mark** it, add `code` and *more* words. "
        .chars()
        .cycle()
        .take(n)
        .map(|c| egui::Event::Text(c.into()))
        .collect()
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

/// `text` cut to at most `n` bytes on a char boundary.
fn cut(mut text: String, n: usize) -> String {
    let n = (0..=n.min(text.len()))
        .rev()
        .find(|&i| text.is_char_boundary(i))
        .unwrap_or(0);
    text.truncate(n);
    text
}

#[test]
#[ignore = "benchmark; run scripts/bench-live.sh (release)"]
fn bench_live_typing() {
    // Just under each cap, so the typing never crosses it.
    let at_cap = cut(sample(8_000), super::LIVE_MAX_BYTES - 1024);
    let read_cap = cut(sample(8_000), super::READ_EDIT_MAX - 1024);
    let sizes = [2_500, 5_000, 6_000, 7_000].map(sample);
    for text in sizes.iter().chain([&read_cap, &at_cap]) {
        let lines = text.lines().count();
        let mid = text[..text.len() / 2].chars().count();
        for mode in [Mode::Source, Mode::Live, Mode::Read] {
            if mode == Mode::Read && text.len() > super::read_max() {
                continue;
            }
            let mut t = measure(text, mode, mid, &typing_mix(45));
            t.drain(..5);
            t.sort();
            println!(
                "{mode:?} {lines} lines {} KB: median {:.2} ms, worst {:.2} ms",
                text.len() / 1024,
                ms(t[t.len() / 2]),
                ms(*t.last().unwrap())
            );
        }
    }
    // Opening a fence at the top restyles every paragraph below it.
    let fence: Vec<egui::Event> = "```"
        .chars()
        .map(|c| egui::Event::Text(c.into()))
        .chain([egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }])
        .collect();
    for mode in [Mode::Live, Mode::Read] {
        let text = if mode == Mode::Read {
            &read_cap
        } else {
            &at_cap
        };
        let t = measure(text, mode, 0, &fence);
        println!(
            "{mode:?} fence typed at the top, {} KB: frames {:?} ms",
            text.len() / 1024,
            t.iter()
                .map(|d| (ms(*d) * 10.0).round() / 10.0)
                .collect::<Vec<_>>()
        );
    }
    // Read: the caret walking down through blocks re-reveals at each one.
    let down = egui::Event::Key {
        key: egui::Key::ArrowDown,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    let mid = read_cap[..read_cap.len() / 2].chars().count();
    let mut keys = vec![down; 40];
    keys.push(egui::Event::Text("x".into()));
    let mut t = measure(&read_cap, Mode::Read, mid, &keys);
    t.sort();
    println!(
        "Read caret down 40 lines, {} KB: median {:.2} ms, worst {:.2} ms",
        read_cap.len() / 1024,
        ms(t[t.len() / 2]),
        ms(*t.last().unwrap())
    );
    // Ruling A1: body text at 32 clamps the hard-wrapped sample's column, so
    // Read lays its soft breaks out as spaces while typing.
    let big = Settings {
        base_size: 32.0,
        ..Settings::default()
    };
    let lines = read_cap.lines().count();
    let mut t = measure_with(big, &read_cap, Mode::Read, mid, &typing_mix(45));
    t.drain(..5);
    t.sort();
    println!(
        "Read reflowed {lines} lines {} KB: median {:.2} ms, worst {:.2} ms",
        read_cap.len() / 1024,
        ms(t[t.len() / 2]),
        ms(*t.last().unwrap())
    );
}

/// R-Q4i's gate: text spacing at its widest (0.36, word following) just under
/// its cap must keep every frame under 16 ms, typing, opening a fence at the
/// top, walking the caret and idle.
#[test]
#[ignore = "benchmark; run scripts/bench-live.sh (release)"]
fn bench_live_spacing() {
    let mut s = Settings::default();
    s.typography.letter_spacing = 0.36;
    let text = cut(sample(3_000), super::SPACING_MAX_BYTES - 1024);
    let report = |what: &str, mut t: Vec<Duration>| {
        t.sort();
        println!(
            "spacing {what}, {} KB: median {:.2} ms, worst {:.2} ms",
            text.len() / 1024,
            ms(t[t.len() / 2]),
            ms(*t.last().unwrap())
        );
    };
    let mid = text[..text.len() / 2].chars().count();
    let key = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    let fence: Vec<egui::Event> = "```"
        .chars()
        .map(|c| egui::Event::Text(c.into()))
        .chain([key(egui::Key::Enter)])
        .collect();
    for mode in [Mode::Live, Mode::Read] {
        let mut t = measure_with(s.clone(), &text, mode, mid, &typing_mix(45));
        t.drain(..5);
        report(&format!("{mode:?} typing"), t);
        report(
            &format!("{mode:?} fence at the top"),
            measure_with(s.clone(), &text, mode, 0, &fence),
        );
    }
    let mut keys = vec![key(egui::Key::ArrowDown); 40];
    keys.push(egui::Event::Text("x".into()));
    report(
        "Read caret down 40 lines",
        measure_with(s.clone(), &text, Mode::Read, mid, &keys),
    );
}
#[test]
#[ignore = "benchmark; run scripts/bench-live.sh (release)"]
fn bench_live_parts() {
    for _ in 0..3 {
        parts();
    }
}

fn parts() {
    let text = sample(5_000);
    let pal = crate::theme::builtin(&Settings::default().theme);
    let t = Instant::now();
    let s = crate::markdown::spans::spans(&text);
    let a = t.elapsed();
    let t = Instant::now();
    let j = super::live::job(
        &text,
        &pal,
        16.0,
        &Default::default(),
        super::live::Flavor::Live,
        &mut |s, _| s.len() as f32,
    )
    .job;
    let b = t.elapsed();
    let t = Instant::now();
    let _c = j.clone();
    let c = t.elapsed();
    let t = Instant::now();
    let _ = pulldown_cmark::Parser::new(&text).count();
    let d = t.elapsed();
    let t = Instant::now();
    let _ = crate::markdown::page::parse(&text);
    let e = t.elapsed();
    let t = Instant::now();
    let _ = super::read::edit::plain_job(&text, &pal, 16.0, &Default::default(), &mut |s, _| {
        s.len() as f32
    });
    let f = t.elapsed();
    println!("parts read: page {e:?}, page+spans+job {f:?}");
    println!(
        "parts {} KB {} spans: parse {d:?}, spans {a:?}, job {b:?}, clone {c:?}",
        text.len() / 1024,
        s.len()
    );
}

/// Runs one headless frame of the document view.
fn frame(ctx: &egui::Context, doc: &mut Document) {
    let settings = Settings::default();
    let pal = crate::theme::builtin(&settings.theme);
    let mut toast = Toast::default();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(900.0, 700.0),
        )),
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let mut env = Env {
                pal: &pal,
                settings: &settings,
                toast: &mut toast,
                find_highlight: None,
                find_scroll: false,
            };
            show(ui, doc, &mut env);
        });
    });
    out.textures_delta.clear();
    ctx.tessellate(out.shapes, out.pixels_per_point);
}

/// The top visible char as read from the real scroll offset (the stored
/// anchor is forgotten first, so it is measured, not remembered).
fn measured_top(ctx: &egui::Context, doc: &mut Document) -> (Mode, usize) {
    let key = super::anchor_id(doc);
    let kept = ctx.data(|d| d.get_temp::<super::Anchor>(key)).unwrap();
    let forget = super::Anchor {
        offset: -100.0,
        ..kept
    };
    ctx.data_mut(|d| d.insert_temp(key, forget));
    frame(ctx, doc);
    let a = ctx.data(|d| d.get_temp::<super::Anchor>(key)).unwrap();
    ctx.data_mut(|d| d.insert_temp(key, kept));
    (a.mode, a.at)
}

#[test]
fn mode_switch_keeps_the_top_line() {
    let ctx = egui::Context::default();
    fonts::install(&ctx, None, None);
    let text = sample(2_000);
    let mut doc = Document::new_untitled(Mode::Live);
    doc.text = text.clone();
    let target = text[..text.len() / 2].chars().count();
    // Source was scrolled so that char `target` was at the top; now Live shows.
    let anchor = super::Anchor {
        mode: Mode::Source,
        at: target,
        offset: 0.0,
    };
    ctx.data_mut(|d| d.insert_temp(super::anchor_id(&doc), anchor));
    for want in [Mode::Live, Mode::Source, Mode::Live] {
        doc.mode = want;
        for _ in 0..4 {
            frame(&ctx, &mut doc);
        }
        assert!(
            doc.scroll > 1000.0,
            "{want:?} did not scroll: {}",
            doc.scroll
        );
        let (mode, top) = measured_top(&ctx, &mut doc);
        assert_eq!(mode, want);
        assert!(
            target.abs_diff(top) < 200,
            "{want:?} top {top}, wanted {target}"
        );
    }
    // Through Read and back: Read lands near the same place, and where Read
    // was scrolled to is where Source opens (review 06, B1).
    doc.mode = Mode::Read;
    for _ in 0..4 {
        frame(&ctx, &mut doc);
    }
    let mid = doc.scroll;
    assert!(mid > 1000.0, "Read did not scroll: {mid}");
    let jump = egui::Id::unique(("scroll-jump", doc.id));
    ctx.data_mut(|d| d.insert_temp(jump, mid * 1.5));
    for _ in 0..4 {
        frame(&ctx, &mut doc);
    }
    doc.mode = Mode::Source;
    for _ in 0..4 {
        frame(&ctx, &mut doc);
    }
    let (mode, top) = measured_top(&ctx, &mut doc);
    assert_eq!(mode, Mode::Source);
    let chars = text.chars().count();
    let want = chars * 3 / 4;
    assert!(
        want.abs_diff(top) < chars / 20,
        "Source after Read: top {top}, wanted near {want}"
    );
}

/// Drive E15, AE-6: at the top of a document, each mode switch opens the
/// new view at the top, its padding and first line in view.
#[test]
fn a_mode_switch_at_the_top_stays_at_the_top() {
    let ctx = egui::Context::default();
    fonts::install(&ctx, None, None);
    let mut doc = Document::new_untitled(Mode::Read);
    doc.text = sample(400);
    for _ in 0..4 {
        frame(&ctx, &mut doc);
    }
    for want in [Mode::Source, Mode::Live, Mode::Read, Mode::Live] {
        doc.mode = want;
        for _ in 0..4 {
            frame(&ctx, &mut doc);
        }
        assert_eq!(doc.scroll, 0.0, "{want:?} opened scrolled");
    }
}

#[test]
fn live_falls_back_to_source_above_the_cap() {
    let mut doc = Document::new_untitled(Mode::Live);
    doc.text = "x".repeat(super::LIVE_MAX_BYTES);
    assert_eq!(super::shown_mode(&doc), Mode::Live);
    doc.text.push('x');
    assert_eq!(super::shown_mode(&doc), Mode::Source);
    doc.mode = Mode::Read;
    assert_eq!(super::shown_mode(&doc), Mode::Read);
}

#[test]
fn source_draws_markers_dimmed() {
    let ctx = egui::Context::default();
    fonts::install(&ctx, None, None);
    let mut doc = Document::new_untitled(Mode::Source);
    doc.text = "# Head\n".into();
    frame(&ctx, &mut doc);
    let g = super::live::last_galley(&ctx, super::live::Flavor::Source).expect("no Source layout");
    let pal = crate::theme::builtin(&Settings::default().theme);
    assert_eq!(g.job.sections[0].format.color, pal.syntax.marker.0);
}

#[test]
fn default_column_fits_66_to_75_characters_of_prose() {
    use pulldown_cmark::{Event, Parser, Tag, TagEnd};
    let ctx = egui::Context::default();
    let found = Available::scan();
    fonts::install(
        &ctx,
        fonts::pick(&found.body, None),
        fonts::pick(&found.mono, None),
    );
    let settings = Settings::default();
    let mut width = 0.0;
    ctx.run_ui(egui::RawInput::default(), |ui| {
        width = super::column_width(ui, &settings, f32::INFINITY);
    })
    .textures_delta
    .clear();
    // Top-level paragraphs of the welcome card, as Read shows them.
    let text = include_str!("../../samples/welcome.md");
    let (mut paras, mut cur, mut depth) = (Vec::new(), None::<String>, 0);
    for ev in Parser::new_ext(text, super::read::model::OPTIONS) {
        match ev {
            Event::Start(Tag::Paragraph) if depth == 0 => cur = Some(String::new()),
            Event::Start(Tag::List(_) | Tag::BlockQuote(_)) => depth += 1,
            Event::End(TagEnd::List(_) | TagEnd::BlockQuote(_)) => depth -= 1,
            Event::End(TagEnd::Paragraph) => paras.extend(cur.take()),
            Event::Text(t) | Event::Code(t) => cur.iter_mut().for_each(|c| c.push_str(&t)),
            Event::SoftBreak => cur.iter_mut().for_each(|c| c.push(' ')),
            _ => {}
        }
    }
    // A full line holds `len` characters and could not take the next word, so
    // the column fits between `len` and `len` plus that word.
    let mut full = Vec::new();
    for p in &paras {
        let job = egui::text::LayoutJob::simple(
            p.clone(),
            fonts::body(settings.base_size),
            egui::Color32::WHITE,
            width,
        );
        let g = ctx.fonts_mut(|f| f.layout_job(job));
        for pair in g.rows.windows(2) {
            let len = pair[0].row.glyphs.len();
            let next = pair[1]
                .row
                .glyphs
                .iter()
                .take_while(|g| g.chr != ' ')
                .count();
            full.push((len, len + next));
        }
    }
    assert!(!full.is_empty(), "no full prose lines to measure");
    assert!(
        full.iter().all(|&(len, more)| len <= 75 && more >= 66),
        "(characters, with the next word) per full line: {full:?}"
    );
}

/// R-Q4i: text spacing stops at 64 KiB a tab; above it the tab is drawn
/// unspaced, says so in Read and Live, and the setting is kept.
#[test]
fn text_spacing_stops_at_its_cap_and_says_so() {
    let mut t = crate::config::groups::Typography::default();
    let mut doc = Document::new_untitled(Mode::Read);
    doc.text = "x".repeat(super::SPACING_MAX_BYTES + 1);
    assert_eq!(super::spacing_line(&doc, &t), None, "spacing off: no line");
    t.letter_spacing = 0.12;
    assert_eq!(
        super::spacing_line(&doc, &t),
        Some("Text spacing stops at 64 KB.")
    );
    assert_eq!(super::spaced(&doc, &t).letter_spacing, 0.0);
    assert_eq!(super::spaced(&doc, &t).word_space(), 0.0);
    doc.mode = Mode::Source;
    assert_eq!(super::spacing_line(&doc, &t), None, "never in Source");
    doc.mode = Mode::Live;
    doc.text.truncate(super::SPACING_MAX_BYTES);
    assert_eq!(super::spacing_line(&doc, &t), None);
    assert_eq!(super::spaced(&doc, &t).letter_spacing, 0.12);
    // Word spacing set alone also counts.
    t.letter_spacing = 0.0;
    t.word_spacing = Some(0.2);
    doc.text.push_str("xx");
    assert!(super::spacing_line(&doc, &t).is_some());
    assert_eq!(super::spaced(&doc, &t).word_space(), 0.0);
}
#[test]
fn the_fallback_notice_says_the_limit_and_joins_others() {
    let mut doc = Document::new_untitled(Mode::Live);
    doc.text = "x".repeat(super::LIVE_MAX_BYTES + 1);
    let kb = super::LIVE_MAX_BYTES / 1024;
    let want = format!("Live styling stops at {kb} KB. Showing Source.");
    assert_eq!(
        super::notice(&doc, &Default::default()).as_deref(),
        Some(want.as_str())
    );
    doc.notice = Some("Read only".into());
    assert_eq!(
        super::notice(&doc, &Default::default()),
        Some(format!("Read only\n{want}"))
    );
    doc.text.clear();
    assert_eq!(
        super::notice(&doc, &Default::default()).as_deref(),
        Some("Read only")
    );
}

#[test]
fn undo_survives_a_mode_switch() {
    let ctx = egui::Context::default();
    fonts::install(&ctx, None, None);
    let settings = Settings::default();
    let pal = crate::theme::builtin(&settings.theme);
    let mut toast = Toast::default();
    let mut doc = Document::new_untitled(Mode::Live);
    doc.text = "hello\n".into();
    let id = super::editor_id(&doc);
    let mut time = 0.0;
    let mut run = |doc: &mut Document, events: Vec<egui::Event>| {
        time += 1.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 700.0),
            )),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let mut env = Env {
                    pal: &pal,
                    settings: &settings,
                    toast: &mut toast,
                    find_highlight: None,
                    find_scroll: false,
                };
                show(ui, doc, &mut env);
            });
        });
        out.textures_delta.clear();
    };
    run(&mut doc, vec![]);
    let mut st = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
    st.cursor.set_char_range(Some(egui::text::CCursorRange::one(
        egui::text::CCursor::new(5),
    )));
    st.store(&ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
    run(&mut doc, vec![]);
    run(&mut doc, vec![egui::Event::Text(" world".into())]);
    for _ in 0..3 {
        run(&mut doc, vec![]);
    }
    assert_eq!(doc.text, "hello world\n");
    // Same editor id in Source (R-F26): its undo history is Live's.
    doc.mode = Mode::Source;
    for _ in 0..2 {
        run(&mut doc, vec![]);
    }
    let undo = egui::Event::Key {
        key: egui::Key::Z,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    run(&mut doc, vec![undo]);
    assert_eq!(doc.text, "hello\n");
}

#[test]
fn source_above_the_cap_is_plain() {
    // Dimming costs a parse per keystroke, like Live; above the cap Source
    // stays the plain fast editor.
    let ctx = egui::Context::default();
    fonts::install(&ctx, None, None);
    let mut doc = Document::new_untitled(Mode::Source);
    doc.text = "# x\n".repeat(super::LIVE_MAX_BYTES / 4 + 1);
    frame(&ctx, &mut doc);
    assert!(super::live::last_galley(&ctx, super::live::Flavor::Source).is_none());
}

/// One headless frame of `doc` in a window `w` wide; returns Live's galley.
fn wide_frame(
    ctx: &egui::Context,
    doc: &mut Document,
    w: f32,
) -> Option<std::sync::Arc<egui::Galley>> {
    wide_frame_with(ctx, doc, w, &Settings::default())
}

fn wide_frame_with(
    ctx: &egui::Context,
    doc: &mut Document,
    w: f32,
    settings: &Settings,
) -> Option<std::sync::Arc<egui::Galley>> {
    let pal = crate::theme::builtin(&settings.theme);
    let mut toast = Toast::default();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(w, 900.0),
        )),
        ..Default::default()
    };
    ctx.run_ui(input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let mut env = Env {
                pal: &pal,
                settings,
                toast: &mut toast,
                find_highlight: None,
                find_scroll: false,
            };
            show(ui, doc, &mut env);
        });
    })
    .textures_delta
    .clear();
    super::live::last_galley(ctx, super::live::Flavor::Live)
}

/// R-Q4k follow-up: under text spacing, an 80-column hard-wrapped file still
/// fits a window wide enough to hold its lines, whether spacing was on when
/// the tab opened or set afterwards.
#[test]
fn spaced_80_column_lines_fit_a_wide_window() {
    let line = "Measure before switching. If the p95 does not hold we stop here and keep it.";
    let line = format!("{line}{}", "x".repeat(80 - line.len()));
    let text = format!("{line}\n{line}\n{line}\n\n{line}\n{line}\n");
    let spaced = Settings {
        typography: crate::config::groups::Typography {
            letter_spacing: 0.12,
            ..Default::default()
        },
        ..Settings::default()
    };
    for switch in [false, true] {
        let ctx = egui::Context::default();
        fonts::install(&ctx, None, None);
        let mut doc = Document::new_untitled(Mode::Live);
        doc.text = text.clone();
        if switch {
            for _ in 0..3 {
                wide_frame(&ctx, &mut doc, 1900.0);
            }
        }
        let mut g = None;
        for _ in 0..3 {
            g = wide_frame_with(&ctx, &mut doc, 1900.0, &spaced);
        }
        let g = g.unwrap();
        let wrapped = g.rows.iter().filter(|r| !r.ends_with_newline).count();
        assert!(
            wrapped <= 1,
            "switch {switch}: {wrapped} rows wrapped at {}",
            g.job.wrap.max_width
        );
    }
}

/// R-J3: a font change alone measures Live's widest line again; the column
/// no longer keeps the old font's width until a reload or save.
#[test]
fn a_font_change_remeasures_live() {
    let line = "Measure before switching. If the p95 does not hold we stop here and keep it.";
    // 91 characters: wider than the 70-unit floor in either font.
    let line = format!("{line} and then some");
    let text = format!("{line}\n{line}\n{line}\n\n{line}\n{line}\n");
    let ctx = egui::Context::default();
    fonts::install(&ctx, None, None);
    let mut doc = Document::new_untitled(Mode::Live);
    doc.text = text;
    let mut g = None;
    for _ in 0..3 {
        g = wide_frame(&ctx, &mut doc, 1900.0);
    }
    let before = g.take().unwrap().job.wrap.max_width;
    fonts::install_wide_body(&ctx);
    for _ in 0..3 {
        g = wide_frame(&ctx, &mut doc, 1900.0);
    }
    let g = g.unwrap();
    let wrapped = g.rows.iter().filter(|r| !r.ends_with_newline).count();
    assert!(
        wrapped <= 1,
        "{wrapped} rows wrapped at {} (was {before}) after a wider font",
        g.job.wrap.max_width
    );
}

/// Round-20 review S1: a theme change measures the widest line again.
/// Dracula sets quotes in italic, narrower than another theme's upright
/// quotes, so a column measured under Dracula must not keep its width.
#[test]
fn a_theme_change_remeasures_live() {
    let line = "Measure before switching. If the p95 does not hold we stop here and keep it.";
    let quote = format!("> {line} too");
    let line = &line[..64];
    let text = format!("{line}\n{line}\n{line}\n\n{quote}\n{quote}\n");
    let ctx = egui::Context::default();
    let found = Available::scan();
    fonts::install(
        &ctx,
        fonts::pick(&found.body, None),
        fonts::pick(&found.mono, None),
    );
    let with = |doc: &mut Document, theme: &str| {
        let s = Settings {
            theme: theme.into(),
            ..Settings::default()
        };
        let mut g = None;
        for _ in 0..3 {
            g = wide_frame_with(&ctx, doc, 1900.0, &s);
        }
        g.unwrap().job.wrap.max_width
    };
    let tab = |text: &str| {
        let mut doc = Document::new_untitled(Mode::Live);
        doc.text = text.to_owned();
        doc
    };
    // A tab opened under Sepia is the reference.
    let fresh = with(&mut tab(&text), "Sepia");
    let mut doc = tab(&text);
    with(&mut doc, "Dracula");
    let after = with(&mut doc, "Sepia");
    assert_eq!(after, fresh, "Dracula to Sepia kept the old column");
}

#[test]
fn live_fits_a_hard_wrapped_document_without_rewrapping() {
    let ctx = egui::Context::default();
    let found = Available::scan();
    fonts::install(
        &ctx,
        fonts::pick(&found.body, None),
        fonts::pick(&found.mono, None),
    );
    let mut doc = Document::new_untitled(Mode::Live);
    doc.text = include_str!("../../samples/welcome.md").into();
    let mut g = None;
    for _ in 0..3 {
        g = wide_frame(&ctx, &mut doc, 1600.0);
    }
    let g = g.unwrap();
    let rows = g.rows.len();
    let wrapped: Vec<String> = g.rows[..rows - 1]
        .iter()
        .filter(|r| !r.ends_with_newline)
        .map(|r| r.row.glyphs.iter().map(|g| g.chr).collect())
        .collect();
    assert!(wrapped.is_empty(), "lines wrapped in Live: {wrapped:?}");
}

#[test]
fn a_soft_wrapped_document_keeps_the_line_width_column() {
    let ctx = egui::Context::default();
    fonts::install(&ctx, None, None);
    let long = "word ".repeat(40);
    let mut doc = Document::new_untitled(Mode::Live);
    doc.text = format!("{long}\n\n").repeat(6);
    let settings = Settings::default();
    let mut want = 0.0;
    ctx.run_ui(egui::RawInput::default(), |ui| {
        want = super::column_width(ui, &settings, f32::INFINITY);
    })
    .textures_delta
    .clear();
    let mut g = None;
    for _ in 0..3 {
        g = wide_frame(&ctx, &mut doc, 1600.0);
    }
    let got = g.unwrap().job.wrap.max_width;
    assert!(
        (got - want).abs() < 1.0,
        "Live column {got}, line width column {want}"
    );
}

/// Round 11 L1: in Live with the Wide spacing profile, a wrapped list or
/// quote line still hangs under its text, as it does without the profile.
#[test]
fn wide_spacing_wrapped_list_and_quote_lines_hang_under_their_text() {
    let base = Settings {
        profile: Some(crate::config::profiles::WIDE.to_owned()),
        ..Settings::default()
    };
    let wide = crate::config::profiles::effective(&base, &mut Vec::new());
    assert!(wide.typography.letter_spacing > 0.0);
    let long = "Prototype the parser, then measure it in production and keep the numbers";
    let text = format!("- {long}\n\n> {long}\n\n1. {long}\n");
    let ctx = egui::Context::default();
    fonts::install(&ctx, None, None);
    let mut doc = Document::new_untitled(Mode::Live);
    doc.text = text;
    let mut g = None;
    for _ in 0..3 {
        g = wide_frame_with(&ctx, &mut doc, 420.0, &wide);
    }
    let g = g.unwrap();
    let mut checked = 0;
    for (i, pair) in g.rows.windows(2).enumerate() {
        let (first, next) = (&pair[0], &pair[1]);
        let starts = i == 0 || g.rows[i - 1].ends_with_newline;
        if !starts || first.ends_with_newline {
            continue;
        }
        let line: String = first.row.glyphs.iter().map(|g| g.chr).collect();
        let Some(at) = line.find('P').map(|b| line[..b].chars().count()) else {
            continue;
        };
        let text_x = first.pos.x + first.row.glyphs[at].pos.x;
        let wrap_x = next.pos.x + next.row.glyphs[0].pos.x;
        assert!(
            (wrap_x - text_x).abs() < 0.5,
            "{line:?}: wrapped row starts at {wrap_x}, its text at {text_x}"
        );
        checked += 1;
    }
    assert_eq!(checked, 3, "rows: {}", g.rows.len());
}

/// Presses the primary button at `p` over the document view (in `mode`, a
/// 900 by 700 window) and says whether the app asked to drag the window.
fn press_drags(mode: Mode, p: egui::Pos2) -> bool {
    press_drags_with(mode, p, crate::settings::CopyButton::Bar)
}

fn press_drags_with(mode: Mode, p: egui::Pos2, copy_button: crate::settings::CopyButton) -> bool {
    press_at(mode, p, copy_button, egui::PointerButton::Primary).0
}

/// Presses and releases `button` at `p`; says whether the window was asked to
/// drag and whether a menu is open after.
fn press_at(
    mode: Mode,
    p: egui::Pos2,
    copy_button: crate::settings::CopyButton,
    button: egui::PointerButton,
) -> (bool, bool) {
    let ctx = egui::Context::default();
    fonts::install(&ctx, None, None);
    let mut doc = Document::new_untitled(mode);
    doc.text = sample(40);
    let settings = Settings {
        copy_button,
        ..Settings::default()
    };
    let pal = crate::theme::builtin(&settings.theme);
    let mut toast = Toast::default();
    let mut dragged = false;
    let press = |pressed| egui::Event::PointerButton {
        pos: p,
        button,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let frames = [
        vec![],
        vec![egui::Event::PointerMoved(p)],
        vec![press(true)],
        vec![press(false)],
        vec![],
    ];
    for events in frames {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 700.0),
            )),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let mut env = Env {
                        pal: &pal,
                        settings: &settings,
                        toast: &mut toast,
                        find_highlight: None,
                        find_scroll: false,
                    };
                    show(ui, &mut doc, &mut env);
                });
        });
        out.textures_delta.clear();
        dragged |= out.viewport_output.values().any(|v| {
            v.commands
                .iter()
                .any(|c| matches!(c, egui::ViewportCommand::StartDrag))
        });
    }
    (dragged, egui::Popup::is_any_open(&ctx))
}

/// R-M2: a right-click on the text opens the menu in every mode.
#[test]
fn a_right_click_on_the_text_opens_the_menu() {
    let bar = crate::settings::CopyButton::Bar;
    let right = egui::PointerButton::Secondary;
    for (mode, p) in [
        (Mode::Source, egui::pos2(100.0, 300.0)),
        (Mode::Live, egui::pos2(450.0, 120.0)),
        (Mode::Read, egui::pos2(450.0, 120.0)),
    ] {
        assert!(press_at(mode, p, bar, right).1, "{mode:?}: no menu");
    }
}

/// Final review F1: in Read, a right-click on text outside the selection
/// moves the caret there before the menu opens, so its checks describe the
/// text under the pointer (the caret was in bold; Bold stayed checked).
#[test]
fn a_right_click_in_read_moves_the_caret_to_the_click() {
    let text = "Some **bold** words.\n\nPlain line here.\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, text.find("bold").unwrap() + 2);
    let target = text.find("line").unwrap() + 1;
    let pos = read_char_pos(&w, &d, target);
    let right = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    // A quick click arrives as press and release in one frame, as the
    // driven window saw it.
    w.run(&mut d, vec![egui::Event::PointerMoved(pos)]);
    w.run(&mut d, vec![right(true), right(false)]);
    w.run(&mut d, vec![]);
    assert!(egui::Popup::is_any_open(&w.ctx), "no menu");
    let at = w.caret_at(&d).expect("no caret");
    assert!(
        (target - 1..=target + 1).contains(&at),
        "the caret stayed at {at}, not at the click ({target})"
    );
}

/// Final review G1: a right-click past a line's last character, or on an
/// empty line, moves the caret to the nearest position as a left click
/// does, in every view (it stayed at the old caret, so the menu's checks
/// described other text).
#[test]
fn a_right_click_past_a_line_end_moves_the_caret() {
    let text = "Some **bold** words.\n\nPlain line here.\n\nEnd.\n";
    let line_end = text.find("here.").unwrap() + "here.".len();
    let blank = text.find("words.").unwrap() + "words.\n".len();
    for mode in [Mode::Read, Mode::Live, Mode::Source] {
        for (target, dx, what) in [(line_end, 120.0, "past the end"), (blank, 40.0, "empty")] {
            if mode == Mode::Read && what == "empty" {
                continue; // Read draws no blank line to click on.
            }
            let mut w = Win::new();
            w.step = 0.05;
            let mut d = Document::new_untitled(mode);
            d.text = text.into();
            w.caret(&mut d, text.find("bold").unwrap() + 2);
            let id = super::editor_id(&d);
            let rect = w.ctx.read_response(id).expect("no editor").rect;
            let g = match mode {
                Mode::Read => super::read::edit::last_galley(&w.ctx, d.id),
                Mode::Live => super::live::last_galley(&w.ctx, super::live::Flavor::Live),
                Mode::Source => super::live::last_galley(&w.ctx, super::live::Flavor::Source),
            }
            .unwrap();
            let c = g.pos_from_cursor(egui::text::CCursor::new(target));
            let pos = rect.min + c.left_center().to_vec2() + egui::vec2(dx, 0.0);
            let right = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            w.run(&mut d, vec![egui::Event::PointerMoved(pos)]);
            w.run(&mut d, vec![right(true), right(false)]);
            w.run(&mut d, vec![]);
            assert!(egui::Popup::is_any_open(&w.ctx), "{mode:?} {what}: no menu");
            assert_eq!(w.caret_at(&d), Some(target), "{mode:?} {what}");
        }
    }
}

/// R-K2: the margins beside the text column move the window in every mode;
/// the column itself, the copy control and the scroll bar do not.
#[test]
fn a_press_in_the_margin_drags_the_window() {
    let p = egui::pos2;
    for mode in [Mode::Read, Mode::Live] {
        assert!(press_drags(mode, p(40.0, 300.0)), "{mode:?} left margin");
        assert!(press_drags(mode, p(860.0, 300.0)), "{mode:?} right margin");
        assert!(!press_drags(mode, p(450.0, 120.0)), "{mode:?} column");
    }
    // Source fills the width; its margin is the edge inset.
    assert!(press_drags(Mode::Source, p(2.0, 300.0)), "Source margin");
    assert!(!press_drags(Mode::Source, p(450.0, 40.0)), "Source column");
    // The copy control and the scroll bar strip keep their own presses.
    let copy = super::copy_rect(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(900.0, 700.0),
    ));
    let page = crate::settings::CopyButton::Page;
    assert!(
        !press_drags_with(Mode::Read, copy.center(), page),
        "copy control"
    );
    // With Copy in the bar (R-K4) that corner is margin like the rest.
    assert!(press_drags(Mode::Read, copy.center()), "no page copy");
    assert!(!press_drags(Mode::Read, p(895.0, 300.0)), "scroll bar");
}

/// A headless window for one document, run frame by frame with input.
struct Win {
    ctx: egui::Context,
    settings: Settings,
    time: f64,
    /// Seconds per frame: a click must release within egui's click time.
    step: f64,
    /// URLs the app asked to open.
    opened: Vec<String>,
    /// Text the app put on the clipboard.
    copied: Vec<String>,
    /// The current find match, as the find bar passes it.
    find: Option<std::ops::Range<usize>>,
    /// The next frame jumps to `find`, as the bar's Enter does.
    jump: bool,
    /// The window's size.
    size: egui::Vec2,
    /// A bar of this height above (true) or below the page, as the app's.
    bar: Option<(bool, f32)>,
}

impl Win {
    fn new() -> Self {
        let ctx = egui::Context::default();
        fonts::install(&ctx, None, None);
        Win {
            ctx,
            settings: Settings::default(),
            time: 0.0,
            step: 1.0,
            opened: Vec::new(),
            copied: Vec::new(),
            find: None,
            jump: false,
            size: egui::vec2(900.0, 700.0),
            bar: None,
        }
    }

    /// One frame with `events`; returns what was painted.
    fn run(
        &mut self,
        doc: &mut Document,
        events: Vec<egui::Event>,
    ) -> Vec<egui::epaint::ClippedShape> {
        self.time += self.step;
        let pal = crate::theme::builtin(&self.settings.theme);
        let mut toast = Toast::default();
        let settings = &self.settings;
        let find = self.find.clone();
        let jump = std::mem::take(&mut self.jump);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let bar = self.bar;
        let mut out = self.ctx.run_ui(input, |ui| {
            if let Some((top, h)) = bar {
                let panel = if top {
                    egui::Panel::top("bar")
                } else {
                    egui::Panel::bottom("bar")
                };
                panel
                    .exact_size(h)
                    .resizable(false)
                    .show_separator_line(false)
                    .show(ui, |_| {});
            }
            egui::CentralPanel::default().show(ui, |ui| {
                let mut env = Env {
                    pal: &pal,
                    settings,
                    toast: &mut toast,
                    find_highlight: find.clone(),
                    find_scroll: jump,
                };
                show(ui, doc, &mut env);
            });
        });
        for c in &out.platform_output.commands {
            match c {
                egui::OutputCommand::OpenUrl(u) => self.opened.push(u.url.clone()),
                egui::OutputCommand::CopyText(t) => self.copied.push(t.clone()),
                _ => {}
            }
        }
        out.textures_delta.clear();
        out.shapes
    }

    /// Puts the caret at char `at` of the tab's editor and focuses it.
    fn caret(&mut self, doc: &mut Document, at: usize) {
        let id = super::editor_id(doc);
        self.run(doc, vec![]);
        let mut st = egui::text_edit::TextEditState::load(&self.ctx, id).unwrap_or_default();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(at),
        )));
        st.store(&self.ctx, id);
        self.ctx.memory_mut(|m| m.request_focus(id));
        self.run(doc, vec![]);
    }

    /// The caret's char index in the tab's editor.
    fn caret_at(&self, doc: &Document) -> Option<usize> {
        egui::text_edit::TextEditState::load(&self.ctx, super::editor_id(doc))
            .and_then(|s| s.cursor.char_range())
            .map(|r| r.primary.index.0)
    }
}

fn undo_key() -> egui::Event {
    egui::Event::Key {
        key: egui::Key::Z,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    }
}

const READ_DOC: &str = "# Title\n\nSome **bold** words here.\n\n- [ ] a task\n\n| alpha | beta |\n|---|---|\n| one | two |\n\n![pic](pic.png)\n\nThe end.\n";

#[test]
fn typing_in_read_writes_the_markdown() {
    let mut w = Win::new();
    let mut doc = Document::new_untitled(Mode::Read);
    doc.text = READ_DOC.into();
    let at = READ_DOC.find("Some ").unwrap() + 5;
    w.caret(&mut doc, at);
    w.run(&mut doc, vec![egui::Event::Text("very ".into())]);
    w.run(&mut doc, vec![]);
    assert!(
        doc.text.contains("Some very **bold** words"),
        "Read did not take typing: {:?}",
        &doc.text[..40]
    );
    assert!(doc.is_dirty());
}

#[test]
fn undo_in_read_restores_the_markdown() {
    let mut w = Win::new();
    let mut doc = Document::new_untitled(Mode::Read);
    doc.text = READ_DOC.into();
    w.caret(&mut doc, READ_DOC.find("The end").unwrap());
    w.run(&mut doc, vec![egui::Event::Text("Truly. ".into())]);
    for _ in 0..3 {
        w.run(&mut doc, vec![]);
    }
    assert!(doc.text.contains("Truly. The end"), "no edit to undo");
    w.run(&mut doc, vec![undo_key()]);
    w.run(&mut doc, vec![]);
    assert_eq!(doc.text, READ_DOC);
}

#[test]
fn a_click_in_read_puts_the_caret_on_the_clicked_character() {
    let mut w = Win::new();
    let mut doc = Document::new_untitled(Mode::Read);
    doc.text = READ_DOC.into();
    for _ in 0..2 {
        w.run(&mut doc, vec![]);
    }
    let id = super::editor_id(&doc);
    let rect = w.ctx.read_response(id).expect("Read has no editor").rect;
    let g = super::read::edit::last_galley(&w.ctx, doc.id).unwrap();
    // "bold" is drawn without its `**`; aim at the left edge of its "o".
    let o = READ_DOC.find("bold").unwrap() + 1;
    let at = g.pos_from_cursor(egui::text::CCursor::new(o));
    let w_o = g.pos_from_cursor(egui::text::CCursor::new(o + 1)).left() - at.left();
    // The editor has no frame, so its galley sits at its rect.
    let pos = rect.min + at.left_center().to_vec2() + egui::vec2(w_o * 0.25, 0.0);
    let click = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    w.run(&mut doc, vec![egui::Event::PointerMoved(pos), click(true)]);
    w.run(&mut doc, vec![click(false)]);
    assert_eq!(w.caret_at(&doc), Some(o));
}

#[test]
fn read_still_draws_tables_images_and_task_boxes() {
    let dir = tempfile::tempdir().unwrap();
    image::RgbaImage::new(40, 20)
        .save(dir.path().join("pic.png"))
        .unwrap();
    let mut w = Win::new();
    let mut doc = Document::new_untitled(Mode::Read);
    doc.path = Some(dir.path().join("doc.md"));
    doc.text = READ_DOC.into();
    let mut shapes = Vec::new();
    for _ in 0..3 {
        shapes = w.run(&mut doc, vec![]);
    }
    fn walk<'a>(s: &'a egui::Shape, out: &mut Vec<&'a egui::Shape>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            s => out.push(s),
        }
    }
    let mut all = Vec::new();
    shapes.iter().for_each(|c| walk(&c.shape, &mut all));
    let texts: Vec<String> = all
        .iter()
        .filter_map(|s| match s {
            egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    // Table cells are laid out on their own, not as `| alpha | beta |`.
    assert!(
        texts.iter().any(|t| t == "alpha"),
        "no table cell: {texts:?}"
    );
    let image = all.iter().any(|s| match s {
        egui::Shape::Mesh(m) => m.texture_id != egui::TextureId::default(),
        _ => false,
    });
    assert!(image, "image not drawn");
    // The editor holds the source as is; what is drawn instead takes no room.
    let g = super::read::edit::last_galley(&w.ctx, doc.id).unwrap();
    assert_eq!(g.text(), READ_DOC);
    let wide = |s: &str| {
        let a = READ_DOC[..READ_DOC.find(s).unwrap()].chars().count();
        let x = |c| g.pos_from_cursor(egui::text::CCursor::new(c)).left();
        x(a + s.chars().count()) - x(a)
    };
    for hidden in ["| alpha | beta |", "[ ]", "**", "![pic](pic.png)", "# "] {
        assert!(wide(hidden) < 1.0, "{hidden:?} is {} wide", wide(hidden));
    }
    assert!(wide("bold") > 10.0);
}

#[test]
fn the_caret_reveals_its_block_only_and_escape_hides_it_again() {
    let mut w = Win::new();
    w.settings.read_markers = crate::settings::ReadMarkers::CaretBlock;
    let mut doc = Document::new_untitled(Mode::Read);
    doc.text = READ_DOC.into();
    let id = doc.id;
    let width = |w: &Win, s: &str| {
        let g = super::read::edit::last_galley(&w.ctx, id).unwrap();
        let a = READ_DOC[..READ_DOC.find(s).unwrap()].chars().count();
        let x = |c| g.pos_from_cursor(egui::text::CCursor::new(c)).left();
        x(a + s.chars().count()) - x(a)
    };
    w.caret(&mut doc, READ_DOC.find("bold").unwrap());
    w.run(&mut doc, vec![]);
    assert!(
        width(&w, "**") > 2.0,
        "caret's block keeps its markers hidden"
    );
    assert!(width(&w, "# ") < 1.0, "another block was revealed");
    let esc = egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    w.run(&mut doc, vec![esc]);
    w.run(&mut doc, vec![]);
    assert!(width(&w, "**") < 1.0, "Escape left the block revealed");
}

#[test]
fn a_task_box_click_ticks_it_as_one_undo_step() {
    let mut w = Win::new();
    let mut doc = Document::new_untitled(Mode::Read);
    doc.text = READ_DOC.into();
    for _ in 0..2 {
        w.run(&mut doc, vec![]);
    }
    let id = super::editor_id(&doc);
    let rect = w.ctx.read_response(id).unwrap().rect;
    let g = super::read::edit::last_galley(&w.ctx, doc.id).unwrap();
    let line = READ_DOC[..READ_DOC.find("- [ ]").unwrap()].chars().count();
    let row = g.pos_from_cursor(egui::text::CCursor::new(line));
    // The box sits in the list gutter, left of the item's text.
    let gutter = super::read::list_gutter(Settings::default().base_size, 0.0);
    let pos = rect.min + egui::vec2(gutter * 0.45, row.center().y);
    let press = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    w.step = 0.05;
    w.run(&mut doc, vec![egui::Event::PointerMoved(pos), press(true)]);
    w.run(&mut doc, vec![press(false)]);
    w.step = 1.0;
    for _ in 0..2 {
        w.run(&mut doc, vec![]);
    }
    assert!(doc.text.contains("- [x] a task"), "box not ticked");
    w.run(&mut doc, vec![undo_key()]);
    w.run(&mut doc, vec![]);
    assert_eq!(doc.text, READ_DOC);
}

#[test]
fn read_above_the_cap_is_the_read_only_page_with_a_notice() {
    let mut w = Win::new();
    let mut doc = Document::new_untitled(Mode::Read);
    doc.text = cut(sample(40_000), super::read_max() + 1);
    let before = doc.text.clone();
    assert_eq!(
        super::notice(&doc, &Default::default()).as_deref(),
        Some("Editing in Read stops at 256 KB. Switch to Source to edit (Ctrl+Shift+E).")
    );
    // The way out names the chord the person has bound, or none (drive N3).
    let mut keys = crate::config::shortcuts::Shortcuts {
        cycle_mode: vec!["Ctrl+M".parse().unwrap()],
        ..Default::default()
    };
    assert_eq!(
        super::notice(&doc, &keys).as_deref(),
        Some("Editing in Read stops at 256 KB. Switch to Source to edit (Ctrl+M).")
    );
    keys.cycle_mode.clear();
    assert_eq!(
        super::notice(&doc, &keys).as_deref(),
        Some("Editing in Read stops at 256 KB. Switch to Source to edit.")
    );
    w.caret(&mut doc, 10);
    w.run(&mut doc, vec![egui::Event::Text("x".into())]);
    assert_eq!(doc.text, before);
    assert_eq!(super::shown_mode(&doc), Mode::Read);
}

#[test]
fn a_link_opens_on_click_until_its_block_is_revealed() {
    let text = "Go to [the site](https://example.com/) now.\n\nOther.\n";
    let mut w = Win::new();
    w.settings.read_markers = crate::settings::ReadMarkers::CaretBlock;
    let mut doc = Document::new_untitled(Mode::Read);
    doc.text = text.into();
    for _ in 0..2 {
        w.run(&mut doc, vec![]);
    }
    let rect = w.ctx.read_response(super::editor_id(&doc)).unwrap().rect;
    let g = super::read::edit::last_galley(&w.ctx, doc.id).unwrap();
    let at = g.pos_from_cursor(egui::text::CCursor::new(text.find("site").unwrap()));
    let pos = rect.min + at.center().to_vec2();
    let press = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    w.step = 0.05;
    w.run(&mut doc, vec![egui::Event::PointerMoved(pos), press(true)]);
    w.run(&mut doc, vec![press(false)]);
    assert_eq!(w.opened, ["https://example.com/"]);
    // The page stays as it was: nothing revealed, no caret kept.
    assert!(!w.ctx.memory(|m| m.has_focus(super::editor_id(&doc))));
    // In a revealed block a plain click edits instead.
    w.caret(&mut doc, 2);
    w.opened.clear();
    let at = super::read::edit::last_galley(&w.ctx, doc.id)
        .unwrap()
        .pos_from_cursor(egui::text::CCursor::new(text.find("site").unwrap()));
    let pos = rect.min + at.center().to_vec2();
    let press = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    w.run(&mut doc, vec![egui::Event::PointerMoved(pos), press(true)]);
    w.run(&mut doc, vec![press(false)]);
    assert!(
        w.opened.is_empty(),
        "a revealed link opened on a plain click"
    );
}

#[test]
fn read_widens_like_live_for_a_hard_wrapped_document() {
    read_widens(include_str!("../../samples/welcome.md"));
    // The tour's quote is indented more in Read than in Live.
    read_widens(include_str!("../../samples/tour.md"));
}

fn read_widens(text: &str) {
    let ctx = egui::Context::default();
    fonts::install(&ctx, None, None);
    let mut doc = Document::new_untitled(Mode::Live);
    doc.text = text.into();
    let mut live = None;
    for _ in 0..3 {
        live = wide_frame(&ctx, &mut doc, 1600.0);
    }
    let live = live.unwrap().job.wrap.max_width;
    // R-K1b: the switch to Read keeps the column, and no prose line wraps.
    doc.mode = Mode::Read;
    for _ in 0..3 {
        wide_frame(&ctx, &mut doc, 1600.0);
    }
    let g = super::read::edit::last_galley(&ctx, doc.id).unwrap();
    assert!(
        (g.job.wrap.max_width - live).abs() < 1.0,
        "Read column {}, Live column {live}",
        g.job.wrap.max_width
    );
    let rows = g.rows.len();
    let wrapped: Vec<String> = g.rows[..rows - 1]
        .iter()
        .filter(|r| !r.ends_with_newline && r.rect().width() > 1.0)
        .map(|r| r.row.glyphs.iter().map(|g| g.chr).collect())
        .collect();
    assert!(wrapped.is_empty(), "lines wrapped in Read: {wrapped:?}");
}

fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// Puts the caret at the `|` in `doc` (in `mode`), presses `keys` and returns
/// the window, the document and the caret's row in the editor's galley.
fn press(doc: &str, mode: Mode, keys: Vec<egui::Event>) -> (Win, Document, egui::Rect) {
    let mut w = Win::new();
    let mut d = Document::new_untitled(mode);
    let at = doc.find('|').unwrap();
    d.text = doc.replacen('|', "", 1);
    let ch = d.text[..at].chars().count();
    w.caret(&mut d, ch);
    for k in keys {
        w.run(&mut d, vec![k]);
    }
    for _ in 0..2 {
        w.run(&mut d, vec![]);
    }
    let row = match mode {
        Mode::Read => super::read::edit::last_galley(&w.ctx, d.id),
        _ => super::live::last_galley(&w.ctx, super::live::Flavor::Live),
    }
    .map_or(egui::Rect::NOTHING, |g| {
        g.pos_from_cursor(egui::text::CCursor::new(w.caret_at(&d).unwrap()))
    });
    (w, d, row)
}

/// The text with the caret shown as `|`.
fn shown(w: &Win, d: &Document) -> String {
    let at = w.caret_at(d).unwrap();
    let b = d
        .text
        .char_indices()
        .nth(at)
        .map_or(d.text.len(), |(b, _)| b);
    let mut s = d.text.clone();
    s.insert(b, '|');
    s
}

const ENTER: egui::Modifiers = egui::Modifiers::NONE;

#[test]
fn enter_in_read_starts_a_visible_new_paragraph() {
    let body = 16.0 * 1.55 - 1.0;
    // Mid-paragraph: the rest moves to a new row with the caret on it.
    let doc = "# Title\n\nSome |words here.\n\nThe end.\n";
    let (_, _, before) = press(doc, Mode::Read, vec![]);
    let (w, d, row) = press(doc, Mode::Read, vec![key(egui::Key::Enter, ENTER)]);
    assert_eq!(
        shown(&w, &d),
        "# Title\n\nSome \n\n|words here.\n\nThe end.\n"
    );
    assert!(
        row.top() > before.bottom(),
        "the caret did not move down a row"
    );
    assert!(row.height() >= body, "caret row {} high", row.height());
    // At the paragraph's end: an empty line, caret on it, at full height.
    let doc = "Some words here.|\n\nThe end.\n";
    let (w, mut d, row) = press(doc, Mode::Read, vec![key(egui::Key::Enter, ENTER)]);
    assert_eq!(shown(&w, &d), "Some words here.\n\n|\n\nThe end.\n");
    assert!(row.height() >= body, "empty line {} high", row.height());
    // Typing there makes a paragraph; Enter twice never hides the caret.
    let mut w = w;
    w.run(&mut d, vec![egui::Event::Text("x".into())]);
    assert_eq!(d.text, "Some words here.\n\nx\n\nThe end.\n");
    let (_, _, row) = press(
        "Some words here.|\n",
        Mode::Read,
        vec![key(egui::Key::Enter, ENTER), key(egui::Key::Enter, ENTER)],
    );
    assert!(
        row.height() >= body,
        "second empty line {} high",
        row.height()
    );
}

#[test]
fn enter_in_read_continues_and_ends_lists_and_is_plain_in_code() {
    let enter = || key(egui::Key::Enter, ENTER);
    let (w, d, _) = press("- one|\n- two\n", Mode::Read, vec![enter()]);
    assert_eq!(shown(&w, &d), "- one\n- |\n- two\n");
    let (w, d, _) = press(
        "Intro.\n\n- one|\n\nEnd.\n",
        Mode::Read,
        vec![enter(), enter()],
    );
    assert_eq!(shown(&w, &d), "Intro.\n\n- one\n\n|\n\nEnd.\n");
    let (w, d, _) = press("```\nlet |x;\n```\n", Mode::Read, vec![enter()]);
    assert_eq!(shown(&w, &d), "```\nlet \n|x;\n```\n");
    let (w, d, _) = press(
        "One |two.\n",
        Mode::Read,
        vec![key(egui::Key::Enter, egui::Modifiers::SHIFT)],
    );
    assert_eq!(shown(&w, &d), "One \\\n|two.\n");
}

#[test]
fn backspace_in_read_joins_a_block_to_the_one_above() {
    let (w, d, _) = press(
        "One.\n\n|Two.\n",
        Mode::Read,
        vec![key(egui::Key::Backspace, ENTER)],
    );
    assert_eq!(shown(&w, &d), "One.|Two.\n");
}

#[test]
fn enter_in_live_continues_a_list() {
    let (w, d, _) = press(
        "- [x] one|\n",
        Mode::Live,
        vec![key(egui::Key::Enter, ENTER)],
    );
    assert_eq!(shown(&w, &d), "- [x] one\n- [ ] |\n");
}

const SHIFT: egui::Modifiers = egui::Modifiers::SHIFT;

/// R-K1d: Tab on a list item nests it, in every mode,
/// Shift+Tab lifts it back, and the editor keeps the keyboard focus.
#[test]
fn tab_nests_a_list_item_and_shift_tab_lifts_it() {
    for mode in [Mode::Read, Mode::Live, Mode::Source] {
        let tab = key(egui::Key::Tab, ENTER);
        let (w, d, _) = press("- a\n- |b\n", mode, vec![tab.clone()]);
        assert_eq!(shown(&w, &d), "- a\n  - |b\n", "{mode:?}");
        assert!(
            w.ctx.memory(|m| m.has_focus(super::editor_id(&d))),
            "{mode:?} kept focus"
        );
        let (w, d, _) = press(
            "- a\n- b|\n",
            mode,
            vec![tab.clone(), key(egui::Key::Tab, SHIFT)],
        );
        assert_eq!(shown(&w, &d), "- a\n- b|\n", "{mode:?}");
        assert!(
            w.ctx.memory(|m| m.has_focus(super::editor_id(&d))),
            "{mode:?} kept focus"
        );
        // One undo step each.
        let (w, d, _) = press("- a\n- |b\n", mode, vec![tab, undo_key()]);
        assert_eq!(d.text, "- a\n- b\n", "{mode:?}");
        drop(w);
    }
}

/// R-K1d: Read draws the nested item to the right of its parent.
#[test]
fn read_shows_a_tabbed_item_nested() {
    let (w, d, _) = press("- a\n- |b\n", Mode::Read, vec![key(egui::Key::Tab, ENTER)]);
    let g = super::read::edit::last_galley(&w.ctx, d.id).unwrap();
    let x = |c: char| {
        let i = d.text.chars().position(|x| x == c).unwrap();
        g.pos_from_cursor(egui::text::CCursor::new(i)).left()
    };
    assert!(
        x('b') > x('a') + 10.0,
        "b at {} under a at {}",
        x('b'),
        x('a')
    );
}

/// a11y-edge AE-8: deep nesting stops indenting after a few levels, so the
/// text keeps a readable column instead of one character per line.
#[test]
fn deep_nesting_in_read_stops_indenting() {
    let mut text: String = (0..30)
        .map(|i| format!("{}- level {i}\n", "  ".repeat(i)))
        .collect();
    text.push_str("\nEnd\n");
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text;
    w.run(&mut d, vec![]);
    w.run(&mut d, vec![]);
    let g = super::read::edit::last_galley(&w.ctx, d.id).unwrap();
    let x = |s: &str| {
        let i = d.text[..d.text.find(s).unwrap()].chars().count();
        g.pos_from_cursor(egui::text::CCursor::new(i)).left()
    };
    let gutter = super::read::list_gutter(w.settings.base_size, 0.0);
    let deepest = x("level 29") - x("End");
    assert!(
        deepest <= gutter * 6.5,
        "level 29 is indented {deepest}, past six levels of {gutter}"
    );
    assert!(x("level 3") > x("level 2"), "shallow levels still indent");
}

/// a11y-edge AE-19: an empty code block (a trailing unclosed fence) is at
/// least a line tall, so its Copy control sits inside it.
#[test]
fn an_empty_code_block_holds_its_copy_control() {
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Read);
    d.text = "Text\n\n```\n".into();
    w.run(&mut d, vec![]);
    let shapes = w.run(&mut d, vec![]);
    let pal = crate::theme::builtin(&w.settings.theme);
    let (mut surface, mut copy) = (None, None);
    for s in &shapes {
        flat(&s.shape, &mut |s| match s {
            egui::Shape::Rect(r) if r.fill == pal.code_bg.0 && r.rect.width() > 200.0 => {
                surface = Some(r.rect)
            }
            egui::Shape::Text(t) if t.galley.text() == "Copy" => {
                copy = Some(t.visual_bounding_rect())
            }
            _ => {}
        });
    }
    let (surface, copy) = (surface.expect("no code surface"), copy.expect("no Copy"));
    assert!(
        surface.contains_rect(copy),
        "Copy {copy:?} outside its block {surface:?}"
    );
}

/// R-K1d: a selection across items moves them all; numbered lists renumber.
#[test]
fn tab_moves_every_selected_item_and_renumbers() {
    for mode in [Mode::Read, Mode::Live, Mode::Source] {
        let mut w = Win::new();
        let mut d = Document::new_untitled(mode);
        d.text = "1. a\n2. b\n3. c\n4. d\n".into();
        w.caret(&mut d, 0);
        let id = super::editor_id(&d);
        let mut st = egui::text_edit::TextEditState::load(&w.ctx, id).unwrap();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(6),
            egui::text::CCursor::new(11),
        )));
        st.store(&w.ctx, id);
        w.run(&mut d, vec![key(egui::Key::Tab, ENTER)]);
        assert_eq!(d.text, "1. a\n   1. b\n   2. c\n2. d\n", "{mode:?}");
    }
}

/// R-K1d: Backspace at the start of a nested item's text lifts it first.
#[test]
fn backspace_lifts_a_nested_item_first() {
    for mode in [Mode::Read, Mode::Live] {
        let (w, d, _) = press(
            "- a\n  - |b\n",
            mode,
            vec![key(egui::Key::Backspace, ENTER)],
        );
        assert_eq!(shown(&w, &d), "- a\n- |b\n", "{mode:?}");
    }
}

/// R-K1d: outside a list, Tab writes spaces in Source and Live, does nothing
/// visible in a Read paragraph, indents code in Read, and never moves focus.
#[test]
fn tab_outside_a_list_keeps_focus() {
    let tab = || key(egui::Key::Tab, ENTER);
    for (mode, doc, want) in [
        (Mode::Source, "ab|c\n", "ab    |c\n"),
        (Mode::Live, "ab|c\n", "ab    |c\n"),
        (Mode::Read, "ab|c\n", "ab|c\n"),
        (Mode::Read, "```\n|x\n```\n", "```\n    |x\n```\n"),
        (Mode::Read, "- |a\n", "- |a\n"),
    ] {
        let (w, d, _) = press(doc, mode, vec![tab()]);
        assert_eq!(shown(&w, &d), want, "{mode:?}");
        assert!(
            w.ctx.memory(|m| m.has_focus(super::editor_id(&d))),
            "{mode:?}"
        );
    }
}

/// R-K1e, so making a list just works: typing a list marker in Read turns
/// the line into a list item at
/// once, caret or not, and the list goes on with Enter and nests with Tab.
#[test]
fn typing_a_marker_in_read_makes_a_list_at_once() {
    let t = |s: &str| egui::Event::Text(s.into());
    for (m, bullet, nested) in [
        ("- ", true, "  - "),
        ("* ", true, "  * "),
        ("1. ", false, "   1. "),
        ("- [ ] ", true, "  - [ ] "),
    ] {
        let mut keys = vec![key(egui::Key::Enter, ENTER)];
        keys.extend(m.chars().map(|c| t(&c.to_string())));
        let (w, d, row) = press("Para.|\n", Mode::Read, keys.clone());
        assert_eq!(shown(&w, &d), format!("Para.\n\n{m}|\n"), "{m:?}");
        let g = super::read::edit::last_galley(&w.ctx, d.id).unwrap();
        let line = g
            .rows
            .iter()
            .find(|r| r.rect().top() >= row.top() - 1.0)
            .unwrap();
        if bullet {
            let seen: String = line
                .row
                .glyphs
                .iter()
                .filter(|g| g.size().x > 1.0)
                .map(|g| g.chr)
                .collect();
            assert_eq!(seen.trim(), "", "{m:?}: the marker shows as {seen:?}");
        }
        // The caret sits where the item's text will start.
        keys.push(t("item"));
        let (w2, d2, _) = press("Para.|\n", Mode::Read, keys.clone());
        let g2 = super::read::edit::last_galley(&w2.ctx, d2.id).unwrap();
        let i = d2.text.find("item").unwrap();
        let ix = g2.pos_from_cursor(egui::text::CCursor::new(i)).left();
        assert!(
            (row.left() - ix).abs() < 1.0,
            "{m:?}: caret {} text {ix}",
            row.left()
        );
        // Enter continues the list, Tab nests the new item.
        keys.extend([
            key(egui::Key::Enter, ENTER),
            t("next"),
            key(egui::Key::Tab, ENTER),
        ]);
        let (w3, d3, _) = press("Para.|\n", Mode::Read, keys);
        assert_eq!(
            shown(&w3, &d3),
            format!("Para.\n\n{m}item\n{nested}next|\n"),
            "{m:?}"
        );
    }
}

/// R-K1e: the hidden marker is not a caret stop, and Backspace at the start
/// of a top-level item's text turns it back into a paragraph.
#[test]
fn read_list_markers_take_no_caret_stop() {
    let left = || key(egui::Key::ArrowLeft, ENTER);
    let (w, d, _) = press("- one\n- |two\n", Mode::Read, vec![left()]);
    assert_eq!(shown(&w, &d), "- one|\n- two\n");
    let right = || key(egui::Key::ArrowRight, ENTER);
    let (w, d, _) = press("- one|\n- two\n", Mode::Read, vec![right()]);
    assert_eq!(shown(&w, &d), "- one\n- |two\n");
    let (w, d, _) = press(
        "Para.\n\n- |item\n",
        Mode::Read,
        vec![key(egui::Key::Backspace, ENTER)],
    );
    assert_eq!(shown(&w, &d), "Para.\n\n|item\n");
}

/// R-M5: a middle press on the page, then the pointer below the anchor,
/// scrolls down over frames; a key ends it; the caret never moves.
#[test]
fn middle_click_autoscroll_scrolls_and_a_key_ends_it() {
    let ctx = egui::Context::default();
    fonts::install(&ctx, None, None);
    let mut doc = Document::new_untitled(Mode::Source);
    doc.text = sample(400);
    let settings = Settings::default();
    let pal = crate::theme::builtin(&settings.theme);
    let mut toast = Toast::default();
    let mut run = |events: Vec<egui::Event>, doc: &mut Document| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 700.0),
            )),
            events,
            predicted_dt: 1.0 / 60.0,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let mut env = Env {
                        pal: &pal,
                        settings: &settings,
                        toast: &mut toast,
                        find_highlight: None,
                        find_scroll: false,
                    };
                    show(ui, doc, &mut env);
                });
        });
        out.textures_delta.clear();
    };
    let id = super::editor_id(&doc);
    let caret = |ctx: &egui::Context| {
        egui::text_edit::TextEditState::load(ctx, id).and_then(|s| s.cursor.char_range())
    };
    run(vec![], &mut doc);
    let a = egui::pos2(300.0, 300.0);
    let middle = |pressed| egui::Event::PointerButton {
        pos: a,
        button: egui::PointerButton::Middle,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    run(vec![egui::Event::PointerMoved(a)], &mut doc);
    let before = caret(&ctx);
    run(vec![middle(true)], &mut doc);
    run(vec![middle(false)], &mut doc);
    assert_eq!(caret(&ctx), before, "the press moved the caret");
    let below = egui::pos2(300.0, 420.0);
    run(vec![egui::Event::PointerMoved(below)], &mut doc);
    let start = doc.scroll;
    for _ in 0..30 {
        run(vec![], &mut doc);
    }
    let moved = doc.scroll - start;
    assert!(moved > 100.0, "scrolled {moved}");
    assert_eq!(caret(&ctx), before, "autoscroll moved the caret");
    let key = egui::Event::Key {
        key: egui::Key::ArrowDown,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    run(vec![key], &mut doc);
    run(vec![], &mut doc);
    let stopped = doc.scroll;
    for _ in 0..10 {
        run(vec![], &mut doc);
    }
    assert_eq!(doc.scroll, stopped, "still scrolling after a key");
}

/// R-K1c, so lists cannot be broken by Enter: Enter on an
/// empty nested item lifts it a level, and on an empty top-level item ends
/// the list, so pressing Enter again and again never makes a run of empty
/// items. Source has no list continuation at all.
#[test]
fn enter_on_empty_items_lifts_then_ends_the_list() {
    let e = || key(egui::Key::Enter, ENTER);
    let t = |s: &str| egui::Event::Text(s.into());
    for mode in [Mode::Read, Mode::Live] {
        let doc = "- Top\n  - Man this is neat|\n- This is a cool thing\n";
        let (w, d, _) = press(doc, mode, vec![e()]);
        assert_eq!(
            shown(&w, &d),
            "- Top\n  - Man this is neat\n  - |\n- This is a cool thing\n",
            "{mode:?}"
        );
        let (w, d, _) = press(doc, mode, vec![e(), e()]);
        assert_eq!(
            shown(&w, &d),
            "- Top\n  - Man this is neat\n- |\n- This is a cool thing\n",
            "{mode:?} empty nested item lifts"
        );
        let (w, d, _) = press(doc, mode, vec![e(), e(), e(), t("x")]);
        assert!(
            !shown(&w, &d).contains("- x"),
            "{mode:?} empty top item ends the list: {:?}",
            shown(&w, &d)
        );
        let (w, d, _) = press("- a|\n", mode, vec![e(), e(), e(), e()]);
        assert_eq!(
            d.text.matches("- ").count(),
            1,
            "{mode:?}: {:?}",
            shown(&w, &d)
        );
    }
    let (w, d, _) = press("- a|\n", Mode::Source, vec![e(), e()]);
    assert_eq!(shown(&w, &d), "- a\n\n|\n");
}

/// Seen in a Read capture: an empty item is a full row with its own
/// bullet, never a zero-height row whose bullet lands on the next one.
#[test]
fn empty_items_in_read_keep_their_rows() {
    let doc = "- one\n- \n  - \n- |two\n";
    let (w, d, _) = press(doc, Mode::Read, vec![]);
    let g = super::read::edit::last_galley(&w.ctx, d.id).unwrap();
    let starts: Vec<usize> = [0, 6, 9, 14]
        .iter()
        .map(|b| d.text[..*b].chars().count())
        .collect();
    let ys: Vec<f32> = starts
        .iter()
        .map(|&c| g.pos_from_cursor(egui::text::CCursor::new(c + 2)).top())
        .collect();
    let body = 16.0;
    for pair in ys.windows(2) {
        assert!(pair[1] - pair[0] >= body, "rows {ys:?}");
    }
}

/// R-A9, so tables read cleanly: Live lays a table's rows out in the
/// code font, so a table written with aligned pipes shows them aligned.
#[test]
fn live_table_pipes_line_up() {
    let table = "| Mode   | What it shows                  |\n|--------|--------------------------------|\n| Source | The Markdown as typed          |\n| Live   | The editor, styled as you type |\n";
    let doc = format!("Some text.\n\n{table}\nAfter.\n");
    for mode in [Mode::Live, Mode::Read] {
        let mut w = Win::new();
        let mut d = Document::new_untitled(mode);
        d.text = doc.clone();
        // In Read the caret's block (the table) shows its source.
        w.caret(&mut d, doc.find("Source").unwrap());
        w.run(&mut d, vec![]);
        let g = match mode {
            Mode::Read => super::read::edit::last_galley(&w.ctx, d.id),
            _ => super::live::last_galley(&w.ctx, super::live::Flavor::Live),
        }
        .unwrap();
        let start = d.text[..doc.find(table).unwrap()].chars().count();
        let mut cols: Vec<Vec<f32>> = Vec::new();
        let mut i = start;
        for line in table.lines() {
            let xs: Vec<f32> = line
                .char_indices()
                .filter(|(_, c)| *c == '|')
                .map(|(b, _)| {
                    let c = i + line[..b].chars().count();
                    g.pos_from_cursor(egui::text::CCursor::new(c)).left()
                })
                .collect();
            cols.push(xs);
            i += line.chars().count() + 1;
        }
        for row in &cols[1..] {
            for (a, b) in cols[0].iter().zip(row) {
                assert!((a - b).abs() < 1.0, "{mode:?}: pipes at {:?}", cols);
            }
        }
    }
}

/// R-M6, so the caret matches the text it sits in: the caret spans the font
/// at the caret, body or
/// heading, not the whole line.
#[test]
fn the_caret_is_sized_to_its_text() {
    let doc = "Body text here.\n\n# Heading here\n";
    for mode in [Mode::Live, Mode::Read, Mode::Source] {
        for at in [doc.find("text").unwrap(), doc.find("ding").unwrap()] {
            let mut w = Win::new();
            w.step = 0.05;
            w.settings.caret_blink = false;
            let mut d = Document::new_untitled(mode);
            d.text = doc.into();
            w.caret(&mut d, at);
            let shapes = w.run(&mut d, vec![]);
            let g = match mode {
                Mode::Read => super::read::edit::last_galley(&w.ctx, d.id),
                Mode::Live => super::live::last_galley(&w.ctx, super::live::Flavor::Live),
                Mode::Source => super::live::last_galley(&w.ctx, super::live::Flavor::Source),
            }
            .unwrap();
            let mut start = 0;
            let mut glyph = None;
            for r in &g.rows {
                let n = r.char_count_including_newline().0;
                if at < start + n {
                    glyph = r.row.glyphs.get(at - start);
                    break;
                }
                start += n;
            }
            let glyph = glyph.unwrap();
            let want = glyph.font_height;
            let carets: Vec<f32> = shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::LineSegment { points, stroke }
                        if points[0].x == points[1].x && stroke.width > 0.0 =>
                    {
                        Some((points[1].y - points[0].y).abs())
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(carets.len(), 1, "{mode:?}: {carets:?}");
            assert!(
                (carets[0] - want).abs() <= want * 0.1,
                "{mode:?} at {at}: caret {} for text {want}",
                carets[0]
            );
        }
    }
}

/// Widths of the glyphs of `c` in the last Read galley.
fn glyph_widths(w: &Win, d: &Document, c: char) -> Vec<f32> {
    let g = super::read::edit::last_galley(&w.ctx, d.id).unwrap();
    g.rows
        .iter()
        .flat_map(|r| r.row.glyphs.iter())
        .filter(|g| g.chr == c)
        .map(|g| g.size().x)
        .collect()
}

/// R-K1f and R-K1h: by default Read never shows a marker, caret or not;
/// `read_markers: "caret_block"` keeps R-K1a's reveal of the caret's block.
#[test]
fn read_markers_never_show_unless_set_to_the_caret_block() {
    let doc = "Some **bo|ld** words.\n";
    let (w, d, _) = press(doc, Mode::Read, vec![]);
    let stars = glyph_widths(&w, &d, '*');
    assert!(stars.iter().all(|x| *x < 1.0), "stars shown: {stars:?}");
    let mut w = Win::new();
    w.settings.read_markers = crate::settings::ReadMarkers::CaretBlock;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = doc.replacen('|', "", 1);
    w.caret(&mut d, doc.find('|').unwrap());
    w.run(&mut d, vec![]);
    let stars = glyph_widths(&w, &d, '*');
    assert!(stars.iter().all(|x| *x > 1.0), "stars hidden: {stars:?}");
}

/// R-K1f: no key stops on what Read does not show. Walking a line with Right
/// moves the caret every press, and as many presses as there are visible
/// characters reach the end.
#[test]
fn arrow_keys_never_stop_on_a_hidden_marker() {
    for doc in [
        "Some **bold** and *it* and `code` and [a link](https://example.com/) and ~~gone~~.\n",
        "# Heading here\n",
        "> quoted *words*\n",
    ] {
        let mut w = Win::new();
        let mut d = Document::new_untitled(Mode::Read);
        d.text = doc.into();
        w.caret(&mut d, 0);
        let (ctx, id) = (w.ctx.clone(), d.id);
        let g = || super::read::edit::last_galley(&ctx, id).unwrap();
        let visible = g()
            .rows
            .iter()
            .flat_map(|r| r.row.glyphs.iter())
            .filter(|g| g.size().x > 1.0)
            .count();
        let mut last = g().pos_from_cursor(egui::text::CCursor::new(0)).left();
        // Line start: the caret sits before the first visible character.
        let mut steps = 0;
        loop {
            let before = w.caret_at(&d).unwrap();
            w.run(&mut d, vec![key(egui::Key::ArrowRight, ENTER)]);
            let at = w.caret_at(&d).unwrap();
            if d.text[..d.text.char_indices().nth(at).map_or(d.text.len(), |c| c.0)].ends_with('\n')
                || at == before
            {
                break;
            }
            steps += 1;
            let x = g().pos_from_cursor(egui::text::CCursor::new(at)).left();
            assert!(
                x > last + 1.0,
                "{doc:?}: Right to char {at} did not move ({x})"
            );
            last = x;
        }
        assert_eq!(steps, visible, "{doc:?}");
    }
}

/// R-K1g (8): Shift+Right extends the selection by one visible character
/// each press, never onto a hidden marker.
#[test]
fn shift_arrows_never_stop_on_a_hidden_marker() {
    let doc = "Some **bold** and [a link](https://example.com/) and `code`.\n";
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Read);
    d.text = doc.into();
    w.caret(&mut d, 0);
    let (ctx, id) = (w.ctx.clone(), d.id);
    let g = || super::read::edit::last_galley(&ctx, id).unwrap();
    let visible = g()
        .rows
        .iter()
        .flat_map(|r| r.row.glyphs.iter())
        .filter(|g| g.size().x > 1.0)
        .count();
    let mut last = g().pos_from_cursor(egui::text::CCursor::new(0)).left();
    let mut steps = 0;
    loop {
        let before = w.caret_at(&d).unwrap();
        w.run(
            &mut d,
            vec![key(egui::Key::ArrowRight, egui::Modifiers::SHIFT)],
        );
        let at = w.caret_at(&d).unwrap();
        let past_line = d.text.chars().nth(at.wrapping_sub(1)) == Some('\n');
        if at == before || past_line {
            break;
        }
        let x = g().pos_from_cursor(egui::text::CCursor::new(at)).left();
        assert!(
            x > last + 1.0,
            "Shift+Right to char {at} did not move ({x})"
        );
        last = x;
        steps += 1;
    }
    assert_eq!(steps, visible);
    let sel = egui::text_edit::TextEditState::load(&w.ctx, super::editor_id(&d))
        .and_then(|s| s.cursor.char_range())
        .unwrap();
    assert_eq!(sel.secondary.index.0, 0, "the anchor moved");
}

/// Visible characters in the last Read galley (glyphs wider than a pixel).
fn seen(w: &Win, d: &Document) -> String {
    let g = super::read::edit::last_galley(&w.ctx, d.id).unwrap();
    g.rows
        .iter()
        .flat_map(|r| r.row.glyphs.iter())
        .filter(|g| g.size().x > 1.0)
        .map(|g| g.chr)
        .collect()
}

/// R-K1g (3)(c), (d): Ctrl+B with no selection writes nothing; the typed
/// run then comes out bold, spaces included, and no keystroke shows a star.
#[test]
fn bold_with_no_selection_waits_for_typing() {
    use crate::markdown::format::{Command, Inline};
    use crate::settings::ReadMarkers;
    let bold = Command::Inline(Inline::Bold);
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Read);
    d.text = "Say \n".into();
    w.caret(&mut d, 4);
    let words = super::format::run(&w.ctx, &mut d, bold, ReadMarkers::Never);
    assert_eq!(d.text, "Say \n", "the toggle wrote nothing");
    assert_eq!(words.unwrap().as_deref(), Some("Bold on"));
    for c in ["a", " ", "b"] {
        w.run(&mut d, vec![egui::Event::Text(c.into())]);
        w.run(&mut d, vec![]);
        assert!(
            !seen(&w, &d).contains('*'),
            "a star shows after {c:?}: {:?}",
            d.text
        );
    }
    assert_eq!(shown(&w, &d), "Say **a b|**\n");
    // In the middle of bold, the pending state splits the run.
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Read);
    d.text = "**abcd**\n".into();
    w.caret(&mut d, 4);
    let _ = super::format::run(&w.ctx, &mut d, bold, ReadMarkers::Never);
    w.run(&mut d, vec![egui::Event::Text("x".into())]);
    assert_eq!(d.text, "**ab**x**cd**\n");
    // Moving the caret drops a pending format.
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Read);
    d.text = "ab\n".into();
    w.caret(&mut d, 2);
    let _ = super::format::run(&w.ctx, &mut d, bold, ReadMarkers::Never);
    w.run(&mut d, vec![key(egui::Key::ArrowLeft, ENTER)]);
    w.run(&mut d, vec![egui::Event::Text("x".into())]);
    assert_eq!(d.text, "axb\n");
}

/// R-K1g (3)(c) at an edge, and Ctrl+Enter on a task.
#[test]
fn bold_at_an_edge_crosses_and_ctrl_enter_ticks() {
    use crate::markdown::format::{Command, Inline};
    use crate::settings::ReadMarkers;
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Read);
    d.text = "x **bo** y\n".into();
    // The end of bold: the caret rests inside, so typing continues bold.
    w.caret(&mut d, 6);
    w.run(&mut d, vec![egui::Event::Text("z".into())]);
    assert_eq!(d.text, "x **boz** y\n");
    let words = super::format::run(
        &w.ctx,
        &mut d,
        Command::Inline(Inline::Bold),
        ReadMarkers::Never,
    );
    assert_eq!(words.unwrap().as_deref(), Some("Bold off"));
    w.run(&mut d, vec![egui::Event::Text("q".into())]);
    assert_eq!(d.text, "x **boz**q y\n");
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Read);
    d.text = "- [ ] task\n".into();
    w.caret(&mut d, 8);
    let _ = super::format::run(&w.ctx, &mut d, Command::ToggleTask, ReadMarkers::Never);
    assert_eq!(d.text, "- [x] task\n");
    let _ = super::format::run(&w.ctx, &mut d, Command::ToggleTask, ReadMarkers::Never);
    assert_eq!(d.text, "- [ ] task\n");
}

/// R-K1g (3)(e): Backspace removes the visible character before the caret,
/// never a marker byte, and the last character of a run takes its pair.
#[test]
fn backspace_never_eats_a_marker() {
    let bs = || key(egui::Key::Backspace, ENTER);
    let (w, d, _) = press("**b|old** x\n", Mode::Read, vec![bs()]);
    assert_eq!(shown(&w, &d), "**|old** x\n");
    let (w, d, _) = press("a **b**| x\n", Mode::Read, vec![bs()]);
    assert_eq!(shown(&w, &d), "a | x\n");
    let (w, d, _) = press("**bold** |x\n", Mode::Read, vec![bs()]);
    assert_eq!(shown(&w, &d), "**bold**|x\n");
    let del = || key(egui::Key::Delete, ENTER);
    let (w, d, _) = press("a |**b** x\n", Mode::Read, vec![del()]);
    assert_eq!(shown(&w, &d), "a | x\n");
    let (w, d, _) = press("**bo|**ld\n", Mode::Read, vec![del()]);
    assert_eq!(shown(&w, &d), "**bo|**d\n");
}

/// R-K1g (3)(e)(f): in Read, Backspace at a heading's or quote's text start
/// removes the format, and Enter on an empty quoted line ends the quote.
#[test]
fn read_backspace_unformats_and_enter_leaves_a_quote() {
    let bs = || key(egui::Key::Backspace, ENTER);
    let (w, d, _) = press("Para.\n\n# |Title\n", Mode::Read, vec![bs()]);
    assert_eq!(shown(&w, &d), "Para.\n\n|Title\n");
    let (w, d, _) = press("Para.\n\n> |quote\n", Mode::Read, vec![bs()]);
    assert_eq!(shown(&w, &d), "Para.\n\n|quote\n");
    let enter = || key(egui::Key::Enter, ENTER);
    let (w, d, _) = press("> a|\n", Mode::Read, vec![enter(), enter()]);
    assert_eq!(shown(&w, &d), "> a\n\n|\n");
}

/// R-K1g (3)(b): the caret rests outside a link, so typing at its end never
/// extends it; it still continues a run the link sits in.
#[test]
fn the_caret_rests_outside_a_link() {
    let left = || key(egui::Key::ArrowLeft, ENTER);
    let right = || key(egui::Key::ArrowRight, ENTER);
    let (w, d, _) = press("see [docs](u) |x\n", Mode::Read, vec![left()]);
    assert_eq!(shown(&w, &d), "see [docs](u)| x\n");
    let (w, d, _) = press("see [do|cs](u) x\n", Mode::Read, vec![right(), right()]);
    assert_eq!(shown(&w, &d), "see [docs](u)| x\n");
    let (w, d, _) = press("**see [do|cs](u)** x\n", Mode::Read, vec![right(), right()]);
    assert_eq!(shown(&w, &d), "**see [docs](u)|** x\n");
}

/// R-K1g (3)(f): Down from the last line of a closing code block adds a
/// paragraph after it; Down in the middle of a document only moves.
#[test]
fn down_past_a_closing_code_block_adds_a_paragraph() {
    let down = || key(egui::Key::ArrowDown, ENTER);
    let (w, d, _) = press("Para.\n\n```\nx|\n```\n", Mode::Read, vec![down()]);
    assert_eq!(shown(&w, &d), "Para.\n\n```\nx\n```\n\n|");
    let (w, d, _) = press("|Para.\n\nnext\n", Mode::Read, vec![down()]);
    assert_eq!(d.text, "Para.\n\nnext\n");
    drop(w);
}

/// R-Q4e: Read underlines links solidly, in the full link colour, just under
/// the baseline (R-Q4h), not at the font box bottom where epaint puts it.
#[test]
fn read_underlines_links_solidly_near_the_baseline() {
    let mut w = Win::new();
    let mut doc = Document::new_untitled(Mode::Read);
    doc.text = "A [link](https://example.com) here.\n".into();
    for _ in 0..2 {
        w.run(&mut doc, vec![]);
    }
    let g = super::read::edit::last_galley(&w.ctx, doc.id).unwrap();
    let lines = super::read::link_lines(&g);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let (a, b, color) = lines[0];
    let pal = crate::theme::builtin(&crate::settings::Settings::default().theme);
    assert_eq!(color, pal.syntax.link.0, "full link colour");
    let size = crate::settings::Settings::default().base_size;
    let row = &g.rows[0];
    let base = row.pos.y + row.row.glyphs[3].pos.y;
    assert!(
        a.y > base && a.y - base <= 0.15 * size,
        "{} vs baseline {base}",
        a.y
    );
    assert!(b.x - a.x > 20.0, "covers the word");
}

/// Screen position of char `c` in the Read editor (its left centre, nudged in).
fn read_char_pos(w: &Win, d: &Document, c: usize) -> egui::Pos2 {
    let id = super::editor_id(d);
    let rect = w.ctx.read_response(id).expect("Read has no editor").rect;
    let g = super::read::edit::last_galley(&w.ctx, d.id).unwrap();
    rect.min
        + g.pos_from_cursor(egui::text::CCursor::new(c))
            .left_center()
            .to_vec2()
        + egui::vec2(2.0, 0.0)
}

fn click_at(pos: egui::Pos2) -> [egui::Event; 2] {
    let b = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    [b(true), b(false)]
}

/// R-K1g (1)(b): a pointer selection in Read brings up the bubble above it,
/// never over it; its Bold makes the selection bold and leaves the focus in
/// the editor; a keyboard selection, a caret move and the setting's "off"
/// bring no bubble.
#[test]
fn a_pointer_selection_in_read_brings_the_bubble() {
    use crate::settings::FormatBubble;
    let start = |off: bool| {
        let mut w = Win::new();
        w.step = 0.05;
        if off {
            w.settings.format_bubble = FormatBubble::Off;
        }
        let mut d = Document::new_untitled(Mode::Read);
        d.text = "First line.\n\nSome words here.\n".into();
        w.caret(&mut d, 0);
        (w, d)
    };
    let (mut w, mut d) = start(false);
    let p = read_char_pos(&w, &d, "First line.\n\nSome w".chars().count());
    w.run(&mut d, vec![egui::Event::PointerMoved(p)]);
    let [down, up] = click_at(p);
    for e in [down.clone(), up.clone(), down, up] {
        w.run(&mut d, vec![e]);
    }
    w.run(&mut d, vec![]);
    let sel = egui::text_edit::TextEditState::load(&w.ctx, super::editor_id(&d))
        .and_then(|s| s.cursor.char_range())
        .unwrap();
    assert!(!sel.is_empty(), "the double click selected nothing");
    let bubble = super::format::bubble_rect(&w.ctx).expect("no bubble after a pointer selection");
    assert!(
        bubble.bottom() <= p.y - 4.0,
        "the bubble is not above the selection: {bubble:?}"
    );
    // Its first button is Bold.
    let b = egui::pos2(bubble.left() + 14.0, bubble.center().y);
    w.run(&mut d, vec![egui::Event::PointerMoved(b)]);
    let [down, up] = click_at(b);
    w.run(&mut d, vec![down]);
    w.run(&mut d, vec![up]);
    w.run(&mut d, vec![]);
    assert_eq!(d.text, "First line.\n\nSome **words** here.\n");
    assert_eq!(
        w.ctx.memory(|m| m.focused()),
        Some(super::editor_id(&d)),
        "the bubble took the focus"
    );
    // A caret move sends it away.
    w.run(
        &mut d,
        vec![key(egui::Key::ArrowRight, egui::Modifiers::NONE)],
    );
    w.run(&mut d, vec![]);
    assert_eq!(
        super::format::bubble_rect(&w.ctx),
        None,
        "the bubble stayed"
    );
    // A keyboard selection brings none.
    w.run(
        &mut d,
        vec![key(egui::Key::ArrowRight, egui::Modifiers::SHIFT)],
    );
    w.run(&mut d, vec![]);
    assert_eq!(
        super::format::bubble_rect(&w.ctx),
        None,
        "a keyboard selection brought it"
    );
    // "off" never shows it.
    let (mut w, mut d) = start(true);
    let p = read_char_pos(&w, &d, "First line.\n\nSome w".chars().count());
    w.run(&mut d, vec![egui::Event::PointerMoved(p)]);
    let [down, up] = click_at(p);
    for e in [down.clone(), up.clone(), down, up] {
        w.run(&mut d, vec![e]);
    }
    w.run(&mut d, vec![]);
    assert_eq!(
        super::format::bubble_rect(&w.ctx),
        None,
        "off still shows it"
    );
}

/// R-K1g (3)(g): in Read, Copy of a bold word's visible text carries its
/// markers, and Cut takes the whole run, leaving no empty pair.
#[test]
fn copy_and_cut_of_a_whole_run_carry_its_markers() {
    for (ev, want_text) in [
        (egui::Event::Copy, "a **bold** b\n"),
        (egui::Event::Cut, "a  b\n"),
    ] {
        let mut w = Win::new();
        let mut d = Document::new_untitled(Mode::Read);
        d.text = "a **bold** b\n".into();
        w.caret(&mut d, 0);
        let id = super::editor_id(&d);
        let mut st = egui::text_edit::TextEditState::load(&w.ctx, id).unwrap();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(4),
            egui::text::CCursor::new(8),
        )));
        st.store(&w.ctx, id);
        w.run(&mut d, vec![ev]);
        assert_eq!(w.copied.last().map(String::as_str), Some("**bold**"));
        assert_eq!(d.text, want_text);
    }
    // Paste inserts the clipboard text as Markdown, unescaped.
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Read);
    d.text = "a b\n".into();
    w.caret(&mut d, 2);
    w.run(&mut d, vec![egui::Event::Paste("**x** ".into())]);
    assert_eq!(d.text, "a **x** b\n");
}

/// R-K1g (1)(c): the context menu's Bold acts on the selection it kept.
#[test]
fn the_context_menu_formats_the_selection() {
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = "Some words here.\n".into();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    let mut st = egui::text_edit::TextEditState::load(&w.ctx, id).unwrap();
    st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
        egui::text::CCursor::new(5),
        egui::text::CCursor::new(10),
    )));
    st.store(&w.ctx, id);
    w.run(&mut d, vec![key(egui::Key::Menu, egui::Modifiers::NONE)]);
    let shapes = w.run(&mut d, vec![]);
    let bold = shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "Bold" => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .expect("no Bold in the menu");
    w.run(&mut d, vec![egui::Event::PointerMoved(bold)]);
    let [down, up] = click_at(bold);
    w.run(&mut d, vec![down]);
    w.run(&mut d, vec![up]);
    w.run(&mut d, vec![]);
    assert_eq!(d.text, "Some **words** here.\n");
}

/// R-K1g (5): with markers hidden a plain click on a link places the caret
/// and Ctrl+click opens it.
#[test]
fn a_plain_click_on_a_link_edits_and_ctrl_click_opens() {
    let text = "Go to [the site](https://example.com/) now.\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    for _ in 0..2 {
        w.run(&mut d, vec![]);
    }
    let pos = read_char_pos(&w, &d, text.find("site").unwrap());
    let press = |pressed, modifiers| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    };
    w.run(
        &mut d,
        vec![
            egui::Event::PointerMoved(pos),
            press(true, egui::Modifiers::NONE),
        ],
    );
    w.run(&mut d, vec![press(false, egui::Modifiers::NONE)]);
    assert!(w.opened.is_empty(), "a plain click opened the link");
    assert_eq!(w.caret_at(&d), Some(text.find("site").unwrap()));
    w.step = 1.0;
    w.run(&mut d, vec![]);
    w.step = 0.05;
    w.run(
        &mut d,
        vec![egui::Event::ModifiersChanged(egui::Modifiers::COMMAND)],
    );
    w.run(&mut d, vec![press(true, egui::Modifiers::COMMAND)]);
    w.run(&mut d, vec![press(false, egui::Modifiers::COMMAND)]);
    assert_eq!(w.opened, ["https://example.com/"]);
}

/// R-K1g (1)(c): the context menu over a link in Read offers Remove link,
/// which keeps the text.
#[test]
fn the_context_menu_removes_a_link() {
    let text = "Go to [the site](https://example.com/) now.\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let pos = read_char_pos(&w, &d, text.find("site").unwrap());
    let right = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    w.run(&mut d, vec![egui::Event::PointerMoved(pos), right(true)]);
    w.run(&mut d, vec![right(false)]);
    let shapes = w.run(&mut d, vec![]);
    let item = shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "Remove link" => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .expect("no Remove link in the menu");
    w.run(&mut d, vec![egui::Event::PointerMoved(item)]);
    let [down, up] = click_at(item);
    w.run(&mut d, vec![down]);
    w.run(&mut d, vec![up]);
    assert_eq!(d.text, "Go to the site now.\n");
}

/// Replacing review 08's room under the table, the table
/// card floats over the page, as a popover does, so opening a cell moves no
/// text; it sits below the table, clear of the cell being edited.
#[test]
fn opening_a_cell_moves_no_text() {
    // The source with its backticks is wider than the drawn cell: the editor wraps.
    let text = "Para.\n\n| a | b |\n|---|---|\n| Prefix (`deplo*`) | 2 |\n\nEnd.\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let end_top = |shapes: &[egui::epaint::ClippedShape]| {
        shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().contains("End.") => {
                    let row = t
                        .galley
                        .rows
                        .iter()
                        .rev()
                        .find(|r| r.text().contains("End."))?;
                    Some(t.pos.y + row.pos.y)
                }
                _ => None,
            })
            .expect("no End.")
    };
    // The top of the last text drawn that starts with "Prefix": the open
    // editor's, which is painted over the page.
    let cell_top = |shapes: &[egui::epaint::ClippedShape]| {
        shapes
            .iter()
            .rev()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().starts_with("Prefix") => {
                    Some(t.pos.y + t.galley.rows[0].pos.y)
                }
                _ => None,
            })
            .expect("no Prefix cell")
    };
    let id = super::editor_id(&d);
    let first = w.run(&mut d, vec![]);
    let before = end_top(&first);
    let drawn = cell_top(&first);
    super::read::edit::open_cell(&w.ctx, id, text.find("| a").unwrap(), 1, 0);
    w.run(&mut d, vec![]);
    w.run(&mut d, vec![]);
    let shapes = w.run(&mut d, vec![]);
    let open = cell_top(&shapes);
    assert!(
        (open - drawn).abs() < 0.5,
        "the cell's text moved from {drawn} to {open} as it opened"
    );
    let card = super::read::edit::card_rect(&w.ctx).expect("no card");
    let (editor, _) = super::read::edit::editor_and_cell(&w.ctx).expect("no cell editor");
    let top = end_top(&shapes);
    assert!(
        (top - before).abs() < 0.5,
        "End. moved from {before} to {top}"
    );
    assert!(
        card.top() >= editor.bottom(),
        "the card {card:?} covers the cell {editor:?}"
    );
}

/// Round 18 N2: with text spacing on, the open cell lays its text out with
/// the page's letter and word spacing, as the drawn cell does, so a word
/// keeps its width under the caret.
#[test]
fn an_open_cell_keeps_the_pages_text_spacing() {
    let text = "Para.\n\n| a | b |\n|---|---|\n| Phrase | 2 |\n\nEnd.\n";
    let mut w = Win::new();
    w.step = 0.05;
    w.settings.typography.letter_spacing = 0.12;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let widths = |shapes: &[egui::epaint::ClippedShape]| -> Vec<f32> {
        shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Phrase" => {
                    Some(t.visual_bounding_rect().width())
                }
                _ => None,
            })
            .collect()
    };
    let drawn = widths(&w.run(&mut d, vec![]));
    let drawn = *drawn.first().expect("no drawn Phrase");
    let id = super::editor_id(&d);
    super::read::edit::open_cell(&w.ctx, id, text.find("| a").unwrap(), 1, 0);
    let mut shapes = Vec::new();
    for _ in 0..3 {
        shapes = w.run(&mut d, vec![]);
    }
    assert!(
        super::read::edit::cell_at(&w.ctx, id).is_some(),
        "no cell open"
    );
    for open in widths(&shapes) {
        assert!(
            (open - drawn).abs() < 0.5,
            "Phrase is {drawn} px drawn but {open} px in the open cell"
        );
    }
}

/// Line numbers are a Settings option, off by default.
/// On, Source and Live number each source line in the margin left
/// of the text, level with its first row; a wrapped line gets one number.
fn flat(shape: &egui::Shape, f: &mut dyn FnMut(&egui::Shape)) {
    match shape {
        egui::Shape::Vec(v) => v.iter().for_each(|s| flat(s, f)),
        s => f(s),
    }
}

#[test]
fn line_numbers_are_off_by_default_and_number_each_line() {
    let long = "word ".repeat(80);
    let text = format!("first\n{long}\nthird\n");
    for mode in [Mode::Source, Mode::Live] {
        for on in [false, true] {
            let mut w = Win::new();
            assert!(!w.settings.line_numbers, "off by default");
            w.settings.line_numbers = on;
            let mut d = Document::new_untitled(mode);
            d.text = text.clone();
            w.caret(&mut d, 0);
            let shapes = w.run(&mut d, vec![]);
            let mut texts = Vec::new();
            for s in &shapes {
                flat(&s.shape, &mut |sh| {
                    if let egui::Shape::Text(t) = sh {
                        texts.push((t.galley.text().to_owned(), t.pos, t.galley.rect.width()));
                    }
                });
            }
            let body = texts
                .iter()
                .find(|t| t.0.starts_with("first"))
                .expect("no body");
            let nums: Vec<_> = texts
                .iter()
                .filter(|t| t.0.trim().parse::<u32>().is_ok())
                .collect();
            if !on {
                assert!(nums.is_empty(), "{mode:?}: numbers while off: {nums:?}");
                continue;
            }
            let shown: Vec<&str> = nums.iter().map(|t| t.0.trim()).collect();
            assert_eq!(shown[..3], ["1", "2", "3"], "{mode:?}: {shown:?}");
            for n in &nums {
                assert!(
                    n.1.x + n.2 <= body.1.x,
                    "{mode:?}: {n:?} is not left of the text at {}",
                    body.1.x
                );
            }
            // One number for the wrapped line: 3 sits well below 2.
            assert!(
                nums[2].1.y - nums[1].1.y > 2.0 * (nums[1].1.y - nums[0].1.y) - 1.0,
                "{mode:?}"
            );
        }
    }
}

/// A cell must never stay at the old, narrower width while typed into:
/// typing into a cell widens its column as it goes, so
/// the editor never wraps inside the old width and spills over the rows below.
#[test]
fn typing_in_a_cell_widens_its_column() {
    let text = "| a | b |\n|---|---|\n| 1 | 52 ms |\n| 2 | 61 ms |\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    super::read::edit::open_cell(&w.ctx, id, 0, 1, 1);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    let (_, before) = super::read::edit::editor_and_cell(&w.ctx).expect("no cell editor");
    w.run(
        &mut d,
        vec![egui::Event::Text(" and a much longer value".into())],
    );
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    let (editor, cell) = super::read::edit::editor_and_cell(&w.ctx).expect("no cell editor");
    assert!(
        cell.width() > before.width() + 100.0,
        "the column grew from {before:?} to {cell:?}"
    );
    assert!(
        editor.height() < 1.6 * before.height(),
        "the editor wrapped: {editor:?} against {before:?}"
    );
}

/// R-Q11: a column of numbers keeps its face while one of its cells is
/// edited, even when the edit leaves it mostly words, and the cell editor
/// draws in that same face.
#[cfg(windows)]
#[test]
fn a_numeric_column_keeps_its_face_while_a_cell_is_edited() {
    let text = "| a | b |\n|---|---|\n| x | 7 |\n| y | 8 |\n";
    let mut w = Win::new();
    w.step = 0.05;
    let serif = (fonts::locate(fonts::BODY_CANDIDATES, &fonts::font_dirs()).into_iter())
        .find(|f| f.name == "Constantia")
        .expect("Constantia, the default reading face, is installed");
    fonts::install(&w.ctx, Some(&serif), None);
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    super::read::edit::open_cell(&w.ctx, id, 0, 1, 1);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    w.run(&mut d, vec![egui::Event::Text(" or more words".into())]);
    let mut shapes = Vec::new();
    for _ in 0..3 {
        shapes = w.run(&mut d, vec![]);
    }
    assert!(d.text.contains("7 or more words"), "{}", d.text);
    let mut flat: Vec<egui::Shape> = shapes.into_iter().map(|c| c.shape).collect();
    // Every galley of a text: the edited cell is drawn under its editor.
    let mut faces = Vec::new();
    while let Some(s) = flat.pop() {
        match s {
            egui::Shape::Vec(v) => flat.extend(v),
            egui::Shape::Text(t) if !t.galley.is_empty() => {
                let fam = t.galley.job.sections[0].format.font_id.family.clone();
                faces.push((t.galley.text().to_owned(), fam));
            }
            _ => {}
        }
    }
    for text in ["8", "7 or more words"] {
        let of: Vec<_> = faces.iter().filter(|(t, _)| t == text).collect();
        assert!(!of.is_empty(), "{text:?} drawn: {faces:?}");
        for (_, fam) in of {
            assert_eq!(*fam, egui::FontFamily::Proportional, "{text:?}: {faces:?}");
        }
    }
}

/// Round-22 review N2, R-K1g: an open header cell shows its text as Read
/// draws the header, bold and as wide, not in the regular face.
#[test]
fn an_open_header_cell_keeps_the_drawn_headers_face() {
    let text = "| Fruit | Count |\n|---|---|\n| Pear | 3 |\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    super::read::edit::open_cell(&w.ctx, id, 0, 0, 0);
    let mut shapes = Vec::new();
    for _ in 0..4 {
        shapes = w.run(&mut d, vec![]);
    }
    let mut flat: Vec<egui::Shape> = shapes.into_iter().map(|c| c.shape).collect();
    // The drawn header lies under its editor: both galleys say "Fruit".
    let mut seen = Vec::new();
    while let Some(s) = flat.pop() {
        match s {
            egui::Shape::Vec(v) => flat.extend(v),
            egui::Shape::Text(t) if t.galley.text() == "Fruit" => {
                let fam = t.galley.job.sections[0].format.font_id.family.clone();
                // The ink's width: the editor's box is clamped to its wrap.
                seen.push((fam, t.galley.mesh_bounds.width()));
            }
            _ => {}
        }
    }
    assert_eq!(seen.len(), 2, "drawn header and its editor: {seen:?}");
    assert_eq!(seen[0], seen[1], "the editor against the drawn header");
}

/// A table wider than the column scrolls sideways in
/// editable Read too (R-B3), instead of being cut off.
#[test]
fn a_wide_table_in_read_scrolls_sideways() {
    let cols = 12;
    let row = |f: &dyn Fn(usize) -> String| {
        format!("| {} |\n", (0..cols).map(f).collect::<Vec<_>>().join(" | "))
    };
    let text = format!(
        "Para.\n\n{}{}{}\nEnd.\n",
        row(&|i| format!("Heading{i}word")),
        row(&|_| "---".into()),
        row(&|i| format!("Cellnumber{i}long")),
    );
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text;
    w.caret(&mut d, 0);
    let first_x = |shapes: &[egui::epaint::ClippedShape]| {
        shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Heading0word" => Some(t.pos.x),
                _ => None,
            })
            .expect("no first heading")
    };
    let shapes = w.run(&mut d, vec![]);
    let before = first_x(&shapes);
    let over = egui::pos2(before + 40.0, 0.0);
    let y = shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "Cellnumber0long" => Some(t.pos.y + 4.0),
            _ => None,
        })
        .unwrap();
    let at = egui::pos2(over.x, y);
    w.run(&mut d, vec![egui::Event::PointerMoved(at)]);
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(-300.0, 0.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    };
    w.run(&mut d, vec![wheel]);
    for _ in 0..10 {
        w.run(&mut d, vec![]);
    }
    let after = first_x(&w.run(&mut d, vec![]));
    assert!(
        after < before - 100.0,
        "the table did not scroll: {before} to {after}"
    );
}

/// Drive V2: Row below on a table wider than the column opens the table as
/// text; the caret goes to the new row's first cell, not the table's start,
/// so typing does not land in front of the header.
#[test]
fn a_new_row_in_a_wide_table_takes_the_typing() {
    let cols = 12;
    let row = |f: &dyn Fn(usize) -> String| {
        format!("| {} |\n", (0..cols).map(f).collect::<Vec<_>>().join(" | "))
    };
    let text = format!(
        "Para.\n\n{}{}{}{}\nEnd.\n",
        row(&|i| format!("Heading{i}word")),
        row(&|_| "---".into()),
        row(&|i| format!("Cellnumber{i}long")),
        row(&|_| String::new()),
    );
    let table = text.find("| Heading").unwrap();
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.clone();
    // As the menu's Row below leaves it: the caret on the table, row 2 open.
    w.caret(&mut d, table);
    let id = super::editor_id(&d);
    super::read::edit::open_cell(&w.ctx, id, table, 2, 0);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    w.run(&mut d, vec![egui::Event::Text("ww".into())]);
    let lines: Vec<&str> = d.text.lines().collect();
    assert!(lines[2].starts_with("| Heading0word"), "{:?}", lines[2]);
    assert!(lines[5].contains("ww"), "the new row is {:?}", lines[5]);
}

/// After a card button (Column right) the pointer still rests
/// on the card, and Escape must still leave the cell; a new empty column is
/// wide enough for its editor.
#[test]
fn escape_leaves_a_cell_with_the_pointer_on_the_card() {
    let text = "Para.\n\n| a | b |  |\n|---|---|---|\n| 1 | 2 |  |\n\nEnd.\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    super::read::edit::open_cell(&w.ctx, id, text.find("| a").unwrap(), 1, 2);
    for _ in 0..4 {
        w.run(&mut d, vec![]);
    }
    let (editor, cell) = super::read::edit::editor_and_cell(&w.ctx).expect("no cell editor");
    assert!(
        editor.right() <= cell.right() + 1.0,
        "the editor {editor:?} hangs out of its empty column {cell:?}"
    );
    let card = super::read::edit::card_rect(&w.ctx).expect("no card");
    w.run(&mut d, vec![egui::Event::PointerMoved(card.center())]);
    w.run(&mut d, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
    w.run(&mut d, vec![]);
    assert_eq!(
        super::read::edit::cell_at(&w.ctx, id),
        None,
        "Escape did nothing"
    );
}

/// Round 15 S1, R-Q10: a click on the table card that is no action (its
/// empty area, or a right-click on a button) keeps the cell's session, and
/// a later click away or Escape still closes cell and card.
#[test]
fn a_click_on_the_card_that_is_no_action_never_strands_the_cell() {
    let text = "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nEnd.\n";
    for route in ["empty", "right"] {
        for then in ["away", "escape"] {
            let mut w = Win::new();
            w.step = 0.05;
            let mut d = Document::new_untitled(Mode::Read);
            d.text = text.into();
            w.caret(&mut d, 0);
            let id = super::editor_id(&d);
            super::read::edit::open_cell(&w.ctx, id, text.find("| a").unwrap(), 1, 0);
            let mut shapes = Vec::new();
            for _ in 0..4 {
                shapes = w.run(&mut d, vec![]);
            }
            let card = super::read::edit::card_rect(&w.ctx).expect("no card");
            let (pos, button) = if route == "empty" {
                (
                    egui::pos2(card.right() - 3.0, card.center().y),
                    egui::PointerButton::Primary,
                )
            } else {
                let p = menu_text_at(&shapes, "Row below").expect("no Row below");
                (p, egui::PointerButton::Secondary)
            };
            let b = |pressed| egui::Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            // The pointer comes onto the card a frame before its press, so
            // the press is the card's (R-Q27), not a click away.
            w.run(&mut d, vec![egui::Event::PointerMoved(pos)]);
            w.run(&mut d, vec![b(true)]);
            w.run(&mut d, vec![b(false)]);
            w.run(&mut d, vec![]);
            assert_eq!(
                super::read::edit::cell_at(&w.ctx, id),
                Some((1, 0)),
                "{route}: the card click closed the cell"
            );
            if then == "away" {
                let away = egui::pos2(card.center().x, 660.0);
                let [down, up] = click_at(away);
                w.run(&mut d, vec![egui::Event::PointerMoved(away), down]);
                w.run(&mut d, vec![up]);
            } else {
                w.run(&mut d, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
            }
            w.run(&mut d, vec![]);
            w.run(&mut d, vec![]);
            assert_eq!(
                super::read::edit::cell_at(&w.ctx, id),
                None,
                "{route} then {then}: the cell and card stayed"
            );
        }
    }
}

/// A click that opens a closed cell leaves the caret at the clicked
/// character, so typing lands there, in the first column (which hangs its
/// padding into the margin) and in a later one.
#[test]
fn a_click_into_a_cell_puts_the_caret_at_the_click() {
    let text = "Para.\n\n| abcdefgh | ijklmnop |\n|---|---|\n| qrstuvwx | 12345678 |\n";
    for (col, cell, other) in [(0, "qrstuvwx", "12345678"), (1, "12345678", "qrstuvwx")] {
        let mut w = Win::new();
        w.step = 0.05;
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.into();
        w.caret(&mut d, 0);
        let id = super::editor_id(&d);
        // The boundary after the cell's 2nd character, as drawn.
        let pos = w
            .run(&mut d, vec![])
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == cell => Some(
                    t.pos
                        + t.galley
                            .pos_from_cursor(egui::text::CCursor::new(2))
                            .left_center()
                            .to_vec2()
                        + egui::vec2(1.0, 0.0),
                ),
                _ => None,
            })
            .expect("cell not drawn");
        let [down, up] = click_at(pos);
        w.run(&mut d, vec![egui::Event::PointerMoved(pos), down]);
        w.run(&mut d, vec![up]);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        assert_eq!(super::read::edit::cell_at(&w.ctx, id), Some((1, col)));
        w.run(&mut d, vec![egui::Event::Text("X".into())]);
        w.run(&mut d, vec![]);
        let start = d.text.find("| abc").unwrap();
        let t = crate::markdown::table::parse(&d.text[start..]).unwrap();
        let typed = t.rows[1][col].find('X');
        assert!(
            typed.is_some_and(|i| (1..=3).contains(&i)),
            "col {col}: X at {typed:?} in {:?}",
            d.text
        );
        assert_eq!(
            t.rows[1][1 - col],
            other,
            "col {col}: the other cell changed"
        );
    }
}

/// Up and Down in an open cell move to the cell above or below, as in a
/// spreadsheet; in a wrapped cell they first move between its lines.
#[test]
fn up_and_down_move_between_cell_rows() {
    let text = "Para.\n\n| a | b |\n|---|---|\n| A long cell of words that runs on and on past the width of one line of this column for sure | zz |\n| 3 | yy |\n\nEnd.\n";
    let at = text.find("| a").unwrap();
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    let frames = |w: &mut Win, d: &mut Document, k: egui::Key| {
        w.run(d, vec![key(k, egui::Modifiers::NONE)]);
        for _ in 0..3 {
            w.run(d, vec![]);
        }
    };
    super::read::edit::open_cell(&w.ctx, id, at, 2, 1);
    frames(&mut w, &mut d, egui::Key::F24);
    frames(&mut w, &mut d, egui::Key::ArrowUp);
    assert_eq!(super::read::edit::cell_at(&w.ctx, id), Some((1, 1)));
    frames(&mut w, &mut d, egui::Key::ArrowUp);
    assert_eq!(super::read::edit::cell_at(&w.ctx, id), Some((0, 1)));
    frames(&mut w, &mut d, egui::Key::ArrowUp);
    assert_eq!(super::read::edit::cell_at(&w.ctx, id), Some((0, 1)));
    frames(&mut w, &mut d, egui::Key::ArrowDown);
    assert_eq!(super::read::edit::cell_at(&w.ctx, id), Some((1, 1)));
    // The wrapped cell: the caret starts on its last line, so the first Up
    // moves to its first line and the second leaves it.
    super::read::edit::open_cell(&w.ctx, id, at, 1, 0);
    frames(&mut w, &mut d, egui::Key::F24);
    frames(&mut w, &mut d, egui::Key::ArrowUp);
    assert_eq!(super::read::edit::cell_at(&w.ctx, id), Some((1, 0)));
    frames(&mut w, &mut d, egui::Key::ArrowUp);
    assert_eq!(super::read::edit::cell_at(&w.ctx, id), Some((0, 0)));
    assert_eq!(d.text, text, "a move changed the table");
}

/// Round 16 S1: with a cell open, a click on text below the table closes
/// the cell and puts the caret where the click landed, as the same click
/// with no cell open does; typing then lands in the clicked word.
#[test]
fn a_click_below_an_open_cell_puts_the_caret_at_the_click() {
    let text = "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nOne.\n\nTwo.\n\n\
                The misses were few.\n\nThree.\n\nFour.\n\n## Rollback plan\n\nEnd.\n";
    for (word, at) in [("misses", 3), ("Rollback", 4)] {
        let mut w = Win::new();
        w.step = 0.05;
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.into();
        w.caret(&mut d, 0);
        let id = super::editor_id(&d);
        super::read::edit::open_cell(&w.ctx, id, text.find("| a").unwrap(), 1, 0);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        w.run(&mut d, vec![egui::Event::Text("QQ".into())]);
        w.run(&mut d, vec![]);
        let pos = read_char_pos(&w, &d, d.text.find(word).unwrap() + at);
        let card = super::read::edit::card_rect(&w.ctx).expect("no card");
        assert!(
            pos.y > card.bottom(),
            "{word} at {pos:?} is under the card {card:?}"
        );
        let [down, up] = click_at(pos);
        w.run(&mut d, vec![egui::Event::PointerMoved(pos), down]);
        w.run(&mut d, vec![up]);
        w.run(&mut d, vec![]);
        w.run(&mut d, vec![]);
        assert_eq!(
            super::read::edit::cell_at(&w.ctx, id),
            None,
            "{word}: cell stayed at {pos:?}"
        );
        let start = d.text.find(word).unwrap();
        let caret = w.caret_at(&d).expect("no caret");
        assert!(
            (start + at - 1..=start + at + 1).contains(&caret),
            "{word}: caret at {caret}, the word is at {start} in {:?}",
            d.text
        );
        w.run(&mut d, vec![egui::Event::Text("X".into())]);
        assert!(d.text.contains("QQ"), "{word}: the typing was lost");
        let typed = d.text.find('X').expect("X not typed");
        assert!(
            (start..start + word.len()).contains(&typed),
            "{word}: X landed at {typed}, not in the word, in {:?}",
            d.text
        );
    }
}

/// Escape from a cell puts the caret back on the table's
/// stop (its start, where the ring shows), not on the line under it.
#[test]
fn escape_from_a_cell_returns_to_the_table_stop() {
    let text = "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nEnd.\n";
    let table = text.find("| a").unwrap();
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    super::read::edit::open_cell(&w.ctx, id, table, 1, 1);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    w.run(&mut d, vec![egui::Event::Text("x".into())]);
    w.run(&mut d, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    assert_eq!(d.text, text);
    assert_eq!(w.caret_at(&d), Some(table), "the caret is not on the table");
    assert!(w.ctx.memory(|m| m.has_focus(id)), "the page lost the focus");
}

/// Text typed in the frame right after Tab lands in the next
/// cell; Tab never hands the focus to the table card on its way.
#[test]
fn typing_right_after_tab_reaches_the_next_cell() {
    let text = "| a | b | c |\n|---|---|---|\n| 1 | 2 | 3 |\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    super::read::edit::open_cell(&w.ctx, id, 0, 1, 0);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    let tab = || key(egui::Key::Tab, egui::Modifiers::NONE);
    w.run(&mut d, vec![egui::Event::Text("x".into())]);
    w.run(&mut d, vec![tab()]);
    w.run(&mut d, vec![egui::Event::Text("y".into())]);
    w.run(&mut d, vec![tab()]);
    w.run(&mut d, vec![egui::Event::Text("z".into())]);
    w.run(&mut d, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
    w.run(&mut d, vec![]);
    // A cell opened in place keeps its text; one Tab enters selects (N4).
    assert!(
        d.text.contains("| 1x | y | z |"),
        "typed text lost: {:?}",
        d.text
    );
}

/// Drive N4: Tab or Shift+Tab into a cell selects its text, so typing
/// replaces it, as in a spreadsheet; a cell opened in place (a click, or
/// Enter on the table) keeps the caret and its text.
#[test]
fn tab_into_a_cell_selects_its_text() {
    let text = "| a | b | c |\n|---|---|---|\n| 1 | 2 | 3 |\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    super::read::edit::open_cell(&w.ctx, id, 0, 1, 1);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    w.run(&mut d, vec![egui::Event::Text("x".into())]);
    w.run(&mut d, vec![key(egui::Key::Tab, egui::Modifiers::NONE)]);
    w.run(&mut d, vec![egui::Event::Text("9".into())]);
    w.run(&mut d, vec![key(egui::Key::Tab, egui::Modifiers::SHIFT)]);
    w.run(&mut d, vec![key(egui::Key::Tab, egui::Modifiers::SHIFT)]);
    w.run(&mut d, vec![egui::Event::Text("7".into())]);
    w.run(&mut d, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
    w.run(&mut d, vec![]);
    assert!(d.text.contains("| 7 | 2x | 9 |"), "{:?}", d.text);
}

/// Text typed into a cell is in the document at once, so the
/// tab shows unsaved (is_dirty compares the text), Ctrl+S saves it and closing asks; Escape restores the
/// cell; leaving it is one undo step.
#[test]
fn typing_in_a_cell_reaches_the_document() {
    let text = "| a | b |\n|---|---|\n| 1 | beta |\n\nAfter.\n";
    let run = |escape: bool| {
        let mut w = Win::new();
        w.step = 0.05;
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.into();
        w.caret(&mut d, 0);
        let id = super::editor_id(&d);
        super::read::edit::open_cell(&w.ctx, id, 0, 1, 1);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        w.run(&mut d, vec![egui::Event::Text("QQQ".into())]);
        for _ in 0..2 {
            w.run(&mut d, vec![]);
        }
        assert!(
            d.text.contains("betaQQQ"),
            "typed text not written: {:?}",
            d.text
        );
        let leave = if escape {
            egui::Key::Escape
        } else {
            egui::Key::Enter
        };
        w.run(&mut d, vec![key(leave, egui::Modifiers::NONE)]);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        (w, d)
    };
    let (_, d) = run(true);
    assert_eq!(d.text, text, "Escape keeps the cell as it was");
    let (mut w, mut d) = run(false);
    assert!(d.text.contains("| betaQQQ |"), "{:?}", d.text);
    w.run(&mut d, vec![undo_key()]);
    for _ in 0..2 {
        w.run(&mut d, vec![]);
    }
    assert_eq!(d.text, text, "one undo takes the cell edit back");
}

/// The first column's text sits on the text edge, so
/// its cell editor hangs its padding into the margin and the text does not
/// jump when the cell opens.
#[test]
fn a_first_column_editor_keeps_the_text_where_it_was() {
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = "| alpha | b |\n|---|---|\n| one two | 2 |\n".into();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    super::read::edit::open_cell(&w.ctx, id, 0, 1, 0);
    for _ in 0..4 {
        w.run(&mut d, vec![]);
    }
    let (editor, cell) = super::read::edit::editor_and_cell(&w.ctx).expect("no cell editor");
    let pad = w.settings.base_size * 0.7;
    assert!(
        (editor.left() + pad - cell.left()).abs() <= 1.0 && editor.right() <= cell.right() + 1.0,
        "editor {editor:?} for a first-column cell {cell:?}"
    );
}

/// Round-3 drive R3-1: a file past Read's edit cap is read-only in Read, so
/// a format command (the bar's Format, a chord) changes nothing there.
#[test]
fn a_format_command_never_edits_a_read_only_read_view() {
    for mode in [Mode::Source, Mode::Read] {
        let mut w = Win::new();
        let mut d = Document::new_untitled(mode);
        d.text = format!(
            "# Title\n\n{}",
            "word ".repeat(super::READ_EDIT_MAX / 5 + 10)
        );
        w.caret(&mut d, 3);
        w.run(&mut d, vec![]);
        let before = d.text.clone();
        let cmd = crate::markdown::format::Command::Block(crate::markdown::format::Block::Bullet);
        let said = super::format::run(&w.ctx, &mut d, cmd, Default::default());
        if mode == Mode::Read {
            assert_eq!(said, Ok(Some("Read only. Ctrl+Shift+E to edit".into())));
        }
        let changed = d.text != before;
        assert_eq!(changed, mode == Mode::Source, "{mode:?}: changed {changed}");
    }
}

/// Round-2 drive N2: text typed into a cell and saved stays when Escape
/// then leaves the cell; Escape only takes back typing not yet saved, and
/// that is one undo step back.
#[test]
fn escape_after_a_save_keeps_the_saved_cell() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.md");
    let text = "| a | b |\n|---|---|\n| 1 | beta |\n";
    std::fs::write(&path, text).unwrap();
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::load(&path, Mode::Read).unwrap();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    super::read::edit::open_cell(&w.ctx, id, 0, 1, 1);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    w.run(&mut d, vec![egui::Event::Text("QQQ".into())]);
    w.run(&mut d, vec![]);
    d.save().unwrap();
    let saved = d.text.clone();
    assert!(saved.contains("betaQQQ"), "{saved:?}");
    w.run(&mut d, vec![egui::Event::Text("ZZ".into())]);
    w.run(&mut d, vec![]);
    w.run(&mut d, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    assert_eq!(d.text, saved, "Escape took back saved text");
    assert!(!d.is_dirty(), "the tab turned dirty");
}

/// A cell being edited is as wide as its column, not as
/// its own short text, so a column widened by another row keeps its width.
#[test]
fn a_cell_editor_spans_its_column() {
    // First edited while the column is narrow, then the column grows (as
    // when another cell is typed into) and the cell is edited again.
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = "| a | b |\n|---|---|\n| 1 | |\n| 2 | x |\n".into();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    super::read::edit::open_cell(&w.ctx, id, 0, 1, 1);
    for _ in 0..4 {
        w.run(&mut d, vec![]);
    }
    d.text = "| a | b |\n|---|---|\n| 1 | |\n| 2 | a much longer cell in this column |\n".into();
    super::read::edit::open_cell(&w.ctx, id, 0, 1, 1);
    for _ in 0..4 {
        w.run(&mut d, vec![]);
    }
    let (editor, cell) = super::read::edit::editor_and_cell(&w.ctx).expect("no cell editor");
    assert!(cell.width() > 200.0, "the column is wide: {cell:?}");
    assert!(
        (editor.width() - cell.width()).abs() <= 2.0 && (editor.left() - cell.left()).abs() <= 1.0,
        "editor {editor:?} for a cell {cell:?}"
    );
}

/// R-T2, R-O1 rule 4: the table card floats S2 clear of the view's edges,
/// like the find bar, whichever way the view must scroll to show it.
#[test]
fn the_table_card_stays_clear_of_the_view_edge() {
    let fill = "A line of filler text for the page.\n\n".repeat(10);
    let last =
        format!("| a | b |\n|---|---|\n| 1 | 2 |\n\n{fill}| c | d |\n|---|---|\n| 3 | 4 |\n");
    // Below the view, above it once scrolled, and with the table last.
    for (text, end) in [(format!("{last}\nEnd.\n"), true), (last, false)] {
        let mut w = Win::new();
        w.step = 0.05;
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.clone();
        w.caret(&mut d, 0);
        let id = super::editor_id(&d);
        let gap = crate::style::S2;
        let tables = [text.find("| c").unwrap(), 0];
        for &table in &tables[..if end { 2 } else { 1 }] {
            super::read::edit::open_cell(&w.ctx, id, table, 1, 0);
            for _ in 0..6 {
                w.run(&mut d, vec![]);
            }
            let card = super::read::edit::card_rect(&w.ctx).expect("no card");
            let view = super::read::edit::view_rect(&w.ctx).expect("no view");
            assert!(
                card.top() >= view.top() + gap && card.bottom() <= view.bottom() - gap,
                "table at {table} (End. after: {end}): card {card:?} not {gap} inside the view {view:?}"
            );
        }
    }
}

/// R-K1g (1)(c) and R-O1 rule 1: from a cell, Shift+F10 reaches the table
/// card's actions by keyboard, and Escape there returns to the cell.
#[test]
fn shift_f10_in_a_cell_reaches_the_table_actions() {
    let text = "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nEnd.\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    super::read::edit::open_cell(&w.ctx, id, text.find("| a").unwrap(), 1, 0);
    w.run(&mut d, vec![]);
    w.run(&mut d, vec![]);
    w.run(&mut d, vec![key(egui::Key::F10, egui::Modifiers::SHIFT)]);
    w.run(&mut d, vec![]);
    assert_eq!(
        super::read::edit::cell_at(&w.ctx, id),
        Some((1, 0)),
        "the cell closed"
    );
    w.run(&mut d, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
    w.run(&mut d, vec![]);
    w.run(&mut d, vec![]);
    assert_eq!(
        d.text, "Para.\n\n| a | b |\n|---|---|\n|  |  |\n| 1 | 2 |\n\nEnd.\n",
        "Enter on the first action (Row above) did nothing"
    );
}

/// R-K1g (5), second landing: the context menu over a cell offers the row
/// and column actions, each one undo step.
#[test]
fn the_context_menu_adds_a_table_row() {
    let text = "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nEnd.\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let text_at = |shapes: &[egui::epaint::ClippedShape], want: &str| {
        shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == want => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
    };
    let shapes = w.run(&mut d, vec![]);
    let pos = text_at(&shapes, "1").expect("no cell 1");
    let right = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    w.run(&mut d, vec![egui::Event::PointerMoved(pos), right(true)]);
    w.run(&mut d, vec![right(false)]);
    let shapes = w.run(&mut d, vec![]);
    // R-Q15: the table's actions wait in its own submenu.
    assert!(
        text_at(&shapes, "Row below").is_none(),
        "Row below at the top level"
    );
    let table = text_at(&shapes, "Table").expect("no Table row in the menu");
    w.run(&mut d, vec![egui::Event::PointerMoved(table)]);
    let mut shapes = w.run(&mut d, vec![]);
    for _ in 0..2 {
        shapes = w.run(&mut d, vec![]);
    }
    let item = text_at(&shapes, "Row below").expect("no Row below in the Table submenu");
    w.run(&mut d, vec![egui::Event::PointerMoved(item)]);
    let [down, up] = click_at(item);
    w.run(&mut d, vec![down]);
    w.run(&mut d, vec![up]);
    assert_eq!(
        d.text,
        "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n|  |  |\n\nEnd.\n"
    );
    w.run(&mut d, vec![undo_key()]);
    w.run(&mut d, vec![]);
    assert_eq!(d.text, text, "not one undo step");
}

/// Opens the context menu over cell "1" of `text` in Read and its Table
/// submenu; returns the window, the document and the last frame's shapes.
fn table_submenu(text: &str) -> (Win, Document, Vec<egui::epaint::ClippedShape>) {
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let shapes = w.run(&mut d, vec![]);
    let pos = menu_text_at(&shapes, "1").expect("no cell 1");
    let right = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    w.run(&mut d, vec![egui::Event::PointerMoved(pos), right(true)]);
    w.run(&mut d, vec![right(false)]);
    let shapes = w.run(&mut d, vec![]);
    let table = menu_text_at(&shapes, "Table").expect("no Table row in the menu");
    w.run(&mut d, vec![egui::Event::PointerMoved(table)]);
    let mut shapes = w.run(&mut d, vec![]);
    for _ in 0..2 {
        shapes = w.run(&mut d, vec![]);
    }
    (w, d, shapes)
}

/// The centre of the text shape reading `want`.
fn menu_text_at(shapes: &[egui::epaint::ClippedShape], want: &str) -> Option<egui::Pos2> {
    shapes.iter().find_map(|s| match &s.shape {
        egui::Shape::Text(t) if t.galley.text() == want => Some(t.visual_bounding_rect().center()),
        _ => None,
    })
}

/// Drive F11: the Table submenu groups its rows as the card does: rows,
/// columns, then the table as text, with a rule between groups.
#[test]
fn the_table_submenu_rules_off_its_groups() {
    let (_, _, shapes) = table_submenu("Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nEnd.\n");
    let y = |s| menu_text_at(&shapes, s).expect(s).y;
    let x = menu_text_at(&shapes, "Row below").unwrap().x;
    let rule_between = |a: f32, b: f32| {
        shapes.iter().any(|s| match &s.shape {
            egui::Shape::LineSegment { points: [p, q], .. } => {
                p.y == q.y && p.y > a && p.y < b && p.x < x && q.x > x
            }
            _ => false,
        })
    };
    assert!(
        rule_between(y("Delete row"), y("Column left")),
        "no rule between the row and column groups"
    );
    assert!(
        rule_between(y("Delete column"), y("Edit table as text")),
        "no rule before Edit table as text"
    );
}

/// Drive F5: a row or column action from the context menu's Table submenu
/// opens the cell it makes, as the card's own action does, so typing goes
/// into the table.
#[test]
fn the_context_menus_row_below_opens_the_new_cell() {
    let text = "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nEnd.\n";
    let (mut w, mut d, shapes) = table_submenu(text);
    let id = super::editor_id(&d);
    let item = menu_text_at(&shapes, "Row below").expect("no Row below in the Table submenu");
    w.run(&mut d, vec![egui::Event::PointerMoved(item)]);
    let [down, up] = click_at(item);
    w.run(&mut d, vec![down]);
    w.run(&mut d, vec![up]);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    assert_eq!(
        super::read::edit::cell_at(&w.ctx, id),
        Some((2, 0)),
        "the new row's cell is not open"
    );
    type_text(&mut w, &mut d, "q");
    w.run(&mut d, vec![]);
    assert_eq!(
        d.text, "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n| q |  |\n\nEnd.\n",
        "typing did not go into the new cell"
    );
}

/// The text of cell (`row`, `col`) of the first table in `text`.
fn cell_text(text: &str, row: usize, col: usize) -> String {
    let at = text.find("\n|").map_or(0, |i| i + 1);
    let src = &text[at..];
    let end = src.find("\n\n").map_or(src.len(), |e| e + 1);
    crate::markdown::table::parse(&src[..end]).unwrap().rows[row][col].clone()
}

/// Round 17 B1: Ctrl+Z in a newly opened cell never writes an earlier
/// cell's text into it: not after a click away, not after Tab, and not
/// from another tab's cell.
#[test]
fn undo_in_a_fresh_cell_writes_no_other_cells_text() {
    let text = "Para.\n\n| Name | Fruit |\n|---|---|\n| Ada | Pear |\n\nOne.\n\nTwo.\n\nEnd.\n";
    let other = "Para.\n\n| Name | Fruit |\n|---|---|\n| Gus | Kiwi |\n\nEnd.\n";
    for route in ["away", "tab", "other tab"] {
        let mut w = Win::new();
        w.step = 0.05;
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.into();
        w.caret(&mut d, 0);
        let id = super::editor_id(&d);
        super::read::edit::open_cell(&w.ctx, id, text.find("| Name").unwrap(), 1, 0);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        type_text(&mut w, &mut d, "X");
        w.run(&mut d, vec![]);
        assert_ne!(
            cell_text(&d.text, 1, 0),
            "Ada",
            "{route}: typing missed the cell"
        );
        let mut e = Document::new_untitled(Mode::Read);
        e.text = other.into();
        let (doc, col) = match route {
            "away" => {
                let p = read_char_pos(&w, &d, d.text.find("End").unwrap() + 1);
                let [down, up] = click_at(p);
                w.run(&mut d, vec![egui::Event::PointerMoved(p), down]);
                w.run(&mut d, vec![up]);
                for _ in 0..3 {
                    w.run(&mut d, vec![]);
                }
                assert_eq!(super::read::edit::cell_at(&w.ctx, id), None, "still open");
                let at = d.text.find("| Name").unwrap();
                super::read::edit::open_cell(&w.ctx, id, at, 1, 1);
                (&mut d, 1)
            }
            "tab" => {
                w.run(&mut d, vec![key(egui::Key::Tab, egui::Modifiers::NONE)]);
                (&mut d, 1)
            }
            _ => {
                // A tab switch: the first tab's editor is no longer drawn.
                w.caret(&mut e, 0);
                let at = other.find("| Name").unwrap();
                super::read::edit::open_cell(&w.ctx, super::editor_id(&e), at, 1, 1);
                (&mut e, 1)
            }
        };
        for _ in 0..3 {
            w.run(doc, vec![]);
        }
        let before = cell_text(&doc.text, 1, col);
        w.run(doc, vec![undo_key()]);
        for _ in 0..2 {
            w.run(doc, vec![]);
        }
        let after = cell_text(&doc.text, 1, col);
        assert!(
            after == before || after == "Pear",
            "{route}: Ctrl+Z in a fresh cell wrote {after:?} over {before:?}"
        );
    }
}

/// A Read page with a table and a long line under it, the first cell of its
/// first row open; returns the window, the document and the centre of the
/// card's `label`, which floats over the line under the table.
fn card_over_text(label: &str) -> (Win, Document, egui::Pos2) {
    let text = "Para.\n\n| Name | Fruit |\n|---|---|\n| Ada | Pear |\n| Gus | Kiwi |\n\n\
                Ranking matched on ninety four of a hundred sampled queries today.\n\nEnd.\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    super::read::edit::open_cell(&w.ctx, id, text.find("| Name").unwrap(), 1, 0);
    let mut shapes = Vec::new();
    for _ in 0..4 {
        shapes = w.run(&mut d, vec![]);
    }
    let p = menu_text_at(&shapes, label).expect("no such button on the card");
    (w, d, p)
}

/// R-Q27 (round 18 S1): a press on the card that the pointer did not rest
/// on first is a click away: the cell closes, the table is unchanged and
/// the caret goes where the press was, in the line under the table.
#[test]
fn an_unarmed_press_on_the_card_is_a_click_away() {
    let (mut w, mut d, p) = card_over_text("Delete row");
    let text = d.text.clone();
    let id = super::editor_id(&d);
    let [down, up] = click_at(p);
    w.run(&mut d, vec![egui::Event::PointerMoved(p), down]);
    w.run(&mut d, vec![up]);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    assert_eq!(
        d.text, text,
        "a press aimed past the card changed the table"
    );
    assert_eq!(
        super::read::edit::cell_at(&w.ctx, id),
        None,
        "the cell stayed open"
    );
    let line = text[..text.find("Ranking").unwrap()].chars().count();
    let caret = w.caret_at(&d).expect("no caret");
    assert!(
        (line..line + 66).contains(&caret),
        "the caret is at {caret}, not in the line under the table"
    );
}

/// R-Q27 and round 18 37a: Escape from find opens the current match's cell
/// (G2) and its card under a pointer resting there; the card did not arrive
/// under a moving pointer, so a press there is a click away.
#[test]
fn a_card_opened_under_a_resting_pointer_is_unarmed() {
    let text = "Intro.\n\n| Name | Time |\n|---|---:|\n| alpha | 12 ms |\n| beta | 30 ms |\n\n\
                Ranking matched on ninety four of a hundred sampled queries today.\n\nEnd.\n";
    // Find "ms", then Escape back to the page, the pointer resting at `rest`.
    let run = |rest: Option<egui::Pos2>| {
        let mut w = Win::new();
        w.step = 0.05;
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.into();
        let id = super::editor_id(&d);
        let mut f = crate::find::Find::new();
        f.query = "ms".into();
        f.refresh(d.id, &d.text);
        crate::find::share(&w.ctx, &f);
        w.find = Some(f.hit().unwrap());
        w.run(
            &mut d,
            rest.map(egui::Event::PointerMoved).into_iter().collect(),
        );
        w.jump = true;
        w.run(&mut d, vec![]);
        w.run(&mut d, vec![]);
        w.find = None;
        w.ctx.memory_mut(|m| m.request_focus(id));
        let mut shapes = Vec::new();
        for _ in 0..4 {
            shapes = w.run(&mut d, vec![]);
        }
        assert!(
            super::read::edit::cell_at(&w.ctx, id).is_some(),
            "no cell open"
        );
        (w, d, shapes)
    };
    let (_, _, shapes) = run(None);
    let p = menu_text_at(&shapes, "Delete row").expect("no card");
    let (mut w, mut d, _) = run(Some(p));
    let [down, up] = click_at(p);
    w.run(&mut d, vec![down]);
    w.run(&mut d, vec![up]);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    assert_eq!(
        d.text, text,
        "a press on a card that came under the pointer acted"
    );
    let id = super::editor_id(&d);
    assert_eq!(
        super::read::edit::cell_at(&w.ctx, id),
        None,
        "the cell stayed open"
    );
}

/// Round 19 S2: a card that arrives under a resting pointer (by Ctrl+Z
/// after a card action, or by find's Escape) takes a press as a click away
/// with the caret at the press, as R-Q27 says, so the next key typed lands
/// there instead of going nowhere.
#[test]
fn an_unarmed_press_puts_the_caret_at_the_press() {
    for route in ["undo", "find"] {
        let (mut w, mut d, p) = card_over_text("Delete row");
        let text = d.text.clone();
        let mut id = super::editor_id(&d);
        if route == "undo" {
            // Delete row from an armed card, then Ctrl+Z brings the row and
            // the card back under the pointer resting where Delete row was.
            w.run(&mut d, vec![egui::Event::PointerMoved(p)]);
            w.run(&mut d, vec![]);
            let [down, up] = click_at(p);
            w.run(&mut d, vec![down]);
            w.run(&mut d, vec![up]);
            for _ in 0..3 {
                w.run(&mut d, vec![]);
            }
            assert_ne!(d.text, text, "Delete row did nothing");
            w.run(&mut d, vec![undo_key()]);
        } else {
            // The pointer rests at `p`, then find's Escape opens the cell.
            w = Win::new();
            w.step = 0.05;
            d = Document::new_untitled(Mode::Read);
            d.text = text.clone();
            id = super::editor_id(&d);
            w.run(&mut d, vec![egui::Event::PointerMoved(p)]);
            let mut f = crate::find::Find::new();
            f.query = "Ada".into();
            f.refresh(d.id, &d.text);
            crate::find::share(&w.ctx, &f);
            w.find = Some(f.hit().unwrap());
            w.jump = true;
            w.run(&mut d, vec![]);
            w.run(&mut d, vec![]);
            w.find = None;
            w.ctx.memory_mut(|m| m.request_focus(id));
        }
        for _ in 0..4 {
            w.run(&mut d, vec![]);
        }
        assert_eq!(d.text, text, "{route}: the table is not back as it was");
        assert!(
            super::read::edit::cell_at(&w.ctx, id).is_some(),
            "{route}: no cell open"
        );
        let rect = w.ctx.read_response(id).unwrap().rect;
        let g = super::read::edit::last_galley(&w.ctx, d.id).unwrap();
        let at = g.cursor_from_pos(p - rect.min).index.0;
        let [down, up] = click_at(p);
        w.run(&mut d, vec![down]);
        w.run(&mut d, vec![up]);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        type_text(&mut w, &mut d, "Q");
        w.run(&mut d, vec![]);
        let mut want = text.clone();
        want.insert(at, 'Q');
        assert_eq!(d.text, want, "{route}: the Q did not land at the press");
    }
}

/// Round 19 N1: a card that arrives under a resting pointer is unarmed, so
/// the button there shows no hover fill until the pointer moves onto it.
#[test]
fn an_unarmed_card_button_shows_no_hover() {
    let (mut w, mut d, p) = card_over_text("Delete row");
    // Filled shapes under `p`: the card's own frame, and any hover fill.
    let fills = |shapes: &[egui::epaint::ClippedShape]| {
        shapes
            .iter()
            .filter(|s| match &s.shape {
                egui::Shape::Rect(r) => r.rect.contains(p) && r.fill.a() > 0,
                _ => false,
            })
            .count()
    };
    let rest = fills(&w.run(&mut d, vec![]));
    // Delete row, then Ctrl+Z brings the card back under the still pointer.
    w.run(&mut d, vec![egui::Event::PointerMoved(p)]);
    w.run(&mut d, vec![]);
    let [down, up] = click_at(p);
    w.run(&mut d, vec![down]);
    w.run(&mut d, vec![up]);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    w.run(&mut d, vec![undo_key()]);
    let mut shapes = Vec::new();
    for _ in 0..4 {
        shapes = w.run(&mut d, vec![]);
    }
    assert!(menu_text_at(&shapes, "Delete row").is_some_and(|q| q.distance(p) < 1.0));
    assert_eq!(
        fills(&shapes),
        rest,
        "an unarmed button shows its hover fill"
    );
    // Moved onto, it arms and shows it.
    w.run(
        &mut d,
        vec![egui::Event::PointerMoved(p + egui::vec2(1.0, 0.0))],
    );
    for _ in 0..2 {
        shapes = w.run(&mut d, vec![]);
    }
    assert!(fills(&shapes) > rest, "an armed button shows no hover fill");
}

/// Round 19 N2: a card button taking the keyboard focus changes only its
/// colour: no label in the row moves, its own included (round 20 N1).
#[test]
fn focus_on_a_card_button_moves_no_label() {
    let (mut w, mut d, _) = card_over_text("Delete row");
    let labels = [
        "Row above",
        "Row below",
        "Delete row",
        "Column left",
        "Edit table as text",
    ];
    let at =
        |shapes: &[egui::epaint::ClippedShape]| labels.map(|l| menu_text_at(shapes, l).expect(l));
    let before = at(&w.run(&mut d, vec![]));
    // Shift+F10 focuses the first button, Row above.
    w.run(&mut d, vec![key(egui::Key::F10, egui::Modifiers::SHIFT)]);
    let mut shapes = Vec::new();
    for _ in 0..3 {
        shapes = w.run(&mut d, vec![]);
    }
    assert!(
        w.ctx
            .memory(|m| m.focused())
            .is_some_and(|f| f != super::editor_id(&d)),
        "Shift+F10 focused no card button"
    );
    assert_eq!(at(&shapes), before, "a focused button moved the labels");
}

/// R-Q27: with the pointer moved onto the card a frame before, its press
/// acts: Delete row deletes the row.
#[test]
fn an_armed_press_on_the_card_acts() {
    let (mut w, mut d, p) = card_over_text("Delete row");
    w.run(&mut d, vec![egui::Event::PointerMoved(p)]);
    w.run(&mut d, vec![]);
    let [down, up] = click_at(p);
    w.run(&mut d, vec![down]);
    w.run(&mut d, vec![up]);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    assert!(!d.text.contains("Ada"), "Delete row deleted nothing");
}

/// Round 18 S2: the cell left open by a card action has nothing of its own
/// to undo, so Ctrl+Z steps the document back, as the bar's Undo does, and
/// the same cell opens again; Ctrl+Y and Ctrl+Shift+Z step it forward.
#[test]
fn ctrl_z_after_a_card_action_takes_it_back() {
    let text = "Para.\n\n| Name | Fruit |\n|---|---|\n| Ada | Pear |\n| Gus | Kiwi |\n\nEnd.\n";
    let redos = [
        key(egui::Key::Y, egui::Modifiers::COMMAND),
        key(
            egui::Key::Z,
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
        ),
    ];
    for redo in redos {
        let mut w = Win::new();
        w.step = 0.05;
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.into();
        let mut d = d.preview();
        w.caret(&mut d, 0);
        let id = super::editor_id(&d);
        super::read::edit::open_cell(&w.ctx, id, text.find("| Name").unwrap(), 1, 0);
        let mut shapes = w.run(&mut d, vec![]);
        for _ in 0..3 {
            shapes = w.run(&mut d, vec![]);
        }
        let p = menu_text_at(&shapes, "Delete row").expect("no Delete row on the card");
        w.run(&mut d, vec![egui::Event::PointerMoved(p)]);
        let [down, up] = click_at(p);
        w.run(&mut d, vec![down]);
        w.run(&mut d, vec![up]);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        assert!(!d.text.contains("Ada"), "Delete row deleted nothing");
        assert!(
            super::read::edit::cell_at(&w.ctx, id).is_some(),
            "Delete row closed the cell"
        );
        w.run(&mut d, vec![undo_key()]);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        assert_eq!(d.text, text, "Ctrl+Z did not bring the row back");
        assert!(!d.is_dirty(), "dirty after undoing to the original");
        assert_eq!(
            super::read::edit::cell_at(&w.ctx, id),
            Some((1, 0)),
            "the cell did not open again"
        );
        w.run(&mut d, vec![redo.clone()]);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        assert!(
            !d.text.contains("Ada"),
            "{redo:?} did not delete the row again"
        );
    }
}

/// Round 19 S1: typing in a cell and a card action after it are two undo
/// steps. Ctrl+Z takes back the action only, reopening the cell the person
/// was in; a second Ctrl+Z takes back the typing; redo replays both in
/// order. Delete column then Ctrl+Z brings the column back with its typing.
#[test]
fn a_card_action_after_typing_undoes_apart_from_it() {
    let text = "Para.\n\n| Name | Fruit |\n|---|---|\n| Ada | Pear |\n| Gus | Kiwi |\n\nEnd.\n";
    for label in ["Row below", "Delete column"] {
        let mut w = Win::new();
        w.step = 0.05;
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.into();
        let mut d = d.preview();
        w.caret(&mut d, 0);
        let id = super::editor_id(&d);
        super::read::edit::open_cell(&w.ctx, id, text.find("| Name").unwrap(), 1, 1);
        let mut shapes = w.run(&mut d, vec![]);
        for _ in 0..3 {
            shapes = w.run(&mut d, vec![]);
        }
        type_text(&mut w, &mut d, "X");
        for _ in 0..3 {
            shapes = w.run(&mut d, vec![]);
        }
        let typed = d.text.clone();
        assert!(typed.contains('X'), "{label}: typing missed the cell");
        let p = menu_text_at(&shapes, label).expect("no such button on the card");
        w.run(&mut d, vec![egui::Event::PointerMoved(p)]);
        w.run(&mut d, vec![]);
        let [down, up] = click_at(p);
        w.run(&mut d, vec![down]);
        w.run(&mut d, vec![up]);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        let acted = d.text.clone();
        assert_ne!(acted, typed, "{label} did nothing");
        // Off the card, so the next steps are keys only.
        w.run(&mut d, vec![egui::Event::PointerGone]);
        w.run(&mut d, vec![undo_key()]);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        assert_eq!(d.text, typed, "{label}: Ctrl+Z did not stop at the typing");
        assert_eq!(
            super::read::edit::cell_at(&w.ctx, id),
            Some((1, 1)),
            "{label}: Ctrl+Z did not reopen the cell typed in"
        );
        w.run(&mut d, vec![undo_key()]);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        assert_eq!(d.text, text, "{label}: a second Ctrl+Z left the typing");
        for (want, what) in [(&typed, "the typing"), (&acted, "the action")] {
            w.run(&mut d, vec![key(egui::Key::Y, egui::Modifiers::COMMAND)]);
            for _ in 0..3 {
                w.run(&mut d, vec![]);
            }
            assert_eq!(&d.text, want, "{label}: Ctrl+Y did not replay {what}");
        }
    }
}

/// A Read window with cell (1, 1) of a small table open and the card's Row
/// below taken, so a fresh empty cell is open in the new row. Returns the
/// window, the document, its text before the action and after it.
fn after_row_below() -> (Win, Document, String, String) {
    let text = "Para.\n\n| Name | Fruit |\n|---|---|\n| Ada | Pear |\n\nEnd.\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    let mut d = d.preview();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    super::read::edit::open_cell(&w.ctx, id, text.find("| Name").unwrap(), 1, 1);
    let mut shapes = w.run(&mut d, vec![]);
    for _ in 0..3 {
        shapes = w.run(&mut d, vec![]);
    }
    let p = menu_text_at(&shapes, "Row below").expect("no Row below on the card");
    // Onto the card a frame before the press (R-Q27).
    w.run(
        &mut d,
        vec![egui::Event::PointerMoved(p - egui::vec2(1.0, 0.0))],
    );
    w.run(&mut d, vec![egui::Event::PointerMoved(p)]);
    let [down, up] = click_at(p);
    w.run(&mut d, vec![down]);
    w.run(&mut d, vec![up]);
    w.run(&mut d, vec![egui::Event::PointerGone]);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    assert_ne!(d.text, text, "Row below did nothing");
    assert_eq!(super::read::edit::cell_at(&w.ctx, id), Some((2, 1)));
    let acted = d.text.clone();
    (w, d, text.into(), acted)
}

/// Round 22 N3 (a): in a fresh cell after a card action, the cell's menu
/// Undo is enabled, as Ctrl+Z there takes the action back, and it does so.
#[test]
fn a_fresh_cells_menu_undo_does_what_ctrl_z_does() {
    let (mut w, mut d, text, _) = after_row_below();
    assert!(super::history(&w.ctx, &d).0, "the bar's Undo is dimmed");
    let (editor, _) = super::read::edit::editor_and_cell(&w.ctx).expect("no cell editor");
    let pos = editor.center();
    let right = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    w.run(&mut d, vec![egui::Event::PointerMoved(pos), right(true)]);
    w.run(&mut d, vec![right(false)]);
    let mut shapes = w.run(&mut d, vec![]);
    for _ in 0..2 {
        shapes = w.run(&mut d, vec![]);
    }
    let undo = menu_text_at(&shapes, "Undo").expect("no Undo in the cell's menu");
    w.run(&mut d, vec![egui::Event::PointerMoved(undo)]);
    let [down, up] = click_at(undo);
    w.run(&mut d, vec![down]);
    w.run(&mut d, vec![up]);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    assert_eq!(d.text, text, "the menu's Undo did not take the row back");
}

/// Round 22 N3 (b): after typing in a cell and Ctrl+Z, the bar's Redo is
/// enabled, as Ctrl+Y there brings the typing back, and a click on it does
/// so with the cell still open.
#[test]
fn the_bars_redo_in_a_cell_does_what_ctrl_y_does() {
    let (mut w, mut d, _, acted) = after_row_below();
    let id = super::editor_id(&d);
    type_text(&mut w, &mut d, "a");
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    let typed = d.text.clone();
    w.run(&mut d, vec![undo_key()]);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    assert_eq!(d.text, acted, "Ctrl+Z did not take the typing back");
    assert!(super::history(&w.ctx, &d).1, "the bar's Redo is dimmed");
    // A click on the bar's Redo, which keeps the cell as Format does, then
    // the action the bar sends.
    let at = egui::pos2(850.0, 690.0);
    let redo = egui::Rect::from_center_size(at, egui::vec2(40.0, 20.0));
    let [down, up] = click_at(at);
    super::format::keep_focus_over(&w.ctx, "history", Some(redo));
    w.run(&mut d, vec![egui::Event::PointerMoved(at), down]);
    super::format::keep_focus_over(&w.ctx, "history", Some(redo));
    w.run(&mut d, vec![up]);
    super::history_step(&w.ctx, &mut d, true);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    assert_eq!(
        d.text, typed,
        "the bar's Redo did not bring the typing back"
    );
    assert_eq!(
        super::read::edit::cell_at(&w.ctx, id),
        Some((2, 1)),
        "the bar's Redo closed the cell"
    );
}

/// Round 22 N3 (c): a card action, typing after it, two undos and two
/// redos: the redos bring back the row, then the typing (round 19 S1's two
/// steps, after the action as before it).
#[test]
fn undo_twice_redo_twice_replays_a_row_and_its_typing() {
    let (mut w, mut d, text, _) = after_row_below();
    type_text(&mut w, &mut d, "a");
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    let typed = d.text.clone();
    for _ in 0..2 {
        w.run(&mut d, vec![undo_key()]);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
    }
    assert_eq!(d.text, text, "two undos did not take the row away");
    for _ in 0..2 {
        w.run(&mut d, vec![key(egui::Key::Y, egui::Modifiers::COMMAND)]);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
    }
    assert_eq!(d.text, typed, "two redos did not bring back the typing");
}

/// Round 16 (the reviewer once saw an undone "H" come back, and the unsaved
/// dot stay after undoing to the original): random cell typing, table
/// actions, commits, cancels, undos and redos in Read, from fixed seeds.
/// Undo back to the start restores the exact original text (so the tab is
/// clean), and as many redos return the text undo started from. Round 17
/// B1: a second tab's cells are typed into between steps, and an undo in a
/// cell only ever brings back text that cell held since it was entered.
/// Round 18 S2: Ctrl+Z in a cell with nothing to take back steps the
/// document, to a text it held before; a card action followed at once by
/// Ctrl+Z is taken back. Round 22 N3: the bar's Undo and Redo in a cell
/// are held to what Ctrl+Z and Ctrl+Y must do.
#[test]
fn random_cell_edits_undo_to_the_original() {
    use crate::markdown::table;
    let text = "Intro.\n\n| Name | Time |\n|---|---|\n| alpha | 12 |\n| beta | 7 |\n\n\
                One.\n\nTwo.\n\nThree.\n\nFour.\n\nFive.\n\nThe end.\n";
    let at = text.find("| Name").unwrap();
    // In a cell, and outside one.
    let in_ops = [
        "type", "type", "type", "back", "tab", "stab", "enter", "esc", "away", "away", "action",
        "action", "cellundo", "cellredo", "select", "bold", "actundo", "barundo", "barredo",
    ];
    let out_ops = ["open", "open", "open", "undo", "redo", "mode", "other"];
    let other = "| Gus | Kiwi |\n|---|---|\n| Zed | Yam |\n\nEnd.\n";
    for seed in 1..=16u64 {
        let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut next = |n: usize| {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            (rng % n as u64) as usize
        };
        let mut w = Win::new();
        w.step = 0.05;
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.into();
        let mut d = d.preview();
        assert!(!d.is_dirty());
        w.caret(&mut d, 0);
        let id = super::editor_id(&d);
        let mut shapes = w.run(&mut d, vec![]);
        let mut log = Vec::new();
        let mut e = Document::new_untitled(Mode::Read);
        e.text = other.into();
        // The open cell's text: what Ctrl+Z in it may bring back.
        let ctx = w.ctx.clone();
        let cell = |d: &Document| {
            let (r, c) = super::read::edit::cell_at(&ctx, id)?;
            let src = &d.text[at..];
            let end = src.find("\n\n").map_or(src.len(), |e| e + 1);
            table::parse(&src[..end])?.rows.get(r)?.get(c).cloned()
        };
        let mut seen: Vec<String> = Vec::new();
        // Every text the document held: a document step lands on one.
        let mut docs = vec![d.text.clone()];
        for _ in 0..60 {
            let open = super::read::edit::cell_at(&w.ctx, id).is_some();
            // Nothing in the cell to take back: Ctrl+Z is the document's.
            let field = super::read::edit::cell_field();
            let fresh =
                open && !cell(&d).is_some_and(|t| crate::text_menu::history(&w.ctx, field, &t).0);
            let op = match open {
                true => in_ops[next(in_ops.len())],
                false => out_ops[next(out_ops.len())],
            };
            let mut events = Vec::new();
            match op {
                "open" if !open => {
                    let src = &d.text[at..];
                    let end = src.find("\n\n").map_or(src.len(), |e| e + 1);
                    let Some(m) = table::parse(&src[..end]) else {
                        continue;
                    };
                    let (r, c) = (next(m.rows.len()), next(m.columns()));
                    log.push(format!("open {r},{c}"));
                    super::read::edit::open_cell(&w.ctx, id, at, r, c);
                }
                "type" if open => {
                    let ch = ["H", "x", "7", " ", "q"][next(5)];
                    log.push(format!("type {ch:?}"));
                    events.push(egui::Event::Text(ch.into()));
                }
                "back" if open => events.push(key(egui::Key::Backspace, egui::Modifiers::NONE)),
                "tab" if open => events.push(key(egui::Key::Tab, egui::Modifiers::NONE)),
                "stab" if open => events.push(key(egui::Key::Tab, egui::Modifiers::SHIFT)),
                "enter" if open => events.push(key(egui::Key::Enter, egui::Modifiers::NONE)),
                "esc" if open => events.push(key(egui::Key::Escape, egui::Modifiers::NONE)),
                "cellundo" if open => events.push(undo_key()),
                "cellredo" if open => events.push(key(egui::Key::Y, egui::Modifiers::COMMAND)),
                // The bar's Undo and Redo: what their action runs (round 22 N3).
                "barundo" | "barredo" if open => {
                    super::history_step(&w.ctx, &mut d, op == "barredo")
                }
                "select" if open => events.push(key(egui::Key::A, egui::Modifiers::COMMAND)),
                "bold" if open => {
                    let bold = crate::markdown::format::Command::Inline(
                        crate::markdown::format::Inline::Bold,
                    );
                    let _ = super::format::run(&w.ctx, &mut d, bold, Default::default());
                }
                "away" if open => {
                    let p = read_char_pos(&w, &d, d.text.find("Five").unwrap() + 1);
                    let [down, up] = click_at(p);
                    w.run(&mut d, vec![egui::Event::PointerMoved(p), down]);
                    events.push(up);
                }
                "action" | "actundo" if open => {
                    let (label, ok) = match next(6) {
                        0 => ("Row above", true),
                        1 => ("Row below", true),
                        2 => ("Column left", true),
                        3 => ("Column right", true),
                        4 => (
                            "Delete row",
                            d.text[at..]
                                .lines()
                                .take_while(|l| l.starts_with('|'))
                                .count()
                                > 4,
                        ),
                        _ => (
                            "Delete column",
                            d.text[at..].lines().next().unwrap().matches('|').count() > 3,
                        ),
                    };
                    let Some(p) = menu_text_at(&shapes, label).filter(|_| ok) else {
                        continue;
                    };
                    // Onto the card a frame before the press (R-Q27); the
                    // pointer may rest at `p` from the last action, so it
                    // moves there by way of a point beside it.
                    let [down, up] = click_at(p);
                    w.run(
                        &mut d,
                        vec![egui::Event::PointerMoved(p - egui::vec2(1.0, 0.0))],
                    );
                    w.run(&mut d, vec![egui::Event::PointerMoved(p)]);
                    w.run(&mut d, vec![down]);
                    events.push(up);
                }
                "mode" => {
                    // A Source round trip, as Ctrl+Shift+E's cycle makes.
                    d.mode = Mode::Source;
                    w.run(&mut d, vec![]);
                    w.run(&mut d, vec![]);
                    d.mode = Mode::Read;
                }
                "other" => {
                    // The second tab: a cell typed into and left.
                    let (r, c) = (next(3), next(2));
                    log.push(format!("other {r},{c}"));
                    w.caret(&mut e, 0);
                    super::read::edit::open_cell(&w.ctx, super::editor_id(&e), 0, r, c);
                    for _ in 0..3 {
                        w.run(&mut e, vec![]);
                    }
                    type_text(&mut w, &mut e, "Q");
                    w.run(&mut e, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
                    w.run(&mut e, vec![]);
                    w.caret(&mut d, 0);
                    continue;
                }
                "undo" if !open => events.push(undo_key()),
                "redo" if !open => events.push(key(egui::Key::Y, egui::Modifiers::COMMAND)),
                _ => continue,
            }
            if !op.starts_with("open") && !op.starts_with("type") {
                log.push(op.into());
            }
            if matches!(op, "open" | "tab" | "stab" | "enter") {
                seen.clear();
            }
            w.run(&mut d, events);
            for _ in 0..3 {
                shapes = w.run(&mut d, vec![]);
            }
            if op == "actundo" {
                let done = d.text.clone();
                docs.push(done.clone());
                w.run(&mut d, vec![undo_key()]);
                for _ in 0..3 {
                    shapes = w.run(&mut d, vec![]);
                }
                assert!(
                    docs.contains(&d.text) && d.text != done,
                    "seed {seed}: Ctrl+Z after a card action did not take it back, after {log:?}"
                );
                seen.clear();
            }
            let op = match op {
                "barundo" => "cellundo",
                "barredo" => "cellredo",
                op => op,
            };
            if op == "cellundo" && fresh {
                assert!(
                    docs.contains(&d.text),
                    "seed {seed}: Ctrl+Z in a fresh cell made a text the document never held, after {log:?}"
                );
                seen.clear();
            }
            docs.push(d.text.clone());
            match cell(&d) {
                Some(now) if op == "cellundo" && !fresh => assert!(
                    seen.contains(&now),
                    "seed {seed}: undo in a cell wrote {now:?}, not one of {seen:?}, after {log:?}"
                ),
                Some(now) => seen.push(now),
                None => seen.clear(),
            }
        }
        // Leave any cell, then undo to the start.
        if super::read::edit::cell_at(&w.ctx, id).is_some() {
            let p = read_char_pos(&w, &d, d.text.find("Five").unwrap() + 1);
            let [down, up] = click_at(p);
            w.run(&mut d, vec![egui::Event::PointerMoved(p), down]);
            w.run(&mut d, vec![up]);
            for _ in 0..3 {
                w.run(&mut d, vec![]);
            }
        }
        let top = d.text.clone();
        let mut steps = Vec::new();
        for _ in 0..200 {
            if d.text == text {
                break;
            }
            let before = d.text.clone();
            w.run(&mut d, vec![undo_key()]);
            w.run(&mut d, vec![]);
            steps.push(d.text.clone());
            if d.text == before && steps.len() > 1 && steps[steps.len() - 2] == before {
                break;
            }
        }
        assert_eq!(
            d.text, text,
            "seed {seed}: undo stopped short after {log:?}"
        );
        assert!(!d.is_dirty(), "seed {seed}: dirty at the original");
        // As many redos as undos: back to where undo started.
        for _ in 0..steps.len() {
            w.run(&mut d, vec![key(egui::Key::Y, egui::Modifiers::COMMAND)]);
            w.run(&mut d, vec![]);
        }
        assert_eq!(
            d.text, top,
            "seed {seed}: redo did not return after {log:?}"
        );
    }
}

/// Round 17 N1: a format that does not apply in an open cell explains
/// itself as a passing hint, not a failure that stays until dismissed.
#[test]
fn a_format_a_cell_cannot_take_is_a_hint_not_a_failure() {
    use crate::markdown::format::{Block, Command, Inline};
    let text = "Para.\n\n| a | b |\n|---|---|\n| one | 2 |\n\nEnd.\n";
    for cmd in [Command::Block(Block::Quote), Command::Inline(Inline::Bold)] {
        let mut w = Win::new();
        w.step = 0.05;
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.into();
        w.caret(&mut d, 0);
        let id = super::editor_id(&d);
        super::read::edit::open_cell(&w.ctx, id, text.find("| a").unwrap(), 1, 0);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        let said = super::format::run(&w.ctx, &mut d, cmd, Default::default());
        assert!(
            matches!(said, Ok(Some(_))),
            "{cmd:?} in a cell said {said:?}"
        );
    }
}

/// Round 16 N1: with text selected in an open cell, Bold (Ctrl+B, or the
/// bar's Format popover, whose click keeps the cell) wraps the cell's
/// selection; the cell stays open with the selection on the bold text.
#[test]
fn bold_in_an_open_cell_formats_its_selection() {
    use crate::markdown::format::{Command, Inline};
    let text = "Para.\n\n| a | b |\n|---|---|\n| one two | 2 |\n\nEnd.\n";
    for route in ["chord", "bar"] {
        let mut w = Win::new();
        w.step = 0.05;
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.into();
        w.caret(&mut d, 0);
        let id = super::editor_id(&d);
        super::read::edit::open_cell(&w.ctx, id, text.find("| a").unwrap(), 1, 0);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        let field = super::read::edit::cell_field();
        let mut st = egui::text_edit::TextEditState::load(&w.ctx, field).expect("no cell field");
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(3),
        )));
        st.store(&w.ctx, field);
        w.run(&mut d, vec![]);
        if route == "bar" {
            // A click on the popover's area, as on its Bold row.
            let at = egui::pos2(850.0, 650.0);
            let popover = egui::Rect::from_center_size(at, egui::vec2(60.0, 30.0));
            super::format::keep_focus_over(&w.ctx, "popover", Some(popover));
            let [down, up] = click_at(at);
            w.run(&mut d, vec![egui::Event::PointerMoved(at), down]);
            super::format::keep_focus_over(&w.ctx, "popover", Some(popover));
            w.run(&mut d, vec![up]);
        }
        let said = super::format::run(
            &w.ctx,
            &mut d,
            Command::Inline(Inline::Bold),
            Default::default(),
        );
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        assert_eq!(
            super::read::edit::cell_at(&w.ctx, id),
            Some((1, 0)),
            "{route}: Bold closed the cell ({said:?})"
        );
        assert!(
            d.text.contains("| **one** two |"),
            "{route}: not bold: {:?}",
            d.text
        );
        let st = egui::text_edit::TextEditState::load(&w.ctx, field).unwrap();
        let r = st.cursor.char_range().expect("no selection");
        let (lo, hi) = (
            r.primary.index.0.min(r.secondary.index.0),
            r.primary.index.0.max(r.secondary.index.0),
        );
        assert_eq!(
            (lo, hi),
            (2, 5),
            "{route}: the selection is not on the bold word"
        );
    }
}

/// Round 16 N2: Escape on an open cell's right-click menu closes the menu
/// only; the cell stays open with its typing, and a second Escape leaves.
#[test]
fn escape_on_the_cells_menu_keeps_the_cell() {
    let text = "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nEnd.\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    super::read::edit::open_cell(&w.ctx, id, text.find("| a").unwrap(), 1, 0);
    w.run(&mut d, vec![]);
    w.run(&mut d, vec![]);
    w.run(&mut d, vec![egui::Event::Text("K".into())]);
    let (_, cell) = super::read::edit::editor_and_cell(&w.ctx).expect("no cell editor");
    let pos = cell.center();
    let right = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    w.run(&mut d, vec![egui::Event::PointerMoved(pos), right(true)]);
    w.run(&mut d, vec![right(false)]);
    let mut shapes = Vec::new();
    for _ in 0..3 {
        shapes = w.run(&mut d, vec![]);
    }
    assert!(menu_text_at(&shapes, "Cut").is_some(), "no menu");
    w.run(&mut d, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
    for _ in 0..2 {
        shapes = w.run(&mut d, vec![]);
    }
    assert!(
        menu_text_at(&shapes, "Cut").is_none(),
        "Escape left the menu"
    );
    assert_eq!(
        super::read::edit::cell_at(&w.ctx, id),
        Some((1, 0)),
        "Escape on the menu closed the cell"
    );
    assert!(d.text.contains('K'), "the typing went: {:?}", d.text);
    w.run(&mut d, vec![egui::Event::Text("J".into())]);
    assert!(
        d.text.contains('J'),
        "the cell lost its focus: {:?}",
        d.text
    );
    w.run(&mut d, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
    w.run(&mut d, vec![]);
    assert_eq!(
        super::read::edit::cell_at(&w.ctx, id),
        None,
        "Escape stayed"
    );
}

/// Drive F6: a right-click inside an open cell brings the text menu for
/// the cell (Cut, Copy, Paste, Select all) with the Table submenu, whose
/// actions go through the card's path; the cell stays open meanwhile.
#[test]
fn a_right_click_in_an_open_cell_brings_its_menu() {
    let text = "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nEnd.\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    super::read::edit::open_cell(&w.ctx, id, text.find("| a").unwrap(), 1, 0);
    w.run(&mut d, vec![]);
    w.run(&mut d, vec![]);
    let (_, cell) = super::read::edit::editor_and_cell(&w.ctx).expect("no cell editor");
    let pos = cell.center();
    let right = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    w.run(&mut d, vec![egui::Event::PointerMoved(pos), right(true)]);
    w.run(&mut d, vec![right(false)]);
    let mut shapes = w.run(&mut d, vec![]);
    for _ in 0..2 {
        shapes = w.run(&mut d, vec![]);
    }
    for word in ["Cut", "Copy", "Paste", "Select all", "Table"] {
        assert!(
            menu_text_at(&shapes, word).is_some(),
            "no {word} in the cell's menu"
        );
    }
    assert_eq!(
        super::read::edit::cell_at(&w.ctx, id),
        Some((1, 0)),
        "the menu closed the cell"
    );
    let table = menu_text_at(&shapes, "Table").unwrap();
    w.run(&mut d, vec![egui::Event::PointerMoved(table)]);
    for _ in 0..3 {
        shapes = w.run(&mut d, vec![]);
    }
    // The submenu's Row below, not the card's.
    let card = super::read::edit::card_rect(&w.ctx).expect("no card");
    let item = shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "Row below" => {
                Some(t.visual_bounding_rect().center()).filter(|p| !card.contains(*p))
            }
            _ => None,
        })
        .expect("no Row below in the Table submenu");
    w.run(&mut d, vec![egui::Event::PointerMoved(item)]);
    let [down, up] = click_at(item);
    w.run(&mut d, vec![down]);
    w.run(&mut d, vec![up]);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    assert_eq!(
        d.text, "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n|  |  |\n\nEnd.\n",
        "Row below did nothing"
    );
    assert_eq!(super::read::edit::cell_at(&w.ctx, id), Some((2, 0)));
}

/// Drive F12: an indented code block's first and last lines sit as far
/// inside its card as a fenced block's do.
#[test]
fn an_indented_code_block_has_the_fenced_insets() {
    // (Top of the card to "one", "two" to the card's bottom), at the
    // glyphs' baselines.
    let insets = |text: &str| {
        let mut w = Win::new();
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.into();
        let mut shapes = Vec::new();
        for _ in 0..3 {
            shapes = w.run(&mut d, vec![]);
        }
        let pal = crate::theme::builtin(&w.settings.theme);
        let card = shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Vec(v) => v.iter().find_map(|s| match s {
                    egui::Shape::Rect(r) if r.fill == pal.code_bg.0 => Some(r.rect),
                    _ => None,
                }),
                egui::Shape::Rect(r) if r.fill == pal.code_bg.0 => Some(r.rect),
                _ => None,
            })
            .expect("no code card");
        let (pos, g) = shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.text() == text => Some((t.pos, t.galley.clone())),
                _ => None,
            })
            .expect("no page text");
        let y = |ch: char| {
            pos.y
                + g.rows
                    .iter()
                    .find_map(|r| {
                        (r.glyphs.iter())
                            .find(|c| c.chr == ch)
                            .map(|c| r.pos.y + c.pos.y)
                    })
                    .unwrap()
        };
        (y('o') - card.top(), card.bottom() - y('w'))
    };
    let fenced = insets("```\none\ntwo\n```\n\nafter\n");
    let indented = insets("    one\n    two\n\nafter\n");
    assert!(
        (fenced.0 - indented.0).abs() < 1.0 && (fenced.1 - indented.1).abs() < 1.0,
        "indented (top, bottom) {indented:?}, fenced {fenced:?}"
    );
}

/// Drive F13: a column of numbers keeps its header on one line when a long
/// cell elsewhere makes the table wrap (as typing in a cell does).
#[test]
fn a_number_columns_header_never_wraps() {
    let long = "and a few more words to make it long enough to wrap around ".repeat(4);
    let text = format!(
        "| Query | Old cluster | FTS5 |\n|---|---|---|\n| Single word | 38 ms | 4 ms |\n| Prefix {long}| 61 ms | 11 ms |\n"
    );
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text;
    let mut shapes = Vec::new();
    for _ in 0..3 {
        shapes = w.run(&mut d, vec![]);
    }
    let rows = shapes
        .iter()
        .find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text() == "Old cluster" => Some(t.galley.rows.len()),
            _ => None,
        })
        .expect("no Old cluster header");
    assert_eq!(rows, 1, "the number column's header wrapped");
}

/// R-K1g (3)(b): fence lines are not caret stops; Up and Down step over
/// them.
#[test]
fn fence_lines_are_not_stops() {
    let up = || key(egui::Key::ArrowUp, ENTER);
    let down = || key(egui::Key::ArrowDown, ENTER);
    let (w, d, _) = press("Para.\n\n```\n|x\n```\n\nEnd.\n", Mode::Read, vec![up()]);
    let s = shown(&w, &d);
    assert!(!s.contains("```\n|") && !s.contains("|```"), "{s:?}");
    let (w, d, _) = press("Para.\n\n```\nx|\n```\n\nEnd.\n", Mode::Read, vec![down()]);
    let s = shown(&w, &d);
    assert!(!s.contains("x\n|```") && !s.contains("```|"), "{s:?}");
}

/// R-K1g (5): a code block's language is a muted label beside Copy; a
/// click edits it, Enter writes it into the fence, and the text stays.
#[test]
fn the_code_language_label_edits_the_fence() {
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = "Para.\n\n```rust\nlet x;\n```\n".into();
    w.caret(&mut d, 0);
    let shapes = w.run(&mut d, vec![]);
    let label = shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "rust" => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .expect("no language label");
    w.run(&mut d, vec![egui::Event::PointerMoved(label)]);
    let [down, up] = click_at(label);
    w.run(&mut d, vec![down]);
    w.run(&mut d, vec![up]);
    w.run(&mut d, vec![]);
    let select_all = key(egui::Key::A, egui::Modifiers::COMMAND);
    w.run(&mut d, vec![select_all, egui::Event::Text("python".into())]);
    w.run(&mut d, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
    w.run(&mut d, vec![]);
    assert_eq!(d.text, "Para.\n\n```python\nlet x;\n```\n");
}

/// R-T2: the language field fits the 22 px label band, so it never spills
/// into the code under it.
#[test]
fn the_code_language_field_fits_its_band() {
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = "Para.\n\n```rust\nlet x;\n```\n".into();
    w.caret(&mut d, 0);
    let shapes = w.run(&mut d, vec![]);
    let label = shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "rust" => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .expect("no language label");
    w.run(&mut d, vec![egui::Event::PointerMoved(label)]);
    let [down, up] = click_at(label);
    w.run(&mut d, vec![down]);
    w.run(&mut d, vec![up]);
    w.run(&mut d, vec![]);
    let shapes = w.run(&mut d, vec![]);
    // The focus stroke's width marks the field (this window keeps egui's colours).
    let field = crate::style::tests::rects(&shapes)
        .into_iter()
        .find(|r| r.stroke.width == crate::style::FOCUS_WIDTH)
        .expect("no focused field");
    assert!(field.rect.height() <= 22.0, "field {:?}", field.rect);
}

/// R-K1g (5): with the caret on an image, Backspace removes the line,
/// Enter adds a paragraph below and typing starts one there.
#[test]
fn keys_on_an_image_act_on_it_whole() {
    let doc = "One.\n\n![pic](|p.png)\n\nTwo.\n";
    let bs = key(egui::Key::Backspace, ENTER);
    let (_, d, _) = press(doc, Mode::Read, vec![bs]);
    assert_eq!(d.text, "One.\n\nTwo.\n");
    let (_, d, _) = press(doc, Mode::Read, vec![key(egui::Key::Enter, ENTER)]);
    assert_eq!(d.text, "One.\n\n![pic](p.png)\n\n\n\nTwo.\n");
    let (_, d, _) = press(doc, Mode::Read, vec![egui::Event::Text("x".into())]);
    assert_eq!(d.text, "One.\n\n![pic](p.png)\n\nx\n\nTwo.\n");
}

/// R-K1g (5): Ctrl+K on an image's stop opens its card; Enter writes the
/// new description back as one undo step, and Remove takes the line.
#[test]
fn the_image_card_edits_and_removes() {
    use crate::markdown::format::Command;
    use crate::settings::ReadMarkers;
    let text = "One.\n\n![pic](p.png)\n\nTwo.\n";
    let open = || {
        let mut w = Win::new();
        w.step = 0.05;
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.into();
        w.caret(&mut d, text.find("p.png").unwrap());
        w.run(&mut d, vec![]);
        let _ = super::format::run(&w.ctx, &mut d, Command::Link, ReadMarkers::Never);
        w.run(&mut d, vec![]);
        w.run(&mut d, vec![]);
        (w, d)
    };
    let (mut w, mut d) = open();
    let field = w.ctx.memory(|m| m.focused());
    assert!(
        field.is_some() && field != Some(super::editor_id(&d)),
        "no card field"
    );
    // Design review: the picture keeps its selection ring while its card is open.
    let accent = crate::theme::builtin(&w.settings.theme).accent.0;
    let shapes = w.run(&mut d, vec![]);
    let ring = shapes.iter().any(|s| {
        matches!(&s.shape, egui::Shape::Rect(r) if r.stroke.color == accent && r.stroke.width >= 2.0)
    });
    assert!(ring, "no ring while the card is open");
    let words: Vec<String> = shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    for caption in ["Description", "Address"] {
        assert!(
            words.iter().any(|w| w == caption),
            "no {caption} caption: {words:?}"
        );
    }
    let all = key(egui::Key::A, egui::Modifiers::COMMAND);
    w.run(&mut d, vec![all, egui::Event::Text("A cat".into())]);
    w.run(&mut d, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
    w.run(&mut d, vec![]);
    assert_eq!(d.text, "One.\n\n![A cat](p.png)\n\nTwo.\n");
    w.run(&mut d, vec![undo_key()]);
    w.run(&mut d, vec![]);
    assert_eq!(d.text, text, "not one undo step");
    let (mut w, mut d) = open();
    let shapes = w.run(&mut d, vec![]);
    let remove = shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "Remove" => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .expect("no Remove on the card");
    w.run(&mut d, vec![egui::Event::PointerMoved(remove)]);
    let [down, up] = click_at(remove);
    w.run(&mut d, vec![down]);
    w.run(&mut d, vec![up]);
    w.run(&mut d, vec![]);
    assert_eq!(d.text, "One.\n\nTwo.\n");
}

/// R-K1g (5): a table is one caret stop at its start; Down from it goes on
/// past the table, Up from below comes back to it.
#[test]
fn a_table_is_one_stop() {
    let t = "Para|.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n\nEnd.\n";
    let down = || key(egui::Key::ArrowDown, ENTER);
    let up = || key(egui::Key::ArrowUp, ENTER);
    let table = t.replacen('|', "", 1).find("| a").unwrap();
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Read);
    d.text = t.replacen('|', "", 1);
    w.caret(&mut d, 4);
    let mut at = vec![];
    for _ in 0..4 {
        w.run(&mut d, vec![down()]);
        w.run(&mut d, vec![]);
        at.push(w.caret_at(&d).unwrap());
    }
    assert!(at.contains(&table), "never rested on the table: {at:?}");
    let end = d.text.find("End").unwrap();
    assert!(at.contains(&end), "never left the table: {at:?}");
    let table_end = d.text.find("\n\nEnd").unwrap();
    let inside = |b: usize| b > table && b < table_end;
    assert!(
        !at.iter().any(|b| inside(*b)),
        "rested inside the table: {at:?}"
    );
    w.caret(&mut d, end);
    let mut back = vec![];
    for _ in 0..2 {
        w.run(&mut d, vec![up()]);
        w.run(&mut d, vec![]);
        back.push(w.caret_at(&d).unwrap());
    }
    assert!(
        !back.iter().any(|b| inside(*b)),
        "rested inside going up: {back:?}"
    );
    assert!(
        back.contains(&table),
        "never rested on the table going up: {back:?}"
    );
}

/// R-K1g (5): Enter on a table's stop shows it as text, where typing edits
/// the rows; the caret leaving ends it. Typing on the stop otherwise starts a
/// paragraph below.
#[test]
fn enter_on_a_table_edits_its_first_cell() {
    let text = "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nEnd.\n";
    let table = text.find("| a").unwrap();
    let start = || {
        let mut w = Win::new();
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.into();
        w.caret(&mut d, table);
        w.run(&mut d, vec![]);
        (w, d)
    };
    let (mut w, mut d) = start();
    let id = super::editor_id(&d);
    w.run(&mut d, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
    w.run(&mut d, vec![]);
    assert_eq!(d.text, text, "Enter wrote something");
    // Second landing: Enter edits the first cell in place.
    assert_eq!(
        super::read::edit::cell_at(&w.ctx, id),
        Some((0, 0)),
        "no cell"
    );
    assert_eq!(super::read::edit::as_text(&w.ctx, id), None);
    w.run(&mut d, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
    w.run(&mut d, vec![]);
    assert_eq!(super::read::edit::cell_at(&w.ctx, id), None, "Escape stays");
    assert_eq!(d.text, text, "Escape wrote something");
    // "Edit table as text" still shows the rows.
    super::read::edit::edit_table_as_text(&w.ctx, id, &d.text, table);
    w.caret(&mut d, table);
    assert!(
        super::read::edit::as_text(&w.ctx, id).is_some(),
        "not shown as text"
    );
    type_text(&mut w, &mut d, "x");
    assert!(
        d.text.contains("x| a | b |"),
        "typing did not edit the row: {:?}",
        d.text
    );
    let end = d.text.find("End").unwrap();
    w.caret(&mut d, end);
    w.run(&mut d, vec![]);
    assert_eq!(
        super::read::edit::as_text(&w.ctx, id),
        None,
        "still shown as text"
    );
    let (mut w, mut d) = start();
    type_text(&mut w, &mut d, "y");
    assert!(d.text.contains("| 1 | 2 |\n\ny\n"), "{:?}", d.text);
}

/// Final review G4: typing on the blank line under a Read table starts a
/// paragraph of its own, with a blank line each side, as one undo step; it
/// made a table row and pulled the next paragraph into the table.
#[test]
fn typing_under_a_read_table_starts_a_paragraph() {
    let text = "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nEnd.\n";
    for (doc, want) in [
        (
            text,
            "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nZ\n\nEnd.\n",
        ),
        // At the end of the file too.
        (
            "| a | b |\n|---|---|\n| 1 | 2 |\n",
            "| a | b |\n|---|---|\n| 1 | 2 |\n\nZ\n",
        ),
    ] {
        let mut w = Win::new();
        let mut d = Document::new_untitled(Mode::Read);
        d.text = doc.into();
        let below = doc.find("| 2 |\n").unwrap() + "| 2 |\n".len();
        w.caret(&mut d, below);
        type_text(&mut w, &mut d, "Z");
        w.run(&mut d, vec![]);
        assert_eq!(d.text, want);
        w.run(&mut d, vec![undo_key()]);
        w.run(&mut d, vec![]);
        assert_eq!(d.text, doc, "undo is not one step");
    }
}

/// R-K1g (6): a find match inside a link's hidden address marks the link's
/// shown text, not an invisible sliver.
#[test]
fn a_hidden_find_hit_marks_its_owner() {
    let text = "See [docs](https://x.y/page) here.\n";
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    let at = text.find("page").unwrap();
    w.find = Some(at..at + 4);
    w.run(&mut d, vec![]);
    let shapes = w.run(&mut d, vec![]);
    let pal = crate::theme::builtin(&w.settings.theme);
    let tint = pal.accent.0.gamma_multiply(0.22);
    let mark = shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Rect(r) if r.fill == tint => Some(r.rect),
            _ => None,
        })
        .expect("no find mark");
    assert!(mark.width() > 10.0, "the mark is a sliver: {mark:?}");
}

/// Final review G2: find in Read marks a match inside a drawn table on its
/// cell, with find's wash and the current one's underline, paints nothing
/// over the hidden source line beside the table, and Escape back to the
/// page leaves the caret on the match: its cell opens with it selected.
#[test]
fn find_in_a_read_table_marks_the_cell() {
    let text =
        "Intro.\n\n| Name | Time |\n|---|---:|\n| alpha | 12 ms |\n| beta | 30 ms |\n\nEnd.\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    let id = super::editor_id(&d);
    let mut f = crate::find::Find::new();
    f.query = "ms".into();
    f.refresh(d.id, &d.text);
    crate::find::share(&w.ctx, &f);
    let hit = f.hit().unwrap();
    w.find = Some(hit.clone());
    // The page is up before the bar's Enter jumps to the match.
    w.run(&mut d, vec![]);
    w.jump = true;
    w.run(&mut d, vec![]);
    let shapes = w.run(&mut d, vec![]);
    let pal = crate::theme::builtin(&w.settings.theme);
    let fills = |c: egui::Color32| -> Vec<egui::Rect> {
        (shapes.iter())
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.fill == c => Some(r.rect),
                _ => None,
            })
            .collect()
    };
    let cur = fills(pal.accent.0.gamma_multiply(0.22));
    assert_eq!(cur.len(), 1, "current marks: {cur:?}");
    let cell = |r: egui::Rect| super::read::edit::cell_under(&w.ctx, id, r.center());
    assert_eq!(cell(cur[0]).map(|c| (c.1, c.2)), Some((1, 1)), "{cur:?}");
    let others = fills(crate::find::other_tint(&pal));
    assert_eq!(others.len(), 1, "other marks: {others:?}");
    assert_eq!(cell(others[0]).map(|c| (c.1, c.2)), Some((2, 1)));
    // Every accent line lies on the current cell, none out to the column edge.
    for s in &shapes {
        if let egui::Shape::LineSegment { points, stroke } = &s.shape
            && stroke.color == pal.accent.0
        {
            for p in points {
                assert!(
                    cur[0].expand(2.0).contains(*p),
                    "a line at {points:?} outside the cell {:?}",
                    cur[0]
                );
            }
        }
    }
    // Escape: the bar goes and the editor takes the keyboard.
    w.find = None;
    w.ctx.memory_mut(|m| m.request_focus(id));
    w.run(&mut d, vec![]);
    w.run(&mut d, vec![]);
    assert_eq!(
        super::read::edit::cell_at(&w.ctx, id),
        Some((1, 1)),
        "no cell open"
    );
    let field = super::read::edit::cell_field();
    let sel = egui::text_edit::TextEditState::load(&w.ctx, field)
        .and_then(|s| s.cursor.char_range())
        .map(|r| {
            let [a, b] = r.sorted_cursors();
            (a.index.0, b.index.0)
        });
    assert_eq!(sel, Some((3, 5)), "the match is not selected in its cell");
}

/// The current match's underline spans the match, 1 px inside its wash,
/// as it did before the cell marks shared its painter (G2 follow-up: the
/// README find image showed it 2 px wider and 1 px lower).
#[test]
fn the_find_underline_spans_the_match() {
    let text = "the cat and the dog\n";
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Source);
    d.text = text.into();
    w.find = Some(4..7);
    w.run(&mut d, vec![]);
    let shapes = w.run(&mut d, vec![]);
    let pal = crate::theme::builtin(&w.settings.theme);
    let wash = (shapes.iter())
        .find_map(|s| match &s.shape {
            egui::Shape::Rect(r) if r.fill == pal.accent.0.gamma_multiply(0.22) => Some(r.rect),
            _ => None,
        })
        .expect("no wash");
    let line = (shapes.iter())
        .find_map(|s| match &s.shape {
            egui::Shape::LineSegment { points, stroke } if stroke.color == pal.accent.0 => {
                Some(*points)
            }
            _ => None,
        })
        .expect("no underline");
    assert_eq!(
        (line[0].x, line[1].x, line[0].y),
        (wash.left() + 1.0, wash.right() - 1.0, wash.bottom()),
        "wash {wash:?}"
    );
}

/// Drive F8: find marks every match in view, the others in a quieter
/// tint than the current one, which alone keeps its underline; in every
/// editable view.
#[test]
fn find_marks_every_match_and_the_current_one_stronger() {
    let text = "the cat and the dog and the end\n";
    for mode in [Mode::Read, Mode::Live, Mode::Source] {
        let mut w = Win::new();
        let mut d = Document::new_untitled(mode);
        d.text = text.into();
        let mut f = crate::find::Find::new();
        f.query = "the".into();
        f.refresh(d.id, &d.text);
        crate::find::share(&w.ctx, &f);
        w.find = f.hit();
        w.run(&mut d, vec![]);
        let shapes = w.run(&mut d, vec![]);
        let pal = crate::theme::builtin(&w.settings.theme);
        let count = |c: egui::Color32| {
            shapes
                .iter()
                .filter(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.fill == c))
                .count()
        };
        assert_eq!(
            count(pal.accent.0.gamma_multiply(0.22)),
            1,
            "{mode:?}: current"
        );
        assert_eq!(
            count(crate::find::other_tint(&pal)),
            2,
            "{mode:?}: the others"
        );
    }
}

/// R-K1g (3)(h): moving the caret never reparses the page; the stop
/// lookup reads the layouter's cache.
#[test]
fn caret_moves_never_reparse() {
    use crate::markdown::page::PARSES;
    let text = "One line.\n\nTwo line.\n\n```\ncode\n```\n\nThree.\n";
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    w.run(&mut d, vec![]);
    let before = PARSES.with(|n| n.get());
    for k in [
        egui::Key::ArrowDown,
        egui::Key::ArrowDown,
        egui::Key::ArrowUp,
    ] {
        w.run(&mut d, vec![key(k, ENTER)]);
        w.run(&mut d, vec![]);
    }
    assert_eq!(d.text, text);
    let after = PARSES.with(|n| n.get());
    assert_eq!(after - before, 0, "caret moves reparsed the page");
}

/// An open cell or image card scrolled out of view stays open, and the
/// frames while it is away never reparse the page.
#[test]
fn an_open_cell_or_card_out_of_view_never_reparses() {
    use crate::markdown::page::PARSES;
    let mut text = "| a | b |\n|---|---|\n| 1 | 2 |\n\n![pic](p.png)\n\n".to_owned();
    for i in 0..200 {
        text.push_str(&format!("Line {i}.\n\n"));
    }
    for cell in [true, false] {
        let mut w = Win::new();
        w.step = 0.05;
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.clone();
        w.caret(&mut d, 0);
        let id = super::editor_id(&d);
        match cell {
            true => super::read::edit::open_cell(&w.ctx, id, 0, 1, 0),
            false => super::read::edit::open_image_card(&w.ctx, id, text.find("![").unwrap()),
        }
        for _ in 0..5 {
            w.run(&mut d, vec![]);
        }
        let at = egui::pos2(450.0, 600.0);
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -3000.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        };
        w.run(&mut d, vec![egui::Event::PointerMoved(at), wheel]);
        for _ in 0..10 {
            w.run(&mut d, vec![]);
        }
        let image = read_char_pos(&w, &d, text.find("![").unwrap());
        assert!(
            image.y < 0.0,
            "cell {cell}: not scrolled away, image at {image:?}"
        );
        let before = PARSES.with(|n| n.get());
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        let after = PARSES.with(|n| n.get());
        match cell {
            true => assert!(
                super::read::edit::cell_at(&w.ctx, id).is_some(),
                "cell closed"
            ),
            false => assert!(super::read::edit::card_open(&w.ctx, id), "card closed"),
        }
        assert_eq!(after - before, 0, "cell {cell}: reparsed off screen");
    }
}

/// A cell holding a trailing space or a bare pipe settles once typed: the
/// idle frames after it never rewrite the table.
#[test]
fn an_idle_cell_with_a_space_or_pipe_writes_nothing() {
    use crate::markdown::table::WRITES;
    let text = "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nEnd.\n";
    for typed in ["x ", "x|y"] {
        let mut w = Win::new();
        w.step = 0.05;
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.into();
        w.caret(&mut d, 0);
        let id = super::editor_id(&d);
        super::read::edit::open_cell(&w.ctx, id, text.find("| a").unwrap(), 1, 0);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        w.run(&mut d, vec![egui::Event::Text(typed.into())]);
        w.run(&mut d, vec![]);
        let written = d.text.clone();
        let before = WRITES.with(|n| n.get());
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        let idle = WRITES.with(|n| n.get()) - before;
        assert_eq!(idle, 0, "{typed:?}: idle frames wrote");
        assert_eq!(d.text, written);
        assert_ne!(d.text, text, "{typed:?} was not typed");
    }
}

/// R-K1g (8): with the bubble up and nothing changing, a frame never
/// rescans the document for the bubble's ticks (the 256 KB bench).
#[test]
fn an_idle_bubble_never_rescans() {
    use crate::markdown::format::SCANS;
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = "First line.\n\nSome **bold** words here.\n".into();
    w.caret(&mut d, 0);
    let p = read_char_pos(&w, &d, "First line.\n\nSo".chars().count());
    w.run(&mut d, vec![egui::Event::PointerMoved(p)]);
    let [down, up] = click_at(p);
    for e in [down.clone(), up.clone(), down, up] {
        w.run(&mut d, vec![e]);
    }
    w.run(&mut d, vec![]);
    assert!(super::format::bubble_rect(&w.ctx).is_some(), "no bubble");
    let before = SCANS.with(|n| n.get());
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    assert!(
        super::format::bubble_rect(&w.ctx).is_some(),
        "the bubble went"
    );
    assert_eq!(SCANS.with(|n| n.get()) - before, 0, "idle frames rescanned");
}

/// Design review (R-K1g (8)): the bubble's six labels share one baseline.
#[test]
fn the_bubble_labels_share_a_baseline() {
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = "First line.\n\nSome words here.\n".into();
    w.caret(&mut d, 0);
    let p = read_char_pos(&w, &d, "First line.\n\nSome w".chars().count());
    w.run(&mut d, vec![egui::Event::PointerMoved(p)]);
    let [down, up] = click_at(p);
    for e in [down.clone(), up.clone(), down, up] {
        w.run(&mut d, vec![e]);
    }
    let shapes = w.run(&mut d, vec![]);
    let bubble = super::format::bubble_rect(&w.ctx).expect("no bubble");
    let lines: Vec<(String, f32)> = shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) if bubble.contains(t.pos) => {
                let row = &t.galley.rows[0];
                let g = row.row.glyphs.first()?;
                Some((t.galley.text().to_owned(), t.pos.y + row.pos.y + g.pos.y))
            }
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 6, "{lines:?}");
    let first = lines[0].1;
    assert!(
        lines.iter().all(|(_, y)| (y - first).abs() < 0.6),
        "{lines:?}"
    );
}

/// R-K1g (5), second landing: a click on a cell edits it in place; Tab
/// moves to the next cell and Enter down a row, each commit one undo step
/// that rewrites only the changed rows.
#[test]
fn table_cells_edit_in_place() {
    let text = "Para.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nEnd.\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let shapes = w.run(&mut d, vec![]);
    let one = shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "1" => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .expect("no drawn cell 1");
    w.run(&mut d, vec![egui::Event::PointerMoved(one)]);
    let [down, up] = click_at(one);
    w.run(&mut d, vec![down]);
    w.run(&mut d, vec![up]);
    w.run(&mut d, vec![]);
    let id = super::editor_id(&d);
    assert_eq!(
        super::read::edit::cell_at(&w.ctx, id),
        Some((1, 0)),
        "no cell field"
    );
    let all = key(egui::Key::A, egui::Modifiers::COMMAND);
    w.run(&mut d, vec![all.clone(), egui::Event::Text("9".into())]);
    w.run(&mut d, vec![key(egui::Key::Tab, egui::Modifiers::NONE)]);
    w.run(&mut d, vec![]);
    assert_eq!(
        super::read::edit::cell_at(&w.ctx, id),
        Some((1, 1)),
        "Tab did not move on"
    );
    assert!(d.text.contains("| 9 | 2 |"), "{:?}", d.text);
    w.run(&mut d, vec![key(egui::Key::Tab, egui::Modifiers::SHIFT)]);
    w.run(&mut d, vec![]);
    assert_eq!(
        super::read::edit::cell_at(&w.ctx, id),
        Some((1, 0)),
        "Shift+Tab"
    );
    w.run(&mut d, vec![key(egui::Key::Tab, egui::Modifiers::NONE)]);
    w.run(&mut d, vec![]);
    w.run(&mut d, vec![all, egui::Event::Text("8".into())]);
    w.run(&mut d, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
    w.run(&mut d, vec![]);
    assert_eq!(d.text, "Para.\n\n| a | b |\n|---|---|\n| 9 | 8 |\n\nEnd.\n");
    assert_eq!(
        super::read::edit::cell_at(&w.ctx, id),
        None,
        "Enter on the last row stays"
    );
    w.run(&mut d, vec![undo_key()]);
    w.run(&mut d, vec![]);
    assert!(
        d.text.contains("| 9 | 2 |"),
        "not one step per cell: {:?}",
        d.text
    );
}

fn type_text(w: &mut Win, d: &mut Document, s: &str) {
    w.run(d, vec![egui::Event::Text(s.into())]);
}

/// R-K1g (5): Ctrl+K on a selection opens an address field under it; Enter
/// writes the link as one undo step and gives the editor its focus back;
/// Escape writes nothing; on a link the field starts with its address.
#[test]
fn ctrl_k_asks_for_an_address_and_writes_the_link() {
    use crate::markdown::format::Command;
    use crate::settings::ReadMarkers;
    let open = |text: &str, a: usize, b: usize| {
        let mut w = Win::new();
        w.step = 0.05;
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.into();
        w.caret(&mut d, 0);
        let id = super::editor_id(&d);
        let mut st = egui::text_edit::TextEditState::load(&w.ctx, id).unwrap();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(a),
            egui::text::CCursor::new(b),
        )));
        st.store(&w.ctx, id);
        w.run(&mut d, vec![]);
        let _ = super::format::run(&w.ctx, &mut d, Command::Link, ReadMarkers::Never);
        w.run(&mut d, vec![]);
        w.run(&mut d, vec![]);
        (w, d)
    };
    let (mut w, mut d) = open("see docs now\n", 4, 8);
    assert!(
        super::format::link_card(&w.ctx).is_some(),
        "no address field"
    );
    assert_eq!(
        w.ctx.memory(|m| m.focused()),
        Some(super::format::link_field_id()),
        "the field has no focus"
    );
    // Design review: the text the link will wrap stays marked while the field is open.
    let tint = super::format::pending_tint(&crate::theme::builtin(&w.settings.theme));
    let shapes = w.run(&mut d, vec![]);
    let marked = shapes.iter().any(
        |s| matches!(&s.shape, egui::Shape::Rect(r) if r.fill == tint && r.rect.width() > 10.0),
    );
    assert!(marked, "the selection is not shown");
    let card = super::format::link_card(&w.ctx).unwrap();
    assert!(
        card.height() < 52.0,
        "an empty row under the field: {card:?}"
    );
    type_text(&mut w, &mut d, "https://x.y");
    w.run(&mut d, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
    w.run(&mut d, vec![]);
    assert_eq!(d.text, "see [docs](https://x.y) now\n");
    assert_eq!(super::format::link_card(&w.ctx), None, "the field stayed");
    assert_eq!(w.ctx.memory(|m| m.focused()), Some(super::editor_id(&d)));
    w.run(&mut d, vec![undo_key()]);
    w.run(&mut d, vec![]);
    assert_eq!(d.text, "see docs now\n", "not one undo step");
    // Escape writes nothing.
    let (mut w, mut d) = open("see docs now\n", 4, 8);
    type_text(&mut w, &mut d, "abc");
    w.run(&mut d, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
    w.run(&mut d, vec![]);
    assert_eq!(d.text, "see docs now\n");
    assert_eq!(super::format::link_card(&w.ctx), None);
    // On a link the field holds its address.
    let (w, _) = open("x [docs](https://old.example/) y\n", 4, 4);
    assert_eq!(
        super::format::card_address(&w.ctx).as_deref(),
        Some("https://old.example/")
    );
}

/// R-K1g (5): resting the pointer on a link brings a card with its address,
/// Open, Edit and Remove; Remove keeps the text.
#[test]
fn hovering_a_link_brings_its_card() {
    let text = "Go to [the site](https://example.com/) now.\n";
    let mut w = Win::new();
    w.step = 0.1;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    for _ in 0..2 {
        w.run(&mut d, vec![]);
    }
    let pos = read_char_pos(&w, &d, text.find("site").unwrap());
    w.run(&mut d, vec![egui::Event::PointerMoved(pos)]);
    w.run(&mut d, vec![]);
    assert_eq!(
        super::format::link_card(&w.ctx),
        None,
        "the card came at once"
    );
    let mut shapes = Vec::new();
    for _ in 0..8 {
        shapes = w.run(&mut d, vec![]);
    }
    assert!(
        super::format::link_card(&w.ctx).is_some(),
        "no card after a still hover"
    );
    let find = |shapes: &[egui::epaint::ClippedShape], word: &str| {
        shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == word => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no {word} on the card"))
    };
    find(&shapes, "https://example.com/");
    find(&shapes, "Open");
    find(&shapes, "Edit");
    let remove = find(&shapes, "Remove");
    w.run(&mut d, vec![egui::Event::PointerMoved(remove)]);
    let [down, up] = click_at(remove);
    w.run(&mut d, vec![down]);
    w.run(&mut d, vec![up]);
    w.run(&mut d, vec![]);
    assert_eq!(d.text, "Go to the site now.\n");
}

/// A link to a file beside the document gets Open on its
/// card too, and Open asks the app to open that file in a tab.
#[test]
fn a_local_link_card_opens_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let other = dir.path().join("other notes.md");
    std::fs::write(&other, "# Other\n").unwrap();
    let text = "See [the notes](other%20notes.md#top) here.\n";
    let mut w = Win::new();
    w.step = 0.1;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    d.path = Some(dir.path().join("doc.md"));
    for _ in 0..2 {
        w.run(&mut d, vec![]);
    }
    let pos = read_char_pos(&w, &d, text.find("notes").unwrap());
    w.run(&mut d, vec![egui::Event::PointerMoved(pos)]);
    let mut shapes = Vec::new();
    for _ in 0..8 {
        shapes = w.run(&mut d, vec![]);
    }
    let open = shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "Open" => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .expect("no Open on a local link's card");
    w.run(&mut d, vec![egui::Event::PointerMoved(open)]);
    let [down, up] = click_at(open);
    w.run(&mut d, vec![down]);
    w.run(&mut d, vec![up]);
    assert_eq!(super::format::take_open_request(&w.ctx), Some(other));
    assert!(w.opened.is_empty(), "a local file went to the browser");
}

/// While an image's card is open, resting on a link brings
/// no second card over it.
#[test]
fn no_link_card_over_an_open_image_card() {
    use crate::markdown::format::Command;
    use crate::settings::ReadMarkers;
    let text = "Go to [the site](https://example.com/) now.\n\n![pic](p.png)\n\nTwo.\n";
    let mut w = Win::new();
    w.step = 0.1;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, text.find("p.png").unwrap());
    w.run(&mut d, vec![]);
    super::format::run(&w.ctx, &mut d, Command::Link, ReadMarkers::Never).unwrap();
    w.run(&mut d, vec![]);
    w.run(&mut d, vec![]);
    let pos = read_char_pos(&w, &d, text.find("site").unwrap());
    w.run(&mut d, vec![egui::Event::PointerMoved(pos)]);
    for _ in 0..8 {
        w.run(&mut d, vec![]);
    }
    assert_eq!(super::format::link_card(&w.ctx), None, "two cards at once");
}

/// Remove on the card of either of two links in a line,
/// under a heading and a paragraph, keeps the text and does not crash.
#[test]
fn removing_one_of_two_links_from_its_card() {
    let text = "# Features\n\nPlain words then **bold words** here.\n\nA [local link](tables.md) and a [web link](https://example.com) in a line.\n\n```rust\nfn main() {}\n```\n";
    for (word, left) in [
        (
            "web link",
            "A [local link](tables.md) and a web link in a line.\n",
        ),
        (
            "local link",
            "A local link and a [web link](https://example.com) in a line.\n",
        ),
    ] {
        let mut w = Win::new();
        w.step = 0.1;
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.into();
        for _ in 0..2 {
            w.run(&mut d, vec![]);
        }
        let pos = read_char_pos(&w, &d, text.find(word).unwrap() + 2);
        w.run(&mut d, vec![egui::Event::PointerMoved(pos)]);
        let mut shapes = Vec::new();
        for _ in 0..9 {
            shapes = w.run(&mut d, vec![]);
        }
        let remove = shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Remove" => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .expect("no Remove on the card");
        // The pointer travels to the card as a hand would.
        for k in 1..=4 {
            let p = pos + (remove - pos) * (k as f32 / 4.0);
            w.run(&mut d, vec![egui::Event::PointerMoved(p)]);
        }
        let [down, up] = click_at(remove);
        w.run(&mut d, vec![down]);
        w.run(&mut d, vec![up]);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        assert!(d.text.contains(left), "{word}: {:?}", d.text);
    }
}

/// Selects chars `a..b` (`b` the caret) in the tab's editor.
fn select(w: &Win, d: &Document, a: usize, b: usize) {
    let id = super::editor_id(d);
    let mut st = egui::text_edit::TextEditState::load(&w.ctx, id).unwrap_or_default();
    st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
        egui::text::CCursor::new(a),
        egui::text::CCursor::new(b),
    )));
    st.store(&w.ctx, id);
}

/// Tab over a selection outside a list indents the lines it
/// touches and Shift+Tab takes the indent back; the text is never replaced.
#[test]
fn tab_over_a_selection_indents_its_lines() {
    for mode in [Mode::Source, Mode::Live] {
        let mut w = Win::new();
        let mut d = Document::new_untitled(mode);
        d.text = "one\ntwo\n".into();
        w.caret(&mut d, 0);
        select(&w, &d, 0, 8);
        w.run(&mut d, vec![key(egui::Key::Tab, ENTER)]);
        w.run(&mut d, vec![]);
        assert_eq!(d.text, "    one\n    two\n", "{mode:?}");
        w.run(&mut d, vec![key(egui::Key::Tab, SHIFT)]);
        w.run(&mut d, vec![]);
        assert_eq!(d.text, "one\ntwo\n", "{mode:?}");
    }
}

/// Enter in Source continues a list as it does in Live, and
/// Enter on an empty item ends it.
#[test]
fn enter_continues_a_list_in_source_as_in_live() {
    let enter = || vec![key(egui::Key::Enter, ENTER)];
    for doc in ["- one|\n", "1. one|\n", "- one\n- |\n"] {
        let (w, d, _) = press(doc, Mode::Live, enter());
        let live = shown(&w, &d);
        let (w, d, _) = press(doc, Mode::Source, enter());
        assert_eq!(shown(&w, &d), live, "{doc:?}");
    }
    let (w, d, _) = press("- one|\n", Mode::Source, enter());
    assert_eq!(shown(&w, &d), "- one\n- |\n");
}

/// With word wrap off, a long line stays one row in Source
/// and Live (the view scrolls sideways, R10).
#[test]
fn word_wrap_off_keeps_a_long_line_on_one_row() {
    for (mode, flavor) in [
        (Mode::Source, super::live::Flavor::Source),
        (Mode::Live, super::live::Flavor::Live),
    ] {
        let mut w = Win::new();
        w.settings.word_wrap = false;
        let mut d = Document::new_untitled(mode);
        d.text = format!("{}\n", "word ".repeat(200));
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        let g = super::live::last_galley(&w.ctx, flavor).unwrap();
        let first = g.rows.iter().take_while(|r| !r.ends_with_newline).count();
        assert_eq!(
            first,
            0,
            "{mode:?}: the line wrapped into {} rows",
            first + 1
        );
    }
}

/// Moving the caret is no undo step, and it keeps
/// Redo.
#[test]
fn caret_moves_neither_take_an_undo_step_nor_drop_redo() {
    let right = || key(egui::Key::ArrowRight, ENTER);
    let redo = || key(egui::Key::Y, egui::Modifiers::COMMAND);
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Source);
    d.text = "hello world\n".into();
    w.caret(&mut d, 0);
    w.run(&mut d, vec![egui::Event::Text("AB".into())]);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    for _ in 0..2 {
        w.run(&mut d, vec![right()]);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
    }
    w.run(&mut d, vec![undo_key()]);
    w.run(&mut d, vec![]);
    assert_eq!(
        d.text, "hello world\n",
        "one Ctrl+Z did not undo the typing"
    );
    for _ in 0..2 {
        w.run(&mut d, vec![right()]);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
    }
    w.run(&mut d, vec![redo()]);
    w.run(&mut d, vec![]);
    assert_eq!(d.text, "ABhello world\n", "the caret move dropped Redo");
}

/// The link card never draws over the right-click
/// menu.
#[test]
fn the_link_card_goes_while_the_menu_is_open() {
    let text = "Go to [the site](https://example.com/) now.\n";
    let mut w = Win::new();
    w.step = 0.1;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    for _ in 0..2 {
        w.run(&mut d, vec![]);
    }
    let pos = read_char_pos(&w, &d, text.find("site").unwrap());
    w.run(&mut d, vec![egui::Event::PointerMoved(pos)]);
    for _ in 0..9 {
        w.run(&mut d, vec![]);
    }
    assert!(super::format::link_card(&w.ctx).is_some(), "no hover card");
    let right = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    w.run(&mut d, vec![right(true)]);
    w.run(&mut d, vec![right(false)]);
    for _ in 0..12 {
        w.run(&mut d, vec![]);
    }
    assert!(egui::Popup::is_any_open(&w.ctx), "no menu");
    assert_eq!(
        super::format::link_card(&w.ctx),
        None,
        "the card is over the menu"
    );
}

/// In a small window the right-click menu fits (it
/// scrolls), so every item can be reached.
#[test]
fn the_right_click_menu_fits_a_small_window() {
    let mut w = Win::new();
    w.size = egui::vec2(400.0, 300.0);
    w.step = 0.1;
    let mut d = Document::new_untitled(Mode::Source);
    d.text = "Some words here.\n".into();
    w.caret(&mut d, 2);
    let rect = w.ctx.read_response(super::editor_id(&d)).unwrap().rect;
    let pos = rect.left_top() + egui::vec2(20.0, 8.0);
    let right = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    w.run(&mut d, vec![egui::Event::PointerMoved(pos), right(true)]);
    w.run(&mut d, vec![right(false)]);
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    let menu =
        egui::Popup::default_response_id(&w.ctx.read_response(super::editor_id(&d)).unwrap());
    let r = w.ctx.read_response(menu).expect("no menu").rect;
    assert!(
        r.top() >= 0.0 && r.bottom() <= 300.0,
        "the menu runs past the window: {r:?}"
    );
}

/// Drive C2, E6: a click on the empty page below the text puts the caret at
/// the end, in every editing mode, so typing lands there.
#[test]
fn a_click_below_the_text_puts_the_caret_at_the_end() {
    for mode in [Mode::Source, Mode::Live, Mode::Read] {
        let mut w = Win::new();
        w.step = 0.05;
        let mut d = Document::new_untitled(mode);
        d.text = "short\n".into();
        w.run(&mut d, vec![]);
        let p = egui::pos2(450.0, 500.0);
        w.run(&mut d, vec![egui::Event::PointerMoved(p)]);
        for e in click_at(p) {
            w.run(&mut d, vec![e]);
        }
        w.run(&mut d, vec![egui::Event::Text("END".into())]);
        assert_eq!(d.text, "short\nEND", "{mode:?}");
    }
}

/// Left, Right, Backspace and Delete step over a whole
/// grapheme cluster (a ZWJ family, a skin tone, a combining accent, an
/// emoji's variation selector) in every editor, so none is ever split.
#[test]
fn caret_keys_step_over_whole_grapheme_clusters() {
    use egui::Key::{ArrowLeft, ArrowRight, Backspace, Delete};
    let n = egui::Modifiers::NONE;
    let fam = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let thumb = "\u{1F44D}\u{1F3FD}";
    for mode in [Mode::Source, Mode::Live, Mode::Read] {
        let check = |doc: &str, keys: Vec<egui::Event>, want: &str| {
            let (w, d, _) = press(doc, mode, keys);
            assert_eq!(shown(&w, &d), want, "{mode:?} from {doc:?}");
        };
        // The report's cases: Left twice then Backspace; Left then typing.
        check(
            &format!("x\na{fam}b|"),
            vec![key(ArrowLeft, n), key(ArrowLeft, n), key(Backspace, n)],
            &format!("x\n|{fam}b"),
        );
        check(
            &format!("x\n{thumb}|"),
            vec![key(ArrowLeft, n), egui::Event::Text("X".into())],
            &format!("x\nX|{thumb}"),
        );
        check(&format!("a{fam}|b"), vec![key(Backspace, n)], "a|b");
        check(&format!("a|{fam}b"), vec![key(Delete, n)], "a|b");
        check(
            &format!("a|{fam}b"),
            vec![key(ArrowRight, n)],
            &format!("a{fam}|b"),
        );
        check("ae\u{301}|b", vec![key(ArrowLeft, n)], "a|e\u{301}b");
        check("a\u{2764}\u{FE0F}|b", vec![key(Backspace, n)], "a|b");
    }
}

/// Ctrl+End shows the end even when the caret is
/// already there (after a wheel scroll, or put there without a scroll).
#[test]
fn ctrl_end_shows_the_end_with_the_caret_already_there() {
    let text: String = (1..=200)
        .map(|i| format!("Line {i} of the file.\n\n"))
        .collect();
    for mode in [Mode::Live, Mode::Read] {
        let mut w = Win::new();
        let mut d = Document::new_untitled(mode);
        d.text = text.clone();
        let end = d.text.chars().count();
        w.caret(&mut d, end);
        w.run(&mut d, vec![key(egui::Key::End, egui::Modifiers::COMMAND)]);
        for _ in 0..5 {
            w.run(&mut d, vec![]);
        }
        let g = match mode {
            Mode::Read => super::read::edit::last_galley(&w.ctx, d.id),
            _ => super::live::last_galley(&w.ctx, super::live::Flavor::Live),
        }
        .unwrap();
        let rect = w.ctx.read_response(super::editor_id(&d)).unwrap().rect;
        let at = g.pos_from_cursor(egui::text::CCursor::new(end));
        let y = rect.min.y + at.center().y;
        assert!(
            (0.0..w.size.y).contains(&y),
            "{mode:?}: the caret at the end is at y {y}, out of view"
        );
    }
}

/// In the editable Read view a table still shows the
/// rule under its last row; its clip used to cut the rule centred on the
/// table's bottom edge.
#[test]
fn an_editable_read_table_shows_its_closing_rule() {
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Read);
    d.text = "Intro.\n\n| a | b |\n|---|---|\n| one | two |\n\nAfter.\n".into();
    let mut shapes = Vec::new();
    for _ in 0..3 {
        shapes = w.run(&mut d, vec![]);
    }
    let shown = shapes
        .iter()
        .filter(|c| match &c.shape {
            egui::Shape::LineSegment { points: [a, b], .. } => {
                a.y == b.y && c.clip_rect.y_range().contains(a.y)
            }
            _ => false,
        })
        .count();
    assert_eq!(shown, 2, "the header rule and the closing rule");
}

/// Drive N5, AE-14: in a tall window the right-click menu uses the height it
/// has (egui's 400 by 600 default area no longer caps it), is sized to its
/// rows rather than 600 wide, and every row's words start at one x.
#[test]
fn the_right_click_menu_is_tall_narrow_and_on_one_edge() {
    let mut w = Win::new();
    w.size = egui::vec2(1100.0, 1000.0);
    w.step = 0.1;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = "Some words here.\n".into();
    w.caret(&mut d, 2);
    let rect = w.ctx.read_response(super::editor_id(&d)).unwrap().rect;
    let pos = rect.left_top() + egui::vec2(20.0, 8.0);
    let right = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    w.run(&mut d, vec![egui::Event::PointerMoved(pos), right(true)]);
    w.run(&mut d, vec![right(false)]);
    let mut shapes = Vec::new();
    for _ in 0..3 {
        shapes = w.run(&mut d, vec![]);
    }
    let menu =
        egui::Popup::default_response_id(&w.ctx.read_response(super::editor_id(&d)).unwrap());
    let r = w.ctx.read_response(menu).expect("no menu").rect;
    assert!(r.width() < 320.0, "the menu is too wide: {r:?}");
    // R-Q15: the long list is the Format submenu now; it shows whole, its
    // last row inside it, with no scrolling.
    let format = shapes
        .iter()
        .find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text() == "Format" => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .expect("no Format row");
    w.run(&mut d, vec![egui::Event::PointerMoved(format)]);
    let mut after = Vec::new();
    for _ in 0..3 {
        after = w.run(&mut d, vec![]);
    }
    let sub = crate::text_menu::submenu_rect(&w.ctx).expect("no submenu");
    let last = after
        .iter()
        .find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text() == "Code block" => {
                Some(t.visual_bounding_rect())
            }
            _ => None,
        })
        .expect("no Code block row");
    assert!(
        sub.contains_rect(last),
        "the submenu stops short: {sub:?}, {last:?}"
    );
    assert!(sub.width() < 320.0, "the submenu is too wide: {sub:?}");
    let x = |want: &str| {
        shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.text() == want => Some(t.pos.x),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no {want:?} row"))
    };
    assert_eq!(
        x("Select all"),
        x("Bold"),
        "the groups start at different x"
    );
}

/// Drive N3 and a11y-edge NEW-3: in an empty document, and on the empty
/// line after a file's last newline, the caret is a full line tall in every
/// view, not a dot.
#[test]
fn the_caret_on_an_empty_line_is_a_line_tall() {
    for (text, at) in [("", 0), ("Some text\n", 10)] {
        for mode in [Mode::Live, Mode::Read, Mode::Source] {
            let mut w = Win::new();
            w.step = 0.05;
            w.settings.caret_blink = false;
            let mut d = Document::new_untitled(mode);
            d.text = text.into();
            w.caret(&mut d, at);
            let shapes = w.run(&mut d, vec![]);
            let carets: Vec<f32> = shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::LineSegment { points, stroke }
                        if points[0].x == points[1].x && stroke.width > 0.0 =>
                    {
                        Some((points[1].y - points[0].y).abs())
                    }
                    _ => None,
                })
                .collect();
            let body = w.settings.base_size;
            assert_eq!(carets.len(), 1, "{mode:?} {text:?}: {carets:?}");
            assert!(
                carets[0] >= body * 0.8,
                "{mode:?} {text:?}: a caret {} tall for text {body}",
                carets[0]
            );
        }
    }
}

/// Drive N4: with the caret on a table's stop the ring is the only mark;
/// no caret as tall as the table blinks inside it.
#[test]
fn a_table_stop_shows_its_ring_and_no_caret() {
    let mut w = Win::new();
    w.step = 0.05;
    w.settings.caret_blink = false;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = "Intro.\n\n| a | b |\n|---|---|\n| one | two |\n\nAfter.\n".into();
    let at = d.text.find('|').unwrap();
    w.caret(&mut d, at);
    let shapes = w.run(&mut d, vec![]);
    let carets: Vec<f32> = shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::LineSegment { points, stroke }
                if points[0].x == points[1].x && stroke.width > 0.0 =>
            {
                Some((points[1].y - points[0].y).abs())
            }
            _ => None,
        })
        .collect();
    assert_eq!(w.caret_at(&d), Some(at), "the caret left the table's stop");
    assert!(carets.is_empty(), "a caret on the table: {carets:?}");
}

/// Drive R4 (round 2): the cell editor looks like the cell (R-K1g: no
/// markers shown, code in its face), so a cell that renders on one line
/// edits on one line and never runs over the paragraph below.
#[test]
fn the_cell_editor_hides_markers_and_keeps_to_its_row() {
    let text = "Para.\n\n| a | b |\n|---|---|\n| Prefix (`deplo*`) | 2 |\n\nEnd.\n";
    let mut w = Win::new();
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    w.caret(&mut d, 0);
    let id = super::editor_id(&d);
    w.run(&mut d, vec![]);
    super::read::edit::open_cell(&w.ctx, id, text.find("| a").unwrap(), 1, 0);
    let mut shapes = Vec::new();
    for _ in 0..3 {
        shapes = w.run(&mut d, vec![]);
    }
    let (editor, cell) = super::read::edit::editor_and_cell(&w.ctx).expect("no cell editor");
    assert!(
        editor.height() <= cell.height() + 0.5,
        "the editor {editor:?} runs past its row {cell:?}"
    );
    // The backticks take no room: what shows is the cell's text.
    let shown = shapes.iter().find_map(|s| match &s.shape {
        egui::Shape::Text(t) if t.galley.text().contains("`deplo*`") && editor.contains(t.pos) => {
            Some(t.galley.clone())
        }
        _ => None,
    });
    let g = shown.expect("no editor text");
    let tick = g.text().find('`').unwrap();
    let x = |c| g.pos_from_cursor(egui::text::CCursor::new(c)).left();
    assert!(
        x(tick + 1) - x(tick) < 1.0,
        "a backtick shows in the editor"
    );
}

/// Drive N10: in Live the opening fence line has the code card's padding
/// above it, as in Read, instead of touching the card's top edge.
#[test]
fn a_live_code_card_pads_its_opening_fence() {
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Live);
    d.text = "Para.\n\n```sql\nSELECT 1;\n```\n\nAfter.\n".into();
    let mut shapes = Vec::new();
    for _ in 0..3 {
        shapes = w.run(&mut d, vec![]);
    }
    let pal = crate::theme::builtin(&w.settings.theme);
    let card = crate::style::tests::rects(&shapes)
        .into_iter()
        .find(|r| r.fill == pal.code_bg.0)
        .expect("no code card")
        .rect;
    let top = shapes
        .iter()
        .find_map(|c| match &c.shape {
            egui::Shape::Text(t) => {
                let row = t
                    .galley
                    .rows
                    .iter()
                    .find(|r| r.text().starts_with("```sql"))?;
                let g = row.row.glyphs.first()?;
                Some(t.pos.y + row.pos.y + g.font_rect().top())
            }
            _ => None,
        })
        .expect("no fence line");
    assert!(
        top - card.top() >= 6.0,
        "the fence's text is {} px under the card's top",
        top - card.top()
    );
}

/// Drive V11: a code card, fenced or indented, has one left edge in Live,
/// Read and Read's read-only page, so a mode switch never moves it.
#[test]
fn a_code_card_keeps_its_left_edge_across_views() {
    let left = |mode: Mode, read_only: bool, text: &str| {
        let mut w = Win::new();
        let mut d = Document::new_untitled(mode);
        d.text = text.into();
        d.read_only = read_only;
        let mut shapes = Vec::new();
        for _ in 0..3 {
            shapes = w.run(&mut d, vec![]);
        }
        let pal = crate::theme::builtin(&w.settings.theme);
        crate::style::tests::rects(&shapes)
            .into_iter()
            .find(|r| r.fill == pal.code_bg.0)
            .expect("no code card")
            .rect
            .left()
    };
    for text in [
        "Para.\n\n```\none\n```\n\nAfter.\n",
        "Para.\n\n    one\n    two\n\nAfter.\n",
    ] {
        let live = left(Mode::Live, false, text);
        let read = left(Mode::Read, false, text);
        let page = left(Mode::Read, true, text);
        assert!(
            (live - read).abs() < 0.5 && (live - page).abs() < 0.5,
            "{text:?}: Live {live}, Read {read}, read-only Read {page}"
        );
    }
}

/// Drive N8: with word wrap off, the sideways scroll bar's thumb on a very
/// long line is long enough to find and drag, not 12 px.
#[test]
fn the_sideways_thumb_has_a_usable_length() {
    let mut w = Win::new();
    w.settings.word_wrap = false;
    w.step = 0.05;
    let mut d = Document::new_untitled(Mode::Source);
    d.text = format!("{}\n", "word ".repeat(4000));
    let low = egui::pos2(450.0, w.size.y - 4.0);
    let mut shapes = Vec::new();
    for _ in 0..6 {
        shapes = w.run(&mut d, vec![egui::Event::PointerMoved(low)]);
    }
    let thumbs: Vec<egui::Rect> = crate::style::tests::rects(&shapes)
        .into_iter()
        .map(|r| r.rect)
        .filter(|r| r.bottom() > w.size.y - 20.0 && r.height() < 12.0 && r.width() < 400.0)
        .collect();
    assert!(!thumbs.is_empty(), "no sideways bar");
    let thumb = thumbs
        .iter()
        .map(|r| r.width())
        .fold(f32::INFINITY, f32::min);
    assert!(thumb >= 32.0, "the thumb is {thumb} px long: {thumbs:?}");
}

/// Drive N9 and R-Q10: while a cell is edited, the table keeps the room it
/// is drawn in, so no row is sliced and the card never covers its table.
/// The drive's slice was seen once and does not reproduce here; this guards
/// the path it took (Column right, then typing).
#[test]
fn an_edited_table_is_never_sliced_or_covered_by_its_card() {
    let text = "## Mixed\n\n| Name |     | Notes | n   |       |\n| :--- | --- | :---: | --: | ----- |\n| a    |     | a very long note that is much wider than the header of its column | 1   |       |\n| beta |     |       | 22  |       |\n|      |     | short | 333 | extra |\n\n## Wide\n\nEnd.\n";
    for col in [0, 1, 4] {
        let mut w = Win::new();
        w.size = egui::vec2(1100.0, 800.0);
        w.step = 0.05;
        let mut d = Document::new_untitled(Mode::Read);
        d.text = text.into();
        w.caret(&mut d, 0);
        let id = super::editor_id(&d);
        super::read::edit::open_cell(&w.ctx, id, text.find("| Name").unwrap(), 2, col);
        let mut shapes = Vec::new();
        for _ in 0..3 {
            shapes = w.run(&mut d, vec![]);
        }
        if col == 0 {
            // As the drive did: the card's Column right, then typing.
            let at = shapes
                .iter()
                .find_map(|c| match &c.shape {
                    egui::Shape::Text(t) if t.galley.text() == "Column right" => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .expect("no Column right");
            // The card settles, then the pointer comes onto it and rests a
            // frame, so its press acts (R-Q27).
            for _ in 0..3 {
                w.run(&mut d, vec![]);
            }
            w.run(&mut d, vec![egui::Event::PointerMoved(at)]);
            w.run(&mut d, vec![]);
            for e in click_at(at) {
                w.run(&mut d, vec![e]);
            }
            for _ in 0..2 {
                w.run(&mut d, vec![]);
            }
        }
        w.run(&mut d, vec![egui::Event::Text("extra".into())]);
        let mut shapes = Vec::new();
        for _ in 0..3 {
            shapes = w.run(&mut d, vec![]);
        }
        let last = shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.text() == "333" => {
                    Some((t.visual_bounding_rect(), c.clip_rect))
                }
                _ => None,
            })
            .expect("no last row");
        assert!(
            last.1.contains_rect(last.0),
            "col {col}: the last row {:?} is cut by {:?}",
            last.0,
            last.1
        );
        let card = super::read::edit::card_rect(&w.ctx).expect("no card");
        assert!(
            card.top() >= last.0.bottom(),
            "col {col}: the card {card:?} covers the last row {:?}",
            last.0
        );
    }
}

/// A11y-edge NEW-10 and R-K1b: in Read, saving a hard-wrapped file whose
/// edited line became the widest keeps the column where it was (Read
/// measures on open, reload and mode switch, not on save); a reload still
/// measures again.
#[test]
fn a_save_in_read_never_moves_the_column() {
    let ctx = egui::Context::default();
    fonts::install(&ctx, None, None);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("wrapped.md");
    let line = |n: usize| format!("{}\n", "word ".repeat(n).trim_end());
    let text: String = (0..8).map(|_| line(16)).collect();
    std::fs::write(&path, &text).unwrap();
    let mut doc = Document::new_untitled(Mode::Read);
    doc.path = Some(path.clone());
    doc.text = text.clone();
    doc.save().unwrap();
    let width = |ctx: &egui::Context, doc: &mut Document| {
        for _ in 0..3 {
            wide_frame(ctx, doc, 1600.0);
        }
        let g = super::read::edit::last_galley(ctx, doc.id).unwrap();
        g.job.wrap.max_width
    };
    let before = width(&ctx, &mut doc);
    let end = doc.text.find('\n').unwrap();
    doc.text.insert_str(end, " more words here");
    width(&ctx, &mut doc);
    doc.save().unwrap();
    let after = width(&ctx, &mut doc);
    assert!(
        (after - before).abs() < 0.5,
        "the column moved on save: {before} to {after}"
    );
    // A reload with a longer line measures again.
    std::fs::write(&path, format!("{}{}", line(19), text)).unwrap();
    doc.reload().unwrap();
    let reloaded = width(&ctx, &mut doc);
    assert!(
        reloaded > before + 1.0,
        "a reload kept {before}: {reloaded}"
    );
}

/// A11y-edge NEW-15: Ctrl+Home shows the page's top with its padding, as on
/// open, not just the first line scrolled to the window's edge.
#[test]
fn ctrl_home_scrolls_to_the_very_top() {
    for mode in [Mode::Read, Mode::Live, Mode::Source] {
        let mut w = Win::new();
        let mut d = Document::new_untitled(mode);
        d.text = (0..200)
            .map(|i| format!("Line {i} of the page.\n\n"))
            .collect();
        w.caret(&mut d, 0);
        w.run(
            &mut d,
            vec![key(
                egui::Key::End,
                egui::Modifiers::CTRL | egui::Modifiers::COMMAND,
            )],
        );
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        assert!(
            d.scroll > 100.0,
            "{mode:?}: not scrolled down ({})",
            d.scroll
        );
        w.run(
            &mut d,
            vec![key(
                egui::Key::Home,
                egui::Modifiers::CTRL | egui::Modifiers::COMMAND,
            )],
        );
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        assert_eq!(w.caret_at(&d), Some(0), "{mode:?}");
        assert_eq!(
            d.scroll, 0.0,
            "{mode:?}: Ctrl+Home left the page at {}",
            d.scroll
        );
    }
}

/// R-Q15: every Format command the top level leaves out is reached through
/// the Format submenu and acts on the selection the menu kept, as the same
/// command run straight on that selection does.
#[test]
fn every_format_command_is_reachable_through_the_submenu() {
    let text = "Some words here.\n";
    let keys = crate::config::shortcuts::Shortcuts::default();
    let promoted = ["Bold", "Italic", "Link"];
    let labels: Vec<(String, crate::markdown::format::Command)> =
        super::format::entries(text, 5, 10, &keys)
            .into_iter()
            .flatten()
            .filter(|e| !promoted.contains(&e.label.as_str()))
            .map(|e| (e.label, e.cmd))
            .collect();
    assert_eq!(labels.len(), 11, "{labels:?}");
    let center = |shapes: &[egui::epaint::ClippedShape], want: &str| {
        shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == want => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
    };
    let select = |w: &mut Win, d: &mut Document| {
        w.caret(d, 0);
        let id = super::editor_id(d);
        let mut st = egui::text_edit::TextEditState::load(&w.ctx, id).unwrap();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(5),
            egui::text::CCursor::new(10),
        )));
        st.store(&w.ctx, id);
    };
    for (label, cmd) in labels {
        let mut w = Win::new();
        w.step = 0.05;
        let mut d = Document::new_untitled(Mode::Source);
        d.text = text.into();
        select(&mut w, &mut d);
        w.run(&mut d, vec![key(egui::Key::Menu, egui::Modifiers::NONE)]);
        let shapes = w.run(&mut d, vec![]);
        let format = center(&shapes, "Format").expect("no Format row");
        w.run(&mut d, vec![egui::Event::PointerMoved(format)]);
        let mut shapes = w.run(&mut d, vec![]);
        for _ in 0..2 {
            shapes = w.run(&mut d, vec![]);
        }
        let item = center(&shapes, &label).unwrap_or_else(|| panic!("no {label} in the submenu"));
        w.run(&mut d, vec![egui::Event::PointerMoved(item)]);
        let [down, up] = click_at(item);
        w.run(&mut d, vec![down]);
        w.run(&mut d, vec![up]);
        w.run(&mut d, vec![]);
        // The same command run straight on the same selection.
        let mut w2 = Win::new();
        let mut d2 = Document::new_untitled(Mode::Source);
        d2.text = text.into();
        select(&mut w2, &mut d2);
        let _ = super::format::run(&w2.ctx, &mut d2, cmd, w2.settings.read_markers);
        assert_eq!(d.text, d2.text, "{label} through the submenu");
        assert!(
            !egui::Popup::is_any_open(&w.ctx),
            "{label}: the menu stayed"
        );
    }
}

/// Gate review of R-Q15: the right-click menu and its submenu stay inside
/// the page, 8 px in from its edges, never over the bar, with the bar below
/// or above, even for a click low on the page.
#[test]
fn the_menu_and_its_submenu_stay_inside_the_page() {
    for top in [false, true] {
        let mut w = Win::new();
        w.step = 0.05;
        w.bar = Some((top, 36.0));
        // Short enough that a long menu would fill the window's height.
        w.size = egui::vec2(900.0, 480.0);
        let area = if top {
            egui::Rect::from_min_max(egui::pos2(0.0, 36.0), egui::pos2(900.0, 480.0))
        } else {
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(900.0, 444.0))
        };
        let mut d = Document::new_untitled(Mode::Source);
        d.text = "Some words here.\n".repeat(60);
        w.caret(&mut d, 2);
        let pos = egui::pos2(100.0, area.bottom() - 30.0);
        let right = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        w.run(&mut d, vec![egui::Event::PointerMoved(pos), right(true)]);
        w.run(&mut d, vec![right(false)]);
        let mut shapes = Vec::new();
        for _ in 0..3 {
            shapes = w.run(&mut d, vec![]);
        }
        let menu =
            egui::Popup::default_response_id(&w.ctx.read_response(super::editor_id(&d)).unwrap());
        let r = w.ctx.read_response(menu).expect("no menu").rect;
        let inside = area.shrink(8.0);
        assert!(
            inside.contains_rect(r),
            "top {top}: the menu {r:?} leaves {inside:?}"
        );
        let format = shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Format" => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .expect("no Format row");
        w.run(&mut d, vec![egui::Event::PointerMoved(format)]);
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        let sub = crate::text_menu::submenu_rect(&w.ctx).expect("no submenu");
        assert!(
            inside.contains_rect(sub),
            "top {top}: the submenu {sub:?} leaves {inside:?}"
        );
    }
}

/// Drive F3: "Edit table as text" on a table whose delimiter row is wider
/// than the column wraps it in the column; the pipes are not a hanging
/// indent, so no row is pushed off the page.
#[test]
fn a_table_as_text_wider_than_the_column_stays_on_the_page() {
    let text = "## Mixed widths\n\n| Name | Notes                                                             | n   |       |\n| :--- | :---------------------------------------------------------------: | --: | ----- |\n| a    | a very long note that is much wider than the header of its column | 1   |       |\n\n## Wide\n";
    let table = text.find("| Name").unwrap();
    let mut w = Win::new();
    w.size = egui::vec2(600.0, 400.0);
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    let id = super::editor_id(&d);
    w.run(&mut d, vec![]);
    super::read::edit::edit_table_as_text(&w.ctx, id, &d.text, table);
    w.caret(&mut d, table + 2);
    w.run(&mut d, vec![]);
    let g = super::read::edit::last_galley(&w.ctx, d.id).unwrap();
    for r in &g.rows {
        let s: String = r.glyphs.iter().map(|g| g.chr).collect();
        assert!(
            r.rect().left() < w.size.x / 2.0,
            "row {s:?} starts at x {}",
            r.rect().left()
        );
    }
}

/// A window 1100 px wide at zoom 2.0 (550 points), as the round-6 review's
/// shots 31 and 32, with `text` open in `mode`.
fn zoomed(text: &str, mode: Mode) -> (Win, Document) {
    let mut w = Win::new();
    w.ctx.set_zoom_factor(2.0);
    w.size = egui::vec2(550.0, 450.0);
    let mut d = Document::new_untitled(mode);
    d.text = text.into();
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    (w, d)
}

/// The byte where each galley row starts, and the row's width.
fn row_starts(g: &egui::Galley, text: &str) -> Vec<(usize, f32)> {
    let bytes: Vec<usize> = text.char_indices().map(|(b, _)| b).collect();
    let mut ch = 0;
    g.rows
        .iter()
        .map(|r| {
            let s = (
                bytes.get(ch).copied().unwrap_or(text.len()),
                r.rect().width(),
            );
            ch += r.char_count_including_newline().0;
            s
        })
        .collect()
}

/// R-K1a, restated for ruling A1: the galley text is the source, except that
/// a soft break Read reflows shows as a space, one char for one char. Returns
/// how many soft breaks show as spaces.
fn galley_is_source(g: &egui::Galley, text: &str) -> usize {
    assert_eq!(g.text().chars().count(), text.chars().count());
    let mut spaced = 0;
    for (i, (a, b)) in g.text().chars().zip(text.chars()).enumerate() {
        match (a, b) {
            (a, b) if a == b => {}
            (' ', '\n') => spaced += 1,
            _ => panic!("char {i}: galley {a:?}, source {b:?}"),
        }
    }
    spaced
}

/// Ruling A1 (a): at zoom 2.0 in an 1100 px window the R-J3 column is
/// clamped, so Read reflows a hard-wrapped paragraph: no line but a
/// paragraph's last is under a quarter of the column.
#[test]
fn read_reflows_a_clamped_hard_wrapped_file() {
    // A checkout may write the sample with CRLF; these cases start from LF.
    let lf: &str = &include_str!("../../samples/tour.md").replace("\r\n", "\n");
    reflows(lf, None);
    // A `\r` before a reflowed break takes no room.
    reflows(&lf.replace('\n', "\r\n"), None);
    // Condition 5: the caret's revealed block reflows as the rest does.
    reflows(lf, Some("already live"));
    reflows(lf, Some("the cluster."));
}

/// Checks `text` reflows at zoom 2.0, with the caret's block revealed at the
/// first `caret` when given.
fn reflows(text: &str, caret: Option<&str>) {
    let (mut w, mut d) = zoomed(text, Mode::Read);
    if let Some(c) = caret {
        w.settings.read_markers = crate::settings::ReadMarkers::CaretBlock;
        let ch = text[..text.find(c).unwrap()].chars().count();
        w.caret(&mut d, ch);
        w.run(&mut d, vec![]);
    }
    let g = super::read::edit::last_galley(&w.ctx, d.id).unwrap();
    let column = g.job.wrap.max_width;
    let opts = super::read::model::OPTIONS;
    let paras: Vec<std::ops::Range<usize>> = pulldown_cmark::Parser::new_ext(text, opts)
        .into_offset_iter()
        .filter(|(e, _)| {
            matches!(
                e,
                pulldown_cmark::Event::Start(pulldown_cmark::Tag::Paragraph)
            )
        })
        .map(|(_, r)| r.start..text[..r.end].trim_end().len())
        .collect();
    let rows = row_starts(&g, text);
    let mut short = Vec::new();
    for pair in rows.windows(2) {
        let ((a, wid), (b, _)) = (pair[0], pair[1]);
        if paras.iter().any(|p| p.contains(&a) && p.contains(&b)) && wid < column * 0.25 {
            short.push(text[a..b].to_owned());
        }
    }
    assert!(
        short.is_empty(),
        "lines under a quarter of the {column} column: {short:?}"
    );
}

/// Ruling A1 (b): not clamped, Read keeps every source line as its own row
/// (R-K1b), and the galley is the source exactly.
#[test]
fn read_keeps_the_lines_of_an_unclamped_hard_wrapped_file() {
    let text = include_str!("../../samples/tour.md");
    let mut w = Win::new();
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text.into();
    for _ in 0..3 {
        w.run(&mut d, vec![]);
    }
    let g = super::read::edit::last_galley(&w.ctx, d.id).unwrap();
    assert_eq!(g.text(), text);
    let ends = g.rows.iter().filter(|r| r.ends_with_newline).count();
    assert_eq!(ends, text.matches('\n').count());
}

/// Ruling A1 (c): clamped or not, chars map one for one, so the caret, typing,
/// undo and a save round trip leave the bytes as they were, LF and CRLF.
#[test]
fn read_reflow_keeps_offsets_and_bytes() {
    // A checkout may write the sample with CRLF; these cases start from LF.
    let lf: &str = &include_str!("../../samples/tour.md").replace("\r\n", "\n");
    let crlf = lf.replace('\n', "\r\n");
    for (src, clamped) in [(lf, true), (crlf.as_str(), true), (lf, false)] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tour.md");
        std::fs::write(&path, src).unwrap();
        let mut w = Win::new();
        if clamped {
            w.ctx.set_zoom_factor(2.0);
            w.size = egui::vec2(550.0, 450.0);
        }
        let mut d = Document::load(&path, Mode::Read).unwrap();
        let loaded = d.text.clone();
        for _ in 0..3 {
            w.run(&mut d, vec![]);
        }
        let g = super::read::edit::last_galley(&w.ctx, d.id).unwrap();
        let spaced = galley_is_source(&g, &d.text);
        assert_eq!(spaced > 0, clamped, "soft breaks shown as spaces: {spaced}");
        // Type just after a soft break, check the map again, then undo.
        let at = d.text.find("already live").unwrap();
        let ch = d.text[..at].chars().count();
        w.caret(&mut d, ch);
        w.run(&mut d, vec![egui::Event::Text("X".into())]);
        w.run(&mut d, vec![]);
        assert!(d.text.contains("Notes\nXalready") || d.text.contains("Notes\r\nXalready"));
        let g = super::read::edit::last_galley(&w.ctx, d.id).unwrap();
        galley_is_source(&g, &d.text);
        w.run(&mut d, vec![undo_key()]);
        for _ in 0..2 {
            w.run(&mut d, vec![]);
        }
        assert_eq!(d.text, loaded);
        d.save().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), src.as_bytes());
    }
    // Loading turns CRLF into LF; a `\r` left in the text still maps.
    let (w, d) = zoomed(&crlf, Mode::Read);
    let g = super::read::edit::last_galley(&w.ctx, d.id).unwrap();
    assert!(galley_is_source(&g, &d.text) > 0);
}

/// Ruling A1 (d): Live at zoom 2.0 keeps the file's lines.
#[test]
fn live_keeps_the_lines_of_a_clamped_hard_wrapped_file() {
    // A checkout may write the sample with CRLF; these cases start from LF.
    let text: &str = &include_str!("../../samples/tour.md").replace("\r\n", "\n");
    let (w, _d) = zoomed(text, Mode::Live);
    let g = super::live::last_galley(&w.ctx, super::live::Flavor::Live).unwrap();
    assert_eq!(g.text(), text);
    let ends = g.rows.iter().filter(|r| r.ends_with_newline).count();
    assert_eq!(ends, text.matches('\n').count());
}

/// Round 14 N1: a find jump to a match already in view leaves the page
/// where it is; one out of view still scrolls it in, in every view.
#[test]
fn find_scrolls_only_to_a_match_out_of_view() {
    let top_of = |shapes: &[egui::epaint::ClippedShape], needle: &str| {
        shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Text(t) => (t.galley.rows.iter()).find_map(|r| {
                let text: String = r.glyphs.iter().map(|g| g.chr).collect();
                text.contains(needle)
                    .then(|| r.rect().translate(t.pos.to_vec2()).top())
            }),
            _ => None,
        })
    };
    let jump_to = |w: &mut Win, d: &mut Document, query: &str| {
        let mut f = crate::find::Find::new();
        f.query = query.into();
        f.refresh(d.id, &d.text);
        crate::find::share(&w.ctx, &f);
        w.find = f.hit();
        w.jump = true;
        w.run(d, vec![]);
        w.run(d, vec![]);
        w.run(d, vec![])
    };
    for mode in [Mode::Source, Mode::Live, Mode::Read] {
        let mut w = Win::new();
        let mut d = Document::new_untitled(mode);
        let line = "A line of the page.\n\n";
        let (above, below) = (line.repeat(10), line.repeat(60));
        d.text = format!("{above}Kiwi in the lower half.\n\n{below}Zebra far below.\n");
        w.run(&mut d, vec![]);
        let before = w.run(&mut d, vec![]);
        let kiwi = top_of(&before, "Kiwi").expect("no Kiwi");
        // In view, below the middle: centring it would move the page.
        assert!(kiwi > w.size.y / 2.0 + 40.0, "{mode:?}: Kiwi at {kiwi}");
        let after = jump_to(&mut w, &mut d, "Kiwi");
        assert_eq!(
            top_of(&after, "Kiwi"),
            Some(kiwi),
            "{mode:?}: a match in view moved the page"
        );
        let after = jump_to(&mut w, &mut d, "Zebra");
        let zebra = top_of(&after, "Zebra").expect("Zebra not scrolled into view");
        assert!(
            (0.0..w.size.y).contains(&zebra),
            "{mode:?}: Zebra at {zebra}"
        );
    }
}

/// A blank line between two items of one list keeps them one list in
/// editable Read: the next item sits where it would without the blank line,
/// as plain Read draws it, and not a list break below.
#[test]
fn a_blank_line_between_items_does_not_split_the_list_in_read() {
    let y = |text: &str, at: &str| {
        let mut w = Win::new();
        let mut doc = Document::new_untitled(Mode::Read);
        doc.text = text.into();
        for _ in 0..3 {
            w.run(&mut doc, vec![]);
        }
        let g = super::read::edit::last_galley(&w.ctx, doc.id).unwrap();
        let c = text[..text.find(at).unwrap()].chars().count();
        g.pos_from_cursor(egui::text::CCursor::new(c)).top()
    };
    let tight = "- aa\n- bb\n  - cc\n  - dd\n- ee\n\n1. ff\n";
    let loose = "- aa\n- bb\n  - cc\n  - dd\n\n- ee\n\n1. ff\n";
    assert_eq!(
        y(loose, "ee"),
        y(tight, "ee"),
        "the blank line split the list"
    );
    // A real break between two lists keeps its gap.
    assert!(y(tight, "ff") - y(tight, "ee") > y(tight, "ee") - y(tight, "dd"));
}

/// A table's height in editable Read follows a settings change at the same
/// width: switching from a large size to a small one leaves no gap under it.
#[test]
fn a_size_change_at_the_same_width_remeasures_a_table() {
    let text = "| Task | Owner |\n|---|---|\n| Changelog | Ana |\n| Publish | Raj |\n\nafter\n";
    let y = |w: &Win, doc: &Document| {
        let g = super::read::edit::last_galley(&w.ctx, doc.id).unwrap();
        let c = text[..text.find("after").unwrap()].chars().count();
        g.pos_from_cursor(egui::text::CCursor::new(c)).top()
    };
    let at = |size: f32, w: &mut Win, doc: &mut Document| {
        w.settings.base_size = size;
        // The column is the window's width at either size.
        w.settings.line_width = 400;
        for _ in 0..3 {
            w.run(doc, vec![]);
        }
    };
    let (mut fresh, mut doc) = (Win::new(), Document::new_untitled(Mode::Read));
    doc.text = text.into();
    at(16.0, &mut fresh, &mut doc);
    let want = y(&fresh, &doc);
    let (mut w, mut doc) = (Win::new(), Document::new_untitled(Mode::Read));
    doc.text = text.into();
    at(30.0, &mut w, &mut doc);
    at(16.0, &mut w, &mut doc);
    assert_eq!(
        y(&w, &doc),
        want,
        "the table kept its height from the larger size"
    );
}

/// The spell check squiggles painted in `shapes`: paths in the theme's
/// `spell` color, as (left, right, top) in screen points.
fn squiggles(shapes: &[egui::epaint::ClippedShape], color: egui::Color32) -> Vec<(f32, f32, f32)> {
    let mut out = Vec::new();
    for s in shapes {
        flat(&s.shape, &mut |sh| {
            if let egui::Shape::Path(p) = sh
                && p.stroke.color == egui::epaint::ColorMode::Solid(color)
            {
                let r = sh.visual_bounding_rect();
                out.push((r.left(), r.right(), r.top()));
            }
        });
    }
    out
}

/// R-Q30: off by default, with no worker; on, the same word is marked in
/// Source, Live and editable Read, and not while the caret is on it.
#[test]
fn spell_check_marks_the_same_word_in_every_editable_view() {
    let text = "The cat sat on teh mat.\n";
    let mut w = Win::new();
    assert!(!w.settings.spell_check, "off by default");
    let mut d = Document::new_untitled(Mode::Live);
    d.text = text.to_owned();
    w.caret(&mut d, 0);
    w.run(&mut d, vec![]);
    assert!(!crate::spell::started(&w.ctx), "a worker while off");
    let spell = crate::theme::builtin(&w.settings.theme).spell.0;
    for mode in [Mode::Source, Mode::Live, Mode::Read] {
        let mut w = Win::new();
        w.settings.spell_check = true;
        crate::spell::use_checker(&w.ctx, crate::spell::flag_teh);
        let mut d = Document::new_untitled(mode);
        d.text = text.to_owned();
        // The caret at the end of "teh", as if it had just been typed.
        let end = text.find("teh").unwrap() + 3;
        w.caret(&mut d, end);
        let mut marks = Vec::new();
        for _ in 0..200 {
            std::thread::sleep(Duration::from_millis(5));
            let shapes = w.run(&mut d, vec![]);
            marks = squiggles(&shapes, spell);
            if crate::spell::checked(&w.ctx) {
                break;
            }
        }
        assert!(crate::spell::started(&w.ctx), "{mode:?}: no worker");
        assert!(marks.is_empty(), "{mode:?}: marked under the caret");
        // The caret leaves the word: now it is marked, under its glyphs.
        w.caret(&mut d, 0);
        let shapes = w.run(&mut d, vec![]);
        let marks = squiggles(&shapes, spell);
        assert_eq!(marks.len(), 1, "{mode:?}: {marks:?}");
        let teh = text_pos(&shapes, "teh");
        let (l, r, top) = marks[0];
        assert!(
            l >= teh.0 - 1.0 && r <= teh.1 + 1.0 && r - l > 5.0,
            "{mode:?}: {marks:?} {teh:?}"
        );
        assert!(top > teh.2, "{mode:?}: the line sits under the text");
    }
}

/// Frames until the worker's first answer is in, then one more.
fn spell_settle(w: &mut Win, d: &mut Document) -> Vec<egui::epaint::ClippedShape> {
    for _ in 0..200 {
        std::thread::sleep(Duration::from_millis(5));
        w.run(d, vec![]);
        if crate::spell::checked(&w.ctx) {
            break;
        }
    }
    w.run(d, vec![])
}

/// R-Q30: frames over unchanged text do not hash the whole
/// document again, nor after the checker failed to start.
#[test]
fn spell_check_does_not_rehash_unchanged_text_each_frame() {
    let text = "The cat sat on teh mat.\n\n".repeat(200);
    for failing in [false, true] {
        let mut w = Win::new();
        w.settings.spell_check = true;
        let fail: crate::spell::Opener = || Err("no dictionary".into());
        crate::spell::use_checker(
            &w.ctx,
            if failing {
                fail
            } else {
                crate::spell::flag_teh
            },
        );
        let mut d = Document::new_untitled(Mode::Source);
        d.text = text.clone();
        w.caret(&mut d, 0);
        spell_settle(&mut w, &mut d);
        let before = crate::spell::hashes(&w.ctx);
        for _ in 0..5 {
            w.run(&mut d, vec![]);
        }
        assert_eq!(crate::spell::hashes(&w.ctx), before, "failing: {failing}");
    }
}

/// R-Q30: Source marks a file above the editable Read cap; inert Read,
/// which has no editor, marks nothing.
#[test]
fn spell_check_marks_a_large_file_in_source_but_not_in_inert_read() {
    let text = format!(
        "The cat sat on teh mat.\n\n{}\n",
        "word ".repeat(super::READ_EDIT_MAX / 5 + 10)
    );
    let mut w = Win::new();
    w.settings.spell_check = true;
    crate::spell::use_checker(&w.ctx, crate::spell::flag_teh);
    let spell = crate::theme::builtin(&w.settings.theme).spell.0;
    let mut d = Document::new_untitled(Mode::Source);
    d.text = text.clone();
    w.caret(&mut d, 0);
    let shapes = spell_settle(&mut w, &mut d);
    assert_eq!(squiggles(&shapes, spell).len(), 1, "Source");
    let mut w = Win::new();
    w.settings.spell_check = true;
    crate::spell::use_checker(&w.ctx, crate::spell::flag_teh);
    let mut d = Document::new_untitled(Mode::Read);
    d.text = text;
    assert!(!super::read::editable(&d));
    let shapes = w.run(&mut d, vec![]);
    assert!(squiggles(&shapes, spell).is_empty(), "inert Read");
    assert!(
        !crate::spell::started(&w.ctx),
        "inert Read started a worker"
    );
}

/// Where the word `word` is drawn: (left, right, top of its row).
fn text_pos(shapes: &[egui::epaint::ClippedShape], word: &str) -> (f32, f32, f32) {
    let mut found = None;
    for s in shapes {
        flat(&s.shape, &mut |sh| {
            if let egui::Shape::Text(t) = sh
                && let Some(b) = t.galley.text().find(word)
            {
                let ch = t.galley.text()[..b].chars().count();
                let a = t.galley.pos_from_cursor(egui::text::CCursor::new(ch));
                let z = t
                    .galley
                    .pos_from_cursor(egui::text::CCursor::new(ch + word.chars().count()));
                found = Some((t.pos.x + a.left(), t.pos.x + z.left(), t.pos.y + a.top()));
            }
        });
    }
    found.expect("word not drawn")
}
