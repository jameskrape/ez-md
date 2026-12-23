//! Spell check through the system checker, off by default (R-Q30,
//! docs/research/spell-check.md). The logic here is plain functions behind
//! the `Checker` seam, so the prose mask and the cache are tested without
//! COM; `win` holds the only COM code, on one worker thread.

use crate::views::Env;
use eframe::egui::{
    self,
    text::{CCursor, CCursorRange},
    text_edit::{TextEditOutput, TextEditState},
};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, Weak};

/// What the worker thread asks of a spell checker. Ranges are byte ranges
/// of the text passed in.
pub trait Checker {
    fn check(&mut self, text: &str) -> Result<Vec<Range<usize>>, String>;
    fn suggest(&mut self, word: &str) -> Result<Vec<String>, String>;
    fn add(&mut self, word: &str) -> Result<(), String>;
}

/// The most suggestions the menu offers (R-Q30 (5)).
pub const SUGGESTIONS: usize = 5;

/// `text` with every byte that is not prose turned into a space, newlines
/// kept: Markdown markers, code, link and image destinations, HTML and front
/// matter (from `markdown::spans`), then URLs, emails and words with digits,
/// `_` or interior capitals. Same length, so offsets carry over.
pub fn mask(text: &str) -> String {
    let mut out = text.as_bytes().to_vec();
    let blank = |b: &mut [u8]| {
        b.iter_mut()
            .filter(|c| !matches!(**c, b'\n' | b'\r'))
            .for_each(|c| *c = b' ')
    };
    for (r, s) in crate::markdown::spans::spans(text) {
        if s.marker || s.code || s.code_block || s.html {
            blank(&mut out[r]);
        }
    }
    // pulldown-cmark gives no events for these, so their bytes read as prose.
    // shortcut: a definition whose title sits on the next line keeps that
    // line; blank it too if such titles get marked.
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if ref_definition(line) {
            blank(&mut out[at..at + line.len()]);
        }
        at += line.len();
    }
    blank_entities(&mut out);
    // Whole tokens between whitespace, after the syntax is gone. Blanking
    // whole chars keeps the bytes valid UTF-8.
    let mut start = None;
    for i in 0..=out.len() {
        let space = out.get(i).is_none_or(|c| c.is_ascii_whitespace());
        match (space, start) {
            (false, None) => start = Some(i),
            (true, Some(s)) => {
                let word = std::str::from_utf8(&out[s..i]).unwrap_or("");
                if !checkable(word) {
                    blank(&mut out[s..i]);
                }
                start = None;
            }
            _ => {}
        }
    }
    String::from_utf8(out).unwrap_or_default()
}

/// A link reference definition: `[label]: destination "title"`, up to three
/// spaces in. Footnotes (`[^1]: text`) are prose and stay.
fn ref_definition(line: &str) -> bool {
    let t = line.trim_start_matches(' ');
    let Some(rest) = t.strip_prefix('[').filter(|_| line.len() - t.len() <= 3) else {
        return false;
    };
    !rest.starts_with('^')
        && (rest.find("]:")).is_some_and(|i| i > 0 && !rest[..i].contains(['[', ']']))
}

/// Blanks HTML entities such as `&nbsp;` and `&#8212;`.
fn blank_entities(out: &mut [u8]) {
    let mut i = 0;
    while i < out.len() {
        if out[i] == b'&' {
            let n = out[i + 1..]
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric() || **c == b'#')
                .count();
            let end = i + 1 + n;
            if n > 0 && out.get(end) == Some(&b';') {
                out[i..=end].fill(b' ');
                i = end;
            }
        }
        i += 1;
    }
}

/// Whether a token (between spaces, punctuation and all) is a word to
/// check: not a URL or an email, and no digit, `_` or capital after its
/// first letter. The identifier rule is an untested idea (spell-check.md).
fn checkable(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    if lower.contains("://")
        || lower.contains('@')
        || lower.trim_start_matches('(').starts_with("www.")
    {
        return false;
    }
    let word = token.trim_matches(|c: char| !c.is_alphanumeric());
    !word.chars().any(|c| c.is_numeric() || c == '_')
        && !word.chars().skip(1).any(char::is_uppercase)
}

/// One paragraph of the masked text: where it starts in the document (in
/// bytes, and in chars as the editor counts), and its masked text, which is
/// what is checked and what the cache is keyed on.
#[derive(Clone, Debug, PartialEq)]
pub struct Para {
    pub start: usize,
    pub chars: Range<usize>,
    pub hash: u64,
    pub text: String,
}

/// The masked text of `text` cut at blank lines; paragraphs with nothing to
/// check are left out.
pub fn paragraphs(text: &str) -> Vec<Para> {
    let masked = mask(text);
    let mut out = Vec::new();
    let mut push = |s: usize, e: usize, chars: Range<usize>| {
        let text = &masked[s..e];
        if text.chars().any(char::is_alphabetic) {
            out.push(Para {
                start: s,
                chars,
                hash: hash(text),
                text: text.to_owned(),
            });
        }
    };
    // The mask keeps every newline where it was, so lines cut both alike.
    let (mut start, mut at, mut ch) = (None, 0, 0);
    for line in masked.split_inclusive('\n') {
        match (line.trim().is_empty(), start) {
            (false, None) => start = Some((at, ch)),
            (true, Some((s, c))) => {
                push(s, at, c..ch);
                start = None;
            }
            _ => {}
        }
        ch += text
            .get(at..at + line.len())
            .map_or(0, |l| l.chars().count());
        at += line.len();
    }
    if let Some((s, c)) = start {
        push(s, masked.len(), c..ch);
    }
    out
}

fn hash(v: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// A flagged word: its bytes in the document, and its chars in the editor.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub bytes: Range<usize>,
    pub chars: Range<usize>,
}

/// Results by paragraph hash, and the paragraphs sent and not yet answered.
#[derive(Default)]
pub struct Cache {
    results: HashMap<u64, Vec<Range<usize>>>,
    pending: HashSet<u64>,
    /// Counts changes to `results`, so marks are rebuilt only then.
    version: u64,
}

impl Cache {
    /// The paragraphs overlapping `view` (chars) that have no result and are
    /// not on their way, now marked as sent.
    pub fn wanted<'a>(&mut self, paras: &'a [Para], view: Range<usize>) -> Vec<&'a Para> {
        let mut out = Vec::new();
        let from = paras.partition_point(|p| p.chars.end < view.start);
        for p in &paras[from..] {
            if p.chars.start > view.end {
                break;
            }
            if !self.results.contains_key(&p.hash) && self.pending.insert(p.hash) {
                out.push(p);
            }
        }
        out
    }

    /// A result from the worker, kept only if one of `paras` (every editor's)
    /// still has that hash: the text may have changed while it was checked.
    pub fn receive<'a>(
        &mut self,
        hash: u64,
        found: Vec<Range<usize>>,
        paras: impl IntoIterator<Item = &'a Para>,
    ) {
        self.pending.remove(&hash);
        if paras.into_iter().any(|p| p.hash == hash) {
            self.results.insert(hash, found);
            self.version += 1;
        }
    }

    /// Forgets the results no paragraph uses any more.
    pub fn prune<'a>(&mut self, paras: impl IntoIterator<Item = &'a Para>) {
        let live: HashSet<u64> = paras.into_iter().map(|p| p.hash).collect();
        self.results.retain(|h, _| live.contains(h));
        self.version += 1;
    }

    /// Forgets every result and what was sent.
    fn clear(&mut self) {
        self.results.clear();
        self.pending.clear();
        self.version += 1;
    }

    /// Every word flagged in `paras`, in order, without the words in
    /// `ignored`.
    pub fn marks(&self, text: &str, paras: &[Para], ignored: &HashSet<String>) -> Vec<Mark> {
        let mut out = Vec::new();
        for p in paras {
            for r in self.results.get(&p.hash).into_iter().flatten() {
                let r = p.start + r.start..p.start + r.end;
                if let (Some(before), Some(w)) = (text.get(p.start..r.start), text.get(r.clone()))
                    && !ignored.contains(w)
                {
                    let c = p.chars.start + before.chars().count();
                    out.push(Mark {
                        bytes: r,
                        chars: c..c + w.chars().count(),
                    });
                }
            }
        }
        out
    }
}

/// Whether to draw a mark: not on the word the caret is in or just after, so
/// a word being typed is not marked until the caret leaves it (R-Q30 (5)).
pub fn shown(r: &Range<usize>, caret: Option<usize>) -> bool {
    caret.is_none_or(|c| c < r.start || c > r.end)
}

#[cfg(windows)]
mod win;

enum Job {
    Check(u64, String),
    Suggest(String),
    Add(String),
}

/// What the worker sends back.
#[derive(Debug, PartialEq)]
pub enum Reply {
    Checked(u64, Vec<Range<usize>>),
    Suggested(String, Vec<String>),
    /// A call failed: one status line.
    Failed(String),
    /// The checker could not start; the thread has ended.
    Unavailable(String),
}

/// One thread that owns the checker (and, on Windows, its COM apartment).
/// Dropping it closes the queue and the thread ends.
pub struct Worker {
    jobs: Sender<Job>,
    replies: Receiver<Reply>,
}

/// Starts the worker: `open` makes the checker on the new thread; `wake`
/// runs after each reply so the UI looks for it.
pub fn spawn(
    open: impl FnOnce() -> Result<Box<dyn Checker>, String> + Send + 'static,
    wake: impl Fn() + Send + 'static,
) -> Result<Worker, String> {
    let (jobs, rx) = channel::<Job>();
    let (tx, replies) = channel();
    std::thread::Builder::new()
        .name("spell check".into())
        .spawn(move || {
            let mut c = match open() {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(Reply::Unavailable(e));
                    return wake();
                }
            };
            for job in rx {
                let reply = match job {
                    Job::Check(h, text) => match c.check(&text) {
                        Ok(found) => Reply::Checked(h, found),
                        Err(e) => {
                            // Not asked again: the paragraph shows no marks.
                            let _ = tx.send(Reply::Checked(h, Vec::new()));
                            Reply::Failed(format!("Spell check failed: {e}"))
                        }
                    },
                    Job::Suggest(w) => match c.suggest(&w) {
                        Ok(mut s) => {
                            s.truncate(SUGGESTIONS);
                            Reply::Suggested(w, s)
                        }
                        Err(_) => Reply::Suggested(w, Vec::new()),
                    },
                    Job::Add(w) => match c.add(&w) {
                        Ok(()) => continue,
                        Err(e) => Reply::Failed(format!("Couldn't add {w} to the dictionary: {e}")),
                    },
                };
                if tx.send(reply).is_err() {
                    break;
                }
                wake();
            }
        })
        .map_err(|e| format!("Spell check could not start: {e}"))?;
    Ok(Worker { jobs, replies })
}

/// The system checker for `language` (None: the system's language).
fn open_system(language: Option<String>) -> Result<Box<dyn Checker>, String> {
    #[cfg(windows)]
    return win::open(language.as_deref());
    #[cfg(not(windows))]
    {
        let _ = language;
        Err("Spell check is not available on this system".into())
    }
}

/// One editor's text: its paragraphs and marks, kept until the text changes.
struct Doc {
    key: u64,
    /// The galley last laid out from this text. The same galley means the
    /// same text, so a frame need not hash it; held weakly, its address is
    /// not reused while this lives.
    galley: Weak<egui::Galley>,
    paras: Arc<Vec<Para>>,
    marks: Vec<Mark>,
    /// The `Cache::version` the marks were built at.
    version: Option<u64>,
}

/// Everything spell check keeps between frames, one per app.
#[derive(Default)]
pub struct Spell {
    worker: Option<Worker>,
    /// The checker failed to start: no new worker until the setting is
    /// turned off and on again, or the language changes.
    failed: bool,
    status: Option<String>,
    /// The status line was shown: once until the setting is turned on again.
    said: bool,
    /// The language the worker was opened with.
    lang: Option<String>,
    /// A few texts, newest last: a comparison shows several editors a frame.
    docs: Vec<Doc>,
    cache: Cache,
    ignored: HashSet<String>,
    suggestions: HashMap<String, Vec<String>>,
    /// Opens the checker in place of the system's: the seam tests use.
    opener: Option<Opener>,
    /// Times a whole text was hashed, for the tests.
    hashes: usize,
}

/// Makes a checker on the worker thread.
pub type Opener = fn() -> Result<Box<dyn Checker>, String>;

/// Tests: the next worker opens `f` in place of the system checker.
#[cfg(test)]
pub fn use_checker(ctx: &egui::Context, f: Opener) {
    if let Ok(mut s) = state(ctx).lock() {
        s.opener = Some(f);
    }
}

/// Tests: whether spell check has kept any state (a worker, a cache).
#[cfg(test)]
pub fn started(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Shared>(state_id()))
        .is_some_and(|s| s.lock().is_ok_and(|s| s.worker.is_some()))
}

/// Tests: whether a paragraph has come back from the worker, or the checker
/// failed to start.
#[cfg(test)]
pub fn checked(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Shared>(state_id()))
        .is_some_and(|s| {
            s.lock()
                .is_ok_and(|s| s.failed || !s.cache.results.is_empty())
        })
}

/// Tests: how many times a whole text was hashed.
#[cfg(test)]
pub fn hashes(ctx: &egui::Context) -> usize {
    ctx.data(|d| d.get_temp::<Shared>(state_id()))
        .map_or(0, |s| s.lock().map_or(0, |s| s.hashes))
}

/// Tests: a checker that flags "teh" and suggests "the".
#[cfg(test)]
pub fn flag_teh() -> Result<Box<dyn Checker>, String> {
    struct Teh;
    impl Checker for Teh {
        fn check(&mut self, text: &str) -> Result<Vec<Range<usize>>, String> {
            Ok(text
                .match_indices("teh")
                .map(|(i, w)| i..i + w.len())
                .collect())
        }
        fn suggest(&mut self, _: &str) -> Result<Vec<String>, String> {
            Ok(vec!["the".into(), "tech".into()])
        }
        fn add(&mut self, _: &str) -> Result<(), String> {
            Ok(())
        }
    }
    Ok(Box::new(Teh))
}

impl Spell {
    /// The entry for `text`, hashed and masked only when its galley is new.
    fn doc(&mut self, galley: Option<&Arc<egui::Galley>>, text: &str) -> usize {
        if let Some(g) = galley
            && let Some(i) =
                (self.docs.iter()).position(|d| std::ptr::eq(d.galley.as_ptr(), Arc::as_ptr(g)))
        {
            return i;
        }
        self.hashes += 1;
        let key = hash(text);
        let weak = galley.map_or_else(Weak::new, Arc::downgrade);
        if let Some(i) = self.docs.iter().position(|d| d.key == key) {
            self.docs[i].galley = weak;
            return i;
        }
        if self.docs.len() >= 4 {
            self.docs.remove(0);
        }
        self.docs.push(Doc {
            key,
            galley: weak,
            paras: Arc::new(paragraphs(text)),
            marks: Vec::new(),
            version: None,
        });
        self.docs.len() - 1
    }

    /// Tests: the paragraphs of `text`, now the newest editor's.
    #[cfg(test)]
    fn paras(&mut self, text: &str) -> Arc<Vec<Para>> {
        let i = self.doc(None, text);
        self.docs[i].paras.clone()
    }

    /// Drops the worker; whatever it was sent will go to the next one.
    fn stop(&mut self) {
        self.worker = None;
        self.cache.pending.clear();
    }

    /// Starts over when `spell_language` changed: the old checker, its
    /// results and a failed start belong to the old language.
    fn follow(&mut self, lang: &Option<String>) {
        if self.lang == *lang {
            return;
        }
        self.lang = lang.clone();
        self.stop();
        self.cache.clear();
        (self.failed, self.said) = (false, false);
    }

    /// Takes the worker's replies; results for text no editor shows any more
    /// are dropped.
    fn drain(&mut self) {
        let Some(w) = &self.worker else { return };
        let replies: Vec<Reply> = w.replies.try_iter().collect();
        for r in replies {
            match r {
                Reply::Checked(h, found) => {
                    let live = self.docs.iter().flat_map(|d| d.paras.iter());
                    self.cache.receive(h, found, live);
                }
                Reply::Suggested(w, s) => {
                    self.suggestions.insert(w, s);
                }
                Reply::Failed(e) => {
                    self.status.get_or_insert(e);
                }
                Reply::Unavailable(e) => {
                    self.status.get_or_insert(e);
                    self.failed = true;
                    self.stop();
                    return;
                }
            }
        }
        if self.cache.results.len() > 4096 {
            self.cache
                .prune(self.docs.iter().flat_map(|d| d.paras.iter()));
        }
    }

    /// Shows the status line, once until the setting is turned on again.
    fn say(&mut self, ctx: &egui::Context, env: &mut Env) {
        if let Some(msg) = self.status.take()
            && !std::mem::replace(&mut self.said, true)
        {
            env.toast.show(ctx, msg);
        }
    }
}

type Shared = Arc<Mutex<Spell>>;

fn state_id() -> egui::Id {
    egui::Id::unique("spell-check")
}

fn state(ctx: &egui::Context) -> Shared {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Shared>(state_id()).clone())
}

/// Checks and marks the words in view of a document editor (Source, Live and
/// editable Read; inert Read has no editor). With the setting off, the
/// worker is dropped and nothing else runs.
pub fn mark_editor(ui: &egui::Ui, out: &TextEditOutput, text: &str, env: &mut Env) {
    let ctx = ui.ctx();
    if !env.settings.spell_check {
        if let Some(s) = ctx.data(|d| d.get_temp::<Shared>(state_id()))
            && let Ok(mut s) = s.lock()
        {
            s.stop();
            (s.failed, s.said) = (false, false);
            s.docs.clear();
        }
        return;
    }
    let shared = state(ctx);
    let Ok(mut guard) = shared.lock() else { return };
    let s = &mut *guard;
    s.follow(&env.settings.spell_language);
    if s.worker.is_none() && !s.failed {
        let lang = s.lang.clone();
        let opener = s.opener;
        let open = move || opener.map_or_else(|| open_system(lang), |f| f());
        let wake = ctx.clone();
        match spawn(open, move || wake.request_repaint()) {
            Ok(w) => s.worker = Some(w),
            Err(e) => {
                s.failed = true;
                s.status = Some(e);
            }
        }
    }
    if s.failed {
        return s.say(ctx, env);
    }
    let i = s.doc(Some(&out.galley), text);
    s.drain();
    s.say(ctx, env);
    let Some(w) = &s.worker else { return };
    let g = &out.galley;
    let view = ui.clip_rect().translate(-out.galley_pos.to_vec2());
    let first = g.cursor_from_pos(view.left_top().to_vec2()).index.0;
    let last = g.cursor_from_pos(view.right_bottom().to_vec2()).index.0;
    let d = &mut s.docs[i];
    for p in s.cache.wanted(&d.paras, first..last) {
        let _ = w.jobs.send(Job::Check(p.hash, p.text.clone()));
    }
    if d.version != Some(s.cache.version) {
        d.marks = s.cache.marks(text, &d.paras, &s.ignored);
        d.version = Some(s.cache.version);
    }
    let caret = (ctx.memory(|m| m.has_focus(out.response.id)))
        .then(|| out.state.cursor.char_range())
        .flatten()
        .map(|r| r.primary.index.0);
    paint(ui, out, &d.marks, caret, first..last, env.pal.spell.0);
}

/// Draws a wave under each mark in `view` (chars) but the one at the caret,
/// near the baseline of each row it covers, as an overlay: never the text's
/// own underline.
fn paint(
    ui: &egui::Ui,
    out: &TextEditOutput,
    marks: &[Mark],
    caret: Option<usize>,
    view: Range<usize>,
    color: egui::Color32,
) {
    let marks = &marks[marks.partition_point(|m| m.chars.end < view.start)..];
    if marks.first().is_none_or(|m| m.chars.start > view.end) {
        return;
    }
    let p = ui.painter();
    let stroke = egui::Stroke::new(1.0, color);
    let origin = out.galley_pos.to_vec2();
    let clip = ui.clip_rect();
    let mut row_start = 0usize;
    let mut next = 0;
    for placed in &out.galley.rows {
        let row_end = row_start + placed.row.char_count_excluding_newline().0;
        let rect = placed.rect().translate(origin);
        if rect.top() > clip.bottom() {
            break;
        }
        let visible = clip.y_range().intersects(rect.y_range());
        while next < marks.len() && marks[next].chars.end <= row_start {
            next += 1;
        }
        let mut k = next;
        while visible && k < marks.len() && marks[k].chars.start < row_end {
            let c = &marks[k].chars;
            k += 1;
            if !shown(c, caret) {
                continue;
            }
            let glyphs = &placed.row.glyphs;
            let from = c.start.max(row_start) - row_start;
            let to = c.end.min(row_end) - row_start;
            let mut drawn = (glyphs[from.min(glyphs.len())..to.min(glyphs.len())].iter())
                .filter(|g| g.advance_width > 0.0);
            if let Some(g0) = drawn.next() {
                let g1 = drawn.next_back().unwrap_or(g0);
                let drop = (g0.font_height * 0.12).max(1.5);
                let y = placed.pos.y + g0.pos.y + drop + origin.y;
                let x0 = placed.pos.x + g0.pos.x + origin.x;
                let x1 = placed.pos.x + g1.pos.x + g1.advance_width + origin.x;
                p.add(egui::Shape::line(wave(x0, x1, y), stroke));
            }
        }
        row_start = row_end + usize::from(placed.ends_with_newline);
    }
}

/// A zigzag from `x0` to `x1` with its crests on `y`: 4 px a period,
/// 1.5 px deep. It is a shape, so it does not depend on its color alone.
fn wave(x0: f32, x1: f32, y: f32) -> Vec<egui::Pos2> {
    let mut out = Vec::new();
    let mut x = x0;
    let mut up = true;
    while x < x1 {
        out.push(egui::pos2(x, if up { y } else { y + 1.5 }));
        x += 2.0;
        up = !up;
    }
    out.push(egui::pos2(x1, if up { y } else { y + 1.5 }));
    out
}

/// The marked word at byte `at` of `text` as the editor last drew it, for the
/// right-click menu, and asks the worker for its suggestions.
pub fn target(ctx: &egui::Context, text: &str, at: usize) -> Option<Range<usize>> {
    let shared = ctx.data(|d| d.get_temp::<Shared>(state_id()))?;
    let s = shared.lock().ok()?;
    let key = hash(text);
    let r = at_word(&s.docs.iter().find(|d| d.key == key)?.marks, at)?;
    let word = text.get(r.clone())?.to_owned();
    if !s.suggestions.contains_key(&word)
        && let Some(w) = &s.worker
    {
        let _ = w.jobs.send(Job::Suggest(word));
    }
    Some(r)
}

/// The mark at byte `at`, its end included: a click on the right half of
/// the last letter lands there, and so does the caret after a typed word.
/// Of two that touch, the later one, which starts at `at`.
fn at_word(marks: &[Mark], at: usize) -> Option<Range<usize>> {
    (marks.iter().rev())
        .find(|m| m.bytes.start <= at && at <= m.bytes.end)
        .map(|m| m.bytes.clone())
}

/// What the menu offers for the marked word: its suggestions, if they have
/// come back.
pub fn suggestions(ctx: &egui::Context, word: &str) -> Vec<String> {
    let Some(shared) = ctx.data(|d| d.get_temp::<Shared>(state_id())) else {
        return Vec::new();
    };
    let Ok(s) = shared.lock() else {
        return Vec::new();
    };
    s.suggestions.get(word).cloned().unwrap_or_default()
}

/// Leaves `word` unmarked for this session; with `add`, the Windows user
/// dictionary learns it too.
pub fn accept(ctx: &egui::Context, word: &str, add: bool) {
    let Some(shared) = ctx.data(|d| d.get_temp::<Shared>(state_id())) else {
        return;
    };
    let Ok(mut s) = shared.lock() else { return };
    s.ignored.insert(word.to_owned());
    s.cache.version += 1;
    if add && let Some(w) = &s.worker {
        let _ = w.jobs.send(Job::Add(word.to_owned()));
    }
    ctx.request_repaint();
}

/// Replaces the word at `r` with `with` as one undo step, the caret after it.
pub fn replace(ctx: &egui::Context, id: egui::Id, text: &mut String, r: Range<usize>, with: &str) {
    if text.get(r.clone()).is_none() {
        return;
    }
    let mut st = TextEditState::load(ctx, id).unwrap_or_default();
    let mut u = st.undoer();
    let before = st.cursor.char_range().unwrap_or_default();
    u.add_undo(&(before, text.clone()));
    let at = text[..r.start].chars().count();
    text.replace_range(r, with);
    let caret = CCursorRange::one(CCursor::new(at + with.chars().count()));
    u.add_undo(&(caret, text.clone()));
    st.set_undoer(u);
    st.cursor.set_char_range(Some(caret));
    st.store(ctx, id);
    crate::text_menu::forget_redo(ctx, id);
}

// One-word documents: a single range is the point.
#[cfg(test)]
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;

    /// Flags every run of letters, so whatever reaches the checker is marked.
    struct Everything;

    impl Checker for Everything {
        fn check(&mut self, text: &str) -> Result<Vec<Range<usize>>, String> {
            let mut out = Vec::new();
            let mut start = None;
            for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
                match (c.is_alphabetic() || c == '\'', start) {
                    (true, None) => start = Some(i),
                    (false, Some(s)) => {
                        out.push(s..i);
                        start = None;
                    }
                    _ => {}
                }
            }
            Ok(out)
        }
        fn suggest(&mut self, _: &str) -> Result<Vec<String>, String> {
            Ok(Vec::new())
        }
        fn add(&mut self, _: &str) -> Result<(), String> {
            Ok(())
        }
    }

    /// Every word the pipeline marks in `text`, the whole document in view.
    fn marked(text: &str) -> Vec<String> {
        let paras = paragraphs(text);
        let mut cache = Cache::default();
        let mut c = Everything;
        let jobs: Vec<Para> = cache
            .wanted(&paras, 0..text.len())
            .into_iter()
            .cloned()
            .collect();
        for p in jobs {
            let found = c.check(&p.text).unwrap();
            cache.receive(p.hash, found, &paras);
        }
        let m = cache.marks(text, &paras, &HashSet::new());
        m.into_iter().map(|m| text[m.bytes].to_owned()).collect()
    }

    #[test]
    fn only_prose_reaches_the_checker() {
        let text = "---\ntitle: frontmatterword\n---\n\n\
            # Headingword\n\n\
            Proseword `inlinecodeword` and [linktextword](https://dest.example/destword) \
            ![alttextword](imagedestword.png) <https://autolinkword.example> \
            mail@emailword.example https://bareurlword.example www.wwwword.example \
            word2digit snake_case camelCase <span>htmlword</span>\n\n\
            ```\nfencedword\n```\n\n    indentedword\n\n\
            [ref]: refdestword.md \"Reftitleword\"\n\n\
            A&nbsp;space\n\n\
            - listword\n\n> quoteword\n\n| cellword | b |\n|---|---|\n| x | y |\n";
        let got = marked(text);
        for want in [
            "Headingword",
            "Proseword",
            "linktextword",
            "alttextword",
            "listword",
            "quoteword",
            "cellword",
        ] {
            assert!(got.iter().any(|w| w == want), "{want} not checked: {got:?}");
        }
        for skip in [
            "frontmatterword",
            "title",
            "inlinecodeword",
            "destword",
            "imagedestword",
            "autolinkword",
            "emailword",
            "bareurlword",
            "wwwword",
            "digit",
            "word",
            "snake",
            "case",
            "camelCase",
            "span",
            "fencedword",
            "indentedword",
            "ref",
            "refdestword",
            "md",
            "Reftitleword",
            "nbsp",
        ] {
            assert!(
                !got.iter().any(|w| w == skip),
                "{skip} was checked: {got:?}"
            );
        }
    }

    #[test]
    fn the_worker_answers_on_its_own_thread_and_reports_a_failed_start() {
        let w = spawn(flag_teh, || {}).unwrap();
        w.jobs.send(Job::Check(7, "a teh b".into())).unwrap();
        w.jobs.send(Job::Suggest("teh".into())).unwrap();
        let wait = std::time::Duration::from_secs(5);
        assert_eq!(
            w.replies.recv_timeout(wait),
            Ok(Reply::Checked(7, vec![2..5]))
        );
        assert_eq!(
            w.replies.recv_timeout(wait),
            Ok(Reply::Suggested(
                "teh".into(),
                vec!["the".into(), "tech".into()]
            ))
        );
        let bad = spawn(|| Err("no dictionary".into()), || {}).unwrap();
        assert_eq!(
            bad.replies.recv_timeout(wait),
            Ok(Reply::Unavailable("no dictionary".into()))
        );
    }

    #[test]
    fn the_worker_caps_suggestions_for_every_platform() {
        struct Many;
        impl Checker for Many {
            fn check(&mut self, _: &str) -> Result<Vec<Range<usize>>, String> {
                Ok(Vec::new())
            }
            fn suggest(&mut self, _: &str) -> Result<Vec<String>, String> {
                Ok((0..8).map(|i| i.to_string()).collect())
            }
            fn add(&mut self, _: &str) -> Result<(), String> {
                Ok(())
            }
        }
        let w = spawn(|| Ok(Box::new(Many) as Box<dyn Checker>), || {}).unwrap();
        w.jobs.send(Job::Suggest("x".into())).unwrap();
        let wait = std::time::Duration::from_secs(5);
        match w.replies.recv_timeout(wait) {
            Ok(Reply::Suggested(_, s)) => assert_eq!(s.len(), SUGGESTIONS),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_mask_keeps_length_and_lines() {
        let text = "a **b** `c` é\n\n```\nx\n```\n";
        let m = mask(text);
        assert_eq!(m.len(), text.len());
        assert_eq!(m.matches('\n').count(), text.matches('\n').count());
    }

    #[test]
    fn paragraphs_split_at_blank_lines_and_skip_empty_ones() {
        let p = paragraphs("one two\nthree\n\n   \n\nfour\n");
        let texts: Vec<&str> = p.iter().map(|p| p.text.trim()).collect();
        assert_eq!(texts, ["one two\nthree", "four"]);
        assert_eq!(p[1].start, "one two\nthree\n\n   \n\n".len());
        // The same words hash the same wherever they sit.
        let q = paragraphs("x\n\nfour\n");
        assert_eq!(q[1].hash, p[1].hash);
    }

    #[test]
    fn only_on_screen_paragraphs_without_a_result_are_sent() {
        let text = "aaa\n\nbbb\n\nccc\n";
        let paras = paragraphs(text);
        let mut cache = Cache::default();
        // Only the middle paragraph is on screen.
        let first: Vec<u64> = cache.wanted(&paras, 5..8).iter().map(|p| p.hash).collect();
        assert_eq!(first, [paras[1].hash]);
        // Sent and not answered: not sent again.
        assert!(cache.wanted(&paras, 5..8).is_empty());
        cache.receive(paras[1].hash, vec![0..3], &paras);
        assert!(cache.wanted(&paras, 0..text.len()).len() == 2);
        assert!(cache.wanted(&paras, 0..text.len()).is_empty());
    }

    #[test]
    fn a_result_for_text_that_changed_is_dropped() {
        let paras = paragraphs("teh cat\n");
        let mut cache = Cache::default();
        let old = cache.wanted(&paras, 0..8)[0].hash;
        // The paragraph is edited before the answer comes back.
        let now = paragraphs("the cat\n");
        cache.receive(old, vec![0..3], &now);
        assert!(cache.marks("the cat\n", &now, &HashSet::new()).is_empty());
        assert!(!cache.results.contains_key(&old));
        // An answer for current text is kept, then pruned once it is gone.
        cache.receive(now[0].hash, vec![4..7], &now);
        let m = cache.marks("the cat\n", &now, &HashSet::new());
        assert_eq!(
            m,
            [Mark {
                bytes: 4..7,
                chars: 4..7
            }]
        );
        cache.prune(&paras);
        assert!(cache.results.is_empty());
    }

    #[test]
    fn ignored_words_are_not_marked() {
        let text = "teh cat teh\n";
        let paras = paragraphs(text);
        let mut cache = Cache::default();
        cache.wanted(&paras, 0..text.len());
        cache.receive(paras[0].hash, vec![0..3, 8..11], &paras);
        let ignored = HashSet::from(["teh".to_owned()]);
        assert!(cache.marks(text, &paras, &ignored).is_empty());
    }

    #[test]
    fn the_word_being_typed_is_not_marked_until_the_caret_leaves_it() {
        // Typing "teh": the caret sits at its end, then inside it.
        let teh = 4..7;
        assert!(!shown(&teh, Some(7)), "caret at the end");
        assert!(!shown(&teh, Some(5)), "caret inside");
        assert!(!shown(&teh, Some(4)), "caret at the start");
        // A space typed, or the caret moved away: now it is marked.
        assert!(shown(&teh, Some(8)));
        assert!(shown(&teh, Some(0)));
        assert!(shown(&teh, None));
    }

    /// A worker whose replies the test sends by hand.
    fn fake(s: &mut Spell) -> Sender<Reply> {
        let (tx, replies) = channel();
        let (jobs, _) = channel();
        s.worker = Some(Worker { jobs, replies });
        tx
    }

    #[test]
    fn a_reply_for_another_editor_on_screen_is_kept() {
        let mut s = Spell::default();
        let tx = fake(&mut s);
        let b = s.paras("preview words\n");
        s.paras("page words\n");
        tx.send(Reply::Checked(b[0].hash, vec![0..7])).unwrap();
        s.drain();
        assert!(s.cache.results.contains_key(&b[0].hash));
    }

    #[test]
    fn a_new_worker_is_sent_what_the_old_one_never_answered() {
        let mut s = Spell::default();
        fake(&mut s);
        let p = s.paras("teh cat\n");
        assert_eq!(s.cache.wanted(&p, 0..8).len(), 1);
        s.stop();
        fake(&mut s);
        assert_eq!(s.cache.wanted(&p, 0..8).len(), 1);
    }

    #[test]
    fn a_new_language_starts_over() {
        let mut s = Spell::default();
        let p = s.paras("teh cat\n");
        s.cache.wanted(&p, 0..8);
        s.cache.results.insert(1, vec![0..3]);
        (s.failed, s.said) = (true, true);
        s.follow(&Some("de-DE".into()));
        assert!(!s.failed && !s.said, "a failed start is tried again");
        assert!(s.cache.results.is_empty() && s.cache.pending.is_empty());
        // The same language again changes nothing.
        s.failed = true;
        s.follow(&Some("de-DE".into()));
        assert!(s.failed);
    }

    #[test]
    fn the_menu_finds_the_word_from_its_last_letter() {
        let m = |r: Range<usize>| Mark {
            bytes: r.clone(),
            chars: r,
        };
        let marks = [m(0..3), m(3..6)];
        assert_eq!(at_word(&marks, 6), Some(3..6), "just after the word");
        assert_eq!(at_word(&marks, 3), Some(3..6), "the one starting there");
        assert_eq!(at_word(&marks, 1), Some(0..3));
        assert_eq!(at_word(&marks, 7), None);
    }
}
