//! Profiles (R-G1): named partial settings kept in `settings.json` under
//! `profiles`, with `profile` naming the active one. The app runs on the base
//! settings with the active profile laid over them; a change made in the app
//! while a profile is active is stored in that profile.

use super::{diff, json_of, meta, overlay};
use crate::settings::Settings;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;

/// The built-in profile (R-Q4f): defined here, always listed, and written
/// to `profiles` only as the changes made under it.
pub const WIDE: &str = "Wide spacing";
/// What the Profile row says about it (R-Q4f wording).
pub const WIDE_ABOUT: &str =
    "Wider spacing and an upright sans face. This helps some readers with dyslexia and not others.";

fn builtin(name: &str) -> Option<Map<String, Value>> {
    let Value::Object(p) = json!({
        "reading_face": "sans",
        "body_font": null,
        "typography": {"letter_spacing": 0.12, "body_line_height": 1.6, "italics": false},
        "line_width": 60,
    }) else {
        unreachable!()
    };
    (name == WIDE).then_some(p)
}

/// The profile names the picker lists after None: Wide spacing, then the file's.
pub fn names(s: &Settings) -> Vec<String> {
    let rest = s.profiles.keys().filter(|n| *n != WIDE).cloned();
    std::iter::once(WIDE.to_owned()).chain(rest).collect()
}

/// A profile's patch: the built-in one with the file's entry laid over it.
fn patch_of(base: &Settings, name: &str) -> Option<Map<String, Value>> {
    let file = base.profiles.get(name).cloned();
    match builtin(name) {
        Some(mut p) => {
            if let Some(f) = file {
                merge(&mut p, f, "");
            }
            Some(p)
        }
        None => file,
    }
}

/// Keys a profile cannot override: which profile is active, the profiles
/// themselves, and what the app keeps for itself.
pub const KEEP: [&str; 4] = ["profile", "profiles", "session", "window"];

/// The settings the app runs on: `base` with its active profile laid over it.
pub fn effective(base: &Settings, notices: &mut Vec<String>) -> Settings {
    let Some(name) = base.profile.as_deref() else {
        return base.clone();
    };
    let Some(mut patch) = patch_of(base, name) else {
        notices.push(format!(
            "settings.json: profile \"{name}\" not found, none used"
        ));
        return base.clone();
    };
    for k in KEEP {
        if patch.remove(k).is_some() {
            notices.push(format!(
                "profile {name}: \"{k}\" cannot be set in a profile, ignored"
            ));
        }
    }
    let what = format!("profile {name}");
    let mut s: Settings = overlay(base, &Value::Object(patch), &what, notices);
    s.no_save = base.no_save;
    s.kept = base.kept.clone();
    s
}

/// Takes the settings as the app changed them back into `base`. Returns true
/// when the active profile changed, so the caller rebuilds the effective
/// settings from `base`.
pub fn fold(base: &mut Settings, edited: &Settings) -> bool {
    if edited.profile != base.profile {
        base.profile = edited.profile.clone();
        base.session = edited.session.clone();
        base.window = edited.window;
        return true;
    }
    match base
        .profile
        .clone()
        .filter(|p| base.profiles.contains_key(p) || builtin(p).is_some())
    {
        Some(name) => {
            // Only what this edit changed goes in; the rest of the profile stays
            // as written, bad values and unknown keys included (review 09 B2).
            let before = effective(base, &mut Vec::new());
            let changed = diff(&json_of(edited), &json_of(&before), &KEEP);
            if !changed.is_empty() || base.profiles.contains_key(&name) {
                merge(base.profiles.entry(name).or_default(), changed, "");
            }
            base.session = edited.session.clone();
            base.window = edited.window;
        }
        None => {
            let (no_save, kept) = (base.no_save, std::mem::take(&mut base.kept));
            *base = edited.clone();
            (base.no_save, base.kept) = (no_save, kept);
        }
    }
    false
}

/// Lays `src` into `dst`, recursing into groups and keeping keys `src` lacks.
fn merge(dst: &mut Map<String, Value>, src: Map<String, Value>, path: &str) {
    for (k, v) in src {
        let p = if path.is_empty() {
            k.clone()
        } else {
            format!("{path}.{k}")
        };
        match (dst.get_mut(&k), v) {
            (Some(Value::Object(d)), Value::Object(s)) if meta::find(&p).is_none() => {
                merge(d, s, &p)
            }
            (_, v) => {
                dst.insert(k, v);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn with_writing() -> Settings {
        let mut s = Settings::default();
        let Value::Object(p) = json!({"theme": "Dracula", "base_size": 20, "session": ["x.md"]})
        else {
            unreachable!()
        };
        s.profiles.insert("Writing".into(), p);
        s
    }

    #[test]
    fn a_profile_overrides_only_what_it_names() {
        let mut base = with_writing();
        let mut n = Vec::new();
        assert_eq!(effective(&base, &mut n), base);
        base.profile = Some("Writing".into());
        let e = effective(&base, &mut n);
        assert_eq!(e.theme, "Dracula");
        assert_eq!(e.base_size, 20.0);
        assert_eq!(e.zoom, 1.0);
        assert!(e.session.is_empty());
        assert_eq!(n.len(), 1, "{n:?}");
        base.profile = Some("Gone".into());
        assert_eq!(effective(&base, &mut n).theme, "System");
        assert_eq!(n.len(), 2);
    }

    #[test]
    fn changes_under_a_profile_go_into_the_profile() {
        let mut base = with_writing();
        base.profile = Some("Writing".into());
        let mut e = effective(&base, &mut Vec::new());
        e.zoom = 1.5;
        e.base_size = Settings::default().base_size;
        assert!(!fold(&mut base, &e));
        assert_eq!(base.zoom, 1.0);
        let p = &base.profiles["Writing"];
        assert_eq!(p["zoom"], json!(1.5));
        assert_eq!(p["theme"], json!("Dracula"));
        // Set back to the base value: the profile says so (review 09 B2).
        assert_eq!(p["base_size"], json!(Settings::default().base_size));
        let mut want = e;
        want.profiles = base.profiles.clone();
        assert_eq!(effective(&base, &mut Vec::new()), want);
    }

    #[test]
    fn without_a_profile_changes_go_to_the_base_and_switching_is_reported() {
        let mut base = with_writing();
        let mut e = base.clone();
        e.zoom = 2.0;
        assert!(!fold(&mut base, &e));
        assert_eq!(base.zoom, 2.0);
        e.profile = Some("Writing".into());
        assert!(fold(&mut base, &e));
        assert_eq!(base.profile.as_deref(), Some("Writing"));
        assert_eq!(effective(&base, &mut Vec::new()).theme, "Dracula");
    }
}

#[cfg(test)]
mod wide_spacing {
    use super::*;
    use crate::settings::ReadingFace;
    use serde_json::json;

    fn on() -> Settings {
        Settings {
            profile: Some(WIDE.into()),
            body_font: Some("georgia".into()),
            ..Settings::default()
        }
    }

    #[test]
    fn wide_spacing_is_built_in_and_needs_no_entry() {
        let mut n = Vec::new();
        let e = effective(&on(), &mut n);
        assert!(n.is_empty(), "{n:?}");
        assert_eq!(e.reading_face, ReadingFace::Sans);
        assert_eq!(e.body_font, None);
        assert_eq!(e.typography.letter_spacing, 0.12);
        assert_eq!(e.typography.body_line_height, 1.6);
        assert!(!e.typography.italics);
        assert_eq!(e.line_width, 60);
        assert_eq!(e.typography.word_spacing, None, "word spacing follows");
    }

    #[test]
    fn changes_under_wide_spacing_are_written_as_a_diff() {
        let mut base = on();
        let mut e = effective(&base, &mut Vec::new());
        e.window = Some(crate::settings::WindowState {
            x: 1.0,
            y: 2.0,
            w: 800.0,
            h: 600.0,
            maximized: false,
        });
        assert!(!fold(&mut base, &e));
        assert!(base.profiles.is_empty(), "a window move writes no entry");
        e.zoom = 1.5;
        assert!(!fold(&mut base, &e));
        let Value::Object(want) = json!({"zoom": 1.5}) else {
            unreachable!()
        };
        assert_eq!(base.profiles[WIDE], want);
        assert_eq!(base.body_font.as_deref(), Some("georgia"));
        let e = effective(&base, &mut Vec::new());
        assert_eq!((e.zoom, e.line_width), (1.5, 60));
    }

    #[test]
    fn a_file_entry_overlays_the_patch_key_by_key() {
        let mut base = on();
        let Value::Object(p) = json!({"typography": {"letter_spacing": 0.18}}) else {
            unreachable!()
        };
        base.profiles.insert(WIDE.into(), p);
        let e = effective(&base, &mut Vec::new());
        assert_eq!(e.typography.letter_spacing, 0.18);
        assert_eq!(e.typography.body_line_height, 1.6);
        assert_eq!(e.line_width, 60);
    }

    #[test]
    fn names_list_none_then_wide_spacing_then_the_file() {
        let mut s = Settings::default();
        s.profiles.insert("Night".into(), Map::new());
        assert_eq!(names(&s), vec![WIDE.to_owned(), "Night".to_owned()]);
        s.profiles.insert(WIDE.into(), Map::new());
        assert_eq!(names(&s), vec![WIDE.to_owned(), "Night".to_owned()]);
    }
}

#[cfg(test)]
mod review_09 {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_window_move_under_a_profile_leaves_the_profile_as_written() {
        let mut base = Settings {
            theme: "Dark".into(),
            ..Settings::default()
        };
        let Value::Object(p) = json!({"theme": "Dark", "default_mode": "Live",
            "base_size": 18, "future_key": 1, "line_width": "wide"})
        else {
            unreachable!()
        };
        base.profiles.insert("Night".into(), p.clone());
        base.profile = Some("Night".into());
        let mut e = effective(&base, &mut Vec::new());
        let w = crate::settings::WindowState {
            x: 300.0,
            y: 0.0,
            w: 800.0,
            h: 600.0,
            maximized: false,
        };
        e.window = Some(w);
        e.session = vec!["a.md".into()];
        assert!(!fold(&mut base, &e));
        assert_eq!(base.profiles["Night"], p);
        assert_eq!(base.window, Some(w));
        // A real change adds just that key, printed as written.
        e.zoom = 1.2;
        fold(&mut base, &e);
        let mut want = p;
        want.insert("zoom".into(), json!(1.2));
        assert_eq!(base.profiles["Night"], want);
    }

    /// Every profile shipped in samples/profiles applies with no notice and
    /// reads back as written: no value clamped, none of the wrong shape.
    #[test]
    fn the_sample_profiles_apply_as_written() {
        fn same(want: &Value, got: &Value, at: &str) {
            match (want, got) {
                (Value::Object(w), _) => {
                    for (k, v) in w {
                        same(v, &got[k], &format!("{at}.{k}"));
                    }
                }
                (Value::Array(w), Value::Array(g)) if w.len() == g.len() => {
                    for (i, (a, b)) in w.iter().zip(g).enumerate() {
                        same(a, b, &format!("{at}[{i}]"));
                    }
                }
                (Value::Number(a), Value::Number(b)) => {
                    let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
                    assert!((a - b).abs() < 1e-4, "{at}: wrote {a}, got {b}");
                }
                (Value::String(a), Value::String(b)) => {
                    assert!(a.eq_ignore_ascii_case(b), "{at}: wrote {a}, got {b}")
                }
                _ => panic!("{at}: wrote {want}, got {got}"),
            }
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/profiles");
        let mut seen = 0;
        for f in std::fs::read_dir(dir).unwrap() {
            let path = f.unwrap().path();
            let text = std::fs::read_to_string(&path).unwrap();
            let Value::Object(mut p) = serde_json::from_str(&text).unwrap() else {
                panic!("{path:?} is not an object")
            };
            let name = p.remove("name").and_then(|n| n.as_str().map(String::from));
            let name = name.unwrap();
            let mut base = Settings::default();
            base.profiles.insert(name.clone(), p.clone());
            base.profile = Some(name.clone());
            let mut n = Vec::new();
            let e = effective(&base, &mut n);
            assert!(n.is_empty(), "{name}: {n:?}");
            same(&Value::Object(p), &json_of(&e), &name);
            seen += 1;
        }
        assert_eq!(seen, 5);
    }
}
