//! Things the user keeps: to-dos, own events, screen time. Plain JSON files, written atomically.
use crate::date::Date;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, SendError, Sender};
use std::sync::{Mutex, OnceLock};

static FILE_ID: AtomicU64 = AtomicU64::new(0);
static UNREADABLE: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();

fn unreadable() -> &'static Mutex<HashSet<PathBuf>> {
    UNREADABLE.get_or_init(Default::default)
}

/// Reserve a new file beside the destination without clobbering another writer.
fn reserve(path: &Path, extension: &str) -> std::io::Result<(PathBuf, std::fs::File)> {
    loop {
        let id = FILE_ID.fetch_add(1, Ordering::Relaxed);
        let candidate = path.with_extension(format!("{}.{extension}.{id}", std::process::id()));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&candidate) {
            Ok(file) => return Ok((candidate, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

/// Keep a copy of invalid content without replacing an earlier backup.
fn keep_bad(path: &Path) {
    let Ok(mut source) = std::fs::File::open(path) else { return };
    let first = path.with_extension("bad");
    let target = match std::fs::OpenOptions::new().write(true).create_new(true).open(&first) {
        Ok(file) => (first, file),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => match reserve(path, "bad") {
            Ok(pair) => pair,
            Err(_) => return,
        },
        Err(_) => return,
    };
    let (name, mut file) = target;
    if std::io::copy(&mut source, &mut file).and_then(|_| file.sync_all()).is_err() {
        drop(file);
        let _ = std::fs::remove_file(name);
    }
}

/// One try at a file: its text, or `None` if there is no such file.
fn attempt(path: &Path) -> std::io::Result<Option<String>> {
    let b = match std::fs::read(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            unreadable().lock().unwrap().remove(path);
            return Ok(None);
        }
        b => b?,
    };
    unreadable().lock().unwrap().remove(path);
    if let Some(b) = b.strip_prefix(&[0xff, 0xfe]) {
        // What Notepad calls Unicode.
        return Ok(Some(String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>())));
    }
    let b = b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&b);
    if std::str::from_utf8(b).is_err() {
        keep_bad(path);
    }
    Ok(Some(String::from_utf8_lossy(b).into_owned()))
}

/// The text of a file, or `None` if there is no such file. What the program cannot read it would
/// replace with the next save, so a file that is busy is tried again, and one that is not proper
/// text is copied to `.bad` first.
pub fn read(path: &Path) -> Option<String> {
    for wait in [0, 50, 150, 400, 900] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        if let Ok(text) = attempt(path) {
            return text;
        }
    }
    // An inaccessible file may still be valid. Leave it untouched, until `recover` gets at it.
    unreadable().lock().unwrap().insert(path.to_path_buf());
    None
}

fn parsed<T: DeserializeOwned + Default>(path: &Path, text: &str) -> T {
    serde_json::from_str(text).unwrap_or_else(|_| {
        keep_bad(path);
        T::default()
    })
}
/// Reads a file, or gives the default. A file that makes no sense is kept as `.bad`.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    read(path).map_or_else(T::default, |text| parsed(path, &text))
}

/// Whether this file could not be read. Nothing is written to it until `recover` has.
pub fn locked(path: &Path) -> bool {
    unreadable().lock().unwrap().contains(path)
}
/// What is in a file that could not be read before, once it can be. Does not wait. From then on it can be written
/// again, so whoever asks must put this together with what there is by now.
pub fn recover<T: DeserializeOwned + Default>(path: &Path) -> Option<T> {
    recover_text(path).map(|text| parsed(path, &text))
}
pub fn recover_text(path: &Path) -> Option<String> {
    if !locked(path) {
        return None;
    }
    attempt(path).ok().flatten()
}

pub fn save<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    write_atomic(path, serde_json::to_string_pretty(value)?.as_bytes())
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if unreadable().lock().unwrap().contains(path) {
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "Reload the unreadable file before saving"));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Do not replace an existing file that could not be read during startup.
    match std::fs::File::open(path) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let (tmp, mut file) = reserve(path, "tmp")?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}

/// Writes files one after the other on a thread of its own, so that nothing on the screen waits for the disk.
pub struct Writer(Sender<Job>);
enum Job {
    Write(PathBuf, Vec<u8>),
    /// Says when everything before it is done.
    Done(Sender<Vec<PathBuf>>),
}
impl Writer {
    /// `failed` hears, on that thread, which file could not be written.
    pub fn new(failed: impl Fn(&Path) + Send + 'static) -> Writer {
        let (to, jobs) = channel();
        // Without the thread `write` does it by itself.
        let _ = std::thread::Builder::new().name("writer".into()).spawn(move || {
            let mut errors = HashSet::new();
            for job in jobs {
                match job {
                    Job::Write(path, bytes) => {
                        if write_atomic(&path, &bytes).is_err() {
                            errors.insert(path.clone());
                            failed(&path);
                        } else {
                            errors.remove(&path);
                        }
                    }
                    Job::Done(to) => drop(to.send(errors.iter().cloned().collect())),
                }
            }
        });
        Writer(to)
    }
    /// An error here is one of the disk too: there was no thread to leave it to.
    pub fn write(&self, path: PathBuf, bytes: Vec<u8>) -> std::io::Result<()> {
        match self.0.send(Job::Write(path, bytes)) {
            Err(SendError(Job::Write(path, bytes))) => write_atomic(&path, &bytes),
            _ => Ok(()),
        }
    }
    pub fn save<T: Serialize>(&self, path: PathBuf, value: &T) -> std::io::Result<()> {
        self.write(path, serde_json::to_vec_pretty(value)?)
    }
    /// Wait until everything is written. For the end of the program.
    pub fn finish(&self) -> Result<(), Vec<PathBuf>> {
        let (to, done) = channel();
        if self.0.send(Job::Done(to)).is_ok() {
            return match done.recv() {
                Ok(paths) if paths.is_empty() => Ok(()),
                Ok(paths) => Err(paths),
                Err(_) => Err(Vec::new()),
            };
        }
        Err(Vec::new())
    }
}
impl Drop for Writer {
    /// Also after a panic nothing that was to be written is lost.
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

/// A timer that outlives a restart of the program.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeptTimer {
    pub total: i64,
    /// Milliseconds that were left when it was written down.
    pub left: i64,
    /// That moment, in seconds since 1970.
    pub at: i64,
    pub paused: bool,
    pub focus: bool,
}
impl KeptTimer {
    /// Milliseconds left now, if it still runs.
    pub fn now(&self, utc: i64) -> Option<i64> {
        let gone = if self.paused { 0 } else { (utc - self.at).max(0) * 1000 };
        Some(self.left - gone).filter(|l| self.total > 0 && *l > 0)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Todo {
    pub text: String,
    pub done: bool,
    pub day: Date,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnEvent {
    pub title: String,
    pub start: i64,
    /// Said to be at that time. Without one an event is kept at midnight.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub timed: bool,
}
impl OwnEvent {
    pub fn has_time(&self) -> bool {
        self.timed || crate::date::minutes(self.start) != 0
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ScreenTime {
    /// Day → app → seconds.
    pub days: BTreeMap<String, BTreeMap<String, i64>>,
}

impl ScreenTime {
    /// Adds up what was counted in two places.
    pub fn absorb(&mut self, old: ScreenTime) {
        for (day, apps) in old.days {
            let mine = self.days.entry(day).or_default();
            for (app, secs) in apps {
                *mine.entry(app).or_default() += secs;
            }
        }
    }
    pub fn add(&mut self, day: Date, app: &str, secs: i64) {
        *self.days.entry(day.key()).or_default().entry(app.to_string()).or_default() += secs;
        let oldest = day.add(-60).key();
        self.days.retain(|k, _| *k >= oldest);
    }
    pub fn total(&self, day: Date) -> i64 {
        self.days.get(&day.key()).map_or(0, |d| d.values().sum())
    }
    pub fn top(&self, day: Date, n: usize) -> Vec<(String, i64)> {
        let mut v: Vec<_> = self.days.get(&day.key()).into_iter().flatten().map(|(a, s)| (a.clone(), *s)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v.truncate(n);
        v
    }
}

/// Smooth is removed and the settings stay: what nobody would miss goes, copies of what is elsewhere and notes of the program to itself.
pub fn forget(dir: &Path) {
    for f in ["claude.json", "crash.txt", "update.json", "timer.json"] {
        let _ = std::fs::remove_file(dir.join(f));
    }
    let _ = std::fs::remove_dir_all(dir.join("calendars"));
    // Only goes if nothing is left in it.
    let _ = std::fs::remove_dir(dir);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simultaneous_files_with_the_same_stem_do_not_share_a_temporary() {
        let dir = std::env::temp_dir().join(format!("smooth-atomic-{}", std::process::id()));
        let gate = std::sync::Arc::new(std::sync::Barrier::new(2));
        let mut threads = Vec::new();
        for extension in ["json", "toml"] {
            let (dir, gate) = (dir.clone(), gate.clone());
            threads.push(std::thread::spawn(move || {
                let mut errors = Vec::new();
                for _ in 0..12 {
                    gate.wait();
                    let result = write_atomic(&dir.join(format!("same.{extension}")), extension.as_bytes());
                    gate.wait();
                    if let Err(error) = result {
                        errors.push(error);
                    }
                }
                errors
            }));
        }
        for thread in threads {
            assert!(thread.join().unwrap().is_empty());
        }
        assert_eq!(std::fs::read(dir.join("same.json")).unwrap(), b"json");
        assert_eq!(std::fs::read(dir.join("same.toml")).unwrap(), b"toml");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(windows)]
    #[test]
    fn inaccessible_files_are_neither_moved_nor_overwritten() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("smooth-locked-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("data.json");
        std::fs::write(&path, b"valid").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(4).open(&path).unwrap();
        assert!(read(&path).is_none());
        assert!(path.exists() && !path.with_extension("bad").exists());
        assert!(write_atomic(&path, b"replacement").is_err());
        drop(held);
        assert_eq!(std::fs::read(&path).unwrap(), b"valid");
        assert!(write_atomic(&path, b"replacement").is_err());
        assert_eq!(read(&path).as_deref(), Some("valid"));
        write_atomic(&path, b"replacement").unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }
    #[cfg(windows)]
    #[test]
    fn a_file_that_was_busy_is_found_again() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("smooth-again-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("data.json");
        std::fs::write(&path, "[1, 2]").unwrap();
        assert_eq!(recover::<Vec<i32>>(&path), None, "nothing was wrong with it");
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        assert!(load::<Vec<i32>>(&path).is_empty() && locked(&path));
        assert_eq!(recover::<Vec<i32>>(&path), None, "still busy");
        assert!(locked(&path) && write_atomic(&path, b"[3]").is_err());
        drop(held);
        assert_eq!(recover::<Vec<i32>>(&path), Some(vec![1, 2]));
        assert!(!locked(&path));
        write_atomic(&path, b"[1, 2, 3]").unwrap();
        assert_eq!(recover::<Vec<i32>>(&path), None, "only once");
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn screen_time_of_two_readings_adds_up() {
        let d = Date::new(2026, 12, 24);
        let (mut a, mut b) = (ScreenTime::default(), ScreenTime::default());
        a.add(d, "Edge", 60);
        b.add(d, "Edge", 30);
        b.add(d.add(-1), "Notepad", 5);
        a.absorb(b);
        assert_eq!((a.total(d), a.total(d.add(-1))), (90, 5));
    }
    #[test]
    fn the_last_of_many_writes_stays() {
        let dir = std::env::temp_dir().join(format!("smooth-writer-{}", std::process::id()));
        let (to, failed) = channel();
        let w = Writer::new(move |p| to.send(p.to_path_buf()).unwrap());
        for n in 0..20 {
            w.save(dir.join("a.json"), &n).unwrap();
        }
        w.write(dir.join("b.txt"), b"b".to_vec()).unwrap();
        w.finish().unwrap();
        assert_eq!(load::<i32>(&dir.join("a.json")), 19);
        assert_eq!(read(&dir.join("b.txt")).as_deref(), Some("b"));
        assert!(failed.try_recv().is_err());
        // A file cannot be the folder of another.
        let bad = dir.join("b.txt").join("c.json");
        w.save(bad.clone(), &1).unwrap();
        assert_eq!(w.finish(), Err(vec![bad.clone()]));
        assert_eq!(failed.try_recv(), Ok(bad));
        // Going away waits too.
        w.save(dir.join("a.json"), &7).unwrap();
        drop(w);
        assert_eq!(load::<i32>(&dir.join("a.json")), 7);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn midnight_is_a_time_when_it_was_said() {
        let old: OwnEvent = serde_json::from_str(r#"{"title":"Birthday","start":86400}"#).unwrap();
        assert!(!old.has_time(), "older versions kept those without a time at midnight");
        assert!(OwnEvent { timed: true, ..old.clone() }.has_time() && OwnEvent { start: 86460, ..old.clone() }.has_time());
        assert!(!serde_json::to_string(&old).unwrap().contains("timed"));
    }
    #[test]
    fn a_timer_goes_on() {
        let t = KeptTimer { total: 600, left: 90_000, at: 1000, paused: false, focus: true };
        assert_eq!((t.now(1002), t.now(990), t.now(1090)), (Some(88_000), Some(90_000), None));
        assert_eq!(KeptTimer { paused: true, ..t }.now(5000), Some(90_000));
        assert_eq!(KeptTimer::default().now(0), None);
    }
    #[test]
    fn forgets_only_what_is_not_the_users() {
        let dir = std::env::temp_dir().join(format!("smooth-forget-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("calendars")).unwrap();
        for f in ["claude.json", "crash.txt", "update.json", "calendars/a.ics", "config.toml", "todos.json"] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        forget(&dir);
        let mut left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["config.toml", "todos.json"]);
        left.iter().for_each(|f| std::fs::remove_file(dir.join(f)).unwrap());
        forget(&dir);
        assert!(!dir.exists(), "an empty folder is of no use to anyone");
    }
    #[test]
    fn broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-test-{}.json", std::process::id()));
        std::fs::write(&p, "{oops").unwrap();
        let v: Vec<Todo> = load(&p);
        assert!(v.is_empty() && p.with_extension("bad").exists());
        save(&p, &vec![Todo { text: "x".into(), done: true, day: Date::new(2026, 1, 2) }]).unwrap();
        assert_eq!(load::<Vec<Todo>>(&p).len(), 1);
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(p.with_extension("bad"));
    }
    #[test]
    fn reads_what_editors_write() {
        let p = std::env::temp_dir().join(format!("smooth-read-{}.txt", std::process::id()));
        let bad = p.with_extension("bad");
        assert_eq!(read(&p), None);
        for (bytes, text, kept) in [(&b"\xef\xbb\xbf\xc5\xbb"[..], "Ż", false), (b"\xff\xfe\x7b\x01a\0", "Ża", false), (b"a = \xaf", "a = \u{fffd}", true)] {
            std::fs::write(&p, bytes).unwrap();
            assert_eq!((read(&p).as_deref(), bad.exists()), (Some(text), kept));
        }
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(&bad);
    }
    #[test]
    fn screen_time() {
        let mut s = ScreenTime::default();
        let d = Date::new(2026, 12, 24);
        s.add(d.add(-100), "Old", 5);
        s.add(d, "Edge", 60);
        s.add(d, "Notepad", 90);
        s.add(d, "Edge", 60);
        assert_eq!((s.total(d), s.top(d, 1)), (210, vec![("Edge".into(), 120)]));
        assert_eq!(s.days.len(), 1);
    }
}
