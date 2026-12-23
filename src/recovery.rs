//! Crash recovery (R-F22): dirty buffers are copied to `recovery/` in the config
//! dir about two seconds after the last edit, removed once saved or discarded, and
//! offered on the next start.

use crate::doc::Document;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Seconds after the last edit before the buffer is written.
pub const DELAY: f64 = 2.0;
/// The oldest a dirty buffer's copy may get, however steady the typing (review 04 S2).
pub const MAX_AGE: f64 = 10.0;

/// One recovered buffer: the file it belongs to (none for untitled) and its text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub path: Option<PathBuf>,
    pub text: String,
    /// The file's `\r\n` endings and byte order mark (review 04 N7); absent in
    /// copies from older runs, which leave the tab's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endings: Option<(bool, bool)>,
}

/// A buffer's state as last seen.
struct Seen {
    hash: u64,
    /// When the text last changed.
    changed: f64,
    /// When the oldest change not yet on disk was made.
    since: f64,
    written: bool,
}

/// Keeps this run's recovery copies in step with the open documents.
pub struct Autosave {
    dir: PathBuf,
    /// "<pid>-<start millis>-": unique per run even when Windows reuses a pid
    /// (review 04 S8), so a run never mistakes an earlier run's copies for its own.
    prefix: String,
    seen: HashMap<u64, Seen>,
    /// Held while this run lives so other windows never take its copies (review 04 B1).
    lock: Option<std::fs::File>,
    /// Seconds after the last edit before a copy is written (`timing.recovery_delay`).
    pub delay: f64,
    /// A copy failed and nobody has been told (review 04 N8).
    failed: bool,
    /// Copies are failing; told once until one works again.
    down: bool,
}

fn hash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

/// Creates the recovery folder, readable by its owner only on Unix: it holds
/// copies of unsaved work (review 04 S14).
pub(crate) fn private_dir(dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Opens a run's lock file and tries to hold it. `None` when another live run
/// holds it (or it cannot be opened).
pub fn take_lock(path: &std::path::Path) -> Option<std::fs::File> {
    let f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .ok()?;
    f.try_lock().ok()?;
    Some(f)
}

/// Removes temp files a crash left between create and rename (review 04 N9).
/// Only old ones: a fresh one may be a live window's write in progress.
fn sweep_temp_files(dir: &std::path::Path) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    for p in rd.filter_map(Result::ok).map(|e| e.path()) {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let stale = std::fs::metadata(&p)
            .and_then(|m| m.modified())
            .is_ok_and(|t| t < old);
        if name.starts_with(".ez-md-") && name.ends_with(".tmp") && stale {
            let _ = std::fs::remove_file(&p);
        }
    }
}

impl Autosave {
    pub fn new(dir: PathBuf) -> Autosave {
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        // The counter keeps two runs in one process and one millisecond apart.
        static RUNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let prefix = format!("{}-{millis}-{n}-", std::process::id());
        let lock = private_dir(&dir)
            .ok()
            .and_then(|_| take_lock(&dir.join(format!("{prefix}lock"))));
        sweep_temp_files(&dir);
        Autosave {
            dir,
            prefix,
            seen: HashMap::new(),
            lock,
            delay: DELAY,
            failed: false,
            down: false,
        }
    }

    fn file(&self, id: u64) -> PathBuf {
        self.dir.join(format!("{}{id}.json", self.prefix))
    }

    /// Writes one copy; false when it could not be written.
    fn write(&self, doc: &Document) -> bool {
        let entry = Entry {
            path: doc.path.clone(),
            text: doc.text.clone(),
            endings: Some(doc.endings()),
        };
        let Ok(json) = serde_json::to_string(&entry) else {
            return false;
        };
        private_dir(&self.dir).is_ok()
            && crate::doc::write_atomic(&self.file(doc.id), json.as_bytes()).is_ok()
    }

    /// Call every frame with the open documents and the time in seconds. Returns
    /// how long until the next write is due, to schedule a repaint.
    // shortcut: hashes each dirty buffer every frame (well under a millisecond at
    // the R-F3 size); hook the editor's `changed()` if profiles ever show it.
    pub fn tick(&mut self, docs: &[Document], now: f64) -> Option<f64> {
        let gone: Vec<u64> = self
            .seen
            .keys()
            .copied()
            .filter(|id| !docs.iter().any(|d| d.id == *id && d.is_dirty()))
            .collect();
        for id in gone {
            self.seen.remove(&id);
            let _ = std::fs::remove_file(self.file(id));
        }
        let mut next: Option<f64> = None;
        for d in docs.iter().filter(|d| d.is_dirty()) {
            let h = hash(&d.text);
            let s = self.seen.entry(d.id).or_insert(Seen {
                hash: h,
                changed: now,
                since: now,
                written: false,
            });
            if s.hash != h {
                if s.written {
                    s.since = now;
                }
                s.hash = h;
                s.changed = now;
                s.written = false;
            }
            if s.written {
                continue;
            }
            let wait = (s.changed + self.delay).min(s.since + MAX_AGE) - now;
            if wait <= 0.0 {
                // A failed write retries at the next edit or the next MAX_AGE.
                s.written = true;
                let ok = self.write(d);
                self.failed |= !ok && !self.down;
                self.down = !ok;
            } else {
                next = Some(next.map_or(wait, |n| n.min(wait)));
            }
        }
        next
    }

    /// True once after a copy failed to be written.
    pub fn take_failure(&mut self) -> bool {
        std::mem::take(&mut self.failed)
    }

    /// Writes every dirty buffer now (after a restore, so the copies never lapse).
    /// False when any copy could not be written.
    pub fn flush(&mut self, docs: &[Document], now: f64) -> bool {
        let mut ok = true;
        for d in docs.iter().filter(|d| d.is_dirty()) {
            ok &= self.write(d);
            self.seen.insert(
                d.id,
                Seen {
                    hash: hash(&d.text),
                    changed: now,
                    since: now,
                    written: true,
                },
            );
        }
        ok
    }

    /// Copies left by earlier runs that did not end cleanly, oldest first. Copies
    /// of a run that is still alive (its lock is held) are not leftovers. Files
    /// that do not parse are left alone, never deleted.
    pub fn leftovers(&self) -> Vec<(PathBuf, Entry)> {
        let Ok(rd) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut live: HashMap<String, bool> = HashMap::new();
        let mut found: Vec<(std::time::SystemTime, PathBuf, Entry)> = rd
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                    return false;
                };
                let Some((run, _id)) = name.strip_suffix(".json").and_then(|s| s.rsplit_once('-'))
                else {
                    return false;
                };
                let run = format!("{run}-");
                if run == self.prefix {
                    return false;
                }
                let lock = self.dir.join(format!("{run}lock"));
                !*live
                    .entry(run)
                    .or_insert_with(|| lock.exists() && take_lock(&lock).is_none())
            })
            .filter_map(|p| {
                let entry = serde_json::from_str(&std::fs::read_to_string(&p).ok()?).ok()?;
                let t = std::fs::metadata(&p).and_then(|m| m.modified()).ok()?;
                Some((t, p, entry))
            })
            .collect();
        found.sort_by_key(|(t, _, _)| *t);
        found.into_iter().map(|(_, p, e)| (p, e)).collect()
    }
}

impl Drop for Autosave {
    /// A clean exit releases the lock and removes its file; a crash leaves the
    /// file, unlocked, and the copies become leftovers.
    fn drop(&mut self) {
        if self.lock.take().is_some() {
            let _ = std::fs::remove_file(self.dir.join(format!("{}lock", self.prefix)));
        }
    }
}

/// "Restore all" (R-F22): puts each recovered buffer in a tab, writes this run's
/// copies, and only when they all exist deletes the old files (R-E5, review 04 S6).
/// Returns false when the old files were kept because a new copy failed.
pub fn restore_into(
    tabs: &mut crate::tabs::Tabs,
    auto: Option<&mut Autosave>,
    found: &[(PathBuf, Entry)],
    mode: crate::doc::Mode,
    now: f64,
) -> bool {
    for (file, e) in found {
        let saved_at = std::fs::metadata(file).and_then(|m| m.modified()).ok();
        tabs.restore(e.path.clone(), e.text.clone(), mode, saved_at);
        if let (Some(ends), Some(d)) = (e.endings, tabs.active_mut()) {
            d.set_endings(ends);
        }
    }
    let copied = auto.is_some_and(|a| a.flush(&tabs.docs, now));
    if copied {
        discard(found);
    }
    copied
}

/// Deletes recovery files the user has decided about.
pub fn discard(found: &[(PathBuf, Entry)]) {
    for (p, _) in found {
        let _ = std::fs::remove_file(p);
    }
}

/// `recovery/` in the state dir (review 04 N10).
pub fn dir() -> Option<PathBuf> {
    Some(crate::settings::state_dir()?.join("recovery"))
}

/// Where copies went before review 04 N10, when that differs from `dir`: a
/// crash just before an update still finds its work.
pub fn old_dir() -> Option<PathBuf> {
    let old = crate::settings::config_dir()?.join("recovery");
    (Some(&old) != dir().as_ref()).then_some(old)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Mode;
    use std::path::Path;

    fn files(dir: &Path) -> Vec<PathBuf> {
        let mut v: Vec<_> = std::fs::read_dir(dir)
            .map(|r| r.map(|e| e.unwrap().path()).collect())
            .unwrap_or_default();
        v.sort();
        v
    }

    fn dirty_untitled(text: &str) -> Document {
        let mut d = Document::new_untitled(Mode::Live);
        d.text.push_str(text);
        d
    }

    #[test]
    fn stale_temp_files_are_swept_at_start() {
        let tmp = tempfile::tempdir().unwrap();
        let rec = tmp.path().join("recovery");
        std::fs::create_dir_all(&rec).unwrap();
        let old = rec.join(".ez-md-1-0.tmp");
        let fresh = rec.join(".ez-md-1-1.tmp");
        std::fs::write(&old, "half a copy").unwrap();
        std::fs::write(&fresh, "being written by a live window").unwrap();
        let f = std::fs::File::options().write(true).open(&old).unwrap();
        f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3600))
            .unwrap();
        drop(f);
        let _auto = Autosave::new(rec.clone());
        assert!(!old.exists(), "an hour-old temp file is a crash leftover");
        assert!(fresh.exists(), "a fresh one may belong to a live window");
    }

    /// Two runs started in the same millisecond still get their own files.
    #[test]
    fn two_runs_never_share_a_prefix() {
        let tmp = tempfile::tempdir().unwrap();
        let rec = tmp.path().join("recovery");
        let mut seen = std::collections::HashSet::new();
        for _ in 0..200 {
            let a = Autosave::new(rec.clone());
            assert!(seen.insert(a.prefix.clone()), "shared {}", a.prefix);
        }
    }

    #[test]
    fn a_live_window_copies_are_not_leftovers() {
        let tmp = tempfile::tempdir().unwrap();
        let rec = tmp.path().join("recovery");
        let first = Autosave::new(rec.clone());
        let mut first = first;
        first.flush(&[dirty_untitled("live work")], 0.0);
        let second = Autosave::new(rec.clone());
        assert!(
            second.leftovers().is_empty(),
            "a running window's copies must not be offered"
        );
        // The first window dies: the OS frees its lock, the lock file stays.
        drop(first.lock.take());
        std::mem::forget(first);
        let found = second.leftovers();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1.text, "live work");
    }

    #[test]
    fn a_reused_pid_still_sees_the_crashed_runs_copies() {
        let tmp = tempfile::tempdir().unwrap();
        let rec = tmp.path().join("recovery");
        std::fs::create_dir_all(&rec).unwrap();
        let old = Entry {
            path: None,
            text: "same pid, earlier run".into(),
            endings: None,
        };
        let name = format!("{}-1-3.json", std::process::id());
        std::fs::write(rec.join(&name), serde_json::to_string(&old).unwrap()).unwrap();
        let mut auto = Autosave::new(rec.clone());
        assert_eq!(auto.leftovers().len(), 1);
        // And this run never writes over it.
        let mut d = dirty_untitled("new");
        while d.id < 3 {
            d = dirty_untitled("new");
        }
        auto.flush(&[d], 0.0);
        let back: Entry =
            serde_json::from_str(&std::fs::read_to_string(rec.join(&name)).unwrap()).unwrap();
        assert_eq!(back, old);
    }

    #[test]
    fn steady_typing_still_gets_a_copy_within_ten_seconds() {
        let tmp = tempfile::tempdir().unwrap();
        let rec = tmp.path().join("recovery");
        let mut docs = vec![dirty_untitled("a")];
        let mut auto = Autosave::new(rec.clone());
        let mut t = 0.0;
        while t <= MAX_AGE + 0.5 {
            docs[0].text.push('x');
            auto.tick(&docs, t);
            t += 1.0;
        }
        assert_eq!(json_files(&rec).len(), 1, "no copy after {t} s of typing");
    }

    fn json_files(dir: &Path) -> Vec<PathBuf> {
        files(dir)
            .into_iter()
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect()
    }

    /// Review 04 N7: a recovered copy keeps its file's line endings and byte
    /// order mark, so saving a file deleted after the crash writes them back.
    #[test]
    fn a_recovered_copy_keeps_crlf_and_bom() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("win.md");
        std::fs::write(&p, b"\xEF\xBB\xBFa\r\nb\r\n").unwrap();
        let mut d = Document::load(&p, Mode::Live).unwrap();
        d.text.push_str("c\n");
        let rec = tmp.path().join("recovery");
        let mut first = Autosave::new(rec.clone());
        first.flush(std::slice::from_ref(&d), 0.0);
        drop(first.lock.take());
        std::mem::forget(first);
        std::fs::remove_file(&p).unwrap();
        let found = Autosave::new(rec.clone()).leftovers();
        let mut tabs = crate::tabs::Tabs::default();
        restore_into(&mut tabs, None, &found, Mode::Live, 0.0);
        tabs.docs[0].save().unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"\xEF\xBB\xBFa\r\nb\r\nc\r\n");
    }

    #[test]
    fn restore_keeps_old_copies_when_new_ones_cannot_be_written() {
        let tmp = tempfile::tempdir().unwrap();
        let rec = tmp.path().join("recovery");
        std::fs::create_dir_all(&rec).unwrap();
        let old = rec.join("1-1-1.json");
        let e = Entry {
            path: None,
            text: "precious".into(),
            endings: None,
        };
        std::fs::write(&old, serde_json::to_string(&e).unwrap()).unwrap();
        // This run's copies go to a folder blocked by a plain file.
        let blocked = tmp.path().join("blocked");
        std::fs::write(&blocked, "file in the way").unwrap();
        let mut auto = Autosave::new(blocked.join("recovery"));
        let found = vec![(old.clone(), e.clone())];
        let mut tabs = crate::tabs::Tabs::default();
        assert!(!restore_into(
            &mut tabs,
            Some(&mut auto),
            &found,
            Mode::Live,
            0.0
        ));
        assert_eq!(tabs.docs.len(), 1, "the text is in a tab");
        assert!(old.exists(), "old copy kept while no new copy exists");

        // With a working folder the new copy is written, then the old one goes.
        let mut auto = Autosave::new(tmp.path().join("ok"));
        let mut tabs = crate::tabs::Tabs::default();
        assert!(restore_into(
            &mut tabs,
            Some(&mut auto),
            &found,
            Mode::Live,
            0.0
        ));
        assert!(!old.exists());
        assert_eq!(json_files(&tmp.path().join("ok")).len(), 1);
    }

    #[test]
    fn dirty_buffer_is_written_after_the_delay_and_removed_on_save() {
        let tmp = tempfile::tempdir().unwrap();
        let rec = tmp.path().join("recovery");
        let p = tmp.path().join("n.md");
        std::fs::write(&p, "a\n").unwrap();
        let mut docs = vec![Document::load(&p, Mode::Live).unwrap()];
        let mut auto = Autosave::new(rec.clone());

        assert_eq!(auto.tick(&docs, 0.0), None, "clean: nothing to do");
        docs[0].text.push_str("b\n");
        assert_eq!(auto.tick(&docs, 10.0), Some(DELAY));
        assert!(json_files(&rec).is_empty(), "not before the delay");
        assert!(auto.tick(&docs, 11.0).is_some());
        assert!(json_files(&rec).is_empty());
        assert_eq!(auto.tick(&docs, 12.1), None);
        let f = json_files(&rec);
        assert_eq!(f.len(), 1);
        let e: Entry = serde_json::from_str(&std::fs::read_to_string(&f[0]).unwrap()).unwrap();
        assert_eq!(e.text, "a\nb\n");
        assert_eq!(e.path.as_deref(), Some(p.as_path()));

        // A further edit restarts the clock and rewrites the same file.
        docs[0].text.push_str("c\n");
        auto.tick(&docs, 20.0);
        auto.tick(&docs, 22.5);
        let e: Entry = serde_json::from_str(&std::fs::read_to_string(&f[0]).unwrap()).unwrap();
        assert_eq!(e.text, "a\nb\nc\n");

        docs[0].save().unwrap();
        auto.tick(&docs, 23.0);
        assert!(json_files(&rec).is_empty(), "saved: recovery copy removed");
    }

    #[test]
    fn closed_or_reverted_buffers_lose_their_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let rec = tmp.path().join("recovery");
        let mut docs = vec![
            Document::new_untitled(Mode::Live),
            Document::new_untitled(Mode::Live),
        ];
        docs[0].text.push_str("one");
        docs[1].text.push_str("two");
        let mut auto = Autosave::new(rec.clone());
        auto.tick(&docs, 0.0);
        auto.tick(&docs, 3.0);
        assert_eq!(json_files(&rec).len(), 2);
        docs[0].revert();
        docs.pop();
        auto.tick(&docs, 4.0);
        assert!(json_files(&rec).is_empty());
    }

    /// Review 04 N8: a recovery copy that cannot be written is reported once,
    /// not dropped silently.
    #[test]
    fn a_failed_copy_is_reported_once() {
        let tmp = tempfile::tempdir().unwrap();
        let blocked = tmp.path().join("blocked");
        std::fs::write(&blocked, "file in the way").unwrap();
        let mut auto = Autosave::new(blocked.join("recovery"));
        let docs = vec![dirty_untitled("work")];
        auto.tick(&docs, 0.0);
        auto.tick(&docs, DELAY + 0.1);
        assert!(auto.take_failure(), "the failure was not reported");
        assert!(!auto.take_failure(), "reported twice");
        let docs = vec![dirty_untitled("more work")];
        auto.tick(&docs, 10.0);
        auto.tick(&docs, 10.0 + DELAY + 0.1);
        assert!(!auto.take_failure(), "told again while still failing");
    }

    /// Review 04 S14: the recovery folder is the current user's alone.
    #[cfg(unix)]
    #[test]
    fn the_recovery_folder_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let rec = tmp.path().join("recovery");
        let _auto = Autosave::new(rec.clone());
        let mode = std::fs::metadata(&rec).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
    }

    #[test]
    fn flush_writes_at_once() {
        let tmp = tempfile::tempdir().unwrap();
        let rec = tmp.path().join("recovery");
        let mut docs = vec![Document::new_untitled(Mode::Live)];
        docs[0].text.push_str("now");
        let mut auto = Autosave::new(rec.clone());
        auto.flush(&docs, 0.0);
        assert_eq!(json_files(&rec).len(), 1);
        assert_eq!(auto.tick(&docs, 0.1), None, "nothing left pending");
    }

    #[test]
    fn leftovers_are_other_runs_files_and_survive_until_discarded() {
        let tmp = tempfile::tempdir().unwrap();
        let rec = tmp.path().join("recovery");
        std::fs::create_dir_all(&rec).unwrap();
        let old = Entry {
            path: None,
            text: "lost work".into(),
            endings: None,
        };
        std::fs::write(rec.join("1-7.json"), serde_json::to_string(&old).unwrap()).unwrap();
        std::fs::write(rec.join("1-8.json"), "not json").unwrap();

        // This run's own copies are not leftovers.
        let mut docs = vec![Document::new_untitled(Mode::Live)];
        docs[0].text.push_str("current");
        let mut auto = Autosave::new(rec.clone());
        auto.flush(&docs, 0.0);

        let found = auto.leftovers();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1, old);
        assert_eq!(json_files(&rec).len(), 3, "listing deletes nothing");

        discard(&found);
        assert_eq!(json_files(&rec).len(), 2, "only the decided file goes");
        assert!(
            rec.join("1-8.json").exists(),
            "garbage is kept, not destroyed"
        );
    }

    #[test]
    fn missing_dir_lists_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let auto = Autosave::new(tmp.path().join("none"));
        assert!(auto.leftovers().is_empty());
    }
}
