//! The lock a writing command holds, what it says of its holder, and the
//! temporary files a stopped command leaves.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use crate::process::{own_start_unix, Life, Process, PLACE_LEN};

/// Whether this process holds the lock, which is what lets it remove another's
/// leftover temporary file.
static HELD: AtomicBool = AtomicBool::new(false);
static TIDIED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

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
    pub fn acquire(repo_root: &Path) -> Result<Self, String> {
        let dir = repo_root.join(".urzua/cache");
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("could not create {}: {e}", dir.display()))?;
        let path = dir.join("fix.lock");
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    refusal(&path, std::fs::read_to_string(&path).ok().as_deref())
                } else {
                    format!("could not create {}: {e}", path.display())
                }
            })?;
        let text = Holder::own().to_text();
        if let Err(e) = file.write_all(text.as_bytes()) {
            let _ = std::fs::remove_file(&path);
            return Err(format!("could not write {}: {e}", path.display()));
        }
        HELD.store(true, Ordering::SeqCst);
        Ok(FixLock { path, text })
    }
}

impl Drop for FixLock {
    fn drop(&mut self) {
        HELD.store(false, Ordering::SeqCst);
        // A person may have removed this lock and another command taken its own.
        if std::fs::read_to_string(&self.path).is_ok_and(|now| now == self.text) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// What the lock file says of the command that took it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Holder {
    /// The command's words after `urzua`.
    args: Vec<String>,
    id: u32,
    taken: String,
    started: Option<String>,
    /// What tells whether the process still runs, where the system says it.
    process: Option<Process>,
}

const FIRST_LINE: &str = "urzua-lock 1";
const LAST_LINE: &str = "end";

impl Holder {
    fn own() -> Holder {
        Holder {
            args: std::env::args_os()
                .skip(1)
                .map(|a| a.to_string_lossy().into_owned())
                .collect(),
            id: std::process::id(),
            taken: crate::read_instant(),
            started: own_start_unix().map(crate::instant_text),
            process: Process::own().cloned(),
        }
    }

    fn to_text(&self) -> String {
        let mut lines = vec![
            FIRST_LINE.to_string(),
            format!("process: {}", self.id),
            format!("taken: {}", self.taken),
        ];
        lines.extend(self.started.iter().map(|s| format!("started: {s}")));
        if let Some(p) = &self.process {
            lines.push(format!("started-ticks: {}", p.started));
            lines.push(format!("place: {}", p.place));
        }
        // One line for each word, so what is read back is words and never a
        // shell line somebody else wrote.
        lines.extend(self.args.iter().map(|a| format!("word: {}", escaped(a))));
        lines.push(LAST_LINE.to_string());
        lines.join("\n") + "\n"
    }

    /// `None` for a file an older urzua wrote, one cut short, or anything else.
    fn read(text: &str) -> Option<Holder> {
        let mut lines = text.strip_suffix('\n')?.split('\n');
        if lines.next()? != FIRST_LINE || lines.next_back()? != LAST_LINE {
            return None;
        }
        let mut args = Vec::new();
        let mut one = std::collections::BTreeMap::new();
        for line in lines {
            match line.split_once(": ")? {
                ("word", word) => args.push(unescaped(word)?),
                (key, value) => {
                    one.insert(key, value);
                }
            }
        }
        let instant = |key| -> Option<String> {
            let value: &str = one.get(key)?;
            let plain = |c: char| c.is_ascii_digit() || "-:TZ".contains(c);
            value.chars().all(plain).then(|| value.to_string())
        };
        let id = one.get("process")?.parse().ok()?;
        let process = one.get("started-ticks").zip(one.get("place"));
        Some(Holder {
            args,
            id,
            taken: instant("taken")?,
            started: instant("started"),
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

    /// The command line in backticks, for a shell; cut when it names very many
    /// records.
    fn command(&self) -> String {
        const SHOWN: usize = 400;
        let mut line = "urzua".to_string();
        for arg in &self.args {
            line.push(' ');
            line.push_str(&shell_word(arg));
            if line.chars().count() > SHOWN {
                let cut: String = line.chars().take(SHOWN).collect();
                return format!("`{cut}...` (cut short; the lock file has the whole command)");
            }
        }
        format!("`{line}`")
    }
}

fn escaped(word: &str) -> String {
    word.replace('\\', "\\\\").replace('\n', "\\n")
}

fn unescaped(line: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next()? {
                'n' => '\n',
                '\\' => '\\',
                _ => return None,
            },
            c => c,
        });
    }
    Some(out)
}

fn shell_word(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_./:=@%+,#".contains(c);
    if !word.is_empty() && !word.starts_with('#') && word.chars().all(plain) {
        return word.to_string();
    }
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// Why the command does not run while the lock at `path`, holding `text`, is there.
fn refusal(path: &Path, text: Option<&str>) -> String {
    let holder = text.and_then(Holder::read);
    let life = holder
        .as_ref()
        .map(|h| h.process.as_ref().map_or(Life::Unknown, Process::life));
    refusal_for(path, holder.as_ref().zip(life))
}

fn refusal_for(path: &Path, holder: Option<(&Holder, Life)>) -> String {
    let path = path.display();
    let Some((holder, life)) = holder else {
        return format!(
            "the lock {path} already exists and does not say which command took it: an older urzua did, or one that was stopped as it took it, or one that is starting now. Make sure that no urzua command is running here, then remove {path} and run the command that was stopped again: a change it was making may be half written"
        );
    };
    let command = holder.command();
    let started = holder
        .started
        .as_ref()
        .map(|s| format!(", started {s}"))
        .unwrap_or_default();
    let who = format!(
        "the lock {path} already exists: {command} (process {}{started}) took it at {}",
        holder.id, holder.taken
    );
    let again = format!("a change it was making may be half written. Remove {path} and run the same command again to finish it: {command}");
    match life {
        Life::Running => format!(
            "{who} and is still running. Wait for it to finish, then run this command again"
        ),
        Life::Gone => format!(
            "{who} and no longer runs. It was stopped before it finished, so {again}"
        ),
        Life::Elsewhere => format!(
            "{who}, on another machine, in another container or before this machine last started, so whether it still runs cannot be told from here. Make sure that it does not; then {again}"
        ),
        Life::Unknown => format!(
            "{who}, and this system does not say whether it still runs. Make sure that it does not; then {again}"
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
    if !HELD.load(Ordering::SeqCst) || Process::own().is_none() {
        return;
    }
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
            TIDIED.lock().unwrap_or_else(|e| e.into_inner()).push(path);
        }
    }
}

/// The leftover temporary files this command removed since the last call.
pub fn tidied() -> Vec<PathBuf> {
    std::mem::take(&mut *TIDIED.lock().unwrap_or_else(|e| e.into_inner()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holder() -> Holder {
        Holder {
            args: ["supersede", "ADR-1", "--reason", "it's\\n\nnew"]
                .map(String::from)
                .to_vec(),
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

    #[test]
    fn a_lock_reads_back_as_written_and_one_cut_short_does_not_read() {
        let written = holder();
        let text = written.to_text();
        assert_eq!(Holder::read(&text), Some(written.clone()));
        let bare = Holder {
            process: None,
            started: None,
            ..written
        };
        assert_eq!(Holder::read(&bare.to_text()), Some(bare));
        for cut in 0..text.len() {
            if text.is_char_boundary(cut) {
                assert_eq!(Holder::read(&text[..cut]), None, "{:?}", &text[..cut]);
            }
        }
        let forged = text.replace("2026-01-01T00:00:01Z", "`rm -rf .`");
        assert_eq!(Holder::read(&forged), None);
    }

    #[test]
    fn a_refusal_names_the_command_and_says_what_is_known_of_its_process() {
        let path = Path::new("/r/.urzua/cache/fix.lock");
        let h = holder();
        let who = "`urzua supersede ADR-1 --reason 'it'\\''s\\n\nnew'` (process 7, started 2026-01-01T00:00:00Z) took it at 2026-01-01T00:00:01Z";
        let remove = "Remove /r/.urzua/cache/fix.lock and run the same command again";
        for (life, says, removes) in [
            (Life::Running, "is still running", false),
            (Life::Gone, "no longer runs", true),
            (Life::Elsewhere, "cannot be told from here", true),
            (Life::Unknown, "does not say whether it still runs", true),
        ] {
            let message = refusal_for(path, Some((&h, life)));
            assert!(message.contains(who), "{message}");
            assert!(message.contains(says), "{message}");
            assert_eq!(message.contains(remove), removes, "{message}");
        }
        for unread in [None, Some(""), Some("anything\n")] {
            let message = refusal(path, unread);
            assert!(message.contains("does not say which command took it"));
            assert!(message.contains("remove /r/.urzua/cache/fix.lock"));
        }
    }

    #[test]
    fn a_long_command_is_cut_and_says_where_the_whole_is() {
        let long = Holder {
            args: vec!["docs/adr/x.md".to_string(); 100],
            ..holder()
        };
        assert!(long
            .command()
            .contains("the lock file has the whole command"));
        assert!(long.command().len() < 600);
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
        let root = std::env::temp_dir().join(format!("urzua-io-lock-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let lock = FixLock::acquire(&root).unwrap();
        let path = root.join(".urzua/cache/fix.lock");
        let refused = FixLock::acquire(&root).err().unwrap();
        assert!(refused.contains(&format!("process {}", std::process::id())));
        std::fs::write(&path, "another's").unwrap();
        drop(lock);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "another's");
        std::fs::remove_file(&path).unwrap();
        drop(FixLock::acquire(&root).unwrap());
        assert!(!path.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
