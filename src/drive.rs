//! The test driver (window-only input). In a debug build started for a test run
//! (`EZ_MD_BACKGROUND` and `EZ_MD_DRIVE`), the app reads commands appended to
//! `drive.in` in its config dir and feeds them to egui as input, one frame at
//! a time; `drive.ack` counts the commands done. Nothing reaches Windows'
//! input: the user's cursor, keyboard and foreground stay untouched.
//! A test harness writes the commands to `drive.in` and takes the shots.

use eframe::egui::{
    self, Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, pos2, vec2,
};
use std::collections::VecDeque;
use std::path::PathBuf;

/// Whether this run takes commands: debug builds only, in a test run.
pub fn enabled() -> bool {
    cfg!(debug_assertions)
        && crate::instance::background()
        && std::env::var_os("EZ_MD_DRIVE").is_some()
}

/// A driven instance has no console: its panics, with a backtrace, are
/// appended to `panic.txt` in the config dir, then reported as usual.
pub fn log_panics() {
    let Some(dir) = crate::settings::config_dir().filter(|_| enabled()) else {
        return;
    };
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let bt = std::backtrace::Backtrace::force_capture();
        let line = format!("{info}\n{bt}\n");
        let path = dir.join("panic.txt");
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        let _ = std::fs::write(&path, old + &line);
        usual(info);
    }));
}

/// The paths a driven instance's file dialog answers with: the lines of
/// `drive.dialog` in `dir`, taken once (the file is removed); none is a cancel.
pub fn dialog_answer(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let file = dir.join("drive.dialog");
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let _ = std::fs::remove_file(&file);
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(std::path::PathBuf::from)
        .collect()
}

/// In a driven instance, the file dialog's answer (see `dialog_answer`);
/// `None` when not driven, so the real dialog opens.
pub fn dialog() -> Option<Vec<std::path::PathBuf>> {
    let dir = crate::settings::config_dir().filter(|_| enabled())?;
    Some(dialog_answer(&dir))
}

/// One frame of input.
#[derive(Debug, Default, PartialEq)]
pub struct Frame {
    pub events: Vec<Event>,
    pub modifiers: Modifiers,
}

/// A command line as frames. Coordinates are window pixels, as in a shot,
/// divided by `ppp` into egui points.
pub fn parse(line: &str, ppp: f32) -> Result<Vec<Frame>, String> {
    let w: Vec<&str> = line.split_whitespace().collect();
    let Some((&verb, args)) = w.split_first() else {
        return Ok(Vec::new());
    };
    let num = |i: usize| -> Result<f32, String> {
        args.get(i)
            .ok_or(format!("{verb}: missing argument {}", i + 1))?
            .parse::<f32>()
            .map_err(|_| format!("{verb}: argument {} is not a number", i + 1))
    };
    let at = |i: usize| -> Result<Pos2, String> { Ok(pos2(num(i)? / ppp, num(i + 1)? / ppp)) };
    let button = |s: Option<&&str>| match s.copied() {
        None | Some("left") => Ok(PointerButton::Primary),
        Some("right") => Ok(PointerButton::Secondary),
        Some("middle") => Ok(PointerButton::Middle),
        Some(b) => Err(format!("{verb}: unknown button {b}")),
    };
    let press = |pos, button, pressed| Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let one = |events| {
        vec![Frame {
            events,
            ..Frame::default()
        }]
    };
    Ok(match verb {
        "move" => one(vec![Event::PointerMoved(at(0)?)]),
        "click" => {
            let p = at(0)?;
            let b = button(args.get(2))?;
            let n = args
                .get(3)
                .map_or(Ok(1), |n| n.parse().map_err(|_| "click: bad count"))?;
            let mut f = vec![Frame {
                events: vec![Event::PointerMoved(p)],
                ..Frame::default()
            }];
            for _ in 0..n {
                f.push(Frame {
                    events: vec![press(p, b, true), press(p, b, false)],
                    ..Frame::default()
                });
            }
            f
        }
        "down" => one(vec![
            Event::PointerMoved(at(0)?),
            press(at(0)?, button(args.get(2))?, true),
        ]),
        "up" => one(vec![
            Event::PointerMoved(at(0)?),
            press(at(0)?, button(args.get(2))?, false),
        ]),
        "drag" => {
            let (a, b) = (at(0)?, at(2)?);
            let mut f = vec![Frame {
                events: vec![
                    Event::PointerMoved(a),
                    press(a, PointerButton::Primary, true),
                ],
                ..Frame::default()
            }];
            for s in 1..=8 {
                f.push(Frame {
                    events: vec![Event::PointerMoved(a.lerp(b, s as f32 / 8.0))],
                    ..Frame::default()
                });
            }
            f.extend(one(vec![press(b, PointerButton::Primary, false)]));
            f
        }
        "wheel" => one(vec![
            Event::PointerMoved(at(0)?),
            Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta: vec2(0.0, num(2)?),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            },
        ]),
        "leave" => one(vec![Event::PointerGone]),
        "text" => one(vec![Event::Text(rest(line))]),
        "paste" => one(vec![Event::Paste(rest(line))]),
        "key" => args.iter().map(|c| chord(c)).collect::<Result<_, _>>()?,
        _ => return Err(format!("unknown command {verb}")),
    })
}

/// The line after its verb, spaces kept.
fn rest(line: &str) -> String {
    let t = line.trim_start();
    t.split_once(' ').map_or("", |(_, r)| r).to_owned()
}

/// `Ctrl+Shift+S` as one frame. Ctrl+C, X and V become egui's Copy, Cut and
/// Paste, as egui-winit sends them (Paste carries nothing: use `paste`).
fn chord(c: &str) -> Result<Frame, String> {
    let parts: Vec<&str> = c.split('+').collect();
    let (name, held) = parts.split_last().ok_or("key: empty")?;
    let mut m = Modifiers::NONE;
    for h in held {
        match h.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => {
                m.ctrl = true;
                m.command = true;
            }
            "shift" => m.shift = true,
            "alt" => m.alt = true,
            other => return Err(format!("key: unknown modifier {other}")),
        }
    }
    let key = match name.to_ascii_lowercase().as_str() {
        "esc" => Key::Escape,
        "del" => Key::Delete,
        "back" => Key::Backspace,
        "menu" | "apps" => Key::F10,
        _ => Key::from_name(name)
            .or_else(|| Key::from_name(&name.to_ascii_uppercase()))
            .ok_or(format!("key: unknown key {name}"))?,
    };
    let only_ctrl = m.command && !m.shift && !m.alt;
    let mut events = match (only_ctrl, key) {
        (true, Key::C) => vec![Event::Copy],
        (true, Key::X) => vec![Event::Cut],
        _ => Vec::new(),
    };
    let k = |pressed| Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers: m,
    };
    events.extend([k(true), k(false)]);
    Ok(Frame {
        events,
        modifiers: m,
    })
}

/// The commands read so far and the frames still to deliver.
#[derive(Default)]
pub struct Driver {
    read: u64,
    queue: VecDeque<(usize, Frame)>,
    done: usize,
    taken: usize,
}

impl Driver {
    fn dir() -> Option<PathBuf> {
        crate::settings::config_dir()
    }

    /// Reads new commands, then puts the next frame's events into `raw`.
    pub fn feed(&mut self, ctx: &egui::Context, raw: &mut RawInput) {
        raw.focused = true;
        let Some(dir) = Self::dir() else { return };
        if let Ok(text) = std::fs::read_to_string(dir.join("drive.in")) {
            let new = text.get(self.read as usize..).unwrap_or("");
            // Only whole lines: the writer may be mid-line.
            let upto = new.rfind('\n').map_or(0, |i| i + 1);
            for line in new[..upto].lines() {
                self.taken += 1;
                let ppp = ctx.pixels_per_point();
                match parse(line, ppp) {
                    Ok(f) if !f.is_empty() => {
                        self.queue.extend(f.into_iter().map(|f| (self.taken, f)));
                    }
                    Ok(_) => self.done = self.taken,
                    Err(e) => {
                        let _ = std::fs::write(dir.join("drive.err"), e);
                        self.done = self.taken;
                    }
                }
            }
            self.read += upto as u64;
        }
        if let Some((n, f)) = self.queue.pop_front() {
            raw.events.push(Event::ModifiersChanged(f.modifiers));
            raw.events.extend(f.events);
            if self.queue.front().is_none_or(|(m, _)| *m != n) {
                self.done = n;
            }
            ctx.request_repaint();
        } else {
            let _ = std::fs::write(dir.join("drive.ack"), self.done.to_string());
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A driven instance never opens a native file dialog (one reached a
    /// real screen in an early round): its answer is read from drive.dialog,
    /// one path a line, and taken once; none there is a cancel.
    #[test]
    fn a_dialog_is_answered_from_drive_dialog_once() {
        let dir = tempfile::tempdir().unwrap();
        assert!(dialog_answer(dir.path()).is_empty(), "no file is a cancel");
        std::fs::write(dir.path().join("drive.dialog"), "C:/a.md\nC:/b.md\n").unwrap();
        assert_eq!(
            dialog_answer(dir.path()),
            vec![
                std::path::PathBuf::from("C:/a.md"),
                std::path::PathBuf::from("C:/b.md")
            ]
        );
        assert!(
            dialog_answer(dir.path()).is_empty(),
            "the answer was used twice"
        );
    }

    /// A click is a move, then a press and release on the next frame, in
    /// points: pixels over the scale.
    #[test]
    fn a_click_moves_then_presses_in_points() {
        let f = parse("click 200 100", 2.0).unwrap();
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].events, [Event::PointerMoved(pos2(100.0, 50.0))]);
        assert!(matches!(
            f[1].events[..],
            [
                Event::PointerButton {
                    pressed: true,
                    button: PointerButton::Primary,
                    ..
                },
                Event::PointerButton { pressed: false, .. }
            ]
        ));
        assert_eq!(parse("click 1 1 right 2", 1.0).unwrap().len(), 3);
    }

    /// Chords carry their modifiers on the frame and on the key; Ctrl+C is
    /// egui's Copy as well.
    #[test]
    fn chords_carry_modifiers_and_copy() {
        let f = parse("key Ctrl+Shift+S Esc", 1.0).unwrap();
        assert_eq!(f.len(), 2);
        assert!(f[0].modifiers.ctrl && f[0].modifiers.shift);
        assert!(matches!(
            f[0].events[0],
            Event::Key {
                key: Key::S,
                pressed: true,
                ..
            }
        ));
        assert!(matches!(
            f[1].events[0],
            Event::Key {
                key: Key::Escape,
                ..
            }
        ));
        let c = parse("key Ctrl+C", 1.0).unwrap();
        assert_eq!(c[0].events[0], Event::Copy);
        assert!(parse("key Ctrl+Nope", 1.0).is_err());
    }

    /// Text keeps its spaces; a drag ends where it was pointed; nonsense is
    /// an error, never a panic.
    #[test]
    fn text_drag_and_errors() {
        assert_eq!(
            parse("text  two words", 1.0).unwrap()[0].events,
            [Event::Text(" two words".into())]
        );
        let d = parse("drag 0 0 80 0", 1.0).unwrap();
        assert!(matches!(
            d.last().unwrap().events[0],
            Event::PointerButton { pressed: false, pos, .. } if pos == pos2(80.0, 0.0)
        ));
        for bad in ["click", "click a b", "fly 1 2", "click 1 1 thumb"] {
            assert!(parse(bad, 1.0).is_err(), "{bad}");
        }
        assert!(parse("", 1.0).unwrap().is_empty());
    }
}
