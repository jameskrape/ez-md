//! Single instance (R-F8): the first window listens on a loopback port written to
//! the config dir; a later launch hands its paths over and exits.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Largest request accepted, in bytes; anything longer is dropped unread.
pub const MAX_REQUEST: usize = 64 * 1024;
/// How long either side waits on the other.
const TIMEOUT: Duration = Duration::from_millis(800);
/// The reply to a handoff: "ok " and the token, so a stranger answering on
/// a recorded port is never taken for the window (review 04 N2).
fn ack(token: &str) -> Vec<u8> {
    format!("ok {token}").into_bytes()
}

/// A test or capture run (`EZ_MD_BACKGROUND`, or `EZ_MD_CAPTURE` in debug): the window
/// opens unfocused and off-screen, never joins or raises a running window, and
/// leaves the user's desktop alone (R-E9).
pub fn background() -> bool {
    std::env::var_os("EZ_MD_BACKGROUND").is_some()
        || (cfg!(debug_assertions) && std::env::var_os("EZ_MD_CAPTURE").is_some())
}

/// `instance/instance.port` in the config dir: "<port> <token>". The token
/// lets a process open files in the window, so its folder is the current user's only.
pub fn port_file(dir: &Path) -> PathBuf {
    dir.join("instance").join("instance.port")
}

fn read_port_file(dir: &Path) -> Option<(u16, String)> {
    let s = std::fs::read_to_string(port_file(dir)).ok()?;
    let (port, token) = s.trim().split_once(' ')?;
    Some((port.parse().ok()?, token.to_owned()))
}

/// 128 random bits from the OS-seeded hasher keys; std has no other randomness.
fn new_token() -> String {
    use std::hash::BuildHasher;
    let a = std::collections::hash_map::RandomState::new().hash_one(1u8);
    let b = std::collections::hash_map::RandomState::new().hash_one(2u8);
    format!("{a:016x}{b:016x}")
}

/// What a later launch hands the running window: paths to open and, for a
/// theme comparison (R-T1), its candidates (absolute paths or theme names).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Message {
    pub paths: Vec<PathBuf>,
    pub compare: Vec<String>,
}

/// Marks a compare candidate line. No absolute path starts with it, so a
/// request from an older launch (paths only) reads the same (R-T1).
const COMPARE: &str = "compare=";

/// Tries to give `paths` (absolute) to a running window. True when it took them;
/// false when there is no running window (no port file, a stale one, no answer).
#[cfg(test)]
pub fn hand_off(dir: &Path, paths: &[PathBuf]) -> bool {
    send(
        dir,
        &Message {
            paths: paths.to_vec(),
            compare: Vec::new(),
        },
    )
}

/// `hand_off` for a whole message: one line per path, then one `compare=` line
/// per candidate.
pub fn send(dir: &Path, m: &Message) -> bool {
    let Some((port, token)) = read_port_file(dir) else {
        return false;
    };
    // The running window holds the lock: when it can be taken, the port file
    // is stale and the connect would only wait (review 04 N1).
    if crate::recovery::take_lock(&lock_file(dir)).is_some() {
        return false;
    }
    let mut msg = format!("{token}\n");
    for p in &m.paths {
        // A path that is not Unicode cannot be sent; the caller opens it itself
        // (review 04 N4).
        let Some(s) = p.to_str() else {
            return false;
        };
        msg.push_str(s);
        msg.push('\n');
    }
    for c in &m.compare {
        if c.contains(['\n', '\r']) {
            return false;
        }
        msg.push_str(&format!("{COMPARE}{c}\n"));
    }
    let addr = (Ipv4Addr::LOCALHOST, port).into();
    let Ok(mut s) = TcpStream::connect_timeout(&addr, TIMEOUT) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(TIMEOUT * 3));
    let _ = s.set_write_timeout(Some(TIMEOUT));
    if s.write_all(msg.as_bytes()).is_err() || s.shutdown(Shutdown::Write).is_err() {
        return false;
    }
    let want = ack(&token);
    let mut reply = vec![0u8; want.len()];
    s.read_exact(&mut reply).is_ok() && reply == want
}

/// What `main` does about other windows.
pub enum Join {
    /// A running window took the paths: this process ends.
    HandedOff,
    /// This process runs a window, listening for later launches when it has a server.
    Run(Option<Server>),
}

/// Single instance (R-F8) as one decision. A background run (R-E9) neither hands
/// off to nor listens as the running window, so a test never joins or raises it.
pub fn join_or_listen(dir: Option<&Path>, m: &Message, background: bool) -> Join {
    if background {
        return Join::Run(None);
    }
    let Some(dir) = dir else {
        return Join::Run(None);
    };
    if send(dir, m) {
        return Join::HandedOff;
    }
    Join::Run(listen(dir).ok())
}

/// The first window's listener.
pub struct Server {
    listener: TcpListener,
    pub token: String,
    /// Held while the window runs, so later launches know it is alive.
    lock: Option<std::fs::File>,
}

fn lock_file(dir: &Path) -> PathBuf {
    dir.join("instance.lock")
}

/// Becomes the running instance: binds a loopback port and records it.
pub fn listen(dir: &Path) -> std::io::Result<Server> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let token = new_token();
    let port = listener.local_addr()?.port();
    std::fs::create_dir_all(dir)?;
    crate::recovery::private_dir(&dir.join("instance"))?;
    let lock = crate::recovery::take_lock(&lock_file(dir));
    crate::doc::write_atomic(&port_file(dir), format!("{port} {token}").as_bytes())?;
    Ok(Server {
        listener,
        token,
        lock,
    })
}

impl Server {
    /// Serves requests on a thread, calling `on_paths` for each valid one.
    /// Each connection gets its own short-lived thread with a total deadline, at
    /// most `MAX_CLIENTS` at once, so a slow client cannot hold the door (review
    /// 04 S3); connections beyond that are dropped.
    /// `on_paths` says whether the window took them; only then is "ok" sent
    /// (review 04 N3).
    pub fn spawn(self, on_paths: impl Fn(Message) -> bool + Send + Sync + 'static) {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let on_paths = Arc::new(on_paths);
        let token: Arc<str> = self.token.into();
        let busy = Arc::new(AtomicUsize::new(0));
        let lock = self.lock;
        std::thread::spawn(move || {
            let _held = lock;
            for stream in self.listener.incoming().flatten() {
                if busy.fetch_add(1, Ordering::SeqCst) >= MAX_CLIENTS {
                    busy.fetch_sub(1, Ordering::SeqCst);
                    continue;
                }
                let (on_paths, token, busy) = (on_paths.clone(), token.clone(), busy.clone());
                std::thread::spawn(move || {
                    if let Some((mut s, m)) = read_request(stream, &token)
                        && on_paths(m)
                    {
                        let _ = s.write_all(&ack(&token));
                    }
                    busy.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
    }
}

/// Connections served at once.
const MAX_CLIENTS: usize = 8;

/// Reads and checks one request: loopback peer, our token, at most `MAX_REQUEST`
/// bytes of UTF-8, absolute paths only. Anything else is dropped without a reply.
fn read_request(mut s: TcpStream, token: &str) -> Option<(TcpStream, Message)> {
    if !s.peer_addr().ok()?.ip().is_loopback() {
        return None;
    }
    // One deadline for the whole request, not per read (review 04 S3).
    let deadline = std::time::Instant::now() + TIMEOUT;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let left = deadline.checked_duration_since(std::time::Instant::now())?;
        s.set_read_timeout(Some(left.max(Duration::from_millis(1))))
            .ok()?;
        match s.read(&mut chunk).ok()? {
            0 => break,
            n => buf.extend_from_slice(&chunk[..n]),
        }
        if buf.len() > MAX_REQUEST {
            return None;
        }
    }
    let text = String::from_utf8(buf).ok()?;
    let mut lines = text.lines();
    if lines.next()? != token {
        return None;
    }
    let mut m = Message::default();
    for l in lines.filter(|l| !l.is_empty()) {
        match l.strip_prefix(COMPARE) {
            Some(c) => m.compare.push(c.to_owned()),
            None => m.paths.push(PathBuf::from(l)),
        }
    }
    let compare_ok = m.compare.is_empty()
        || ((crate::compare::MIN..=crate::compare::MAX).contains(&m.compare.len())
            && m.compare.iter().all(|c| !c.trim().is_empty()));
    if !compare_ok || m.paths.iter().any(|p| !p.is_absolute()) {
        return None;
    }
    Some((s, m))
}

/// Removes the port file if it is still ours, so a later launch does not knock on
/// a closed port.
pub fn release(dir: &Path, token: &str) {
    if read_port_file(dir).is_some_and(|(_, t)| t == token) {
        let _ = std::fs::remove_file(port_file(dir));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes a port file by hand, as a crashed or foreign run would leave it.
    fn put_port(dir: &Path, text: impl AsRef<[u8]>) {
        std::fs::create_dir_all(port_file(dir).parent().unwrap()).unwrap();
        std::fs::write(port_file(dir), text).unwrap();
    }

    /// The port file holds the token that lets a process open files in the
    /// window, so it sits in a folder only its owner can read.
    #[test]
    fn the_token_sits_in_a_private_folder() {
        let dir = tempfile::tempdir().unwrap();
        let _server = listen(dir.path()).unwrap();
        let held = port_file(dir.path());
        assert!(held.is_file());
        assert_eq!(held.parent(), Some(dir.path().join("instance").as_path()));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(held.parent().unwrap())
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o077, 0, "{mode:o}");
        }
    }

    /// Review 04 N1: with no window running, a stale port file costs no
    /// connect attempt, so a start is not held up.
    #[test]
    fn a_stale_port_file_is_skipped_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let port = {
            let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            l.local_addr().unwrap().port()
        };
        put_port(dir.path(), format!("{port} token"));
        let t = std::time::Instant::now();
        assert!(!hand_off(dir.path(), &[]));
        // Half a connect timeout: an attempt would cost the whole of it,
        // while a loaded test machine can take over 100 ms for the check.
        assert!(t.elapsed() < TIMEOUT / 2, "{:?}", t.elapsed());
        // With a live window the lock is held and the handoff goes through.
        let server = listen(dir.path()).unwrap();
        server.spawn(|_| true);
        assert!(hand_off(dir.path(), &[]));
    }
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::sync::mpsc;
    use std::time::Duration;

    /// Review 04 N2: another program on the recorded port that answers a
    /// bare "ok" is not taken for the window; the reply must carry the token.
    #[test]
    fn a_bare_ok_from_a_stranger_is_not_a_handoff() {
        let dir = tempfile::tempdir().unwrap();
        let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = l.local_addr().unwrap().port();
        put_port(dir.path(), format!("{port} secret"));
        // As if a window held the lock, so the port is tried.
        let _held = crate::recovery::take_lock(&lock_file(dir.path())).unwrap();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = l.accept() {
                let mut buf = [0u8; 256];
                let _ = s.read(&mut buf);
                let _ = s.write_all(b"ok");
            }
        });
        assert!(!hand_off(dir.path(), &[]), "a stranger's \"ok\" was taken");
    }

    /// Review 04 N3: "ok" means the window took the paths; one that is
    /// closing (its receiver gone) does not answer, so the launch opens them.
    #[test]
    fn ok_only_once_the_window_has_the_paths() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, rx) = mpsc::channel::<Message>();
        drop(rx);
        listen(dir.path())
            .unwrap()
            .spawn(move |m| tx.send(m).is_ok());
        let p = std::env::temp_dir().join("x.md");
        assert!(
            !hand_off(dir.path(), &[p]),
            "acknowledged paths nobody took"
        );
    }

    fn serve(dir: &Path) -> mpsc::Receiver<Vec<PathBuf>> {
        let (tx, rx) = mpsc::channel();
        listen(dir)
            .unwrap()
            .spawn(move |m| tx.send(m.paths).is_ok());
        rx
    }

    fn serve_messages(dir: &Path) -> mpsc::Receiver<Message> {
        let (tx, rx) = mpsc::channel();
        listen(dir).unwrap().spawn(move |m| tx.send(m).is_ok());
        rx
    }

    #[test]
    fn a_compare_request_travels_with_its_document_and_bad_ones_are_dropped() {
        let tmp = tempfile::tempdir().unwrap();
        let rx = serve_messages(tmp.path());
        let (_, token) = read_port_file(tmp.path()).unwrap();
        let m = Message {
            paths: vec![abs(tmp.path(), "notes.md")],
            compare: vec![
                abs(tmp.path(), "a b.json").display().to_string(),
                "Dracula".into(),
            ],
        };
        assert!(send(tmp.path(), &m));
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), m);
        // A plain launch is still just paths.
        assert!(hand_off(tmp.path(), &[]));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(3)).unwrap(),
            Message::default()
        );
        // One candidate, four, or an empty one: dropped without a reply.
        for body in [
            "compare=Dark\n",
            "compare=a\ncompare=b\ncompare=c\ncompare=d\n",
            "compare=\ncompare=Dark\n",
        ] {
            assert!(raw(tmp.path(), format!("{token}\n{body}").as_bytes()).is_empty());
        }
        assert!(rx.try_recv().is_err(), "nothing was opened");
        // A name that would break the line format is never sent.
        let bad = Message {
            compare: vec!["a\nb".into(), "Dark".into()],
            ..Message::default()
        };
        assert!(!send(tmp.path(), &bad));
    }

    fn abs(dir: &Path, name: &str) -> PathBuf {
        dir.join(name)
    }

    /// Sends raw bytes the way a hostile or broken client might; returns the reply.
    fn raw(dir: &Path, bytes: &[u8]) -> Vec<u8> {
        let (port, _) = read_port_file(dir).unwrap();
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let _ = s.write_all(bytes);
        let _ = s.shutdown(std::net::Shutdown::Write);
        let mut out = Vec::new();
        let _ = s.read_to_end(&mut out);
        out
    }

    #[test]
    fn second_launch_hands_its_paths_to_the_first() {
        let tmp = tempfile::tempdir().unwrap();
        let rx = serve(tmp.path());
        let paths = vec![abs(tmp.path(), "a.md"), abs(tmp.path(), "b c.md")];
        assert!(hand_off(tmp.path(), &paths));
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), paths);
        // No paths still counts: the running window just comes forward.
        assert!(hand_off(tmp.path(), &[]));
        assert!(rx.recv_timeout(Duration::from_secs(3)).unwrap().is_empty());
    }

    #[test]
    fn no_port_file_means_no_instance() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(!hand_off(tmp.path(), &[]));
    }

    #[test]
    fn stale_port_file_means_no_instance() {
        let tmp = tempfile::tempdir().unwrap();
        // Take a port, then free it so nothing listens there.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        put_port(tmp.path(), format!("{port} deadbeef"));
        let t = std::time::Instant::now();
        assert!(!hand_off(tmp.path(), &[abs(tmp.path(), "a.md")]));
        assert!(t.elapsed() < Duration::from_secs(3));
        put_port(tmp.path(), "garbage");
        assert!(!hand_off(tmp.path(), &[]));
    }

    #[test]
    fn garbage_wrong_token_relative_and_oversized_requests_are_ignored() {
        let tmp = tempfile::tempdir().unwrap();
        let rx = serve(tmp.path());
        let (_, token) = read_port_file(tmp.path()).unwrap();
        let good = abs(tmp.path(), "a.md");

        assert!(raw(tmp.path(), b"\xff\xfe\x00 nonsense").is_empty());
        assert!(
            raw(
                tmp.path(),
                format!("wrong\n{}\n", good.display()).as_bytes()
            )
            .is_empty()
        );
        assert!(raw(tmp.path(), format!("{token}\nrelative.md\n").as_bytes()).is_empty());
        let mut big = format!("{token}\n").into_bytes();
        big.resize(MAX_REQUEST + 10, b'a');
        assert!(raw(tmp.path(), &big).is_empty());
        assert!(rx.try_recv().is_err(), "nothing was opened");

        // The listener survives all of it.
        assert!(hand_off(tmp.path(), std::slice::from_ref(&good)));
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), vec![good]);
    }

    #[test]
    fn a_trickling_client_cannot_hold_the_listener() {
        let tmp = tempfile::tempdir().unwrap();
        let rx = serve(tmp.path());
        let (port, _) = read_port_file(tmp.path()).unwrap();
        let mut slow = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let trickle = std::thread::spawn(move || {
            // One byte every 0.3 s, well inside any per-read timeout, for 4 s.
            for _ in 0..13 {
                if slow.write_all(b"a").is_err() {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(300));
            }
            let mut b = [0u8; 1];
            slow.set_read_timeout(Some(Duration::from_millis(200)))
                .unwrap();
            // Dropped by the server: reads end (0 bytes or an error).
            !matches!(slow.read(&mut b), Ok(1..))
        });
        std::thread::sleep(Duration::from_millis(200));
        let good = tmp.path().join("a.md");
        let t = std::time::Instant::now();
        assert!(hand_off(tmp.path(), std::slice::from_ref(&good)));
        assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), vec![good]);
        assert!(trickle.join().unwrap(), "the slow client was dropped");
    }

    #[cfg(unix)]
    #[test]
    fn a_path_that_cannot_be_sent_is_not_a_handoff() {
        use std::os::unix::ffi::OsStrExt;
        let tmp = tempfile::tempdir().unwrap();
        let _rx = serve(tmp.path());
        let bad = tmp.path().join(std::ffi::OsStr::from_bytes(b"bad\xff.md"));
        assert!(!hand_off(tmp.path(), &[bad]));
    }

    #[cfg(windows)]
    #[test]
    fn a_path_that_cannot_be_sent_is_not_a_handoff() {
        use std::os::windows::ffi::OsStringExt;
        let tmp = tempfile::tempdir().unwrap();
        let _rx = serve(tmp.path());
        // An unpaired surrogate: a legal Windows file name that is not Unicode.
        let name = std::ffi::OsString::from_wide(&[0xD800, b'a' as u16]);
        let bad = tmp.path().join(name);
        assert!(!hand_off(tmp.path(), &[bad]));
    }

    #[test]
    fn a_background_run_never_joins_or_replaces_the_running_window() {
        let tmp = tempfile::tempdir().unwrap();
        let rx = serve(tmp.path());
        let before = std::fs::read_to_string(port_file(tmp.path())).unwrap();
        let paths = Message {
            paths: vec![tmp.path().join("a.md")],
            ..Message::default()
        };
        match join_or_listen(Some(tmp.path()), &paths, true) {
            Join::Run(None) => {}
            Join::Run(Some(_)) => panic!("a background run must not listen"),
            Join::HandedOff => panic!("a background run must not hand off"),
        }
        assert!(rx.recv_timeout(Duration::from_millis(500)).is_err());
        assert_eq!(
            std::fs::read_to_string(port_file(tmp.path())).unwrap(),
            before
        );
        // A normal run hands off to it.
        assert!(matches!(
            join_or_listen(Some(tmp.path()), &paths, false),
            Join::HandedOff
        ));
        // With nobody running, a normal run becomes the listener.
        let empty = tempfile::tempdir().unwrap();
        assert!(matches!(
            join_or_listen(Some(empty.path()), &paths, false),
            Join::Run(Some(_))
        ));
        assert!(matches!(
            join_or_listen(None, &paths, false),
            Join::Run(None)
        ));
    }

    #[test]
    fn release_removes_only_our_port_file() {
        let tmp = tempfile::tempdir().unwrap();
        let server = listen(tmp.path()).unwrap();
        let token = server.token.clone();
        release(tmp.path(), "someone else");
        assert!(port_file(tmp.path()).exists());
        release(tmp.path(), &token);
        assert!(!port_file(tmp.path()).exists());
    }
}
