//! One open document: its text, where it lives on disk, and safe saving.

use serde::{Deserialize, Serialize};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// How a tab shows its document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Source,
    #[default]
    Live,
    Read,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Source, Mode::Live, Mode::Read];

    pub fn next(self) -> Mode {
        match self {
            Mode::Source => Mode::Live,
            Mode::Live => Mode::Read,
            Mode::Read => Mode::Source,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::Source => "Source",
            Mode::Live => "Live",
            Mode::Read => "Read",
        }
    }
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub struct Document {
    /// Stable for the life of the tab; use it to salt egui ids.
    pub id: u64,
    pub path: Option<PathBuf>,
    /// The text being edited, always with `\n` line endings.
    pub text: String,
    /// The text as last loaded or saved, to tell whether there are unsaved changes.
    saved: String,
    /// The file on disk mostly used `\r\n`; saving writes them back.
    crlf: bool,
    /// The file on disk started with a UTF-8 byte order mark; saving keeps it.
    bom: bool,
    /// The file was not valid UTF-8 and was opened lossily: saving over it is refused.
    pub read_only: bool,
    /// A one-line message shown above the document (why it is read-only, for example).
    pub notice: Option<String>,
    pub mode: Mode,
    /// Vertical scroll offset in points, kept across mode switches.
    pub scroll: f32,
    /// Size and modified time of the file as last loaded or saved (R-F4).
    stamp: Option<Stamp>,
    /// The file changed on disk while this tab had unsaved edits; the user picks.
    pub conflict: bool,
    /// The file was deleted on disk; the tab still holds its text.
    pub missing: bool,
    /// The edits a Reload replaced, for its Undo (review 04 S11 (b)).
    replaced: Option<String>,
    /// Read mode's parsed blocks, measured heights and images.
    pub read: crate::views::read::Cache,
}

/// Size and modified time: cheap to read, and enough to notice an outside write.
type Stamp = (u64, Option<std::time::SystemTime>);

fn stamp(path: &Path) -> Option<Stamp> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()))
}

/// What a disk check found (R-F4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiskChange {
    Unchanged,
    /// A clean tab took the new text from disk.
    Reloaded,
    /// The file changed under unsaved edits.
    Conflict,
    /// The file is gone.
    Missing,
}

/// How a save goes (brief requirement 11, R-F4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveRoute {
    /// Write to the document's own file.
    Write,
    /// Ask for a path: Save as, untitled, or read-only.
    Dialog,
    /// The file changed on disk under unsaved edits: ask "Overwrite?" first.
    AskOverwrite,
}

/// The decoded contents of a file plus what saving needs to write it back alike.
struct Loaded {
    text: String,
    crlf: bool,
    bom: bool,
    lossy: bool,
}

fn read_text(path: &Path) -> io::Result<Loaded> {
    use std::io::Read;
    let not_text = || io::Error::new(io::ErrorKind::InvalidData, "not a text file");
    // Windows device and pipe names can report as small regular files and block
    // the read (review 04 N11).
    if path.to_string_lossy().starts_with(r"\\.\") {
        return Err(not_text());
    }
    // Look before reading: folders, devices and pipes are refused, and so is
    // anything too large to edit (review 02 B4).
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() {
        return Err(not_text());
    }
    if meta.len() > max_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("too large to open (over {} MB)", max_file() / 1024 / 1024),
        ));
    }
    let mut f = std::fs::File::open(path)?;
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    (&mut f).take(8192).read_to_end(&mut bytes)?;
    if looks_binary(&bytes) {
        return Err(not_text());
    }
    // Capped again in case the file grew since the metadata was read.
    f.take(max_file()).read_to_end(&mut bytes)?;
    let bom = bytes.starts_with(b"\xEF\xBB\xBF");
    if bom {
        bytes.drain(..3);
    }
    let (text, lossy) = match String::from_utf8(bytes) {
        Ok(s) => (s, false),
        Err(e) => (String::from_utf8_lossy(e.as_bytes()).into_owned(), true),
    };
    let crlf_count = text.matches("\r\n").count();
    let crlf = crlf_count > 0 && crlf_count * 2 >= text.matches('\n').count();
    let text = if crlf_count > 0 {
        text.replace("\r\n", "\n")
    } else {
        text
    };
    Ok(Loaded {
        text,
        crlf,
        bom,
        lossy,
    })
}

impl Document {
    pub fn new_untitled(mode: Mode) -> Document {
        Document::with_text(None, String::new(), mode)
    }

    /// A Read-only copy with its own id and Read cache, for one column of a
    /// theme comparison (R-T1): ids and measured heights never clash.
    pub fn preview(&self) -> Document {
        Document::with_text(self.path.clone(), self.text.clone(), Mode::Read)
    }

    fn with_text(path: Option<PathBuf>, text: String, mode: Mode) -> Document {
        Document {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            path,
            saved: text.clone(),
            text,
            crlf: false,
            bom: false,
            read_only: false,
            notice: None,
            mode,
            scroll: 0.0,
            stamp: None,
            conflict: false,
            missing: false,
            replaced: None,
            read: Default::default(),
        }
    }

    /// Reads a file. Text that is not valid UTF-8 opens lossily and read-only.
    /// Folders and binary files (a NUL byte in the first 8 KB) are refused.
    pub fn load(path: &Path, mode: Mode) -> io::Result<Document> {
        let mut doc = Document::with_text(Some(path.to_path_buf()), String::new(), mode);
        // Stamp first: a write landing during the read then shows as a change
        // instead of being adopted as ours (review 04 S7).
        let s = stamp(path);
        doc.take(read_text(path)?, s);
        Ok(doc)
    }

    /// A recovered buffer whose file could not be read: it holds the only copy, so
    /// it is dirty, and marked missing when its file is gone.
    pub fn recovered(path: Option<PathBuf>, text: String, mode: Mode) -> Document {
        let mut doc = Document::with_text(path, String::new(), mode);
        doc.missing = doc.path.as_deref().is_some_and(|p| !p.exists());
        doc.text = text;
        doc
    }

    /// The file's `\r\n` endings and byte order mark, as saving writes them.
    pub fn endings(&self) -> (bool, bool) {
        (self.crlf, self.bom)
    }

    /// Sets what `endings` returns (a recovered copy's, review 04 N7).
    pub fn set_endings(&mut self, (crlf, bom): (bool, bool)) {
        (self.crlf, self.bom) = (crlf, bom);
    }

    /// Replaces the text with what was read from disk, keeping the tab (id, mode, scroll).
    fn take(&mut self, l: Loaded, stamp: Option<Stamp>) {
        self.saved = l.text.clone();
        self.text = l.text;
        self.crlf = l.crlf;
        self.bom = l.bom;
        self.read_only = l.lossy;
        self.notice = l.lossy.then(|| {
            "This file is not valid UTF-8, so it opened read-only. Save as to keep a copy."
                .to_owned()
        });
        self.stamp = stamp;
        self.conflict = false;
        self.missing = false;
        self.replaced = None;
    }

    /// Unsaved edits, or a file deleted on disk whose text only this tab still holds.
    pub fn is_dirty(&self) -> bool {
        self.missing || self.text != self.saved
    }

    /// The file name, or "Untitled".
    pub fn title(&self) -> String {
        self.path
            .as_deref()
            .and_then(Path::file_name)
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".to_owned())
    }

    /// Drops unsaved changes, including the claim on a file deleted on disk.
    pub fn revert(&mut self) {
        self.text = self.saved.clone();
        self.missing = false;
    }

    /// Compares the file on disk with what was last loaded or saved (R-F4). A clean
    /// tab reloads; a dirty one is marked `conflict`; a deleted file marks `missing`.
    pub fn check_disk(&mut self) -> DiskChange {
        let Some(path) = self.path.clone() else {
            return DiskChange::Unchanged;
        };
        let now = stamp(&path);
        if now.is_none() {
            self.missing = true;
            return DiskChange::Missing;
        }
        // The file is back: its text decides from here, like any outside change.
        self.missing = false;
        if now == self.stamp {
            return DiskChange::Unchanged;
        }
        if self.is_dirty() {
            // Only the time moved (a checkout, a sync, an identical save): the
            // edits still sit on what is on disk, so no question (review 04 S11).
            if let Ok(l) = read_text(&path)
                && l.text == self.saved
                && l.crlf == self.crlf
                && l.bom == self.bom
            {
                self.stamp = now;
                return DiskChange::Unchanged;
            }
            self.conflict = true;
            return DiskChange::Conflict;
        }
        match read_text(&path) {
            Ok(l) => {
                self.take(l, now);
                DiskChange::Reloaded
            }
            // Mid-write or unreadable: try again on the next check.
            Err(_) => DiskChange::Unchanged,
        }
    }

    /// The file exists and differs from what this tab last loaded or saved, so
    /// saving would overwrite someone else's change.
    pub fn changed_on_disk(&self) -> bool {
        self.path
            .as_deref()
            .and_then(stamp)
            .is_some_and(|s| Some(s) != self.stamp)
    }

    /// Takes the file as it is on disk now, dropping unsaved edits.
    pub fn reload(&mut self) -> io::Result<()> {
        let path = self
            .path
            .clone()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the document has no file"))?;
        let now = stamp(&path);
        let mine = self.is_dirty().then(|| self.text.clone());
        self.take(read_text(&path)?, now);
        self.replaced = mine;
        Ok(())
    }

    /// The last Reload replaced edits, and nothing was typed since.
    pub fn can_undo_reload(&self) -> bool {
        self.replaced.is_some() && self.text == self.saved
    }

    /// Puts back the edits the last Reload replaced, with the conflict strip.
    pub fn undo_reload(&mut self) {
        if self.can_undo_reload()
            && let Some(t) = self.replaced.take()
        {
            self.text = t;
            self.conflict = true;
        }
    }

    /// Which way a save goes; `force_dialog` is Save as.
    pub fn save_route(&self, force_dialog: bool) -> SaveRoute {
        if force_dialog || self.path.is_none() || self.read_only {
            SaveRoute::Dialog
        } else if self.is_dirty() && self.changed_on_disk() {
            SaveRoute::AskOverwrite
        } else {
            SaveRoute::Write
        }
    }

    /// The text was made against an older version of the file: show the conflict
    /// strip and make the next save ask before overwriting.
    pub fn mark_stale(&mut self) {
        self.conflict = true;
        self.stamp = None;
    }

    /// Keeps the edits in the tab and stops asking about the change on disk; the
    /// next save overwrites it.
    pub fn keep_mine(&mut self) {
        self.stamp = self.path.as_deref().and_then(stamp);
        self.conflict = false;
    }

    /// Saves to the document's own path. Fails for untitled and read-only documents.
    pub fn save(&mut self) -> io::Result<()> {
        let path = self
            .path
            .clone()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the document has no file"))?;
        // Nothing to write: leaves mixed line endings and outside edits alone (review 02 S11).
        if !self.is_dirty() {
            return Ok(());
        }
        if self.read_only {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "the file opened read-only; use Save as",
            ));
        }
        self.write_to(&path)
    }

    /// Saves to a new path, which becomes the document's path. A read-only (lossy)
    /// document may not be saved over its own file: that would replace the
    /// original bytes with the damaged text (review 02 B1).
    pub fn save_as(&mut self, path: &Path) -> io::Result<()> {
        if self.read_only
            && let Some(own) = &self.path
            && same_file(own, path)
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "pick another name; saving over the original would damage it",
            ));
        }
        self.write_to(path)?;
        self.path = Some(path.to_path_buf());
        self.read_only = false;
        self.notice = None;
        Ok(())
    }

    /// The name the Save as dialog suggests: a copy's name for a read-only file.
    pub fn save_name(&self) -> String {
        match (&self.path, self.read_only) {
            (None, _) => "Untitled.md".to_owned(),
            (Some(p), true) => {
                let stem = p.file_stem().unwrap_or_default().to_string_lossy();
                match p.extension() {
                    Some(x) => format!("{stem} (copy).{}", x.to_string_lossy()),
                    None => format!("{stem} (copy)"),
                }
            }
            (Some(_), false) => self.title(),
        }
    }

    fn write_to(&mut self, path: &Path) -> io::Result<()> {
        let mut out = Vec::with_capacity(self.text.len() + 3);
        if self.bom {
            out.extend_from_slice(b"\xEF\xBB\xBF");
        }
        if self.crlf {
            out.extend_from_slice(self.text.replace('\n', "\r\n").as_bytes());
        } else {
            out.extend_from_slice(self.text.as_bytes());
        }
        let written = write_atomic_stamped(path, &out)?;
        self.saved = self.text.clone();
        self.stamp = written;
        self.conflict = false;
        self.missing = false;
        Ok(())
    }
}

/// Two paths name the same file (both canonicalized; a path that does not exist
/// yet compares as written).
pub fn same_file(a: &Path, b: &Path) -> bool {
    let c = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    c(a) == c(b)
}

static NEXT_TMP: AtomicU64 = AtomicU64::new(0);
/// Largest file opened, in bytes (review 02 B4); lower it to the R-F3 threshold once measured.
pub const MAX_FILE: u64 = 50 * 1024 * 1024;
static MAX_FILE_NOW: AtomicU64 = AtomicU64::new(MAX_FILE);

/// Sets the largest file opened (`files.max_file_mb`).
pub fn set_max_file(bytes: u64) {
    MAX_FILE_NOW.store(bytes, Ordering::Relaxed);
}

fn max_file() -> u64 {
    MAX_FILE_NOW.load(Ordering::Relaxed)
}

/// A NUL byte in the first 8 KB means the file is not text.
pub fn looks_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8192).any(|&b| b == 0)
}

/// Writes `bytes` to a temp file next to `path`, flushes it to disk, then renames it
/// over `path`, so a crash never leaves a half-written file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_atomic_stamped(path, bytes).map(|_| ())
}

/// `write_atomic`, returning the stamp of the bytes written, taken before the rename
/// so an outside write right after it is never adopted as ours (review 04 S7).
fn write_atomic_stamped(path: &Path, bytes: &[u8]) -> io::Result<Option<Stamp>> {
    // Windows refuses the rename over a read-only file; elsewhere it succeeds
    // in a writable folder, so refuse a file we may not write on every system.
    if std::fs::metadata(path).is_ok_and(|m| m.permissions().readonly()) || not_writable(path) {
        return Err(io::Error::from(io::ErrorKind::PermissionDenied));
    }
    let dir = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d,
        _ => Path::new("."),
    };
    if path.file_name().is_none() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "no file name"));
    }
    let (tmp, f) = temp_in(dir, || NEXT_TMP.fetch_add(1, Ordering::Relaxed))?;
    let result = (|| {
        let mut f = f;
        // The new file keeps the old one's mode, a private 0600 included
        // (review 04 S14).
        #[cfg(unix)]
        if let Ok(m) = std::fs::metadata(path) {
            let _ = f.set_permissions(m.permissions());
        }
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        let s = stamp(&tmp);
        // On Windows this is MoveFileExW with MOVEFILE_REPLACE_EXISTING; a
        // scanner or indexer can hold the target for a moment (review 04 S12).
        let tries = if cfg!(windows) { 5 } else { 1 };
        let wait = std::time::Duration::from_millis(40);
        retry_denied(tries, wait, || std::fs::rename(&tmp, path)).map(|()| s)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// A new temp file in `dir`. Short and unique, so a name near the 255 limit
/// still saves (review 02 N5).
fn temp_in(dir: &Path, mut next: impl FnMut() -> u64) -> io::Result<(PathBuf, std::fs::File)> {
    let mut taken = 0;
    loop {
        let tmp = dir.join(format!(".ez-md-{}-{}.tmp", std::process::id(), next()));
        // create_new never follows or reuses whatever is already at the name.
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
        {
            Ok(f) => return Ok((tmp, f)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && taken < 100 => taken += 1,
            Err(e) => return Err(e),
        }
    }
}

/// True when `path` exists and this user may not open it for writing (on
/// unix a write bit for someone else, or another owner, is not enough).
fn not_writable(path: &Path) -> bool {
    cfg!(unix)
        && path.is_file()
        && std::fs::OpenOptions::new()
            .write(true)
            .open(path)
            .is_err_and(|e| e.kind() == io::ErrorKind::PermissionDenied)
}

/// Runs `f` up to `tries` times, `wait` apart, while it fails with Access
/// denied; any other result returns at once.
fn retry_denied<T>(
    tries: u32,
    wait: std::time::Duration,
    mut f: impl FnMut() -> io::Result<T>,
) -> io::Result<T> {
    let mut left = tries;
    loop {
        match f() {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied && left > 1 => {
                left -= 1;
                std::thread::sleep(wait);
            }
            r => return r,
        }
    }
}

/// The opt-in autosave (R-Q7, `files.autosave`): which tabs are due a save
/// after a pause in typing. A failed save waits for the next edit.
#[derive(Default)]
pub struct AutoSave {
    /// Per tab: the text's hash and when it last changed.
    seen: std::collections::HashMap<u64, (u64, f64)>,
}

impl AutoSave {
    /// The tabs to save now, and the wait until the next one is due.
    pub fn due(&mut self, docs: &[Document], now: f64, pause: f64) -> (Vec<usize>, Option<f64>) {
        let (mut out, mut next) = (Vec::new(), None::<f64>);
        let ok = |d: &Document| {
            d.path.is_some() && !d.read_only && !d.missing && !d.conflict && d.is_dirty()
        };
        self.seen
            .retain(|id, _| docs.iter().any(|d| d.id == *id && ok(d)));
        for (i, d) in docs.iter().enumerate().filter(|(_, d)| ok(d)) {
            let h = {
                use std::hash::{Hash, Hasher};
                let mut s = std::collections::hash_map::DefaultHasher::new();
                d.text.hash(&mut s);
                s.finish()
            };
            let e = self.seen.entry(d.id).or_insert((h, now));
            if e.0 != h {
                *e = (h, now);
            }
            let wait = e.1 + pause - now;
            if e.1.is_infinite() {
                // Done for this edit (saved, refused or failed).
            } else if wait > 0.0 {
                next = Some(next.map_or(wait, |n| n.min(wait)));
            } else {
                // Due once per edit; never over a change on disk (the Overwrite
                // question stays the only route there).
                e.1 = f64::INFINITY;
                if d.save_route(false) == SaveRoute::Write {
                    out.push(i);
                }
            }
        }
        (out, next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The temp name is predictable, so a file or link already there is never
    /// written through: a planted symlink would redirect the save.
    #[test]
    fn a_temp_name_already_taken_is_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let taken = dir
            .path()
            .join(format!(".ez-md-{}-7.tmp", std::process::id()));
        std::fs::write(&taken, "planted").unwrap();
        let mut seq = [7, 8].into_iter();
        let (tmp, _f) = temp_in(dir.path(), || seq.next().unwrap()).unwrap();
        assert_eq!(std::fs::read_to_string(&taken).unwrap(), "planted");
        assert_ne!(tmp, taken);
    }

    #[test]
    fn mode_cycles_through_all_three() {
        assert_eq!(Mode::Source.next(), Mode::Live);
        assert_eq!(Mode::Live.next(), Mode::Read);
        assert_eq!(Mode::Read.next(), Mode::Source);
    }

    /// R-Q7: autosave writes a pause after the last edit, and never an
    /// untitled, read-only, clean or conflicted file, or one changed on disk.
    #[test]
    fn autosave_waits_for_a_pause_and_keeps_its_guards() {
        let dir = tempfile::tempdir().unwrap();
        let open = |name: &str| {
            let p = dir.path().join(name);
            std::fs::write(&p, "a\n").unwrap();
            Document::load(&p, Mode::Read).unwrap()
        };
        let mut untitled = Document::new_untitled(Mode::Read);
        untitled.text = "typed".into();
        let mut ro = open("ro.md");
        ro.read_only = true;
        ro.text.push('x');
        let clean = open("clean.md");
        let mut mine = open("mine.md");
        mine.text.push('x');
        let mut docs = vec![untitled, ro, clean, mine];
        let mut a = AutoSave::default();
        assert_eq!(a.due(&docs, 0.0, 1.0), (vec![], Some(1.0)));
        assert_eq!(a.due(&docs, 0.5, 1.0), (vec![], Some(0.5)), "too soon");
        assert_eq!(
            a.due(&docs, 1.1, 1.0).0,
            vec![3],
            "only the titled, writable, dirty file"
        );
        docs[3].save().unwrap();
        assert_eq!(
            a.due(&docs, 1.2, 1.0),
            (vec![], None),
            "nothing waits once saved"
        );
        docs[3].text.push('y');
        a.due(&docs, 2.0, 1.0);
        assert_eq!(
            a.due(&docs, 3.1, 1.0).0,
            vec![3],
            "the next edit saves again"
        );
        // Changed on disk under the edits: autosave stands down.
        docs[3].text.push('z');
        a.due(&docs, 4.0, 1.0);
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(docs[3].path.as_ref().unwrap(), "someone else\n").unwrap();
        assert_eq!(
            a.due(&docs, 5.1, 1.0),
            (vec![], None),
            "wrote over a disk change"
        );
    }

    /// Review 04 S14: saving keeps a private file private.
    #[cfg(unix)]
    #[test]
    fn saving_keeps_the_file_mode() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("secret.md");
        std::fs::write(&p, "a\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).unwrap();
        let mut d = Document::load(&p, Mode::Live).unwrap();
        d.text.push('b');
        d.save().unwrap();
        let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    /// Review 04 S12 (a): a rename refused for a moment (a scanner holding
    /// the file) is tried again; any other error, or one that lasts, is not.
    #[test]
    fn a_brief_access_denied_is_retried() {
        use std::time::Duration;
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let mut n = 0;
        let r = retry_denied(3, Duration::ZERO, || {
            n += 1;
            if n < 3 { Err(denied()) } else { Ok(n) }
        });
        assert_eq!(r.unwrap(), 3);
        let mut n = 0;
        let r: io::Result<()> = retry_denied(3, Duration::ZERO, || {
            n += 1;
            Err(io::Error::from(io::ErrorKind::NotFound))
        });
        assert!(r.is_err() && n == 1, "only Access denied is retried");
        let mut n = 0;
        let r: io::Result<()> = retry_denied(3, Duration::ZERO, || {
            n += 1;
            Err(denied())
        });
        assert!(r.is_err() && n == 3, "it gives up");
    }

    #[test]
    fn untitled_is_clean_and_named_untitled() {
        let d = Document::new_untitled(Mode::Live);
        assert!(!d.is_dirty());
        assert_eq!(d.title(), "Untitled");
        assert_ne!(d.id, Document::new_untitled(Mode::Live).id);
    }

    #[test]
    fn edit_marks_dirty_and_save_clears_it() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("notes.md");
        std::fs::write(&p, "# hi\n").unwrap();
        let mut d = Document::load(&p, Mode::Live).unwrap();
        assert_eq!(d.title(), "notes.md");
        assert!(!d.is_dirty());
        d.text.push_str("more\n");
        assert!(d.is_dirty());
        d.save().unwrap();
        assert!(!d.is_dirty());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "# hi\nmore\n");
    }

    #[test]
    fn atomic_write_replaces_existing_file_and_leaves_no_temp() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.md");
        std::fs::write(&p, "old old old").unwrap();
        write_atomic(&p, b"new").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "new");
        let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().collect();
        assert_eq!(names.len(), 1, "temp file left behind");
    }

    #[test]
    fn crlf_files_edit_as_lf_and_save_as_crlf() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("w.md");
        std::fs::write(&p, "a\r\nb\r\n").unwrap();
        let mut d = Document::load(&p, Mode::Source).unwrap();
        assert_eq!(d.text, "a\nb\n");
        d.text.push_str("c\n");
        d.save().unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"a\r\nb\r\nc\r\n");
    }

    #[test]
    fn untouched_crlf_bom_file_saves_byte_identical() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("win.md");
        let original = b"\xEF\xBB\xBF# Title\r\n\r\nBody \xC3\xA9\r\n";
        std::fs::write(&p, original).unwrap();
        let mut d = Document::load(&p, Mode::Live).unwrap();
        assert!(!d.text.starts_with('\u{feff}'));
        assert!(!d.text.contains('\r'));
        d.save().unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), original);
    }

    #[test]
    fn binary_files_and_folders_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("photo.png");
        std::fs::write(&p, b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR").unwrap();
        let e = Document::load(&p, Mode::Live).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidData);
        assert!(Document::load(dir.path(), Mode::Live).is_err());
    }

    #[test]
    fn invalid_utf8_opens_read_only_and_refuses_save() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("bad.md");
        std::fs::write(&p, b"ok \xff\xfe bytes").unwrap();
        let mut d = Document::load(&p, Mode::Live).unwrap();
        assert!(d.read_only);
        assert!(d.notice.is_some());
        d.text.push('x');
        assert!(d.save().is_err());
        assert_eq!(std::fs::read(&p).unwrap(), b"ok \xff\xfe bytes");
        let q = dir.path().join("copy.md");
        d.save_as(&q).unwrap();
        assert!(!d.read_only);
        assert_eq!(d.path.as_deref(), Some(q.as_path()));
    }

    #[test]
    fn untitled_save_needs_a_path() {
        let mut d = Document::new_untitled(Mode::Live);
        assert_eq!(d.save().unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn revert_drops_changes() {
        let mut d = Document::new_untitled(Mode::Live);
        d.text.push('x');
        d.revert();
        assert!(!d.is_dirty());
    }

    fn touch(p: &Path, text: &str) {
        std::fs::write(p, text).unwrap();
    }

    #[test]
    fn clean_tab_reloads_silently_when_disk_changes() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("n.md");
        touch(&p, "one\n");
        let mut d = Document::load(&p, Mode::Live).unwrap();
        let id = d.id;
        assert_eq!(d.check_disk(), DiskChange::Unchanged);
        touch(&p, "one\r\ntwo\r\n");
        assert_eq!(d.check_disk(), DiskChange::Reloaded);
        assert_eq!(d.text, "one\ntwo\n");
        assert!(!d.is_dirty());
        assert_eq!(d.id, id, "reload keeps the tab");
        assert_eq!(d.check_disk(), DiskChange::Unchanged);
    }

    #[test]
    fn dirty_tab_reports_a_conflict_and_keeps_edits() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("n.md");
        touch(&p, "one\n");
        let mut d = Document::load(&p, Mode::Live).unwrap();
        d.text.push_str("mine\n");
        touch(&p, "theirs, longer\n");
        assert_eq!(d.check_disk(), DiskChange::Conflict);
        assert!(d.conflict);
        assert_eq!(d.text, "one\nmine\n");
        assert!(d.changed_on_disk(), "a save now must ask first");
        // Keep mine: no more questions, and the next save goes through.
        d.keep_mine();
        assert!(!d.conflict && !d.changed_on_disk());
        assert_eq!(d.check_disk(), DiskChange::Unchanged);
        d.save().unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "one\nmine\n");
    }

    #[test]
    fn reload_takes_the_disk_version() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("n.md");
        touch(&p, "one\n");
        let mut d = Document::load(&p, Mode::Live).unwrap();
        d.text.push_str("mine\n");
        touch(&p, "theirs\n");
        d.check_disk();
        d.reload().unwrap();
        assert_eq!(d.text, "theirs\n");
        assert!(!d.is_dirty() && !d.conflict);
    }

    /// Review 04 S11 (b): Reload over unsaved edits can be undone until the
    /// next edit; the edits come back with the conflict strip.
    #[test]
    fn a_reload_over_edits_can_be_undone() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("n.md");
        touch(&p, "one\n");
        let mut d = Document::load(&p, Mode::Live).unwrap();
        d.text.push_str("mine\n");
        touch(&p, "theirs\n");
        d.check_disk();
        d.reload().unwrap();
        assert!(d.can_undo_reload());
        d.undo_reload();
        assert_eq!(d.text, "one\nmine\n");
        assert!(d.is_dirty() && d.conflict && !d.can_undo_reload());
        // Once typed over, the reload stays.
        d.reload().unwrap();
        d.text.push('x');
        assert!(!d.can_undo_reload());
        // A clean reload has nothing to undo.
        let mut c = Document::load(&p, Mode::Live).unwrap();
        c.reload().unwrap();
        assert!(!c.can_undo_reload());
    }

    #[test]
    fn deleted_file_keeps_the_buffer_marked_missing() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("n.md");
        touch(&p, "keep me\n");
        let mut d = Document::load(&p, Mode::Live).unwrap();
        std::fs::remove_file(&p).unwrap();
        assert_eq!(d.check_disk(), DiskChange::Missing);
        assert!(d.missing);
        assert_eq!(d.text, "keep me\n");
        assert!(d.is_dirty(), "only the tab holds it now");
        assert!(!d.changed_on_disk(), "saving writes it back without asking");
        d.save().unwrap();
        assert!(!d.missing && !d.is_dirty());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "keep me\n");
    }

    #[test]
    fn a_file_that_comes_back_is_no_longer_missing() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("n.md");
        touch(&p, "x\n");
        let mut d = Document::load(&p, Mode::Live).unwrap();
        std::fs::remove_file(&p).unwrap();
        d.check_disk();
        touch(&p, "new from elsewhere\n");
        assert_eq!(d.check_disk(), DiskChange::Reloaded);
        assert!(!d.missing);
        assert_eq!(d.text, "new from elsewhere\n");
    }

    #[test]
    fn revert_of_a_missing_file_lets_it_go() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("n.md");
        touch(&p, "x\n");
        let mut d = Document::load(&p, Mode::Live).unwrap();
        std::fs::remove_file(&p).unwrap();
        d.check_disk();
        d.revert();
        assert!(
            !d.is_dirty(),
            "Don't save on quit must not loop on a deleted file"
        );
    }

    #[test]
    fn own_save_is_not_a_disk_change() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("n.md");
        touch(&p, "a\n");
        let mut d = Document::load(&p, Mode::Live).unwrap();
        d.text.push_str("bb\n");
        d.save().unwrap();
        assert_eq!(d.check_disk(), DiskChange::Unchanged);
    }

    #[test]
    fn read_only_file_cannot_be_saved_as_over_itself() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("bad.md");
        std::fs::write(&p, b"caf\xe9").unwrap();
        let mut d = Document::load(&p, Mode::Live).unwrap();
        assert!(d.read_only);
        let same = dir.path().join(".").join("bad.md");
        assert!(d.save_as(&same).is_err());
        assert_eq!(std::fs::read(&p).unwrap(), b"caf\xe9", "original untouched");
        assert!(d.read_only);
        assert_eq!(d.save_name(), "bad (copy).md");
        assert_eq!(
            Document::new_untitled(Mode::Live).save_name(),
            "Untitled.md"
        );
    }

    #[test]
    fn oversized_files_are_refused_before_reading() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("huge.log");
        let f = std::fs::File::create(&p).unwrap();
        f.set_len(MAX_FILE + 1).unwrap();
        drop(f);
        let e = Document::load(&p, Mode::Live).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidData);
        assert!(e.to_string().contains("too large"), "{e}");
    }

    #[test]
    fn saving_a_clean_document_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("mixed.md");
        let original = b"a\r\nb\r\nc\n";
        std::fs::write(&p, original).unwrap();
        let mut d = Document::load(&p, Mode::Live).unwrap();
        d.save().unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), original);
    }

    #[test]
    fn long_file_names_save() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(format!("{}.md", "n".repeat(240)));
        write_atomic(&p, b"x").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"x");
    }

    #[test]
    fn failed_rename_keeps_original_and_dirty_state() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("n.md");
        std::fs::write(&p, "a\n").unwrap();
        let mut d = Document::load(&p, Mode::Live).unwrap();
        d.text.push('b');
        // A folder in the way makes the final rename fail.
        let blocked = dir.path().join("blocked.md");
        std::fs::create_dir(&blocked).unwrap();
        assert!(d.save_as(&blocked).is_err());
        assert!(d.is_dirty());
        assert_eq!(d.path.as_deref(), Some(p.as_path()));
        let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().collect();
        assert_eq!(names.len(), 2, "no temp file left behind");
    }

    #[test]
    fn a_touch_without_a_change_is_not_a_conflict() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("n.md");
        touch(&p, "same\n");
        let mut d = Document::load(&p, Mode::Live).unwrap();
        d.text.push_str("mine\n");
        // A checkout or sync rewrites the same bytes with a new time.
        let f = std::fs::File::options().write(true).open(&p).unwrap();
        f.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5))
            .unwrap();
        drop(f);
        assert_eq!(d.check_disk(), DiskChange::Unchanged);
        assert!(!d.conflict);
        assert!(!d.changed_on_disk(), "the save goes through without asking");
    }

    #[cfg(windows)]
    #[test]
    fn device_paths_are_refused() {
        let e = Document::load(Path::new(r"\\.\pipe\ez-md-test-none"), Mode::Live).unwrap_err();
        assert_eq!(e.to_string(), "not a text file");
    }

    #[test]
    fn save_route_decides_dialog_overwrite_or_write() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("n.md");
        touch(&p, "a\n");
        let mut d = Document::load(&p, Mode::Live).unwrap();
        assert_eq!(d.save_route(false), SaveRoute::Write);
        assert_eq!(d.save_route(true), SaveRoute::Dialog);
        d.text.push('b');
        touch(&p, "changed elsewhere\n");
        assert_eq!(d.save_route(false), SaveRoute::AskOverwrite);
        assert_eq!(d.save_route(true), SaveRoute::Dialog, "Save as never asks");
        assert_eq!(
            Document::new_untitled(Mode::Live).save_route(false),
            SaveRoute::Dialog
        );
        let q = dir.path().join("bad.md");
        std::fs::write(&q, b"caf\xe9").unwrap();
        let lossy = Document::load(&q, Mode::Live).unwrap();
        assert_eq!(lossy.save_route(false), SaveRoute::Dialog);
    }

    #[test]
    fn a_failed_save_leaves_the_target_bytes_alone() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("n.md");
        touch(&p, "original\n");
        let mut d = Document::load(&p, Mode::Live).unwrap();
        d.text.push_str("edit\n");
        // A read-only target refuses the save on every system.
        let mut perm = std::fs::metadata(&p).unwrap().permissions();
        perm.set_readonly(true);
        std::fs::set_permissions(&p, perm.clone()).unwrap();
        assert!(d.save().is_err());
        assert_eq!(std::fs::read(&p).unwrap(), b"original\n");
        assert!(d.is_dirty());
        let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().collect();
        assert_eq!(names.len(), 1, "no temp file left");
        #[allow(clippy::permissions_set_readonly_false)]
        perm.set_readonly(false);
        std::fs::set_permissions(&p, perm).unwrap();
    }

    /// A file whose only write bit is for its group is refused too, not
    /// replaced by the rename (root may write anything, so it skips).
    #[cfg(unix)]
    #[test]
    fn a_file_only_others_may_write_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("g.md");
        touch(&p, "original\n");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o464)).unwrap();
        if std::fs::OpenOptions::new().write(true).open(&p).is_ok() {
            return;
        }
        assert!(write_atomic(&p, b"new").is_err());
        assert_eq!(std::fs::read(&p).unwrap(), b"original\n");
    }

    #[test]
    fn folders_are_refused_as_not_text() {
        let dir = tempfile::tempdir().unwrap();
        let e = Document::load(dir.path(), Mode::Live).unwrap_err();
        assert_eq!(e.to_string(), "not a text file");
    }
}
