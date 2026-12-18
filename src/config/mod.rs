//! Configuration beyond the plain settings struct (brief requirement 15): the
//! per-field overlay that loads hand-edited JSON, profiles, theme files, the
//! schema, live reload and the agent guide.

pub mod groups;
pub mod meta;
pub mod profiles;
pub mod runtime;
pub mod schema;
pub mod shortcuts;
pub mod themes;
pub mod watch;

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::path::Path;

/// Lays `patch` over `base` one field at a time, recursing into nested groups.
/// A field is kept only if the whole still parses as `T`; anything else (a bad
/// color, a word where a number goes, an unknown name) keeps the base value for
/// that field alone and adds a notice naming `what` and the field's path.
/// Numbers with a range in `meta::find` are clamped, with a notice.
pub fn overlay<T: Serialize + DeserializeOwned + Clone>(
    base: &T,
    patch: &Value,
    what: &str,
    notices: &mut Vec<String>,
) -> T {
    overlay_keeping(base, patch, what, notices, None)
}

/// `overlay`, with each ignored field's dotted path and value added to `kept`
/// (when given), so a save can leave it in the file as written (NEW-9).
pub fn overlay_keeping<T: Serialize + DeserializeOwned + Clone>(
    base: &T,
    patch: &Value,
    what: &str,
    notices: &mut Vec<String>,
    kept: Option<&mut Vec<(String, Value)>>,
) -> T {
    let Ok(mut cur) = serde_json::to_value(base) else {
        return base.clone();
    };
    let Value::Object(patch) = patch else {
        notices.push(format!("{what}: expected an object of settings, ignored"));
        return base.clone();
    };
    let mut kept = kept;
    apply::<T>(&mut cur, &mut Vec::new(), patch, what, notices, &mut kept);
    serde_json::from_value(cur).unwrap_or_else(|_| base.clone())
}

/// Settings that no longer exist but load without a notice.
const RETIRED: &[&str] = &["corner.size", "corner.inner_tint"];

/// The range of each heading size, as multiples of the text size.
pub const SCALE: (f64, f64) = (0.3, 6.0);

fn get_mut<'a>(root: &'a mut Value, path: &[String]) -> Option<&'a mut Value> {
    path.iter().try_fold(root, |v, k| v.get_mut(k))
}

fn apply<T: DeserializeOwned>(
    root: &mut Value,
    path: &mut Vec<String>,
    patch: &Map<String, Value>,
    what: &str,
    notices: &mut Vec<String>,
    kept: &mut Option<&mut Vec<(String, Value)>>,
) {
    for (k, v) in patch {
        // An editor's pointer to the schema, not a setting (review 09 S7).
        if path.is_empty() && k == "$schema" {
            continue;
        }
        path.push(k.clone());
        let dotted = path.join(".");
        // Retired with the triangles (R-T3): accepted from old files, unused.
        if RETIRED.contains(&dotted.as_str()) {
            path.pop();
            continue;
        }
        let leaf = meta::find(&dotted).is_some();
        let here = get_mut(root, path).cloned();
        match (here, v) {
            (None, _) => notices.push(format!("{what}: unknown setting \"{dotted}\", not used")),
            (Some(Value::Object(_)), Value::Object(inner)) if !leaf => {
                apply::<T>(root, path, inner, what, notices, kept)
            }
            (Some(old), _) => {
                let mut v = v.clone();
                // 62.0 in an integer setting means 62 (review 09 S8).
                if (old.is_u64() || old.is_i64())
                    && v.is_f64()
                    && v.as_f64()
                        .is_some_and(|n| n.fract() == 0.0 && n.abs() < 1e15)
                {
                    v = Value::from(v.as_f64().unwrap_or_default() as i64);
                }
                // A choice matches in any case and is kept as the app spells
                // it, so "top" is "Top" (final review F5).
                if let (
                    Some(meta::Meta {
                        kind: meta::Kind::Choice(c),
                        ..
                    }),
                    Some(w),
                ) = (meta::find(&dotted), v.as_str())
                    && let Some(canon) = c.iter().find(|c| c.eq_ignore_ascii_case(w))
                {
                    v = Value::from(*canon);
                }
                // Each heading size is clamped, or one 0 crashes the font atlas (B1).
                if let (
                    Some(meta::Meta {
                        kind: meta::Kind::Scale,
                        ..
                    }),
                    Value::Array(a),
                ) = (meta::find(&dotted), &mut v)
                {
                    for x in a.iter_mut() {
                        if let Some(n) = x.as_f64()
                            && !(SCALE.0..=SCALE.1).contains(&n)
                        {
                            notices.push(format!(
                                "{what}: \"{dotted}\" has {x}, outside {} to {}; clamped",
                                SCALE.0, SCALE.1
                            ));
                            *x = Value::from(n.clamp(SCALE.0, SCALE.1));
                        }
                    }
                }
                if let (Some(m), Some(n)) = (meta::find(&dotted), v.as_f64())
                    && let Some((lo, hi)) = m.range()
                    && !(lo..=hi).contains(&n)
                {
                    notices.push(format!(
                        "{what}: \"{dotted}\" is {n}, outside {lo} to {hi}; clamped"
                    ));
                    v = Value::from(n.clamp(lo, hi));
                    if old.is_u64() || old.is_i64() {
                        v = Value::from(n.clamp(lo, hi).round() as i64);
                    }
                }
                *get_mut(root, path).expect("checked above") = v;
                if let Err(e) = serde_json::from_value::<T>(root.clone()) {
                    let bad = std::mem::replace(get_mut(root, path).expect("checked above"), old);
                    // Plain words, never a Rust type name (drive N2).
                    let why = match meta::find(&dotted).and_then(wants) {
                        Some(w) => format!("{what}: \"{dotted}\" needs {w}; {bad} was ignored"),
                        None => format!("{what}: \"{dotted}\" ignored ({e})"),
                    };
                    match kept {
                        Some(k) => {
                            k.push((dotted.clone(), bad));
                            notices.push(format!("{why}; kept in the file as written"));
                        }
                        None => notices.push(why),
                    }
                }
            }
        }
        path.pop();
    }
}

/// What a setting of kind `m` takes, in the words a person editing the
/// file would use; None where the parser's own message says it better.
fn wants(m: &meta::Meta) -> Option<String> {
    use meta::Kind::*;
    Some(match m.kind {
        Bool => "true or false".into(),
        Num(lo, hi) | Int(lo, hi) => format!("a number from {lo} to {hi}"),
        OptNum(lo, hi) => format!("a number from {lo} to {hi}, or null"),
        OptText => "a name in quotes, or null".into(),
        Theme => "a theme name in quotes".into(),
        Choice(c) => format!(
            "one of {}",
            c.iter()
                .map(|w| format!("\"{w}\""))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Chords => "a list of key chords, like [\"Ctrl+S\"]".into(),
        Words => "a list of words, like [\"md\"]".into(),
        Scale => "six numbers in brackets, H1 to H6".into(),
        Colors | Profiles | Internal => return None,
    })
}

/// The smallest patch that turns `base` into `target`: changed leaves only,
/// nested groups recursed. Top-level keys in `skip` are left out.
pub fn diff(target: &Value, base: &Value, skip: &[&str]) -> Map<String, Value> {
    fn walk(t: &Value, b: &Value, path: &str, out: &mut Map<String, Value>, skip: &[&str]) {
        let (Value::Object(t), Value::Object(b)) = (t, b) else {
            return;
        };
        for (k, tv) in t {
            let p = if path.is_empty() {
                k.clone()
            } else {
                format!("{path}.{k}")
            };
            if path.is_empty() && skip.contains(&k.as_str()) {
                continue;
            }
            let bv = b.get(k);
            if bv == Some(tv) {
                continue;
            }
            match (tv, bv) {
                (Value::Object(_), Some(bv @ Value::Object(_))) if meta::find(&p).is_none() => {
                    let mut inner = Map::new();
                    walk(tv, bv, &p, &mut inner, skip);
                    if !inner.is_empty() {
                        out.insert(k.clone(), Value::Object(inner));
                    }
                }
                _ => {
                    out.insert(k.clone(), tv.clone());
                }
            }
        }
    }
    let mut out = Map::new();
    walk(target, base, "", &mut out, skip);
    out
}

/// A value as JSON, f32 fields in their shortest form.
pub fn json_of<T: Serialize>(v: &T) -> Value {
    // Through the string form, so an f32 prints as written (1.55, not 1.5499999...).
    serde_json::to_string(v)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Writes `text` to `path` only when the file does not already hold it, so a
/// start that changes nothing touches nothing (and trips no reload).
pub fn write_if_changed(path: &Path, text: &str) -> std::io::Result<bool> {
    if std::fs::read(path).is_ok_and(|b| b == text.as_bytes()) {
        return Ok(false);
    }
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    crate::doc::write_atomic(path, text.as_bytes())?;
    Ok(true)
}

/// Where the notices from the last load are written for a person or an agent
/// to read; removed when there are none.
pub const NOTICES_FILE: &str = "settings-notices.txt";

/// Records the notices beside `settings.json` (or removes the stale file).
pub fn write_notices(dir: &Path, notices: &[String]) {
    let p = dir.join(NOTICES_FILE);
    if notices.is_empty() {
        let _ = std::fs::remove_file(p);
    } else {
        let _ = write_if_changed(&p, &(notices.join("\n") + "\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use serde_json::json;

    /// R-T3: the triangles' size and shade settings are gone; a file that
    /// still sets them loads with no notice and keeps the rest.
    #[test]
    fn retired_corner_settings_load_quietly() {
        let mut n = Vec::new();
        let s: crate::settings::Settings = overlay(
            &crate::settings::Settings::default(),
            &serde_json::json!({
                "corner": {"size": 40, "inner_tint": 0.3, "hover_lift": 0.2},
                "timing": {"mode_flash_seconds": 0}
            }),
            "settings.json",
            &mut n,
        );
        assert!(n.is_empty(), "{n:?}");
        assert_eq!(s.corner.hover_lift, 0.2);
        assert_eq!(s.timing.mode_flash_seconds, 0.0);
    }

    #[test]
    fn overlay_keeps_good_fields_and_names_each_bad_one() {
        let mut n = Vec::new();
        let s: Settings = overlay(
            &Settings::default(),
            &json!({
                "zoom": 1.5,
                "word_wrap": "yes",
                "typography": {"body_line_height": 1.8, "code_line_height": "tall"},
                "bar": {"height": 40},
                "nope": 1
            }),
            "settings.json",
            &mut n,
        );
        assert_eq!(s.zoom, 1.5);
        assert!(s.word_wrap);
        assert_eq!(s.typography.body_line_height, 1.8);
        assert_eq!(s.typography.code_line_height, 1.45);
        assert_eq!(s.bar.height, 40.0);
        assert_eq!(n.len(), 3, "{n:?}");
        assert!(n.iter().any(|m| m.contains("\"word_wrap\"")));
        assert!(
            n.iter()
                .any(|m| m.contains("\"typography.code_line_height\""))
        );
        assert!(n.iter().any(|m| m.contains("unknown setting \"nope\"")));
    }

    #[test]
    fn overlay_clamps_ranged_numbers_with_a_notice() {
        let mut n = Vec::new();
        let s: Settings = overlay(
            &Settings::default(),
            &json!({"bar": {"height": 500}, "line_width": 0}),
            "x",
            &mut n,
        );
        assert_eq!(s.bar.height, 64.0);
        assert_eq!(s.line_width, 30);
        assert_eq!(n.len(), 2);
    }

    #[test]
    fn a_wrong_kind_of_value_is_named_in_plain_words() {
        // Drive N2: no serde text ("invalid type", "f32") reaches the page.
        let mut n = Vec::new();
        let _: Settings = overlay(
            &Settings::default(),
            &json!({"zoom": "huge", "follow_os_text_scale": 3, "animations": "sometimes"}),
            "settings.json",
            &mut n,
        );
        assert_eq!(
            n,
            [
                "settings.json: \"animations\" needs one of \"system\", \"on\", \"off\"; \"sometimes\" was ignored",
                "settings.json: \"follow_os_text_scale\" needs true or false; 3 was ignored",
                "settings.json: \"zoom\" needs a number from 0.5 to 4; \"huge\" was ignored",
            ]
        );
    }

    #[test]
    fn diff_then_overlay_round_trips() {
        let base = Settings::default();
        let mut t = base.clone();
        t.zoom = 2.0;
        t.typography.heading_scale[0] = 2.5;
        t.shortcuts.save = vec!["Ctrl+Shift+W".parse().unwrap()];
        let (tv, bv) = (
            serde_json::to_value(&t).unwrap(),
            serde_json::to_value(&base).unwrap(),
        );
        let d = diff(&tv, &bv, &["session"]);
        assert_eq!(d.len(), 3, "{d:?}");
        assert!(d["typography"].as_object().unwrap().len() == 1);
        let mut n = Vec::new();
        let back: Settings = overlay(&base, &Value::Object(d), "x", &mut n);
        assert_eq!(back, t);
        assert!(n.is_empty());
    }

    #[test]
    fn write_if_changed_skips_identical_content() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.txt");
        assert!(write_if_changed(&p, "x").unwrap());
        assert!(!write_if_changed(&p, "x").unwrap());
        assert!(write_if_changed(&p, "y").unwrap());
    }
}

#[cfg(test)]
mod review_09 {
    use super::*;
    use crate::settings::Settings;
    use serde_json::json;

    #[test]
    fn overlay_clamps_each_heading_scale_entry() {
        let mut n = Vec::new();
        let s: Settings = overlay(
            &Settings::default(),
            &json!({"typography": {"heading_scale": [0, -1, 1e39, 200, 1.5, 1]}}),
            "settings.json",
            &mut n,
        );
        let h = s.typography.heading_scale;
        assert!(h.iter().all(|x| (0.3..=6.0).contains(x)), "{h:?}");
        assert_eq!(h[4], 1.5);
        assert!(!n.is_empty());
        // No path hands egui a size outside the range, whatever the struct holds.
        let t = crate::config::groups::Typography {
            heading_scale: [0.0, -1.0, f32::INFINITY, f32::NAN, 1e30, 1.0],
            ..Default::default()
        };
        for l in 1..=6 {
            assert!((0.3..=6.0).contains(&t.heading(l)), "H{l}");
        }
    }

    #[test]
    fn integral_floats_fill_integer_settings_and_schema_is_accepted() {
        let mut n = Vec::new();
        let s: Settings = overlay(
            &Settings::default(),
            &json!({"$schema": "./settings.schema.json", "line_width": 62.0}),
            "settings.json",
            &mut n,
        );
        assert_eq!(s.line_width, 62);
        assert!(n.is_empty(), "{n:?}");
    }

    #[test]
    fn json_prints_f32_in_shortest_form() {
        let v = json_of(&Settings::default());
        assert_eq!(v["typography"]["body_line_height"], json!(1.55));
        assert_eq!(v["zoom_step"], json!(0.1));
    }
}
