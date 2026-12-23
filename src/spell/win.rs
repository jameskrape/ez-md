//! The Windows spell checker (`ISpellChecker`, R-Q30): the only COM code in
//! ez-md. `open` runs on the worker thread, which owns the apartment for as
//! long as the checker lives.

use super::{Checker, SUGGESTIONS};
use std::ops::Range;
use windows::Win32::Globalization::{
    CORRECTIVE_ACTION_GET_SUGGESTIONS, GetUserDefaultLocaleName, ISpellChecker,
    ISpellCheckerFactory, SpellCheckerFactory,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows::core::{HSTRING, PWSTR};

struct Windows {
    checker: ISpellChecker,
}

/// Leaves the apartment after the checker is released (fields drop first).
struct Apartment;

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

struct Owned {
    checker: Windows,
    _com: Apartment,
}

/// A checker for `language`, or the Windows user language when `None`.
pub fn open(language: Option<&str>) -> Result<Box<dyn Checker>, String> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
        .ok()
        .map_err(|e| format!("Spell check could not start: {e}"))?;
    let com = Apartment;
    let lang = match language {
        Some(l) => l.to_owned(),
        None => user_language().ok_or("Spell check found no Windows language")?,
    };
    let factory: ISpellCheckerFactory =
        unsafe { CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER) }
            .map_err(|e| format!("Spell check is not available: {e}"))?;
    let tag = HSTRING::from(lang.as_str());
    let ok = unsafe { factory.IsSupported(&tag) }.is_ok_and(|b| b.as_bool());
    if !ok {
        return Err(format!("Spell check has no dictionary for {lang}"));
    }
    let checker = unsafe { factory.CreateSpellChecker(&tag) }
        .map_err(|e| format!("Spell check could not start: {e}"))?;
    Ok(Box::new(Owned {
        checker: Windows { checker },
        _com: com,
    }))
}

fn user_language() -> Option<String> {
    let mut buf = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(&mut buf) };
    (n > 1).then(|| String::from_utf16_lossy(&buf[..n as usize - 1]))
}

impl Checker for Owned {
    fn check(&mut self, text: &str) -> Result<Vec<Range<usize>>, String> {
        self.checker.check(text)
    }
    fn suggest(&mut self, word: &str) -> Result<Vec<String>, String> {
        self.checker.suggest(word)
    }
    fn add(&mut self, word: &str) -> Result<(), String> {
        unsafe { self.checker.checker.Add(&HSTRING::from(word)) }.map_err(|e| e.to_string())
    }
}

impl Windows {
    fn check(&self, text: &str) -> Result<Vec<Range<usize>>, String> {
        let wide = HSTRING::from(text);
        let errors = unsafe { self.checker.Check(&wide) }.map_err(|e| e.to_string())?;
        // UTF-16 index to byte offset, for every boundary in the text.
        let mut bytes = Vec::with_capacity(wide.len() + 1);
        for (b, c) in text.char_indices() {
            bytes.extend(std::iter::repeat_n(b, c.len_utf16()));
        }
        bytes.push(text.len());
        let mut out = Vec::new();
        loop {
            let mut next = None;
            if unsafe { errors.Next(&mut next) }.is_err() {
                break;
            }
            let Some(e) = next else { break };
            // Repeated words and the like ask to delete or replace; only
            // unknown words are marked.
            if unsafe { e.CorrectiveAction() }.ok() != Some(CORRECTIVE_ACTION_GET_SUGGESTIONS) {
                continue;
            }
            let (Ok(s), Ok(n)) = (unsafe { e.StartIndex() }, unsafe { e.Length() }) else {
                continue;
            };
            let (s, n) = (s as usize, n as usize);
            if let (Some(&a), Some(&b)) = (bytes.get(s), bytes.get(s + n)) {
                out.push(a..b);
            }
        }
        Ok(out)
    }

    fn suggest(&self, word: &str) -> Result<Vec<String>, String> {
        let list =
            unsafe { self.checker.Suggest(&HSTRING::from(word)) }.map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        while out.len() < SUGGESTIONS {
            let mut one = [PWSTR::null()];
            let mut got = 0u32;
            if unsafe { list.Next(&mut one, Some(&mut got)) }.is_err() || got == 0 {
                break;
            }
            let s = unsafe { one[0].to_string() }.unwrap_or_default();
            unsafe { CoTaskMemFree(Some(one[0].0 as *const _)) };
            out.push(s);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs only where Windows has an English dictionary; elsewhere `open`
    /// fails and the test has nothing to check.
    #[test]
    fn the_windows_checker_flags_an_unknown_word_and_suggests() {
        let Ok(mut c) = open(Some("en-US")) else {
            return;
        };
        let text = "The cat sat on teh mat.";
        let found = c.check(text).unwrap();
        let words: Vec<&str> = found.iter().map(|r| &text[r.clone()]).collect();
        assert_eq!(words, ["teh"]);
        let s = c.suggest("teh").unwrap();
        assert!(!s.is_empty() && s.len() <= SUGGESTIONS, "{s:?}");
        // Offsets past a wide character still land on the word.
        let text = "naïve 👩‍👩‍👧 teh";
        let found = c.check(text).unwrap();
        assert!(found.iter().any(|r| &text[r.clone()] == "teh"), "{found:?}");
    }

    /// Times one Check of a real paragraph, cold (first call) and warm, on a
    /// worker thread as the app makes them. Run with
    /// `cargo test --release spell::win::tests::check_timing -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn check_timing() {
        let para = include_str!("../../README.md")
            .split("\n\n")
            .find(|p| p.len() > 300 && !p.starts_with('<') && !p.starts_with('|'))
            .unwrap()
            .to_owned();
        std::thread::spawn(move || {
            let t = std::time::Instant::now();
            let mut c = open(None).expect("a Windows dictionary");
            let opened = t.elapsed();
            let t = std::time::Instant::now();
            c.check(&para).unwrap();
            let cold = t.elapsed();
            let t = std::time::Instant::now();
            for _ in 0..100 {
                c.check(&para).unwrap();
            }
            let warm = t.elapsed() / 100;
            println!(
                "paragraph {} bytes: open {opened:?}, cold check {cold:?}, warm check {warm:?}",
                para.len()
            );
        })
        .join()
        .unwrap();
    }
}
