//! Tab bookkeeping: which documents are open and which one is showing.

use crate::doc::{Document, Mode};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct Tabs {
    pub docs: Vec<Document>,
    pub active: usize,
    /// Tabs answered "Don't save" during a quit still in progress.
    declined: Vec<u64>,
}

/// Paths compare by their canonical form so `a/../b.md` and `b.md` are one tab.
fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The path to store and show for a file: a Windows verbatim drive path
/// (`\\?\C:\x`) loses its prefix so dialogs and labels get `C:\x` (review 02 S5),
/// and a verbatim UNC path becomes `\\host\share\x` (review 04 N17). Other
/// verbatim forms are kept as they are.
pub fn display_path(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        Some(rest) if rest.starts_with(r"UNC\") => PathBuf::from(format!(r"\\{}", &rest[4..])),
        _ => p.to_path_buf(),
    }
}

/// The session files opened after the first frame, by where they sat
/// around the active one.
#[derive(Debug, Default)]
pub struct Later {
    pub before: Vec<crate::settings::SessionTab>,
    pub after: Vec<crate::settings::SessionTab>,
}

impl Later {
    pub fn all(&self) -> impl Iterator<Item = &crate::settings::SessionTab> {
        self.before.iter().chain(&self.after)
    }
}

/// Splits a saved session into the active file (or the first, when none is
/// marked), read before the first frame, and the rest (review 02 S8).
pub fn split_session(
    saved: &[crate::settings::SessionTab],
) -> (Vec<crate::settings::SessionTab>, Later) {
    let Some(i) = saved
        .iter()
        .position(|t| t.active)
        .or((!saved.is_empty()).then_some(0))
    else {
        return (Vec::new(), Later::default());
    };
    let later = Later {
        before: saved[..i].to_vec(),
        after: saved[i + 1..].to_vec(),
    };
    (vec![saved[i].clone()], later)
}

/// What `Tabs::reopen` could not open.
#[derive(Default)]
pub struct Reopened {
    /// Files on a drive or folder that is not there now: kept in the session.
    pub kept: Vec<crate::settings::SessionTab>,
    /// The names of every file not reopened.
    pub failed: Vec<String>,
}

fn file_label(p: &Path) -> String {
    p.file_name().map_or_else(
        || p.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// What to do once an "Overwrite?" question is answered with Overwrite and saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    Nothing,
    Close,
    Quit,
}

/// A question about unsaved changes waiting for an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending {
    /// Closing the tab with this document id.
    Close(u64),
    /// Quitting: asks about each dirty tab in turn.
    Quit,
    /// Saving tab `id` would overwrite a change made on disk (R-F4).
    Overwrite(u64, After),
}

/// The buttons: Save (or Overwrite), Don't save, Cancel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Save,
    DontSave,
    Cancel,
}

impl Pending {
    /// The overwrite question to ask instead when saving tab `id` for this one
    /// finds the file changed on disk; it carries on with this one afterwards.
    pub fn overwrite(self, id: u64) -> Pending {
        let after = match self {
            Pending::Close(_) => After::Close,
            Pending::Quit => After::Quit,
            Pending::Overwrite(_, a) => a,
        };
        Pending::Overwrite(id, after)
    }
}
impl Tabs {
    pub fn active(&self) -> Option<&Document> {
        self.docs.get(self.active)
    }

    pub fn active_mut(&mut self) -> Option<&mut Document> {
        self.docs.get_mut(self.active)
    }

    /// The index of the tab showing `path`, if any.
    pub fn find(&self, path: &Path) -> Option<usize> {
        let want = canonical(path);
        self.docs
            .iter()
            .position(|d| d.path.as_deref().is_some_and(|p| canonical(p) == want))
    }

    /// Opens `path` in a new tab and switches to it, or switches to the tab that
    /// already shows it. Returns the tab's index.
    pub fn open_path(&mut self, path: &Path, mode: Mode) -> io::Result<usize> {
        if let Some(i) = self.find(path) {
            self.active = i;
            return Ok(i);
        }
        let doc = Document::load(&display_path(&canonical(path)), mode)?;
        Ok(self.push(doc))
    }

    /// Adds a document as a new tab and switches to it.
    pub fn push(&mut self, doc: Document) -> usize {
        self.docs.push(doc);
        self.active = self.docs.len() - 1;
        self.active
    }

    /// Brings back a recovered buffer (R-F22) as a dirty tab: into the tab already
    /// showing its file, else a new tab. A file that no longer exists comes back
    /// marked missing; an unreadable one comes back untitled-like with its path.
    pub fn restore(
        &mut self,
        path: Option<PathBuf>,
        text: String,
        mode: Mode,
        saved_at: Option<std::time::SystemTime>,
    ) {
        // The file was written after the copy was made: the edits sit on an older
        // version, so the strip shows and the first save asks (review 04 S4).
        let newer_on_disk = |p: &Path| {
            let modified = std::fs::metadata(p).and_then(|m| m.modified()).ok();
            matches!((modified, saved_at), (Some(m), Some(s)) if m > s)
        };
        if let Some(i) = path.as_deref().and_then(|p| self.find(p)) {
            let d = &self.docs[i];
            if d.is_dirty() && d.text != text {
                // A second copy for one file (two windows died): keep both texts
                // (review 04 S5).
                self.push(Document::recovered(None, text, mode));
                return;
            }
            let stale = path.as_deref().is_some_and(newer_on_disk);
            let d = &mut self.docs[i];
            d.text = text;
            if stale {
                d.mark_stale();
            }
            self.active = i;
            return;
        }
        let stale = path.as_deref().is_some_and(newer_on_disk);
        let mut doc = match path {
            Some(p) => match Document::load(&p, mode) {
                Ok(mut d) => {
                    d.text = text;
                    d
                }
                Err(_) => Document::recovered(Some(p), text, mode),
            },
            None => Document::recovered(None, text, mode),
        };
        if stale {
            doc.mark_stale();
        }
        self.push(doc);
    }

    /// The tab a question is about, or `None` when there is nothing to ask (the tab
    /// is gone, or no tab is dirty while quitting: the quit may go ahead).
    pub fn asking(&self, p: Pending) -> Option<usize> {
        match p {
            Pending::Close(id) | Pending::Overwrite(id, _) => {
                self.docs.iter().position(|d| d.id == id)
            }
            Pending::Quit => self
                .docs
                .iter()
                .position(|d| d.is_dirty() && !self.declined.contains(&d.id)),
        }
    }

    /// Applies the user's answer. For `Save` the caller has already tried to save
    /// the tab and passes whether that worked. Returns the question still open.
    pub fn answer(&mut self, p: Pending, a: Answer, saved: bool) -> Option<Pending> {
        let i = self.asking(p)?;
        match (p, a) {
            (_, Answer::Cancel) => {
                self.declined.clear();
                None
            }
            (Pending::Close(_), Answer::Save) if !saved => Some(p),
            (Pending::Close(_), _) => {
                self.remove(i);
                None
            }
            (Pending::Quit, Answer::DontSave) => {
                // Dropped only if the quit goes ahead (review 04 S9).
                self.declined.push(self.docs[i].id);
                Some(p)
            }
            (Pending::Quit, _) => Some(p),
            (Pending::Overwrite(..), Answer::DontSave) => None,
            (Pending::Overwrite(_, after), Answer::Save) => match (saved, after) {
                (false, _) | (true, After::Nothing) => None,
                (true, After::Close) => {
                    self.remove(i);
                    None
                }
                (true, After::Quit) => Some(Pending::Quit),
            },
        }
    }

    /// After tab `keep` was saved as a file another tab shows, closes that other
    /// tab when clean (two tabs on one file lose each other's saves). A dirty twin
    /// stays and meets the R-F4 conflict notice instead.
    pub fn drop_twins(&mut self, keep: usize) {
        let Some(path) = self.docs.get(keep).and_then(|d| d.path.clone()) else {
            return;
        };
        let id = self.docs[keep].id;
        let want = canonical(&path);
        let twins: Vec<usize> = (0..self.docs.len())
            .rev()
            .filter(|&j| {
                j != keep
                    && !self.docs[j].is_dirty()
                    && self.docs[j]
                        .path
                        .as_deref()
                        .is_some_and(|p| canonical(p) == want)
            })
            .collect();
        for j in twins {
            self.remove(j);
        }
        if let Some(i) = self.docs.iter().position(|d| d.id == id) {
            self.active = i;
        }
    }

    /// Drops the text of the tabs answered "Don't save" once the quit goes ahead.
    pub fn finish_quit(&mut self) {
        for id in std::mem::take(&mut self.declined) {
            if let Some(d) = self.docs.iter_mut().find(|d| d.id == id) {
                // R9: revert rather than close, so the file stays in the session.
                d.revert();
            }
        }
    }

    pub fn new_untitled(&mut self, mode: Mode) -> usize {
        self.push(Document::new_untitled(mode))
    }

    /// Closes tab `index` unless it has unsaved changes. Returns true when it was
    /// kept because the user must be asked first (then call `remove`).
    pub fn close(&mut self, index: usize) -> bool {
        match self.docs.get(index) {
            Some(d) if d.is_dirty() => true,
            Some(_) => {
                self.remove(index);
                false
            }
            None => false,
        }
    }

    /// Closes tab `index` without asking. The tab to its left becomes active when
    /// the active tab closes.
    pub fn remove(&mut self, index: usize) -> Option<Document> {
        if index >= self.docs.len() {
            return None;
        }
        let doc = self.docs.remove(index);
        if self.active > index || self.active >= self.docs.len() {
            self.active = self.active.saturating_sub(1);
        }
        Some(doc)
    }

    pub fn next(&mut self) {
        if !self.docs.is_empty() {
            self.active = (self.active + 1) % self.docs.len();
        }
    }

    pub fn prev(&mut self) {
        if !self.docs.is_empty() {
            self.active = (self.active + self.docs.len() - 1) % self.docs.len();
        }
    }

    /// Paths of the saved documents, in tab order, for session restore.
    pub fn session(&self) -> Vec<crate::settings::SessionTab> {
        (self.docs.iter().enumerate())
            .filter_map(|(i, d)| {
                Some(crate::settings::SessionTab {
                    path: d.path.clone()?,
                    mode: Some(d.mode),
                    active: i == self.active,
                })
            })
            .collect()
    }

    /// Opens the files `split_session` left for after the first frame, the
    /// ones saved before the `anchor` tab just before it and the rest just
    /// after it, keeping the active tab (review 02 S8).
    pub fn reopen_around(&mut self, anchor: Option<u64>, later: &Later, default: Mode) -> Reopened {
        let keep = self.docs.get(self.active).map(|d| d.id);
        let at = |t: &Tabs| anchor.and_then(|id| t.docs.iter().position(|d| d.id == id));
        let mut r = Reopened::default();
        for (list, after) in [(&later.before, false), (&later.after, true)] {
            let n = self.docs.len();
            let got = self.reopen(list, default);
            r.kept.extend(got.kept);
            r.failed.extend(got.failed);
            let new: Vec<_> = self.docs.drain(n..).collect();
            let i = match (at(self), after) {
                (Some(i), false) => i,
                (Some(i), true) => i + 1,
                (None, _) => 0,
            };
            self.docs.splice(i..i, new);
        }
        if let Some(i) = keep.and_then(|id| self.docs.iter().position(|d| d.id == id)) {
            self.active = i;
        }
        r
    }

    /// Opens a saved session: each file in its mode, the active one active.
    /// A file whose folder is missing (a drive not there) is kept for next
    /// time; every file not opened is named in `failed`.
    pub fn reopen(&mut self, saved: &[crate::settings::SessionTab], default: Mode) -> Reopened {
        let mut r = Reopened::default();
        let mut active = None;
        for t in saved {
            if t.path.is_file() && self.open_path(&t.path, t.mode.unwrap_or(default)).is_ok() {
                if t.active {
                    active = Some(self.active);
                }
                continue;
            }
            r.failed.push(file_label(&t.path));
            if t.path.parent().is_some_and(|d| !d.exists()) {
                r.kept.push(t.clone());
            }
        }
        if let Some(a) = active {
            self.active = a;
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, name).unwrap();
        p
    }

    #[test]
    fn open_same_path_switches() {
        let dir = tempfile::tempdir().unwrap();
        let a = file(dir.path(), "a.md");
        let b = file(dir.path(), "b.md");
        let mut t = Tabs::default();
        assert_eq!(t.open_path(&a, Mode::Live).unwrap(), 0);
        assert_eq!(t.open_path(&b, Mode::Live).unwrap(), 1);
        assert_eq!(t.active, 1);
        let again = dir.path().join("sub").join("..").join("a.md");
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        assert_eq!(t.open_path(&again, Mode::Live).unwrap(), 0);
        assert_eq!(t.docs.len(), 2);
        assert_eq!(t.active, 0);
    }

    #[test]
    fn open_missing_file_errors_and_adds_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut t = Tabs::default();
        assert!(
            t.open_path(&dir.path().join("nope.md"), Mode::Live)
                .is_err()
        );
        assert!(t.docs.is_empty());
    }

    #[test]
    fn close_dirty_asks() {
        let mut t = Tabs::default();
        t.new_untitled(Mode::Live);
        t.active_mut().unwrap().text.push('x');
        assert!(t.close(0), "dirty tab must ask");
        assert_eq!(t.docs.len(), 1);
        assert!(t.remove(0).is_some());
        assert!(t.docs.is_empty());
        assert!(t.active().is_none());
    }

    #[test]
    fn close_clean_closes_and_keeps_active_valid() {
        let mut t = Tabs::default();
        for _ in 0..3 {
            t.new_untitled(Mode::Live);
        }
        let ids: Vec<u64> = t.docs.iter().map(|d| d.id).collect();
        t.active = 2;
        assert!(!t.close(2));
        assert_eq!(t.active, 1);
        // Closing a tab left of the active one keeps the same document active.
        assert!(!t.close(0));
        assert_eq!(t.active().unwrap().id, ids[1]);
        assert!(!t.close(5), "out of range is a no-op");
    }

    #[test]
    fn next_and_prev_wrap() {
        let mut t = Tabs::default();
        t.next();
        t.prev();
        for _ in 0..3 {
            t.new_untitled(Mode::Read);
        }
        assert_eq!(t.active, 2);
        t.next();
        assert_eq!(t.active, 0);
        t.prev();
        assert_eq!(t.active, 2);
        assert_eq!(t.active().unwrap().mode, Mode::Read);
    }

    #[test]
    fn restore_puts_recovered_text_in_a_dirty_tab() {
        let dir = tempfile::tempdir().unwrap();
        let a = file(dir.path(), "a.md");
        let mut t = Tabs::default();
        // Already open from the session: the recovered text goes into that tab.
        t.open_path(&a, Mode::Live).unwrap();
        t.restore(Some(a.clone()), "a.md edited".into(), Mode::Live, None);
        assert_eq!(t.docs.len(), 1);
        assert_eq!(t.docs[0].text, "a.md edited");
        assert!(t.docs[0].is_dirty());
        // A deleted file comes back marked missing, its text intact.
        let gone = dir.path().join("gone.md");
        t.restore(Some(gone.clone()), "only copy".into(), Mode::Live, None);
        let d = t.active().unwrap();
        assert_eq!(d.path.as_deref(), Some(gone.as_path()));
        assert!(d.missing && d.is_dirty());
        assert_eq!(d.text, "only copy");
        // Untitled comes back untitled and dirty.
        t.restore(None, "draft".into(), Mode::Live, None);
        assert!(t.active().unwrap().path.is_none() && t.active().unwrap().is_dirty());
        assert_eq!(t.docs.len(), 3);
    }

    #[test]
    fn restore_over_a_newer_file_asks_before_saving() {
        let dir = tempfile::tempdir().unwrap();
        let a = file(dir.path(), "a.md");
        let mut t = Tabs::default();
        // The copy was made long before the file was last written.
        let copy_time = std::time::SystemTime::UNIX_EPOCH;
        t.restore(
            Some(a.clone()),
            "old edits".into(),
            Mode::Live,
            Some(copy_time),
        );
        let d = t.active().unwrap();
        assert!(d.conflict, "the strip shows");
        assert!(d.changed_on_disk(), "the first save asks Overwrite");
        // A copy newer than the file restores quietly.
        let mut t = Tabs::default();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        t.restore(Some(a.clone()), "new edits".into(), Mode::Live, Some(later));
        assert!(!t.active().unwrap().conflict);
        assert!(!t.active().unwrap().changed_on_disk());
    }

    #[test]
    fn two_copies_for_one_file_both_survive() {
        let dir = tempfile::tempdir().unwrap();
        let a = file(dir.path(), "a.md");
        let mut t = Tabs::default();
        t.restore(Some(a.clone()), "from window one".into(), Mode::Live, None);
        t.restore(Some(a.clone()), "from window two".into(), Mode::Live, None);
        let texts: Vec<&str> = t.docs.iter().map(|d| d.text.as_str()).collect();
        assert!(texts.contains(&"from window one"), "{texts:?}");
        assert!(texts.contains(&"from window two"), "{texts:?}");
    }

    #[test]
    fn stored_paths_carry_no_verbatim_prefix() {
        let dir = tempfile::tempdir().unwrap();
        let a = file(dir.path(), "a.md");
        let mut t = Tabs::default();
        t.open_path(&a, Mode::Live).unwrap();
        let p = t.docs[0].path.clone().unwrap();
        assert!(!p.to_string_lossy().starts_with(r"\\?\"), "{}", p.display());
        assert!(p.is_absolute());
        assert_eq!(
            display_path(Path::new(r"\\?\C:\x\a.md")),
            Path::new(r"C:\x\a.md")
        );
        // Review 04 N17: a verbatim UNC path shows as the share path.
        let unc = Path::new(r"\\?\UNC\host\share\a.md");
        assert_eq!(display_path(unc), Path::new(r"\\host\share\a.md"));
        let dev = Path::new(r"\\?\GLOBALROOT\x");
        assert_eq!(display_path(dev), dev, "other verbatim forms stay");
    }

    #[test]
    fn save_as_onto_an_open_file_closes_its_clean_twin() {
        let dir = tempfile::tempdir().unwrap();
        let a = file(dir.path(), "a.md");
        let b = file(dir.path(), "b.md");
        let mut t = Tabs::default();
        t.open_path(&a, Mode::Live).unwrap();
        t.open_path(&b, Mode::Live).unwrap();
        let id_b = t.docs[1].id;
        // Tab b is saved as a.md.
        t.docs[1].text.push('!');
        t.docs[1].save_as(&a).unwrap();
        t.drop_twins(1);
        assert_eq!(t.docs.len(), 1);
        assert_eq!(t.active().unwrap().id, id_b);
        // A dirty twin is kept: its edits are not thrown away.
        t.open_path(&b, Mode::Live).unwrap();
        t.docs[1].text.push('?');
        t.docs[0].text.push('#');
        t.docs[0].save_as(&b).unwrap();
        t.drop_twins(0);
        assert_eq!(t.docs.len(), 2);
    }

    fn two_dirty() -> Tabs {
        let mut t = Tabs::default();
        for _ in 0..2 {
            t.new_untitled(Mode::Live);
            t.active_mut().unwrap().text.push('x');
        }
        t
    }

    #[test]
    fn close_answers() {
        let mut t = two_dirty();
        let id = t.docs[0].id;
        let p = Pending::Close(id);
        assert_eq!(t.asking(p), Some(0));
        // Cancel keeps the tab.
        assert_eq!(t.answer(p, Answer::Cancel, false), None);
        assert_eq!(t.docs.len(), 2);
        // A save that failed or was cancelled keeps asking and keeps the tab.
        assert_eq!(t.answer(p, Answer::Save, false), Some(p));
        assert_eq!(t.docs.len(), 2);
        // Don't save closes it.
        assert_eq!(t.answer(p, Answer::DontSave, false), None);
        assert_eq!(t.docs.len(), 1);
        // The tab is gone (closed elsewhere while asked): nothing to ask.
        assert_eq!(t.asking(p), None);
        let p2 = Pending::Close(t.docs[0].id);
        assert_eq!(t.answer(p2, Answer::Save, true), None);
        assert!(t.docs.is_empty());
    }

    #[test]
    fn quit_answers() {
        let mut t = two_dirty();
        let p = Pending::Quit;
        assert_eq!(t.asking(p), Some(0));
        assert_eq!(
            t.answer(p, Answer::Save, false),
            Some(p),
            "failed save: ask again"
        );
        assert_eq!(t.asking(p), Some(0));
        // Don't save moves on; the text is dropped only once the quit goes ahead
        // (review 04 S9), and the tab stays for the session (R9).
        assert_eq!(t.answer(p, Answer::DontSave, false), Some(p));
        assert_eq!(t.docs.len(), 2);
        assert_eq!(t.asking(p), Some(1));
        assert_eq!(t.answer(p, Answer::DontSave, false), Some(p));
        assert_eq!(
            t.asking(p),
            None,
            "nothing left to ask: the quit may go ahead"
        );
        t.finish_quit();
        assert_eq!(t.docs.len(), 2);
        assert!(!t.docs[0].is_dirty() && !t.docs[1].is_dirty());
    }

    #[test]
    fn dont_save_then_cancel_keeps_the_text() {
        let mut t = two_dirty();
        let p = Pending::Quit;
        assert_eq!(t.answer(p, Answer::DontSave, false), Some(p));
        assert_eq!(t.answer(p, Answer::Cancel, false), None);
        assert!(
            t.docs[0].is_dirty(),
            "the quit was cancelled: keep the edits"
        );
        assert!(t.docs[1].is_dirty());
        // A later quit asks about the first tab again.
        assert_eq!(t.asking(p), Some(0));
    }

    #[test]
    fn overwrite_answers_continue_what_was_asked() {
        let mut t = two_dirty();
        let id = t.docs[0].id;
        assert_eq!(
            Pending::Close(id).overwrite(id),
            Pending::Overwrite(id, After::Close)
        );
        assert_eq!(
            Pending::Quit.overwrite(id),
            Pending::Overwrite(id, After::Quit)
        );
        let plain = Pending::Overwrite(id, After::Nothing);
        assert_eq!(t.asking(plain), Some(0));
        assert_eq!(t.answer(plain, Answer::Save, true), None);
        let q = Pending::Overwrite(id, After::Quit);
        assert_eq!(t.answer(q, Answer::Save, true), Some(Pending::Quit));
        assert_eq!(t.answer(q, Answer::Cancel, false), None);
        let c = Pending::Overwrite(id, After::Close);
        assert_eq!(
            t.answer(c, Answer::Save, false),
            None,
            "failed: stop, keep tab"
        );
        assert_eq!(t.docs.len(), 2);
        assert_eq!(t.answer(c, Answer::Save, true), None);
        assert_eq!(t.docs.len(), 1);
    }

    #[test]
    fn session_lists_saved_paths_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let a = file(dir.path(), "a.md");
        let mut t = Tabs::default();
        t.new_untitled(Mode::Live);
        t.open_path(&a, Mode::Live).unwrap();
        let s = t.session();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].path, display_path(&canonical(&a)));
    }

    /// Review 02 N4 and 04 N14: the session keeps each tab's mode and the
    /// active tab; a file on a drive that is not there is kept for next time,
    /// a deleted one is dropped, and both are named.
    #[test]
    fn a_session_reopens_modes_and_keeps_offline_files() {
        use crate::settings::SessionTab;
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (file(dir.path(), "a.md"), file(dir.path(), "b.md"));
        let offline = dir.path().join("no-such-drive").join("c.md");
        let gone = dir.path().join("gone.md");
        let tab = |p: &Path, mode, active| SessionTab {
            path: p.to_path_buf(),
            mode: Some(mode),
            active,
        };
        let saved = vec![
            tab(&a, Mode::Source, false),
            tab(&offline, Mode::Live, false),
            tab(&b, Mode::Read, true),
            tab(&gone, Mode::Live, false),
        ];
        let mut t = Tabs::default();
        let r = t.reopen(&saved, Mode::Live);
        assert_eq!(t.docs.len(), 2);
        assert_eq!((t.docs[0].mode, t.docs[1].mode), (Mode::Source, Mode::Read));
        assert_eq!(t.active, 1, "the active tab comes back");
        assert_eq!(r.kept.len(), 1, "the offline file is kept");
        assert_eq!(r.kept[0].path, offline);
        assert_eq!(r.failed, ["c.md", "gone.md"]);
        let s = t.session();
        assert_eq!(s[1].mode, Some(Mode::Read));
        assert!(s[1].active && !s[0].active);
    }
    /// Review 02 S8: only the active file is read before the first frame;
    /// the rest open after it, in their saved places around it and around
    /// a file named on the command line.
    #[test]
    fn the_active_file_opens_first_and_the_rest_around_it() {
        use crate::settings::SessionTab;
        let dir = tempfile::tempdir().unwrap();
        let names = ["a.md", "b.md", "c.md", "x.md"];
        let [a, b, c, x] = names.map(|n| file(dir.path(), n));
        let tab = |p: &Path, active| SessionTab {
            path: p.to_path_buf(),
            mode: None,
            active,
        };
        let saved = vec![tab(&a, false), tab(&b, true), tab(&c, false)];
        let (first, rest) = split_session(&saved);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].path, b);
        let mut t = Tabs::default();
        t.reopen(&first, Mode::Live);
        let anchor = t.docs.first().map(|d| d.id);
        t.open_path(&x, Mode::Live).unwrap();
        t.reopen_around(anchor, &rest, Mode::Live);
        assert_eq!(rest.all().count(), 2);
        let order: Vec<_> = t
            .docs
            .iter()
            .map(|d| file_label(d.path.as_ref().unwrap()))
            .collect();
        assert_eq!(order, names);
        assert_eq!(t.active, 3, "the command-line file stays active");
    }
}
