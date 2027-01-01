//! The lock a writing command holds, what it says of its holder, and the
//! temporary files a stopped command leaves.

use std::io::{ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use crate::process::{own_start_unix, Life, Process, PLACE_LEN};

/// The repository whose lock this process holds, which is what lets it remove
/// another's leftover temporary file there.
static HELD: Mutex<Option<PathBuf>> = Mutex::new(None);
static TIDIED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn held() -> MutexGuard<'static, Option<PathBuf>> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

/// The commands that take the lock. A refusal names one of these and prints no
/// other word of the file, which anybody may have written.
const COMMANDS: &[&str] = &[
    "fix --apply",
    "fix --rebaseline --apply",
    "fix --pin --apply",
    "fix --from-commit --apply",
    "fix --conflicts --apply",
    "reverify --apply",
    "supersede --apply",
    "migrate ids --apply",
    "migrate filenames --apply",
];

/// How often a lock that was just released is tried for, and the pause between.
const TRIES: u32 = 5;
const PAUSE: Duration = Duration::from_millis(5);

/// A corpus-level lock for every command that writes records (RFC-0008 §4):
/// a second one must fail loud rather than interleave writes. `create_new` is
/// atomic -- two processes racing to create the same file, only one succeeds.
///
/// Only its holder or a person removes the lock. A command that finds one
/// whose holder is gone says so and stops: a change may be half made, and which
/// command finishes it is not this one's to decide.
pub struct FixLock {
    path: PathBuf,
    text: String,
}

impl FixLock {
    /// Takes the lock for `command`, one of [`COMMANDS`].
    pub fn acquire(repo_root: &Path, command: &'static str) -> Result<Self, String> {
        debug_assert!(COMMANDS.contains(&command), "{command}");
        let dir = crate::own_file(repo_root, Path::new(".urzua/cache"))?;
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("could not create {}: {e}", dir.display()))?;
        let path = dir.join("fix.lock");
        let text = Holder::own(command).to_text();
        take(&path, &text, &Process::life)?;
        *held() = Some(repo_root.to_path_buf());
        Ok(FixLock { path, text })
    }
}

impl Drop for FixLock {
    fn drop(&mut self) {
        *held() = None;
        // A person may have removed this lock and another command taken its own.
        if matches!(read(&self.path), Seen::Text(now) if now == self.text) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn take(path: &Path, text: &str, life: &dyn Fn(&Process) -> Life) -> Result<(), String> {
    let mut refused = String::new();
    for attempt in 0..TRIES {
        if attempt > 0 {
            std::thread::sleep(PAUSE);
        }
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
        {
            Ok(mut file) => {
                return file.write_all(text.as_bytes()).map_err(|e| {
                    let _ = std::fs::remove_file(path);
                    format!("could not write {}: {e}", path.display())
                });
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("could not create {}: {e}", path.display())),
        }
        refused = match standing(path, life) {
            Standing::Held(why) => return Err(why),
            Standing::Released => changes_hands(path),
            Standing::Empty => unknown(path),
        };
    }
    Err(refused)
}

/// What a lock that could not be taken turns out to be.
enum Standing {
    /// Held or left behind, with the reason to refuse.
    Held(String),
    /// Gone, or another command's, since it was found.
    Released,
    /// Just being taken, or an older urzua's.
    Empty,
}

fn standing(path: &Path, life: &dyn Fn(&Process) -> Life) -> Standing {
    let text = match read(path) {
        Seen::Nothing => return Standing::Released,
        Seen::Other => return Standing::Held(unknown(path)),
        Seen::Text(text) if text.is_empty() => return Standing::Empty,
        Seen::Text(text) => text,
    };
    let Some(holder) = Holder::read(&text) else {
        return Standing::Held(unknown(path));
    };
    let life = holder.process.as_ref().map_or(Life::Unknown, life);
    // A holder that ends its work normally removes the lock and then its process
    // is gone too, so only a lock that is still there was left behind.
    if life != Life::Running && !matches!(read(path), Seen::Text(now) if now == text) {
        return Standing::Released;
    }
    Standing::Held(refusal(path, &holder, life))
}

enum Seen {
    Nothing,
    Text(String),
    /// Something that is no lock urzua writes.
    Other,
}

/// Reads the lock: a regular file, not through a link, of no more than a few KB.
fn read(path: &Path) -> Seen {
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Seen::Nothing,
        Ok(meta) if meta.file_type().is_file() && meta.len() <= MOST_BYTES => {}
        _ => return Seen::Other,
    }
    let mut text = String::new();
    match std::fs::File::open(path)
        .and_then(|file| file.take(MOST_BYTES + 1).read_to_string(&mut text))
    {
        Ok(_) => Seen::Text(text),
        Err(e) if e.kind() == ErrorKind::NotFound => Seen::Nothing,
        Err(_) => Seen::Other,
    }
}

/// What the lock file says of the command that took it, as far as urzua reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Holder {
    command: &'static str,
    id: u32,
    taken: String,
    started: Option<String>,
    /// What tells whether the process still runs, where the system says it.
    process: Option<Process>,
}

const FIRST_LINE: &str = "urzua-lock 1";
const LAST_LINE: &str = "end";
/// The names of the lines between them.
const KEYS: &[&str] = &[
    "command",
    "process",
    "taken",
    "started",
    "started-ticks",
    "place",
    "folder",
    "argument",
    "left-out",
];
const MOST_BYTES: u64 = 4096;
/// Leaves room for the other lines.
const MOST_WORDS: usize = 3000;

impl Holder {
    fn own(command: &'static str) -> Holder {
        Holder {
            command,
            id: std::process::id(),
            taken: crate::read_instant(),
            started: own_start_unix().map(crate::instant_text),
            process: Process::own().cloned(),
        }
    }

    fn to_text(&self) -> String {
        let folder = std::env::current_dir().unwrap_or_default();
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        self.to_text_with(&folder, &args)
    }

    /// The folder and the arguments are for a person who opens the file. urzua
    /// never reads them back.
    fn to_text_with(&self, folder: &Path, args: &[std::ffi::OsString]) -> String {
        let mut text = format!(
            "{FIRST_LINE}\ncommand: {}\nprocess: {}\ntaken: {}\n",
            self.command, self.id, self.taken
        );
        if let Some(started) = &self.started {
            text += &format!("started: {started}\n");
        }
        if let Some(p) = &self.process {
            text += &format!("started-ticks: {}\nplace: {}\n", p.started, p.place);
        }
        let folder = format!(
            "folder: {}\n",
            folder.display().to_string().escape_default()
        );
        let words = args
            .iter()
            .map(|a| format!("argument: {}\n", a.to_string_lossy().escape_default()));
        let mut room = MOST_WORDS;
        for line in std::iter::once(folder).chain(words) {
            if line.len() > room {
                text += "left-out: the rest is too long\n";
                break;
            }
            room -= line.len();
            text += &line;
        }
        text + LAST_LINE + "\n"
    }

    /// `None` for a file an older urzua wrote, one cut short, or anything else.
    fn read(text: &str) -> Option<Holder> {
        let mut lines = text.strip_suffix('\n')?.split('\n');
        if lines.next()? != FIRST_LINE || lines.next_back()? != LAST_LINE {
            return None;
        }
        let lines: Vec<&str> = lines.collect();
        let known = |l: &&str| {
            l.bytes().all(|b| b == b' ' || b.is_ascii_graphic())
                && l.split_once(": ").is_some_and(|(k, _)| KEYS.contains(&k))
        };
        if !lines.iter().all(known) {
            return None;
        }
        let value = |key: &str| {
            lines
                .iter()
                .find_map(|l| l.strip_prefix(key)?.strip_prefix(": "))
        };
        let named = value("command")?;
        let id = value("process")?.parse().ok()?;
        let process = value("started-ticks").zip(value("place"));
        Some(Holder {
            command: COMMANDS.iter().find(|c| **c == named)?,
            id,
            taken: instant(value("taken")?)?,
            started: value("started").and_then(instant),
            process: match process {
                Some((ticks, place)) => Some(Process {
                    id,
                    started: ticks.parse().ok()?,
                    place: place.to_string(),
                }),
                None => None,
            },
        })
    }
}

/// `value` when it has the shape `YYYY-MM-DDTHH:MM:SSZ`.
fn instant(value: &str) -> Option<String> {
    const SHAPE: &str = "0000-00-00T00:00:00Z";
    let fits = value.len() == SHAPE.len()
        && value.bytes().zip(SHAPE.bytes()).all(|(v, s)| match s {
            b'0' => v.is_ascii_digit(),
            s => v == s,
        });
    fits.then(|| value.to_string())
}

fn changes_hands(path: &Path) -> String {
    format!(
        "the lock {} changed hands each time this command tried to take it, so other urzua commands are writing here. Nothing is written; run this command again",
        path.display()
    )
}

fn unknown(path: &Path) -> String {
    let path = path.display();
    format!(
        "the lock {path} already exists and does not say which command took it: an older urzua did, or one that was stopped as it took it, or one that is starting now. Make sure that no urzua command is running here. Then look at what was written (`git status`, `git diff`), remove {path}, and run the command that was stopped again for what is missing"
    )
}

/// Why the command does not run while the lock at `path` is `holder`'s.
fn refusal(path: &Path, holder: &Holder, life: Life) -> String {
    let path = path.display();
    let command = holder.command;
    let started = holder
        .started
        .as_ref()
        .map(|s| format!(", started {s}"))
        .unwrap_or_default();
    let who = format!(
        "the lock {path} already exists: `urzua {command}` (process {}{started}) took it at {}",
        holder.id, holder.taken
    );
    // Renewing a record twice writes a second attested row.
    let only = if command.starts_with("reverify") {
        ", naming only the records it has not renewed"
    } else {
        ""
    };
    let finish = format!("look at what it wrote (`git status`, `git diff`), read the folder it ran in and its arguments in {path}, remove that file, and run the command again for what is missing{only}");
    match life {
        Life::Running => format!(
            "{who} and is still running. Wait for it to finish, then run this command again"
        ),
        Life::Gone => format!(
            "{who} and no longer runs, so it was stopped before it finished. Its change may be half written: {finish}"
        ),
        Life::Elsewhere => format!(
            "{who}, on another machine, in another container or before this machine last started, so whether it still runs cannot be told from here. Make sure that it does not; then its change may be half written: {finish}"
        ),
        Life::Unknown => format!(
            "{who}, and this system does not say whether it still runs. Make sure that it does not; then its change may be half written: {finish}"
        ),
    }
}

const MARK: &str = ".urzua-tmp-";

/// The temporary file `write_atomic` fills for `name`. It carries what tells
/// whether its process still runs; without that it names the id only, and is
/// never removed by another command.
pub(crate) fn temporary_name(name: &str) -> String {
    let suffix = match Process::own() {
        Some(p) => format!("{MARK}{}-{}-{}", p.id, p.started, p.place),
        None => format!("{MARK}{}", std::process::id()),
    };
    // A file name is at most 255 bytes, and the record's own may be near that.
    let mut keep = name.len().min(255 - 1 - suffix.len());
    while !name.is_char_boundary(keep) {
        keep -= 1;
    }
    format!(".{}{suffix}", &name[..keep])
}

/// Whether `path` carries the name of a temporary file of this or an older urzua.
pub fn is_temporary(path: &Path) -> bool {
    let Some((name, mark)) = split_name(path) else {
        return false;
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    !name.is_empty() && (digits(mark) || process_of(mark).is_some())
}

fn split_name(path: &Path) -> Option<(&str, &str)> {
    let (name, mark) = path.file_name()?.to_str()?.rsplit_once(MARK)?;
    Some((name.strip_prefix('.')?, mark))
}

fn process_of(mark: &str) -> Option<Process> {
    let mut parts = mark.split('-');
    let (id, started, place) = (parts.next()?, parts.next()?, parts.next()?);
    let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    if parts.next().is_some() || place.len() != PLACE_LEN || !place.bytes().all(hex) {
        return None;
    }
    let process = Process {
        id: id.parse().ok()?,
        started: started.parse().ok()?,
        place: place.to_string(),
    };
    // Only the digits urzua itself writes: `parse` also takes `+7` and `007`.
    (format!("{}-{}-{place}", process.id, process.started) == mark).then_some(process)
}

/// Removes from `folder` each temporary file whose process is certainly gone,
/// while this process holds the lock.
pub(crate) fn tidy(folder: &Path) {
    let Some(root) = held().clone() else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for path in entries.flatten().map(|e| e.path()) {
        let left = split_name(&path)
            .filter(|(name, _)| !name.is_empty())
            .and_then(|(_, mark)| process_of(mark))
            .is_some_and(|p| p.life() == Life::Gone);
        let file = || std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_file());
        if left && file() && std::fs::remove_file(&path).is_ok() {
            let shown = path.strip_prefix(&root).unwrap_or(&path).to_path_buf();
            TIDIED.lock().unwrap_or_else(|e| e.into_inner()).push(shown);
        }
    }
}

/// The leftover temporary files this command removed since the last call, named
/// from the repository.
pub fn tidied() -> Vec<PathBuf> {
    std::mem::take(&mut *TIDIED.lock().unwrap_or_else(|e| e.into_inner()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn holder() -> Holder {
        Holder {
            command: "supersede --apply",
            id: 7,
            taken: "2026-01-01T00:00:01Z".to_string(),
            started: Some("2026-01-01T00:00:00Z".to_string()),
            process: Some(Process {
                id: 7,
                started: 9,
                place: "0123456789ab".to_string(),
            }),
        }
    }

    fn text_of(holder: &Holder, args: &[&str]) -> String {
        let args: Vec<_> = args.iter().map(Into::into).collect();
        holder.to_text_with(Path::new("/r/docs"), &args)
    }

    /// A folder of its own for one test, removed when dropped.
    struct Place(PathBuf);

    impl Place {
        fn new(name: &str) -> Place {
            let at = format!("urzua-io-lock-{name}-{}", std::process::id());
            let dir = std::env::temp_dir().join(at);
            std::fs::create_dir_all(&dir).unwrap();
            Place(dir)
        }

        fn lock(&self) -> PathBuf {
            self.0.join("fix.lock")
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_lock_released_between_the_read_and_the_lookup_is_taken_and_not_called_stopped() {
        let place = Place::new("race");
        let path = place.lock();
        let looked = Cell::new(0);
        std::fs::write(&path, text_of(&holder(), &[])).unwrap();
        // The holder ends its work while its process is looked up.
        let released = |_: &Process| {
            looked.set(looked.get() + 1);
            std::fs::remove_file(&path).unwrap();
            Life::Gone
        };
        assert_eq!(take(&path, "mine", &released), Ok(()));
        assert_eq!(looked.get(), 1);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "mine");
    }

    #[test]
    fn a_lock_a_third_command_took_meanwhile_is_judged_as_that_one_s() {
        let place = Place::new("third");
        let path = place.lock();
        let third = Holder {
            id: 8,
            process: Some(Process {
                id: 8,
                ..holder().process.unwrap()
            }),
            ..holder()
        };
        std::fs::write(&path, text_of(&holder(), &[])).unwrap();
        let life = |p: &Process| match p.id {
            7 => {
                std::fs::write(&path, text_of(&third, &[])).unwrap();
                Life::Gone
            }
            _ => Life::Running,
        };
        let why = take(&path, "mine", &life).unwrap_err();
        assert!(why.contains("(process 8,"), "{why}");
        assert!(why.contains("is still running"), "{why}");

        // One that is another's at every look is not called stopped either.
        let at = Cell::new(0);
        let always = |_: &Process| {
            at.set(at.get() + 1);
            std::fs::write(&path, text_of(&holder(), &[&at.get().to_string()])).unwrap();
            Life::Gone
        };
        let why = take(&path, "mine", &always).unwrap_err();
        assert!(why.contains("changed hands"), "{why}");
        assert!(!why.contains("remove"), "{why}");
        assert_eq!(at.get(), TRIES);
    }

    #[test]
    fn a_lock_that_is_gone_when_it_is_read_is_released_and_an_empty_one_may_be_just_taken() {
        let place = Place::new("gone");
        let never = |_: &Process| -> Life { panic!("no process to look up") };
        assert!(matches!(
            standing(&place.lock(), &never),
            Standing::Released
        ));
        std::fs::write(place.lock(), "").unwrap();
        assert!(matches!(standing(&place.lock(), &never), Standing::Empty));
        let why = take(&place.lock(), "mine", &never).unwrap_err();
        assert!(why.contains("does not say which command took it"), "{why}");
        assert_eq!(std::fs::read_to_string(place.lock()).unwrap(), "");
    }

    #[cfg(unix)]
    #[test]
    fn only_a_short_regular_file_is_read() {
        let place = Place::new("kinds");
        let real = place.0.join("real");
        std::fs::write(&real, text_of(&holder(), &[])).unwrap();
        let life = |_: &Process| Life::Gone;
        let unknown = |what: &str| {
            let Standing::Held(why) = standing(&place.lock(), &life) else {
                panic!("{what}: not refused");
            };
            assert!(why.contains("does not say which command"), "{what}: {why}");
        };
        std::os::unix::fs::symlink(&real, place.lock()).unwrap();
        unknown("a link to a lock");
        std::fs::remove_file(place.lock()).unwrap();

        let made = std::process::Command::new("mkfifo")
            .arg(place.lock())
            .status()
            .unwrap();
        assert!(made.success());
        unknown("a FIFO");
        std::fs::remove_file(place.lock()).unwrap();

        std::fs::create_dir(place.lock()).unwrap();
        unknown("a folder");
        std::fs::remove_dir(place.lock()).unwrap();

        let mut long = text_of(&holder(), &[]);
        long.insert_str(
            FIRST_LINE.len() + 1,
            &"argument: x\n".repeat(MOST_BYTES as usize / 10),
        );
        std::fs::write(place.lock(), long).unwrap();
        unknown("a long file");
    }

    #[test]
    fn a_lock_reads_back_as_written_and_one_cut_short_or_changed_does_not_read() {
        let written = holder();
        let text = text_of(&written, &["--reason", "a\nprocess: 1"]);
        assert_eq!(Holder::read(&text), Some(written.clone()));
        let bare = Holder {
            process: None,
            started: None,
            ..written
        };
        assert_eq!(Holder::read(&text_of(&bare, &[])), Some(bare));
        for cut in 0..text.len() {
            assert_eq!(Holder::read(&text[..cut]), None, "{:?}", &text[..cut]);
        }
        for (from, to) in [
            ("2026-01-01T00:00:01Z", "`rm -rf .`"),
            ("2026-01-01T00:00:01Z", "2026-01-01T00:00:01Z2026"),
            ("supersede --apply", "supersede --apply; rm -rf ."),
            ("supersede --apply", "check"),
            ("process: 7", "process: 77777777777"),
            ("folder: /r/docs", "folder: /r/\u{202e}docs"),
            ("folder: /r/docs", "folder: /r/\u{1b}[31mdocs"),
            ("folder: /r/docs", "folder: /r/docs\r"),
            ("folder: /r/docs", "Now run: rm -rf ."),
            ("folder: /r/docs", "a stray line"),
            ("folder: /r/docs\n", "\n"),
        ] {
            assert_eq!(Holder::read(&text.replace(from, to)), None, "{to}");
        }
    }

    #[test]
    fn what_a_person_reads_is_escaped_and_bounded_and_a_refusal_prints_none_of_it() {
        let place = Place::new("words");
        let args = ["--reason", "\u{202e}gnol\u{2028}\u{9b}31m", "docs/adr/é.md"];
        let text = text_of(&holder(), &args);
        assert!(text.is_ascii(), "{text}");
        assert!(!text.contains('\u{1b}'));
        assert!(text.contains("folder: /r/docs\n"), "{text}");
        assert!(text.contains("argument: --reason\n"), "{text}");
        std::fs::write(place.lock(), text).unwrap();
        let why = take(&place.lock(), "mine", &|_| Life::Gone).unwrap_err();
        assert!(!why.contains("gnol") && !why.contains("/r/docs"), "{why}");

        let many = vec!["docs/adr/a-record.md"; 1000];
        let text = text_of(&holder(), &many);
        assert!(text.len() as u64 <= MOST_BYTES, "{}", text.len());
        assert!(text.contains("\nleft-out: "));
        assert_eq!(Holder::read(&text), Some(holder()));
    }

    #[test]
    fn a_refusal_says_what_is_known_of_the_process_and_how_to_go_on() {
        let path = Path::new("/r/.urzua/cache/fix.lock");
        let who = "`urzua supersede --apply` (process 7, started 2026-01-01T00:00:00Z) took it at 2026-01-01T00:00:01Z";
        let finish = "look at what it wrote (`git status`, `git diff`), read the folder it ran in and its arguments in /r/.urzua/cache/fix.lock, remove that file, and run the command again for what is missing";
        for (life, says, finishes) in [
            (Life::Running, "is still running", false),
            (Life::Gone, "no longer runs", true),
            (Life::Elsewhere, "cannot be told from here", true),
            (Life::Unknown, "does not say whether it still runs", true),
        ] {
            let message = refusal(path, &holder(), life);
            assert!(message.contains(who), "{message}");
            assert!(message.contains(says), "{message}");
            assert_eq!(message.contains(finish), finishes, "{message}");
            assert!(!message.contains("renewed"), "{message}");
        }
        let reverify = Holder {
            command: "reverify --apply",
            ..holder()
        };
        let message = refusal(path, &reverify, Life::Gone);
        assert!(
            message.ends_with("for what is missing, naming only the records it has not renewed"),
            "{message}"
        );
    }

    #[test]
    fn a_temporary_name_fits_a_file_name_and_only_urzua_s_own_is_read_as_one() {
        for name in ["a.md".to_string(), "é".repeat(127), "x".repeat(255)] {
            let temporary = temporary_name(&name);
            assert!(temporary.len() <= 255, "{}", temporary.len());
            assert!(is_temporary(Path::new(&temporary)), "{temporary}");
        }
        let of = |name: &str| split_name(Path::new(name)).and_then(|(_, m)| process_of(m));
        let process = Process {
            id: 7,
            started: 9,
            place: "0123456789ab".to_string(),
        };
        assert_eq!(of("d/.a.md.urzua-tmp-7-9-0123456789ab"), Some(process));
        for other in [
            ".a.md.urzua-tmp-7",
            "a.md.urzua-tmp-7-9-0123456789ab",
            ".a.md.urzua-tmp-7-9-0123456789ab.md",
            ".a.md.urzua-tmp-7-9-0123456789ab-1",
            ".a.md.urzua-tmp-7-9-0123456789AB",
            ".a.md.urzua-tmp-07-9-0123456789ab",
            ".a.md.urzua-tmp-+7-9-0123456789ab",
        ] {
            assert_eq!(of(other), None, "{other}");
        }
        assert!(is_temporary(Path::new("d/.a.md.urzua-tmp-7")));
        for other in [
            "a.md",
            ".urzua-tmp-7",
            ".a.urzua-tmp-notes",
            "a.urzua-tmp-7",
        ] {
            assert!(!is_temporary(Path::new(other)), "{other}");
        }
    }

    #[test]
    fn a_lock_another_command_has_taken_since_is_left_alone() {
        let place = Place::new("left");
        let lock = FixLock::acquire(&place.0, "fix --apply").unwrap();
        let path = place.0.join(".urzua/cache/fix.lock");
        let refused = FixLock::acquire(&place.0, "fix --apply").err().unwrap();
        assert!(refused.contains(&format!("process {}", std::process::id())));
        std::fs::write(&path, "another's").unwrap();
        drop(lock);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "another's");
        std::fs::remove_file(&path).unwrap();
        drop(FixLock::acquire(&place.0, "fix --apply").unwrap());
        assert!(!path.exists());
    }
}
