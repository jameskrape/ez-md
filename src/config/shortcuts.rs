//! Rebindable shortcuts: each action holds a list of key chords written like
//! "Ctrl+Shift+S". "Ctrl" is Command on macOS; "Control" is the Control key
//! everywhere (the tab switch keeps it, since Command+Tab belongs to macOS).

use crate::app::Action;
use eframe::egui::{Key, Modifiers};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// One key with its modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub mods: Modifiers,
    pub key: Key,
}

impl Chord {
    /// How many modifiers it needs: more specific chords are tried first.
    fn weight(&self) -> u8 {
        let m = self.mods;
        m.shift as u8 + (m.command || m.ctrl || m.mac_cmd) as u8
    }

    /// The chord for a person to read: "Ctrl+," rather than "Ctrl+Comma".
    pub fn label(&self) -> String {
        let key = match self.key {
            Key::Minus => "-",
            k => k.symbol_or_name(),
        };
        self.with_key(key)
    }

    fn with_key(&self, key: &str) -> String {
        let m = self.mods;
        let mut s = String::new();
        if m.command {
            s.push_str("Ctrl+");
        } else if m.ctrl {
            s.push_str("Control+");
        }
        if m.shift {
            s.push_str("Shift+");
        }
        s + key
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.with_key(self.key.name()))
    }
}

impl FromStr for Chord {
    type Err = String;

    /// "Ctrl+Shift+S", "Ctrl+,", "Ctrl++", "Control+Tab", "Escape", "F5".
    fn from_str(text: &str) -> Result<Chord, String> {
        let t = text.trim();
        // The key is after the last '+', unless the key itself is '+'.
        let (mods, key) = match t.strip_suffix("++") {
            Some(m) => (m, "+"),
            None => t.rsplit_once('+').unwrap_or(("", t)),
        };
        let key = Key::from_name(key.trim())
            .or_else(|| Key::from_name(&key.trim().to_uppercase()))
            .ok_or_else(|| format!("unknown key \"{key}\" in \"{text}\""))?;
        let mut m = Modifiers::NONE;
        for part in mods.split('+').map(str::trim).filter(|p| !p.is_empty()) {
            match part.to_lowercase().as_str() {
                "ctrl" | "cmd" | "command" => m |= Modifiers::COMMAND,
                "control" => m |= Modifiers::CTRL,
                "shift" => m |= Modifiers::SHIFT,
                "alt" | "option" => {
                    return Err(format!(
                        "\"{text}\": Alt shortcuts are not supported (AltGr types characters)"
                    ));
                }
                other => return Err(format!("unknown modifier \"{other}\" in \"{text}\"")),
            }
        }
        // Any other bare key would steal typing from the editor (R-H3).
        let function = key
            .name()
            .strip_prefix('F')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        if !(m.command || m.ctrl) && key != Key::Escape && !function {
            return Err(format!(
                "\"{text}\": a shortcut needs Ctrl or Control, unless its key is F1 to F35 or Escape"
            ));
        }
        Ok(Chord { mods: m, key })
    }
}

impl Serialize for Chord {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Chord {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Chord, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

fn c(s: &str) -> Vec<Chord> {
    s.split(" | ")
        .filter(|x| !x.is_empty())
        .map(|x| x.parse().expect("default chord"))
        .collect()
}

/// Declares the shortcut table once: field, action and default chords.
macro_rules! shortcuts {
    ($($field:ident: $action:expr => $chords:expr,)*) => {
        /// Every rebindable action and its chords. An empty list turns an
        /// action's shortcut off.
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct Shortcuts {
            $(pub $field: Vec<Chord>,)*
        }

        impl Default for Shortcuts {
            fn default() -> Self {
                Shortcuts { $($field: c($chords),)* }
            }
        }

        impl Shortcuts {
            /// Each action's chords, with the action and its key in the file.
            fn pairs(&self) -> Vec<(&Vec<Chord>, Action, &'static str)> {
                vec![$((&self.$field, $action, stringify!($field)),)*]
            }
        }
    };
}

use crate::markdown::format::{Block, Command, Inline};

shortcuts! {
    new: Action::New => "Ctrl+N",
    open: Action::Open => "Ctrl+O",
    save: Action::Save => "Ctrl+S",
    save_as: Action::SaveAs => "Ctrl+Shift+S",
    close_tab: Action::CloseActive => "Ctrl+W",
    quit: Action::Quit => "Ctrl+Q",
    next_tab: Action::NextTab => "Control+Tab | Ctrl+PageDown",
    prev_tab: Action::PrevTab => "Control+Shift+Tab | Ctrl+PageUp",
    cycle_mode: Action::CycleMode => "Ctrl+Shift+E",
    mode_source: Action::SetMode(crate::doc::Mode::Source) => "",
    mode_live: Action::SetMode(crate::doc::Mode::Live) => "",
    mode_read: Action::SetMode(crate::doc::Mode::Read) => "",
    settings: Action::ToggleSettings => "Ctrl+Comma",
    find: Action::Find => "Ctrl+F",
    copy_all: Action::CopyAll => "Ctrl+Shift+C",
    zoom_in: Action::ZoomIn => "Ctrl+Equals | Ctrl+Plus",
    zoom_out: Action::ZoomOut => "Ctrl+Minus",
    zoom_reset: Action::ZoomReset => "Ctrl+0",
    close_popup: Action::Escape => "Escape",
    bold: Action::Format(Command::Inline(Inline::Bold)) => "Ctrl+B",
    italic: Action::Format(Command::Inline(Inline::Italic)) => "Ctrl+I",
    inline_code: Action::Format(Command::Inline(Inline::Code)) => "Ctrl+E",
    strikethrough: Action::Format(Command::Inline(Inline::Strike)) => "Ctrl+Shift+X",
    link: Action::Format(Command::Link) => "Ctrl+K",
    normal_text: Action::Format(Command::Block(Block::Normal)) => "Ctrl+Shift+N",
    heading_1: Action::Format(Command::Block(Block::Heading(1))) => "Ctrl+Shift+1",
    heading_2: Action::Format(Command::Block(Block::Heading(2))) => "Ctrl+Shift+2",
    heading_3: Action::Format(Command::Block(Block::Heading(3))) => "Ctrl+Shift+3",
    heading_4: Action::Format(Command::Block(Block::Heading(4))) => "Ctrl+Shift+4",
    heading_5: Action::Format(Command::Block(Block::Heading(5))) => "Ctrl+Shift+5",
    heading_6: Action::Format(Command::Block(Block::Heading(6))) => "Ctrl+Shift+6",
    numbered_list: Action::Format(Command::Block(Block::Numbered)) => "Ctrl+Shift+7",
    bullet_list: Action::Format(Command::Block(Block::Bullet)) => "Ctrl+Shift+8",
    task_list: Action::Format(Command::Block(Block::Task)) => "Ctrl+Shift+9",
    quote: Action::Format(Command::Block(Block::Quote)) => "Ctrl+Shift+Period",
    code_block: Action::Format(Command::Block(Block::Code)) => "Ctrl+Shift+K",
    toggle_task_done: Action::Format(Command::ToggleTask) => "Ctrl+Enter",
}

impl Shortcuts {
    /// Every chord and its action, most modifiers first, so Ctrl+Shift+S is
    /// tried before Ctrl+S takes the key.
    pub fn table(&self) -> Vec<(Chord, Action)> {
        let mut t: Vec<(Chord, Action)> = self
            .pairs()
            .into_iter()
            .flat_map(|(cs, a, _)| cs.iter().map(move |c| (*c, a)))
            .collect();
        t.sort_by_key(|(c, _)| std::cmp::Reverse(c.weight()));
        t
    }

    /// One notice per chord bound to more than one action.
    pub fn clashes(&self) -> Vec<String> {
        let mut seen: Vec<(Chord, &str)> = Vec::new();
        let mut out = Vec::new();
        for (chords, _, name) in self.pairs() {
            for c in chords {
                match seen.iter().find(|(x, _)| x == c) {
                    Some((_, first)) if *first != name => out.push(format!(
                        "shortcuts: {c} is set for both \"{first}\" and \"{name}\"; \"{first}\" gets it"
                    )),
                    Some(_) => {}
                    None => seen.push((*c, name)),
                }
            }
        }
        out
    }

    /// The first chord of `action`, for labels; empty when it has none.
    pub fn label(&self, action: Action) -> String {
        self.pairs()
            .into_iter()
            .find(|(_, a, _)| *a == action)
            .and_then(|(cs, _, _)| cs.first())
            .map(Chord::label)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Chord {
        s.parse().unwrap()
    }

    #[test]
    fn chords_parse_and_print() {
        assert_eq!(
            p("Ctrl+Shift+S"),
            Chord {
                mods: Modifiers::COMMAND | Modifiers::SHIFT,
                key: Key::S
            }
        );
        assert_eq!(p("ctrl+shift+s"), p("Ctrl+Shift+S"));
        assert_eq!(p("Ctrl+,").key, Key::Comma);
        assert_eq!(p("Ctrl++").key, Key::Plus);
        assert_eq!(p("Control+Tab").mods, Modifiers::CTRL);
        assert_eq!(p("Escape").mods, Modifiers::NONE);
        assert_eq!(p("F5").key, Key::F5);
        assert_eq!(p("Ctrl+Shift+S").to_string(), "Ctrl+Shift+S");
        assert_eq!(p("Ctrl+,").to_string(), "Ctrl+Comma");
        assert_eq!(p("Ctrl+,").label(), "Ctrl+,");
        assert_eq!(p("Ctrl+-").label(), "Ctrl+-");
        for s in ["Ctrl+Comma", "Control+Shift+Tab", "Ctrl+0", "Ctrl+Plus"] {
            assert_eq!(p(s).to_string(), s);
        }
    }

    #[test]
    fn bad_chords_are_errors() {
        assert!("Ctrl+Nope".parse::<Chord>().is_err());
        assert!("Hyper+S".parse::<Chord>().is_err());
        assert!("Alt+S".parse::<Chord>().unwrap_err().contains("Alt"));
        assert!("".parse::<Chord>().is_err());
    }

    #[test]
    fn defaults_match_the_built_in_table() {
        let t = Shortcuts::default().table();
        assert_eq!(t.len(), 37);
        // More modifiers first: Ctrl+Shift+S before Ctrl+S.
        let at = |a: Action| t.iter().position(|(_, x)| *x == a).unwrap();
        assert!(at(Action::SaveAs) < at(Action::Save));
        assert!(at(Action::PrevTab) < at(Action::NextTab));
        assert_eq!(Shortcuts::default().label(Action::ToggleSettings), "Ctrl+,");
        let json = serde_json::to_value(Shortcuts::default()).unwrap();
        assert_eq!(json["save_as"], serde_json::json!(["Ctrl+Shift+S"]));
        let back: Shortcuts = serde_json::from_value(json).unwrap();
        assert_eq!(back, Shortcuts::default());
    }
}

#[cfg(test)]
mod review_09 {
    use super::*;

    /// R-H3: a chord needs Ctrl or Control unless its key is F1 to F35 or Escape.
    #[test]
    fn bare_keys_are_refused_and_clashes_are_named() {
        for bad in ["Space", "A", "Shift+A", "Enter", "Tab", "Shift+S"] {
            assert!(bad.parse::<Chord>().is_err(), "{bad}");
        }
        for ok in ["F5", "Shift+F3", "Escape", "Ctrl+A", "Control+Tab"] {
            assert!(ok.parse::<Chord>().is_ok(), "{ok}");
        }
        assert!(Shortcuts::default().clashes().is_empty());
        let s = Shortcuts {
            find: vec!["Ctrl+N".parse().unwrap()],
            ..Shortcuts::default()
        };
        let c = s.clashes();
        assert_eq!(c.len(), 1, "{c:?}");
        assert!(c[0].contains("Ctrl+N"));
    }
}
