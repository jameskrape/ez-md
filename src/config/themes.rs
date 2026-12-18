//! Themes: Light, Dark, Sepia, Dracula and High contrast built in, plus every `themes/*.json` in the
//! config dir. A theme file is a partial palette over a named base:
//! `{"name": "Paper", "base": "Light", "accent": "#8A4B2A"}`. Missing roles come
//! from the base; a bad role keeps the base's color and adds a notice.

use super::overlay;
use crate::settings::Settings;
use crate::theme::{Palette, ThemeKind};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub struct Library {
    /// Built-ins first, then files by name.
    pub themes: Vec<(String, Palette)>,
    /// Colour vision check findings for theme files: advice, not errors.
    pub advice: Vec<String>,
}

impl Default for Library {
    fn default() -> Self {
        Library {
            themes: ThemeKind::ALL
                .iter()
                .map(|k| (k.label().to_owned(), k.palette()))
                .collect(),
            advice: Vec::new(),
        }
    }
}

/// The themes folder in the config dir.
pub fn dir(config: &Path) -> PathBuf {
    config.join("themes")
}

/// The theme files in `dir`, sorted by name.
pub fn files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

impl Library {
    /// The built-ins plus every theme file in `dir`.
    pub fn load(dir: &Path, notices: &mut Vec<String>) -> Library {
        let mut raw: Vec<(String, Value, String)> = Vec::new();
        for p in files(dir) {
            let file = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let stem = p
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let parsed = std::fs::read(&p).ok().and_then(|b| {
                let b = b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b).to_vec();
                serde_json::from_slice::<Value>(&b).ok()
            });
            match parsed {
                Some(Value::Object(mut o)) => {
                    let name = match o.remove("name") {
                        Some(Value::String(n)) if !n.trim().is_empty() => n.trim().to_owned(),
                        _ => stem,
                    };
                    raw.push((name, Value::Object(o), format!("themes/{file}")));
                }
                _ => notices.push(format!("themes/{file}: not a JSON object, skipped")),
            }
        }
        let mut lib = Library::default();
        for i in 0..raw.len() {
            let name = raw[i].0.clone();
            if lib.get(&name).is_some() {
                notices.push(format!(
                    "{}: a theme named \"{name}\" already exists, skipped",
                    raw[i].2
                ));
                continue;
            }
            if let Some(p) = build(&raw, i, &lib, notices, 0) {
                for f in crate::vision::check(&p) {
                    lib.advice.push(format!("{}: colour check: {f}", raw[i].2));
                }
                lib.themes.push((name, p));
            }
        }
        lib
    }

    /// A theme by name, ignoring case.
    pub fn get(&self, name: &str) -> Option<&Palette> {
        self.themes
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name.trim()))
            .map(|(_, p)| p)
    }

    /// One theme file at any path, resolved over this library, for a theme
    /// comparison (R-T1). Stricter than loading `themes/`: any notice is an error.
    pub fn candidate(&self, path: &Path) -> Result<(String, Palette), Vec<String>> {
        let shown = path.display().to_string();
        let bytes = std::fs::read(path).map_err(|e| vec![format!("{shown}: {e}")])?;
        let json = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
        let Ok(Value::Object(mut o)) = serde_json::from_slice::<Value>(json) else {
            return Err(vec![format!("{shown}: not a JSON object")]);
        };
        let name = match o.remove("name") {
            Some(Value::String(n)) if !n.trim().is_empty() => n.trim().to_owned(),
            _ => path
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        };
        let mut notices = Vec::new();
        let base = match o.remove("base") {
            None => crate::theme::LIGHT,
            Some(Value::String(b)) => self.get(&b).copied().unwrap_or_else(|| {
                notices.push(format!("{shown}: base theme \"{b}\" not found"));
                crate::theme::LIGHT
            }),
            Some(_) => {
                notices.push(format!("{shown}: \"base\" must be a theme name"));
                crate::theme::LIGHT
            }
        };
        let p = overlay(&base, &Value::Object(o), &shown, &mut notices);
        if notices.is_empty() {
            Ok((name, p))
        } else {
            Err(notices)
        }
    }

    #[cfg(test)]
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.themes.iter().map(|(n, _)| n.as_str())
    }

    /// The palette for `s`: its theme (Light with a notice when the name is
    /// unknown) with `s.colors` laid over it.
    pub fn palette(&self, s: &Settings, notices: &mut Vec<String>) -> Palette {
        let base = self.get(&s.theme).copied().unwrap_or_else(|| {
            notices.push(format!(
                "settings.json: theme \"{}\" not found, using Light",
                s.theme
            ));
            crate::theme::LIGHT
        });
        if s.colors.is_empty() {
            return base;
        }
        overlay(&base, &Value::Object(s.colors.clone()), "colors", notices)
    }
}

/// Resolves raw theme `i` over its base, which may be another file (by name).
fn build(
    raw: &[(String, Value, String)],
    i: usize,
    lib: &Library,
    notices: &mut Vec<String>,
    depth: u8,
) -> Option<Palette> {
    let (_, v, file) = &raw[i];
    let mut patch = v.clone();
    let base_name = match patch.as_object_mut().and_then(|o| o.remove("base")) {
        Some(Value::String(b)) => b,
        None => "Light".to_owned(),
        Some(_) => {
            notices.push(format!(
                "{file}: \"base\" must be a theme name, using Light"
            ));
            "Light".to_owned()
        }
    };
    let base = match lib.get(&base_name) {
        Some(p) => *p,
        None => match raw
            .iter()
            .position(|(n, ..)| n.eq_ignore_ascii_case(&base_name))
        {
            Some(j) if j != i && depth < 8 => build(raw, j, lib, notices, depth + 1)?,
            _ => {
                notices.push(format!(
                    "{file}: base theme \"{base_name}\" not found, using Light"
                ));
                crate::theme::LIGHT
            }
        },
    };
    Some(overlay(&base, &patch, file, notices))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DARK, Hex, LIGHT};
    use eframe::egui::Color32;

    fn write(dir: &Path, name: &str, text: &str) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(name), text).unwrap();
    }

    #[test]
    fn theme_files_inherit_from_a_base_and_keep_good_roles() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        write(
            d,
            "paper.json",
            r##"{"base":"Dark","accent":"#112233","syntax":{"link":"#445566"},"ink":"red"}"##,
        );
        write(
            d,
            "night.json",
            r##"{"name":"Night ink","base":"paper","page":"#000000"}"##,
        );
        write(d, "broken.json", "{ nope");
        let mut n = Vec::new();
        let lib = Library::load(d, &mut n);
        let names: Vec<&str> = lib.names().collect();
        assert_eq!(
            names,
            [
                "Light",
                "Dark",
                "Sepia",
                "Dracula",
                "High contrast",
                "Night ink",
                "paper"
            ]
        );
        let paper = lib.get("Paper").unwrap();
        assert_eq!(paper.accent, Hex(Color32::from_rgb(0x11, 0x22, 0x33)));
        assert_eq!(paper.syntax.link, Hex(Color32::from_rgb(0x44, 0x55, 0x66)));
        assert_eq!(paper.ink, DARK.ink);
        assert_eq!(paper.page, DARK.page);
        let night = lib.get("night ink").unwrap();
        assert_eq!(night.accent, paper.accent);
        assert_eq!(night.page, Hex(Color32::BLACK));
        assert!(n.iter().any(|m| m.contains("broken.json")), "{n:?}");
        assert!(n.iter().any(|m| m.contains("\"ink\"")), "{n:?}");
    }

    #[test]
    fn a_candidate_file_resolves_over_the_library_and_any_notice_is_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        write(
            d,
            "ok.json",
            r##"{"name":"Paper","base":"dark","accent":"#112233"}"##,
        );
        write(d, "plain.json", "\u{feff}{}");
        write(d, "bad.json", r##"{"accent":"blue"}"##);
        write(d, "nobase.json", r##"{"base":"Nope"}"##);
        write(d, "list.json", "[1]");
        let lib = Library::default();
        let (name, p) = lib.candidate(&d.join("ok.json")).unwrap();
        assert_eq!(name, "Paper");
        assert_eq!(p.page, DARK.page);
        assert_eq!(p.accent, Hex(Color32::from_rgb(0x11, 0x22, 0x33)));
        assert_eq!(
            lib.candidate(&d.join("plain.json")).unwrap(),
            ("plain".into(), LIGHT)
        );
        for bad in ["bad.json", "nobase.json", "list.json", "missing.json"] {
            let e = lib.candidate(&d.join(bad)).unwrap_err();
            assert!(
                !e.is_empty() && e.iter().all(|m| m.contains(bad)),
                "{bad}: {e:?}"
            );
        }
    }

    /// R-T2, R-G7: a theme file can remove the panel shadow; the outline stays.
    #[test]
    fn a_theme_file_can_remove_the_shadow() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        write(d, "flat.json", r##"{"base":"Light","shadow":"none"}"##);
        let mut n = Vec::new();
        let lib = Library::load(d, &mut n);
        assert!(n.is_empty(), "{n:?}");
        let p = lib.get("flat").unwrap();
        let v = crate::theme::visuals(p, &Default::default());
        assert_eq!(v.popup_shadow, crate::style::NO_SHADOW);
        assert_eq!(v.window_shadow, crate::style::NO_SHADOW);
        assert!(v.window_stroke.width >= 1.0);
    }

    #[test]
    fn a_theme_without_shadow_inherits_its_base() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        write(
            d,
            "night.json",
            r##"{"base":"Dracula","accent":"#112233"}"##,
        );
        let mut n = Vec::new();
        let lib = Library::load(d, &mut n);
        assert!(n.is_empty(), "{n:?}");
        assert_eq!(lib.get("night").unwrap().shadow, crate::theme::SHADE_DARK);
        // And `colors` over a theme does the same.
        let s = Settings {
            theme: "Light".into(),
            ..Settings::default()
        };
        assert_eq!(lib.palette(&s, &mut n).shadow, crate::theme::SHADE_LIGHT);
    }

    #[test]
    fn a_bad_shadow_keeps_the_base_with_a_notice() {
        for bad in ["\"#000\"", "\"#00000G29\"", "5"] {
            let tmp = tempfile::tempdir().unwrap();
            let d = tmp.path();
            write(d, "x.json", &format!(r#"{{"base":"Dark","shadow":{bad}}}"#));
            let mut n = Vec::new();
            let lib = Library::load(d, &mut n);
            assert_eq!(
                lib.get("x").unwrap().shadow,
                crate::theme::SHADE_DARK,
                "{bad}"
            );
            assert!(n.iter().any(|m| m.contains("\"shadow\"")), "{bad}: {n:?}");
        }
    }

    #[test]
    fn settings_pick_a_theme_and_lay_colors_over_it() {
        let lib = Library::default();
        let mut s = Settings {
            theme: "dracula".into(),
            ..Settings::default()
        };
        let mut n = Vec::new();
        assert_eq!(lib.palette(&s, &mut n), crate::theme::DRACULA);
        s.colors.insert("accent".into(), "#010203".into());
        s.colors.insert("page".into(), "pink".into());
        let p = lib.palette(&s, &mut n);
        assert_eq!(p.accent, Hex(Color32::from_rgb(1, 2, 3)));
        assert_eq!(p.page, crate::theme::DRACULA.page);
        assert_eq!(n.len(), 1);
        s.theme = "Missing".into();
        assert_eq!(
            lib.palette(
                &Settings {
                    colors: Default::default(),
                    ..s
                },
                &mut n
            ),
            LIGHT
        );
        assert_eq!(n.len(), 2);
    }
}
