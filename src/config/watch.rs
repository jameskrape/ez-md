//! Live reload (R-G2): a cheap fingerprint of `settings.json` and the theme
//! files (path, size, modified time), compared on the disk check cadence. The
//! app records the fingerprint right after its own writes, so its own saves
//! never read as outside changes.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

type Print = Vec<(PathBuf, u64, Option<SystemTime>)>;

pub struct Watch {
    config: PathBuf,
    last: Print,
}

impl Watch {
    pub fn new(config: &Path) -> Watch {
        let mut w = Watch {
            config: config.to_path_buf(),
            last: Vec::new(),
        };
        w.last = w.print();
        w
    }

    fn print(&self) -> Print {
        let mut paths = vec![self.config.join("settings.json")];
        paths.extend(super::themes::files(&super::themes::dir(&self.config)));
        paths
            .into_iter()
            .map(|p| {
                let m = std::fs::metadata(&p).ok();
                let len = m.as_ref().map_or(u64::MAX, |m| m.len());
                let t = m.and_then(|m| m.modified().ok());
                (p, len, t)
            })
            .collect()
    }

    /// True once per outside change since the last call or `mark_own_write`.
    pub fn changed(&mut self) -> bool {
        let now = self.print();
        let changed = now != self.last;
        self.last = now;
        changed
    }

    /// Call after the app writes a watched file.
    pub fn mark_own_write(&mut self) {
        self.last = self.print();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outside_edits_are_seen_once_and_own_writes_never() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        let mut w = Watch::new(d);
        assert!(!w.changed());
        std::fs::write(d.join("settings.json"), "{}").unwrap();
        assert!(w.changed());
        assert!(!w.changed());
        std::fs::create_dir(d.join("themes")).unwrap();
        std::fs::write(d.join("themes").join("a.json"), "{}").unwrap();
        assert!(w.changed());
        // The app's own save.
        std::fs::write(d.join("settings.json"), "{\"zoom\":2}").unwrap();
        w.mark_own_write();
        assert!(!w.changed());
        std::fs::remove_file(d.join("themes").join("a.json")).unwrap();
        assert!(w.changed());
    }
}
