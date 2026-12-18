//! What the app keeps of its configuration while it runs: the base settings as
//! stored, the theme library, the palette in use, the disk watcher and the
//! notices from the last load. The app works on the effective settings (base
//! plus active profile) and hands changes back through `commit`.

use super::themes::{self, Library};
use super::watch::Watch;
use super::{profiles, schema, write_if_changed, write_notices};
use crate::settings::{Settings, config_dir};
use crate::theme::Palette;
use eframe::egui;
use std::path::PathBuf;
use std::sync::Arc;

/// The agent guide, written to the config dir as `AGENT_GUIDE.md` (R-G4).
pub const GUIDE: &str = include_str!("../../docs/agent-guide.md");
pub const GUIDE_FILE: &str = "AGENT_GUIDE.md";

/// What the popup's pages need to know, kept in egui memory under `info_id`.
#[derive(Clone, Default)]
pub struct Info {
    pub themes: Vec<(String, Palette)>,
    pub dir: Option<PathBuf>,
    pub notices: Vec<String>,
    /// settings.json does not parse: nothing the app changes is saved (R-H4).
    pub broken: bool,
}

/// Said while settings.json does not parse, as a message and in the popup
/// (drive S3, R-O1 rule 11).
pub const BROKEN: &str =
    "settings.json has an error. Changes made here are not saved until it is fixed.";

pub fn info_id() -> egui::Id {
    egui::Id::unique("ez-md-config-info")
}

/// The current `Info`, empty before the app has stored one.
pub fn info(ctx: &egui::Context) -> Arc<Info> {
    ctx.data(|d| d.get_temp::<Arc<Info>>(info_id()))
        .unwrap_or_default()
}

pub struct Runtime {
    pub dir: Option<PathBuf>,
    pub base: Settings,
    pub library: Library,
    pub palette: Palette,
    pub notices: Vec<String>,
    /// Notices from reading the files, kept until the next read.
    file_notices: Vec<String>,
    watch: Option<Watch>,
    /// Notices not yet shown as a message.
    pub fresh_notices: bool,
    /// settings.json did not parse at the last reload: nothing is saved, and
    /// it is tried again on every check (R-H4).
    broken: bool,
    /// Light or Dark from the system, used while settings.json saves no theme
    /// (R-K3).
    system: Option<&'static str>,
}

/// The reserved theme value that follows the OS (R-Q2), shown this way.
pub const SYSTEM: &str = "System";

/// Whether a theme value means "follow the OS"; it beats a file so named.
pub fn is_system(theme: &str) -> bool {
    theme.trim().eq_ignore_ascii_case(SYSTEM)
}

/// Whether settings.json names a theme at its top level.
fn saves_theme(path: &std::path::Path) -> bool {
    std::fs::read(path)
        .ok()
        .and_then(|b| {
            let b = b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&b).to_vec();
            serde_json::from_slice::<serde_json::Value>(&b).ok()
        })
        .is_some_and(|v| v.get("theme").is_some())
}

impl Runtime {
    /// Loads `settings.json` and the theme files from the config dir.
    pub fn load() -> (Runtime, Settings) {
        Runtime::load_from(config_dir())
    }

    pub fn load_from(dir: Option<PathBuf>) -> (Runtime, Settings) {
        let mut rt = Runtime {
            watch: dir.as_deref().map(Watch::new),
            dir,
            base: Settings::default(),
            library: Library::default(),
            palette: crate::theme::LIGHT,
            notices: Vec::new(),
            file_notices: Vec::new(),
            fresh_notices: false,
            broken: false,
            system: None,
        };
        let s = rt.read();
        (rt, s)
    }

    /// Follows the system's light or dark preference (`Some(true)` is dark) while
    /// no theme is saved, and returns the settings that gives (R-K3).
    pub fn follow_system(&mut self, dark: Option<bool>) -> Settings {
        self.system = dark.map(|d| if d { "Dark" } else { "Light" });
        self.read()
    }

    /// The OS preference last reported: `Some(true)` is dark.
    pub fn system_dark(&self) -> Option<bool> {
        self.system.map(|t| t == "Dark")
    }

    /// The OS switched light or dark (R-Q2): a theme of "system" follows at
    /// once. Nothing is read from disk or written.
    pub fn set_system(&mut self, dark: Option<bool>) {
        self.system = dark.map(|d| if d { "Dark" } else { "Light" });
        let _ = self.recompute();
    }

    /// Settings with a theme of "system" resolved to Light or Dark (R-Q2).
    fn resolved(&self, s: &Settings) -> Settings {
        let mut s = s.clone();
        if is_system(&s.theme) {
            s.theme = self.system.unwrap_or("Light").to_owned();
        }
        s
    }

    /// The palette some settings give, a theme of "system" resolved, with any
    /// notice it raises; for comparison candidates (R-T1c).
    pub fn palette_for(&self, s: &Settings, notices: &mut Vec<String>) -> Palette {
        self.library.palette(&self.resolved(s), notices)
    }

    /// The theme list as the settings show it: System after Dark, so the swatches
    /// read light, dark, special by column (R-Q4d); then files.
    pub fn themes(&self) -> Vec<(String, Palette)> {
        let mut t = self.library.themes.clone();

        let dark = self.system == Some("Dark");
        let pal = if dark {
            crate::theme::DARK
        } else {
            crate::theme::LIGHT
        };
        t.insert(2, (SYSTEM.to_owned(), pal));
        t
    }

    /// Reads base settings and themes; returns the effective settings.
    pub fn read(&mut self) -> Settings {
        let mut n = Vec::new();
        if let Some(d) = &self.dir {
            self.base = Settings::load_noting(&d.join("settings.json"), &mut n);
            // No saved theme follows the OS (R-K3): it is "System" (NEW-4).
            if !saves_theme(&d.join("settings.json")) {
                self.base.theme = SYSTEM.to_owned();
            }
            self.library = Library::load(&themes::dir(d), &mut n);
        }
        self.file_notices = n;
        self.recompute()
    }

    /// The effective settings and palette from the base, with their notices.
    fn recompute(&mut self) -> Settings {
        let mut n = self.file_notices.clone();
        let s = profiles::effective(&self.base, &mut n);
        self.palette = self.library.palette(&self.resolved(&s), &mut n);
        n.extend(s.shortcuts.clashes());
        let ty = &s.typography;
        if ty.word_spacing.is_some_and(|w| w < ty.letter_spacing) {
            n.push("settings.json: word spacing under letter spacing slows reading".into());
        }
        // Inactive profiles too, so a mistake shows before the switch (review 09 S5).
        for name in self.base.profiles.keys() {
            if self.base.profile.as_ref() != Some(name) {
                let mut b = self.base.clone();
                b.profile = Some(name.clone());
                let p = profiles::effective(&b, &mut n);
                let _ = self.library.palette(&self.resolved(&p), &mut n);
            }
        }
        let mut seen = std::collections::HashSet::new();
        n.retain(|x| seen.insert(x.clone()));
        self.set_notices(n);
        s
    }

    /// Notices are values the app could not use; colour check advice for theme
    /// files follows them in the file, never counted or announced.
    fn set_notices(&mut self, n: Vec<String>) {
        if n != self.notices {
            self.fresh_notices = !n.is_empty();
        }
        if let Some(d) = &self.dir {
            write_notices(d, &[n.as_slice(), &self.library.advice].concat());
        }
        self.notices = n;
    }

    /// Writes the schema and the agent guide when they differ from the files
    /// there, so a start that changes nothing writes nothing.
    pub fn write_companions(&self) {
        if let Some(d) = &self.dir {
            let _ = write_if_changed(&d.join(schema::FILE), &schema::text());
            let guide = format!("{GUIDE}{}", schema::reference(d));
            let _ = write_if_changed(&d.join(GUIDE_FILE), &guide);
        }
    }

    /// Stores `Info` for the popup.
    pub fn publish(&self, ctx: &egui::Context) {
        let info = Info {
            themes: self.themes(),
            dir: self.dir.clone(),
            notices: self.notices.clone(),
            broken: self.broken,
        };
        ctx.data_mut(|d| d.insert_temp(info_id(), Arc::new(info)));
    }

    /// Takes the app's changed settings into the base (or the active profile)
    /// and rebuilds them from it, so a profile switch takes effect and the
    /// palette follows the theme.
    pub fn commit(&mut self, s: &mut Settings) {
        profiles::fold(&mut self.base, s);
        let (session, window) = (std::mem::take(&mut s.session), s.window);
        *s = self.recompute();
        s.session = session;
        s.window = window;
    }

    /// Writes `settings.json`, unless it changed on disk since the last read:
    /// then the disk wins and the reread settings come back instead (R-H5).
    pub fn save(&mut self, current: &Settings) -> std::io::Result<Option<Settings>> {
        if self.watch.as_mut().is_some_and(|w| w.changed()) {
            return Ok(self.reload(current));
        }
        if self.broken {
            return Ok(None);
        }
        let r = match &self.dir {
            Some(d) => {
                let file = d.join("settings.json");
                // Following the OS saves no theme; any other is a choice,
                // the one the OS shows included (AE-2, NEW-4).
                let follows = !saves_theme(&file) && is_system(&self.base.theme);
                self.base.save_theme_to(&file, Some(!follows))
            }
            None => Ok(()),
        };
        if let Some(w) = &mut self.watch {
            w.mark_own_write();
        }
        r.map(|_| None)
    }

    /// When settings.json or a theme file changed on disk, rereads them and
    /// returns the new effective settings (keeping the open tabs and window
    /// place the app holds). The disk wins over unsaved changes in the app.
    /// Whether settings.json failed to parse on the last read (R-H4).
    pub fn broken(&self) -> bool {
        self.broken
    }

    pub fn poll(&mut self, current: &Settings) -> Option<Settings> {
        if !current.files.live_reload {
            return None;
        }
        if !self.watch.as_mut()?.changed() && !self.broken {
            return None;
        }
        self.reload(current)
    }

    /// Rereads the files, keeping the app's tabs and window place. A
    /// settings.json that does not parse changes nothing and moves nothing
    /// (R-H4): an agent may be halfway through writing it.
    fn reload(&mut self, current: &Settings) -> Option<Settings> {
        let file = self.dir.as_ref()?.join("settings.json");
        let unreadable = std::fs::read(&file).is_ok_and(|b| {
            let j = b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b);
            !matches!(serde_json::from_slice(j), Ok(serde_json::Value::Object(_)))
        });
        self.broken = unreadable;
        if unreadable {
            self.file_notices = vec![
                "settings.json: not valid JSON; the app keeps its settings until the file is fixed"
                    .into(),
            ];
            self.recompute();
            return None;
        }
        let mut s = self.read();
        s.session = current.session.clone();
        s.window = current.window;
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outside_edit_reloads_and_an_own_save_does_not() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().to_path_buf();
        std::fs::write(d.join("settings.json"), r#"{"zoom":1.5}"#).unwrap();
        let (mut rt, mut s) = Runtime::load_from(Some(d.clone()));
        assert_eq!(s.zoom, 1.5);
        // The app changes something and saves: no reload.
        s.zoom = 2.0;
        rt.commit(&mut s);
        rt.save(&s).unwrap();
        assert!(rt.poll(&s).is_none());
        // An agent writes a theme file and switches to it.
        std::fs::create_dir(d.join("themes")).unwrap();
        std::fs::write(
            d.join("themes").join("paper.json"),
            r##"{"base":"Dark","accent":"#123456"}"##,
        )
        .unwrap();
        std::fs::write(
            d.join("settings.json"),
            r#"{"theme":"paper","bar":{"height":"x"}}"#,
        )
        .unwrap();
        let s2 = rt.poll(&s).expect("reloaded");
        assert_eq!(s2.theme, "paper");
        assert_eq!(s2.zoom, 1.0);
        assert_eq!(rt.palette.page, crate::theme::DARK.page);
        assert_eq!(rt.notices.len(), 1, "{:?}", rt.notices);
        assert!(d.join(super::super::NOTICES_FILE).exists());
        assert!(rt.poll(&s2).is_none());
    }

    /// Drive test AE-2: on a dark system, picking Light sticks (it equals the
    /// default, so a plain diff dropped it), and a save while following the
    /// system does not freeze the system's theme into the file.
    #[test]
    fn a_chosen_theme_is_saved_and_a_followed_one_is_not() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().to_path_buf();
        let file = d.join("settings.json");
        let saved = || -> serde_json::Value {
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap()
        };
        let (mut rt, _) = Runtime::load_from(Some(d.clone()));
        let mut s = rt.follow_system(Some(true));
        s.zoom = 1.25;
        rt.commit(&mut s);
        rt.save(&s).unwrap();
        assert_eq!(saved().get("theme"), None, "the followed theme was frozen");
        assert_eq!(rt.follow_system(Some(false)).theme, SYSTEM);
        assert_eq!(rt.palette, crate::theme::LIGHT);
        let mut s = rt.follow_system(Some(true));
        s.theme = "Light".into();
        rt.commit(&mut s);
        rt.save(&s).unwrap();
        assert_eq!(saved()["theme"], "Light", "the chosen theme was dropped");
        assert_eq!(rt.follow_system(Some(true)).theme, "Light");
    }

    /// Drive test NEW-4: on a dark system a fresh config shows System chosen,
    /// and a click on Dark, the theme the OS already shows, is saved and
    /// survives a restart on a light system.
    #[test]
    fn a_click_on_the_theme_the_system_shows_is_saved() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().to_path_buf();
        let file = d.join("settings.json");
        let (mut rt, _) = Runtime::load_from(Some(d.clone()));
        let mut s = rt.follow_system(Some(true));
        assert_eq!(s.theme, SYSTEM, "a fresh config follows the system");
        assert_eq!(rt.palette, crate::theme::DARK);
        s.theme = "Dark".into();
        rt.commit(&mut s);
        rt.save(&s).unwrap();
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(saved["theme"], "Dark", "the click on Dark was not saved");
        let (mut rt, _) = Runtime::load_from(Some(d.clone()));
        assert_eq!(rt.follow_system(Some(false)).theme, "Dark");
        assert_eq!(rt.palette, crate::theme::DARK);
    }

    /// R-K3: with no saved theme the first start follows the system, writes
    /// nothing, never picks Dracula; a saved theme wins.
    #[test]
    fn the_first_start_follows_the_system_theme() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().to_path_buf();
        let file = d.join("settings.json");
        // No saved theme is "System", drawn in the OS's Light or Dark (NEW-4).
        let theme = |dark| {
            let (mut rt, _) = Runtime::load_from(Some(d.clone()));
            let t = rt.follow_system(dark).theme;
            match is_system(&t) {
                true => crate::theme::ThemeKind::ALL
                    .into_iter()
                    .find(|k| k.palette() == rt.palette)
                    .map_or(t, |k| k.label().to_owned()),
                false => t,
            }
        };
        assert_eq!(theme(Some(true)), "Dark");
        assert_eq!(theme(Some(false)), "Light");
        assert_eq!(theme(None), "Light");
        assert!(
            !file.exists(),
            "a start that changes nothing writes nothing"
        );
        std::fs::write(&file, r#"{"zoom":1.25}"#).unwrap();
        assert_eq!(theme(Some(true)), "Dark");
        std::fs::write(&file, r#"{"theme":"Light"}"#).unwrap();
        assert_eq!(theme(Some(true)), "Light");
        std::fs::write(&file, r#"{"theme":"Dracula"}"#).unwrap();
        assert_eq!(theme(Some(false)), "Dracula");
    }

    /// R-Q2: theme "system" follows the OS live, resolves only to Light or
    /// Dark (Light when unknown), beats a theme file named "system", and is
    /// never written for the person.
    #[test]
    fn theme_system_follows_the_os_live() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().to_path_buf();
        std::fs::create_dir_all(d.join("themes")).unwrap();
        std::fs::write(d.join("themes/system.json"), r##"{"page":"#FF0000"}"##).unwrap();
        let file = d.join("settings.json");
        std::fs::write(&file, r#"{"theme":"SYSTEM"}"#).unwrap();
        let (mut rt, s) = Runtime::load_from(Some(d.clone()));
        assert_eq!(rt.palette, crate::theme::LIGHT, "unknown OS preference");
        assert!(
            rt.notices.iter().all(|n| !n.contains("not found")),
            "{:?}",
            rt.notices
        );
        rt.set_system(Some(true));
        assert_eq!(rt.palette, crate::theme::DARK);
        rt.set_system(Some(false));
        assert_eq!(rt.palette, crate::theme::LIGHT);
        assert_eq!(s.theme, "SYSTEM");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            r#"{"theme":"SYSTEM"}"#
        );
        // Swatch order (R-Q4d).
        let names: Vec<String> = rt.themes().into_iter().map(|(n, _)| n).collect();
        let want = [
            "Light",
            "Dark",
            "System",
            "Sepia",
            "Dracula",
            "High contrast",
        ];
        assert_eq!(&names[..6], want);
    }

    /// Theme files get the colour vision check as advice in the notices file
    /// (inclusive-reading brief): listed, never counted as unusable values.
    #[test]
    fn theme_files_get_colour_check_advice() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().to_path_buf();
        std::fs::create_dir_all(d.join("themes")).unwrap();
        // The Paper sample's old selection, close to its page (the brief's audit).
        let theme = r##"{"name":"Pale","page":"#F0EEE8","selection":"#EACDD0"}"##;
        std::fs::write(d.join("themes/pale.json"), theme).unwrap();
        let (rt, _) = Runtime::load_from(Some(d.clone()));
        assert!(rt.notices.is_empty(), "{:?}", rt.notices);
        let file = std::fs::read_to_string(d.join(super::super::NOTICES_FILE)).unwrap();
        assert!(
            file.contains("themes/pale.json: colour check: the selection is"),
            "{file}"
        );
    }

    /// R-Q4c: word spacing set under letter spacing is kept, with a notice
    /// (Galliussi 2020).
    #[test]
    fn word_spacing_under_letter_spacing_is_noticed() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().to_path_buf();
        let t = r#"{"typography":{"letter_spacing":0.18,"word_spacing":0.06}}"#;
        std::fs::write(d.join("settings.json"), t).unwrap();
        let (rt, s) = Runtime::load_from(Some(d));
        assert_eq!(s.typography.word_spacing, Some(0.06));
        assert!(
            rt.notices.iter().any(|n| n.contains("slows reading")),
            "{:?}",
            rt.notices
        );
    }

    #[test]
    fn companions_are_written_once() {
        let tmp = tempfile::tempdir().unwrap();
        let (rt, _) = Runtime::load_from(Some(tmp.path().to_path_buf()));
        rt.write_companions();
        let g = tmp.path().join(GUIDE_FILE);
        assert!(std::fs::read_to_string(&g).unwrap().starts_with(GUIDE));
        let t = std::fs::metadata(&g).unwrap().modified().unwrap();
        rt.write_companions();
        assert_eq!(std::fs::metadata(&g).unwrap().modified().unwrap(), t);
        let schema: serde_json::Value =
            serde_json::from_slice(&std::fs::read(tmp.path().join(schema::FILE)).unwrap()).unwrap();
        assert!(schema["properties"]["shortcuts"].is_object());
    }
}

#[cfg(test)]
mod guide_tests {
    use super::*;

    /// The ```json blocks of the guide, in order.
    fn examples() -> Vec<serde_json::Value> {
        // A Windows checkout may carry CRLF.
        GUIDE
            .replace("\r\n", "\n")
            .split("```json\n")
            .skip(1)
            .map(|b| {
                let body = b.split("```").next().unwrap();
                serde_json::from_str(body).unwrap_or_else(|e| panic!("{e} in\n{body}"))
            })
            .collect()
    }

    #[test]
    fn every_example_in_the_guide_loads_without_a_notice() {
        let ex = examples();
        assert_eq!(
            ex.len(),
            4,
            "settings, profiles, theme, a profile candidate"
        );
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        std::fs::create_dir(d.join("themes")).unwrap();
        std::fs::write(d.join("themes").join("harbor.json"), ex[2].to_string()).unwrap();
        // The full settings example, with the three profiles merged in and
        // each profile switched on in turn.
        let mut s = ex[0].clone();
        for (k, v) in ex[1]["profiles"].as_object().unwrap() {
            s["profiles"][k] = v.clone();
        }
        s["theme"] = "harbor".into();
        for p in [
            None,
            Some("Writing"),
            Some("Code notes"),
            Some("Presenting"),
        ] {
            s["profile"] = p.into();
            std::fs::write(d.join("settings.json"), s.to_string()).unwrap();
            let (rt, eff) = Runtime::load_from(Some(d.to_path_buf()));
            assert!(rt.notices.is_empty(), "{p:?}: {:?}", rt.notices);
            assert!(eff.extra.is_empty());
            if p.is_none() {
                assert_eq!(eff.base_size, 18.0);
                assert_eq!(eff.shortcuts.quit, vec![]);
                assert_eq!(
                    rt.palette.page.0,
                    eframe::egui::Color32::from_rgb(0x16, 0x23, 0x2E)
                );
            }
            if p == Some("Presenting") {
                assert_eq!(eff.zoom, 1.5);
            }
        }
        // The profile candidate resolves through --compare cleanly (R-T1c).
        let (rt, eff) = Runtime::load_from(Some(d.to_path_buf()));
        let cand = d.join("roomy.json");
        std::fs::write(&cand, ex[3].to_string()).unwrap();
        let palette_of = |s: &Settings, n: &mut Vec<String>| rt.palette_for(s, n);
        let sources = [cand.display().to_string(), "Dark".into()];
        // The fonts the example names stand in as egui's own Hack, so the
        // check runs the same on a machine without them (a Linux runner).
        let hack = d.join("hack.ttf");
        let defs = eframe::egui::FontDefinitions::default();
        std::fs::write(&hack, &*defs.font_data["Hack"].font).unwrap();
        let mut avail = crate::fonts::Available::default();
        let found = |name: &str| crate::fonts::Found {
            name: name.into(),
            files: [Some((hack.clone(), 0)), None, None, None],
        };
        avail.body.push(found("Georgia"));
        avail.mono.push(found("Cascadia Mono"));
        let c = crate::compare::resolve(&rt.library, &eff, &palette_of, &mut avail, &sources);
        assert!(c.as_ref().is_ok_and(|c| c[0].is_profile()), "{c:?}");
    }
}

#[cfg(test)]
mod review_09 {
    use super::*;

    fn dir(text: &str) -> (tempfile::TempDir, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().to_path_buf();
        std::fs::write(d.join("settings.json"), text).unwrap();
        (tmp, d)
    }

    /// R-H5: a save never lands over an outside edit the app has not read.
    #[test]
    fn an_app_save_never_overwrites_an_outside_edit() {
        let (_t, d) = dir(r#"{"zoom":1.5}"#);
        let (mut rt, mut s) = Runtime::load_from(Some(d.clone()));
        s.zoom = 2.0;
        rt.commit(&mut s);
        let outside = r#"{"theme":"Dark","profiles":{"W":{"zoom":1.1}}}"#;
        std::fs::write(d.join("settings.json"), outside).unwrap();
        let back = rt.save(&s).unwrap().expect("the disk wins");
        assert_eq!(back.theme, "Dark");
        assert_eq!(
            std::fs::read_to_string(d.join("settings.json")).unwrap(),
            outside
        );
    }

    /// R-H4: a file that does not parse on reload changes nothing and moves nothing.
    #[test]
    fn a_broken_file_on_reload_keeps_the_settings_and_the_file() {
        let (_t, d) = dir(r#"{"zoom":1.5}"#);
        let (mut rt, s) = Runtime::load_from(Some(d.clone()));
        let broken = "{\"zoom\":1.5,\n \"theme\":\"Dark\",}";
        std::fs::write(d.join("settings.json"), broken).unwrap();
        assert!(rt.poll(&s).is_none());
        assert_eq!(rt.notices.len(), 1, "{:?}", rt.notices);
        assert!(!d.join("settings.bad.json").exists());
        assert!(rt.save(&s).unwrap().is_none());
        assert_eq!(
            std::fs::read_to_string(d.join("settings.json")).unwrap(),
            broken
        );
        // Fixed: read on the next check.
        std::fs::write(d.join("settings.json"), r#"{"zoom":1.5,"theme":"Dark"}"#).unwrap();
        assert_eq!(rt.poll(&s).expect("reloaded").theme, "Dark");
        assert!(rt.notices.is_empty());
    }

    #[test]
    fn inactive_profiles_are_checked() {
        let (_t, d) =
            dir(r#"{"profile":null,"profiles":{"Writing":{"line_width":"62","theme":"Nope"}}}"#);
        let (rt, _) = Runtime::load_from(Some(d));
        assert_eq!(rt.notices.len(), 2, "{:?}", rt.notices);
    }
}
