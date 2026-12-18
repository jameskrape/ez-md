//! The JSON Schema the app writes beside `settings.json` as
//! `settings.schema.json`, built from the `meta` table and the defaults, so it
//! cannot drift from the struct. Theme files follow `$defs/theme`.

use super::meta::{self, Kind};
use crate::settings::Settings;
use serde_json::{Map, Value, json};

pub const FILE: &str = "settings.schema.json";

const COLOR: &str = "^#[0-9A-Fa-f]{6}$";
/// The shadow role: a colour with alpha, or "none" (R-T2).
const SHADE: &str = "^(#[0-9A-Fa-f]{8}|none)$";

fn node(kind: Kind, default: &Value) -> Value {
    let mut v = match kind {
        Kind::Bool => json!({"type": "boolean"}),
        Kind::Num(lo, hi) => json!({"type": "number", "minimum": lo, "maximum": hi}),
        Kind::Int(lo, hi) => json!({"type": "integer", "minimum": lo, "maximum": hi}),
        Kind::OptNum(lo, hi) => json!({"type": ["number", "null"], "minimum": lo, "maximum": hi}),
        Kind::OptText => json!({"type": ["string", "null"]}),
        Kind::Choice(words) => json!({"enum": words}),
        Kind::Theme => json!({"type": "string"}),
        Kind::Chords => json!({"type": "array", "items": {"$ref": "#/$defs/chord"}}),
        Kind::Words => json!({"type": "array", "items": {"type": "string"}}),
        Kind::Scale => json!({
            "type": "array", "items": {"type": "number", "minimum": 0.3, "maximum": 6},
            "minItems": 6, "maxItems": 6
        }),
        Kind::Colors => json!({"$ref": "#/$defs/palette"}),
        Kind::Profiles => json!({
            "type": "object",
            "additionalProperties": {"$ref": "#/$defs/profile"}
        }),
        Kind::Internal => json!({}),
    };
    if !default.is_null() || matches!(kind, Kind::OptNum(..) | Kind::OptText) {
        v["default"] = default.clone();
    }
    v
}

fn palette() -> Value {
    let mut props = Map::new();
    let mut syntax = Map::new();
    for (path, _, help) in meta::PALETTE {
        let t = match *path {
            "dark" | "quote_italic" => json!({"type": "boolean"}),
            "corner_outer" | "corner_inner" | "syntax.rule" => {
                json!({"anyOf": [{"type": "string", "pattern": COLOR}, {"type": "null"}]})
            }
            "shadow" => json!({"type": "string", "pattern": SHADE}),
            _ => json!({"type": "string", "pattern": COLOR}),
        };
        let mut t = t;
        t["description"] = json!(help);
        match path.strip_prefix("syntax.") {
            Some(k) => syntax.insert(k.into(), t),
            None => props.insert((*path).into(), t),
        };
    }
    props.insert(
        "syntax".into(),
        json!({"type": "object", "additionalProperties": false, "properties": syntax,
               "description": "Markdown colors in Live and Read."}),
    );
    json!({
        "type": "object",
        "additionalProperties": false,
        "description": "Palette roles as #RRGGBB (shadow: #RRGGBBAA or none). Any role left out keeps the base theme's color.",
        "properties": props
    })
}

/// The schema document.
pub fn schema() -> Value {
    let defaults = super::json_of(&Settings::default());
    let mut root = json!({"type": "object", "properties": {}});
    for m in meta::SETTINGS {
        let parts: Vec<&str> = m.path.split('.').collect();
        let default = parts.iter().fold(&defaults, |v, k| &v[*k]);
        let mut at = &mut root;
        for p in &parts[..parts.len() - 1] {
            at = &mut at["properties"][*p];
            if at.is_null() {
                *at = json!({"type": "object", "additionalProperties": false, "properties": {}});
            }
        }
        let mut n = node(m.kind, default);
        n["title"] = json!(m.label);
        n["description"] = json!(m.help);
        at["properties"][parts[parts.len() - 1]] = n;
    }
    let mut theme = palette();
    theme["description"] = json!(
        "A theme file in the themes folder: a name, a base theme, and any palette roles to change."
    );
    theme["properties"]["name"] = json!({"type": "string", "description": "Shown in the theme picker; defaults to the file name."});
    theme["properties"]["base"] = json!({
        "type": "string", "default": "Light",
        "description": "Light, Dark, Sepia, Dracula, High contrast or another theme's name; roles left out come from it."
    });
    // An editor's pointer to this file is allowed in both (review 09 S7).
    let pointer = json!({"type": "string", "description": "Optional: the path or URL of this schema, for editors."});
    theme["properties"]["$schema"] = pointer.clone();
    root["properties"]["$schema"] = pointer;
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "ez-md settings",
        "description": "settings.json for ez-md. Every key is optional; a bad value falls back to its default alone and is listed in settings-notices.txt.",
        "type": "object",
        "additionalProperties": false,
        "properties": root["properties"].take(),
        "$defs": {
            "chord": {
                "type": "string",
                "description": "Modifiers and a key joined by +, like \"Ctrl+Shift+S\", \"Ctrl+,\", \"F5\". Ctrl is Command on macOS; Control is the Control key everywhere; Alt is not allowed. A chord needs Ctrl or Control unless its key is F1 to F35 or Escape.",
                "pattern": "^((Ctrl|Cmd|Command|Control|Shift)\\+)*.+$"
            },
            "palette": palette(),
            "theme": theme,
            "profile": {
                "description": "Any settings from this schema except profile, profiles, session and window.",
                "$ref": "#"
            }
        }
    })
}

/// The schema as written to disk.
pub fn text() -> String {
    serde_json::to_string_pretty(&schema()).expect("schema serializes") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_and_role_is_in_the_schema() {
        let s = schema();
        for m in meta::SETTINGS {
            let mut at = &s;
            for p in m.path.split('.') {
                at = &at["properties"][p];
            }
            assert!(at.is_object(), "{} missing", m.path);
            assert_eq!(at["description"], json!(m.help));
        }
        let pal = &s["$defs"]["palette"]["properties"];
        for (p, ..) in meta::PALETTE {
            let at = p.split('.').fold(pal, |v, k| match v.get(k) {
                Some(x) if x.get("properties").is_some() && k == "syntax" => &x["properties"],
                Some(x) => x,
                None => &Value::Null,
            });
            assert!(at.is_object(), "{p} missing");
        }
        assert_eq!(
            s["properties"]["bar"]["properties"]["height"]["default"],
            json!(32.0)
        );
        assert_eq!(
            s["properties"]["typography"]["properties"]["heading_scale"]["default"][0],
            json!(2.0)
        );
        // R-J4: H4 is 1.15 of the text size, so it stands apart from H5.
        assert_eq!(
            s["properties"]["typography"]["properties"]["heading_scale"]["default"][3],
            json!(1.15)
        );
        assert!(text().ends_with("}\n"));
        // R-T2: the shadow role takes alpha or "none".
        assert_eq!(pal["shadow"]["pattern"], json!("^(#[0-9A-Fa-f]{8}|none)$"));
    }
}

/// The reference appended to `AGENT_GUIDE.md`: where the files are on this
/// machine, then every setting and palette role with its default.
pub fn reference(dir: &std::path::Path) -> String {
    let defaults = super::json_of(&Settings::default());
    let mut out = String::new();
    let mut line = |s: String| {
        out.push_str(&s);
        out.push('\n');
    };
    line("\n---\n".into());
    line("## Reference for this computer (written by the app)\n".into());
    line("The app appends this part each time it starts; it always matches the".into());
    line("version that is installed. Paths on this computer:\n".into());
    for (what, p) in [
        ("Settings", dir.join("settings.json")),
        ("Schema", dir.join(FILE)),
        ("Theme files", dir.join("themes")),
        ("Notices", dir.join(super::NOTICES_FILE)),
        ("This guide", dir.join(super::runtime::GUIDE_FILE)),
    ] {
        line(format!("- {what}: `{}`", p.display()));
    }
    line("\n### Every setting\n".into());
    line("Keys are dotted paths: `bar.height` means `{\"bar\": {\"height\": ...}}`.".into());
    line("Every key is optional; a missing key uses the default shown.".into());
    let mut group = "";
    for m in meta::SETTINGS {
        if m.group != group {
            group = m.group;
            line(format!("\n#### {group}\n"));
            line("| Key | Default | Meaning |".into());
            line("|---|---|---|".into());
        }
        let d = m.path.split('.').fold(&defaults, |v, k| &v[k]);
        let range = match m.range() {
            Some((lo, hi)) => format!(" Range {lo} to {hi}."),
            None => String::new(),
        };
        let choices = match m.kind {
            meta::Kind::Choice(w) => format!(" One of {}.", w.join(", ")),
            _ => String::new(),
        };
        line(format!(
            "| `{}` | `{}` | {}{range}{choices} |",
            m.path,
            serde_json::to_string(d).unwrap_or_default(),
            m.help
        ));
    }
    line("\n### Palette roles (theme files and `colors`)\n".into());
    line(
        "Colors are `\"#RRGGBB\"`; `shadow` is `\"#RRGGBBAA\"` or `\"none\"`. Values shown are the Light theme's.\n"
            .into(),
    );
    line("| Key | Light | Meaning |".into());
    line("|---|---|---|".into());
    let light = super::json_of(&crate::theme::LIGHT);
    for (p, _, help) in meta::PALETTE {
        let d = p.split('.').fold(&light, |v, k| &v[k]);
        line(format!(
            "| `{p}` | `{}` | {help} |",
            serde_json::to_string(d).unwrap_or_default()
        ));
    }
    out
}

#[cfg(test)]
mod reference_tests {
    use super::*;

    #[test]
    fn the_reference_lists_every_setting_with_its_default() {
        let dir = std::path::Path::new("cfg");
        let r = reference(dir);
        assert!(r.contains(&dir.join("settings.json").display().to_string()));
        for m in meta::SETTINGS {
            assert!(r.contains(&format!("`{}`", m.path)), "{} missing", m.path);
        }
        for (p, ..) in meta::PALETTE {
            assert!(r.contains(&format!("`{p}`")), "{p} missing");
        }
        assert!(r.contains("| `bar.height` | `32.0` |"), "{r}");
        assert!(r.contains("`[\"Ctrl+Shift+S\"]`"));
    }
}

#[cfg(test)]
mod review_09 {
    use super::*;

    #[test]
    fn defaults_print_as_written_and_schema_key_is_allowed() {
        let r = reference(std::path::Path::new("cfg"));
        assert!(
            r.contains("| `typography.body_line_height` | `1.55` |"),
            "{r}"
        );
        let s = schema();
        assert_eq!(
            s["properties"]["typography"]["properties"]["body_line_height"]["default"],
            serde_json::json!(1.55)
        );
        assert!(s["properties"]["$schema"].is_object());
        assert!(s["$defs"]["theme"]["properties"]["$schema"].is_object());
    }
}
