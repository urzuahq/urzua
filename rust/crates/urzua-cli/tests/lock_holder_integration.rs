//! `BUG-329`: what the next command says and does after one that held the lock
//! was killed. The killed process is a real one, stopped while it holds the
//! lock: a `git` first on its `PATH` waits for as long as the lock file and a
//! `hold` file are there, and says so in a `held` file.
//!
//! Only Linux says when a process started, so only there can a process be known
//! to be gone; the unit tests of `urzua-io`'s `lock.rs` hold what is said elsewhere.
//!
//! Verifies: SPEC-8

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};

const LOCK: &str = ".urzua/cache/fix.lock";
const OLD: &str = "docs/adr/ADR-1-old.md";
const CONFIG: &str = "schema_version: 2
rules: {relation.supersession-reciprocity: error}
record_types:
  adr:
    dir: docs/adr
    prefix: ADR
    required_fields: [Status]
    known_fields: [Swap]
    relation_fields: {supersession: Swap}
    statuses: {values: [Accepted, Superseded], success: [Accepted], failure: [Superseded], superseded: Superseded}
";
const SUPERSEDE: &[&str] = &[
    "supersede",
    "ADR-1",
    "--with",
    "ADR-2",
    "--apply",
    "--reason",
    "it's the new one",
    "--by",
    "a-person",
];
const SHOWN: &str = "`urzua supersede --apply` (process";

struct Repo {
    dir: common::TempDir,
    shim: common::TempDir,
}

fn repo(name: &str) -> Repo {
    let dir = common::TempDir::new(&format!("urzua-lock-{name}"));
    for d in ["docs/adr", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    let record = |n: u32| {
        format!("---\nStatus: Accepted\n---\n# {n} - T\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Filed. | **structural** |\n")
    };
    std::fs::write(dir.join(".gitignore"), ".urzua/cache/\n").unwrap();
    std::fs::write(dir.join(".urzua/config.yaml"), CONFIG).unwrap();
    std::fs::write(dir.join(OLD), record(1)).unwrap();
    std::fs::write(dir.join("docs/adr/ADR-2-new.md"), record(2)).unwrap();
    common::git(&dir, &["init", "-q"]);
    common::git(&dir, &["add", "-A"]);

    let shim = common::TempDir::new("urzua-lock-shim");
    let git = std::process::Command::new("sh")
        .args(["-c", "command -v git"])
        .output()
        .unwrap();
    let git = String::from_utf8(git.stdout).unwrap();
    let script = format!(
        "#!/bin/sh\nif [ -e '{lock}' ] && [ -e '{at}/hold' ]; then\n  : > '{at}/held'\n  while [ -e '{at}/hold' ]; do sleep 0.02; done\nfi\nexec '{git}' \"$@\"\n",
        lock = dir.join(LOCK).display(),
        at = shim.display(),
        git = git.trim()
    );
    std::fs::write(shim.join("git"), script).unwrap();
    std::fs::set_permissions(shim.join("git"), std::fs::Permissions::from_mode(0o755)).unwrap();
    Repo { dir, shim }
}

impl Repo {
    fn run(&self, args: &[&str]) -> (i32, serde_json::Value) {
        let out = common::urzua()
            .args(args)
            .current_dir(&self.dir)
            .output()
            .unwrap();
        let report = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"));
        (out.status.code().unwrap(), report)
    }

    /// [`SUPERSEDE`], holding the lock and waiting before it writes.
    fn holding(&self) -> Child {
        std::fs::write(self.shim.join("hold"), "").unwrap();
        let path = format!(
            "{}:{}",
            self.shim.display(),
            common::path_with_stub_gh().to_str().unwrap()
        );
        let mut child = common::urzua()
            .args(SUPERSEDE)
            .current_dir(&self.dir)
            .env("PATH", path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        while !self.shim.join("held").exists() {
            assert!(child.try_wait().unwrap().is_none(), "it ended early");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        child
    }

    /// Lets the waiting `git` go on.
    fn release(&self) {
        std::fs::remove_file(self.shim.join("hold")).unwrap();
    }

    fn killed(&self) -> u32 {
        let mut child = self.holding();
        child.kill().unwrap();
        child.wait().unwrap();
        self.release();
        child.id()
    }

    fn lock(&self) -> PathBuf {
        self.dir.join(LOCK)
    }

    fn lock_line(&self, key: &str) -> String {
        let text = std::fs::read_to_string(self.lock()).unwrap();
        text.lines()
            .find_map(|l| l.strip_prefix(&format!("{key}: ")))
            .unwrap_or_else(|| panic!("no {key} in {text}"))
            .to_string()
    }

    fn refused(&self, args: &[&str]) -> String {
        let (exit, report) = self.run(args);
        assert_eq!(
            (exit, &report["status"]),
            (2, &"not-run".into()),
            "{report}"
        );
        report["error"].as_str().unwrap().to_string()
    }
}

fn notices<'a>(report: &'a serde_json::Value, subject: &str) -> Vec<&'a serde_json::Value> {
    report["notices"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| n["subject"] == subject)
        .collect()
}

fn temporary(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join("docs/adr").join(name);
    std::fs::write(&path, "half").unwrap();
    path
}

#[cfg(target_os = "linux")]
#[test]
fn a_killed_command_s_lock_is_explained_kept_and_finished_by_the_same_command() {
    let repo = repo("killed");
    let id = repo.killed();
    let (ticks, place) = (repo.lock_line("started-ticks"), repo.lock_line("place"));
    let mark = format!("{id}-{ticks}-{place}");
    let left = temporary(&repo.dir, &format!(".ADR-1-old.md.urzua-tmp-{mark}"));
    let live = std::process::id();
    let keep = [
        // A process that runs, one elsewhere, an older urzua's, and names urzua does not write.
        format!(".ADR-1-old.md.urzua-tmp-{live}-{}-{place}", own_ticks()),
        format!(".ADR-1-old.md.urzua-tmp-{id}-{ticks}-0123456789ab"),
        format!(".ADR-1-old.md.urzua-tmp-{id}"),
        format!("ADR-1-old.md.urzua-tmp-{mark}"),
        format!(".ADR-1-old.md.urzua-tmp-{mark}.bak"),
    ]
    .map(|name| temporary(&repo.dir, &name));

    let before = std::fs::read_to_string(repo.dir.join(OLD)).unwrap();
    let lock = std::fs::read_to_string(repo.lock()).unwrap();
    assert_eq!(repo.lock_line("folder"), repo.dir.display().to_string());
    assert!(lock.contains("\nargument: ADR-1\nargument: --with\nargument: ADR-2\n"));
    for args in [SUPERSEDE, &["migrate", "ids", "--apply"]] {
        let why = repo.refused(args);
        for says in [
            SHOWN.to_string(),
            format!("(process {id}, started {})", repo.lock_line("started")),
            format!("took it at {}", repo.lock_line("taken")),
            "no longer runs".to_string(),
            "may be half written".to_string(),
            "look at what it wrote (`git status`, `git diff`)".to_string(),
            format!(
                "its arguments in {}, remove that file",
                repo.lock().display()
            ),
            "run the command again for what is missing".to_string(),
        ] {
            assert!(why.contains(&says), "lacks {says:?}: {why}");
        }
    }
    assert_eq!(std::fs::read_to_string(repo.lock()).unwrap(), lock);
    assert_eq!(std::fs::read_to_string(repo.dir.join(OLD)).unwrap(), before);
    assert!(
        left.exists(),
        "only a command that holds the lock removes it"
    );

    std::fs::remove_file(repo.lock()).unwrap();
    let (exit, report) = repo.run(SUPERSEDE);
    assert_eq!(
        (exit, &report["status"]),
        (0, &"applied".into()),
        "{report}"
    );
    assert!(!repo.lock().exists());
    assert!(!left.exists(), "{report}");
    let said = notices(&report, "temporary-removed");
    assert_eq!(said.len(), 1, "{report}");
    assert_eq!(
        said[0]["detail"]["files"],
        serde_json::json!([format!("docs/adr/.ADR-1-old.md.urzua-tmp-{mark}")])
    );
    for path in keep {
        assert!(path.exists(), "{} was removed", path.display());
    }
}

/// `index --apply` writes in the folder and takes no lock.
#[cfg(target_os = "linux")]
#[test]
fn a_command_that_writes_without_the_lock_leaves_a_stopped_command_s_file() {
    let repo = repo("unlocked");
    let config = CONFIG.replace(
        "error}",
        "error, index.freshness: {level: error, indexes: [{path: docs/adr/index.md, type: adr, format: '- {file}', begin: '<!-- begin -->', end: '<!-- end -->'}]}}",
    );
    std::fs::write(repo.dir.join(".urzua/config.yaml"), config).unwrap();
    let id = repo.killed();
    let (ticks, place) = (repo.lock_line("started-ticks"), repo.lock_line("place"));
    let name = format!(".ADR-1-old.md.urzua-tmp-{id}-{ticks}-{place}");
    let left = temporary(&repo.dir, &name);
    std::fs::remove_file(repo.lock()).unwrap();

    let (exit, report) = repo.run(&["index", "--apply"]);
    assert_eq!(
        (exit, &report["indexes"][0]["outcome"]),
        (0, &"created".into()),
        "{report}"
    );
    assert!(left.exists(), "{report}");
    assert!(notices(&report, "temporary-removed").is_empty(), "{report}");

    let (_, report) = repo.run(SUPERSEDE);
    assert!(!left.exists(), "the lock's holder removes it: {report}");
}

#[cfg(target_os = "linux")]
fn own_ticks() -> String {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
    let after = &stat[stat.rfind(')').unwrap() + 1..];
    after.split_whitespace().nth(19).unwrap().to_string()
}

#[cfg(target_os = "linux")]
#[test]
fn a_running_holder_is_said_to_run_and_a_reused_process_id_is_not_it() {
    let repo = repo("running");
    let mut child = repo.holding();
    let why = repo.refused(&["migrate", "ids", "--apply"]);
    assert!(why.contains(SHOWN), "{why}");
    assert!(why.contains(&format!("(process {},", child.id())), "{why}");
    assert!(why.contains("is still running. Wait for it"), "{why}");
    assert!(!why.contains("remove"), "{why}");

    // The same id with another start time is another process.
    let text = std::fs::read_to_string(repo.lock()).unwrap();
    let ticks = repo.lock_line("started-ticks");
    let reused = text.replace(
        &format!("started-ticks: {ticks}"),
        &format!("started-ticks: {ticks}1"),
    );
    std::fs::write(repo.lock(), reused).unwrap();
    let why = repo.refused(SUPERSEDE);
    assert!(why.contains("no longer runs"), "{why}");

    let place = repo.lock_line("place");
    std::fs::write(repo.lock(), text.replace(&place, "0123456789ab")).unwrap();
    let why = repo.refused(SUPERSEDE);
    assert!(why.contains("cannot be told from here"), "{why}");

    std::fs::write(repo.lock(), &text).unwrap();
    repo.release();
    assert!(child.wait().unwrap().success());
    assert!(!repo.lock().exists(), "the holder removes its own lock");
}

#[test]
fn a_lock_that_names_nobody_says_so_and_a_command_leaves_it() {
    let repo = repo("older");
    std::fs::create_dir_all(repo.dir.join(".urzua/cache")).unwrap();
    let forged = "urzua-lock 1\ncommand: check; rm -rf .\nprocess: 7\ntaken: 2026-01-01T00:00:01Z\nargument: rm\nend\n";
    for text in [forged, "", "not a lock\n"] {
        std::fs::write(repo.lock(), text).unwrap();
        let why = repo.refused(SUPERSEDE);
        for says in [
            "does not say which command took it: an older urzua did",
            "or one that is starting now",
            &format!("remove {}", repo.lock().display()),
            "run the command that was stopped again for what is missing",
        ] {
            assert!(why.contains(says), "lacks {says:?}: {why}");
        }
        assert!(!why.contains("rm"), "{why}");
        assert_eq!(std::fs::read_to_string(repo.lock()).unwrap(), text);
    }
}

#[test]
fn a_leftover_temporary_file_is_no_record_and_check_says_when_git_tracks_it() {
    let repo = repo("temporary");
    let names = [
        "docs/adr/.ADR-3-x.md.urzua-tmp-7",
        "docs/adr/.ADR-3-x.md.urzua-tmp-7-9-0123456789ab",
    ];
    for name in names {
        std::fs::write(repo.dir.join(name), "---\nStatus: nothing\n---\n").unwrap();
    }
    let examined = |report: &serde_json::Value| report["examined"]["files"].clone();
    let (_, untracked) = repo.run(&["check"]);
    assert_eq!(examined(&untracked), 2, "{untracked}");
    assert!(notices(&untracked, "discovery.untracked-skipped").is_empty());
    assert!(notices(&untracked, "temporary-tracked").is_empty());

    common::git(&repo.dir, &["add", "-A"]);
    let (_, staged) = repo.run(&["check"]);
    assert_eq!(examined(&staged), 2, "{staged}");
    let said = notices(&staged, "temporary-tracked");
    assert_eq!(said.len(), 1, "{staged}");
    assert_eq!(said[0]["detail"]["files"], serde_json::json!(names));
    // The file may be a running command's: `git add -A` stages it during a write.
    let message = said[0]["message"].as_str().unwrap();
    let first = message.find("Make sure that no urzua command is running here");
    let then = message.find("take each out with `git rm --cached` and delete it");
    assert!(first.is_some() && first < then, "{message}");
}
