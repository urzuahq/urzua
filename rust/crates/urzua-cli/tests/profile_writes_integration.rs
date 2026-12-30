//! `MILE-267`: a record `urzua new` makes from a built-in profile takes the
//! commands that write records. The profiles come from the binary's own list,
//! so one added later is held to this with no edit here. A profile need not ship
//! a log to pass: `init` then writes that its type requires none, and the profile
//! is named in `WITHOUT_LOG`.
//!
//! Verifies: SPEC-5, SPEC-8

mod common;

use std::path::Path;

use common::commit_all;
use serde_json::{json, Value};

fn run(dir: &Path, args: &[&str]) -> Value {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("urzua binary should run");
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "{args:?}: not JSON: {e}\n{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// `run` for a command that writes: attributed, with a reason when `reason`.
fn apply(dir: &Path, command: &[&str], record: &str, reason: bool) -> Value {
    let mut args = command.to_vec();
    args.extend(["--apply", "--ids", record, "--by", "tester"]);
    args.extend(["--actor", "agent"]);
    if reason {
        args.extend(["--reason", "read the cited file"]);
    }
    run(dir, &args)
}

fn repo(label: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-profile-writes-{label}"));
    common::git(&dir, &["init", "-q"]);
    common::git(&dir, &["config", "user.name", "tester"]);
    common::git(&dir, &["config", "user.email", "tester@example.com"]);
    common::git(&dir, &["commit", "-q", "--allow-empty", "-m", "init"]);
    dir
}

/// Every built-in profile, as `init` itself lists them when it refuses a name.
fn built_in_profiles() -> Vec<String> {
    let dir = repo("list");
    let refused = run(&dir, &["init", "--types", "no-such-profile"]);
    let error = refused["error"].as_str().expect("an error");
    let (_, list) = error
        .split_once("the built-in profiles are: ")
        .unwrap_or_else(|| panic!("no list of profiles: {error}"));
    let profiles: Vec<String> = list.split(", ").map(str::to_string).collect();
    assert!(profiles.len() > 1, "{error}");
    profiles
}

struct Fixture {
    dir: common::TempDir,
    profile: String,
    record: String,
    /// The type's entry as `init` wrote it, before the fixture's own keys.
    written: Value,
}

impl Fixture {
    fn text(&self) -> String {
        std::fs::read_to_string(self.dir.join(&self.record)).unwrap()
    }

    fn write_source(&self, text: &str) {
        std::fs::write(self.dir.join("a.rs"), text).unwrap();
        commit_all(&self.dir, 0);
    }
}

/// A repository with one built-in profile and a record made by `urzua new`,
/// whose stated `Embodiment` its evidence disagrees with. The fields and rules
/// of evidence are what an adopter adds; the revision log is left as written.
fn fixture(profile: &str) -> Fixture {
    let dir = repo(profile);
    let made = run(&dir, &["init", "--types", profile]);
    assert_eq!(made["status"], "ok", "{profile}: {made}");
    let made = run(&dir, &["new", profile, "x"]);
    assert_eq!(made["status"], "ok", "{profile}: {made}");
    let record = made["path"].as_str().unwrap().to_string();

    let config_path = dir.join(".urzua/config.yaml");
    let mut config: Value =
        yaml_serde::from_str(&std::fs::read_to_string(&config_path).unwrap()).unwrap();
    let ty = &mut config["record_types"][profile];
    let written = ty.clone();
    let known = ty["known_fields"].as_array_mut().unwrap();
    known.extend(["Embodiment", "Realized-by", "Last-audited"].map(Value::from));
    config["rules"]["embodiment.consistency"] = json!("warn");
    config["rules"]["embodiment.claim-expired"] = json!({
        "level": "warn",
        "anchor_field": "Last-audited",
        "require_pin": ["code"],
        "periods": [{"type": profile, "days": 30}],
    });
    std::fs::write(&config_path, yaml_serde::to_string(&config).unwrap()).unwrap();

    let path = dir.join(&record);
    let text = std::fs::read_to_string(&path).unwrap().replacen(
        "\n---\n",
        "\nEmbodiment: Specified\nRealized-by: code:a.rs\n---\n",
        1,
    );
    std::fs::write(&path, text).unwrap();
    let fixture = Fixture {
        dir,
        profile: profile.to_string(),
        record,
        written,
    };
    fixture.write_source("fn a() {}\n");
    fixture
}

const LOG: &str = "**Revision log**";

fn log_rows(text: &str) -> usize {
    text.split_once(LOG).map_or(0, |(_, log)| {
        log.lines()
            .filter(|l| l.trim_start_matches(['>', ' ']).starts_with("| 20"))
            .count()
    })
}

#[test]
fn a_record_from_every_built_in_profile_takes_fix_apply_with_no_hand_edit() {
    let mut refused = Vec::new();
    for profile in built_in_profiles() {
        let f = fixture(&profile);
        let before = f.text();
        let report = apply(&f.dir, &["fix"], &f.record, false);
        if report["status"] != "applied" {
            refused.push(format!("{profile}: {}", report["failed"]));
            continue;
        }
        let after = f.text();
        assert!(
            after.contains("\nEmbodiment: Implemented\n"),
            "{profile}: {after}"
        );
        if before.contains(LOG) {
            assert_eq!(log_rows(&after), log_rows(&before) + 1, "{profile}");
        } else {
            assert_eq!(
                f.written["revision_log"],
                json!({"required": false}),
                "{profile}: a type whose template has no log says so in its configuration"
            );
            let expected = before.replace("Embodiment: Specified", "Embodiment: Implemented");
            assert_eq!(after, expected, "{profile}: only the field changes");
        }
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}

/// The built-in profiles that ship without a revision log on purpose.
const WITHOUT_LOG: [&str; 2] = ["command", "skill"];

#[test]
fn the_built_in_profiles_that_ship_without_a_revision_log_are_the_named_ones() {
    let mut without = built_in_profiles();
    without.retain(|p| !fixture(p).text().contains(LOG));
    without.sort();
    assert_eq!(
        without, WITHOUT_LOG,
        "the built-in profiles with no revision log (left) are not the ones named in WITHOUT_LOG \
         (right). For a profile only on the left, decide whether its records need a history of \
         changes: if they do, give its template a revision log with a first row; if they don't, \
         add it to WITHOUT_LOG. Remove a profile only on the right."
    );
}

/// The records a report says took no row because they have no log.
fn unlogged(report: &Value) -> Value {
    let notices = report["notices"].as_array().into_iter().flatten();
    notices
        .filter(|n| n["subject"] == "revision-log-absent")
        .map(|n| n["detail"]["records"].clone())
        .next()
        .unwrap_or(Value::Null)
}

/// `BUG-325`: whether or not the type requires a log, one that is there takes
/// the row.
#[test]
fn a_record_of_every_built_in_profile_that_has_a_log_gets_the_row() {
    for profile in built_in_profiles() {
        let f = fixture(&profile);
        let pinned = apply(&f.dir, &["fix", "--pin"], &f.record, true);
        assert_eq!(pinned["status"], "applied", "{profile}: {pinned}");
        commit_all(&f.dir, 0);
        let rows = log_rows(&f.text());
        assert!(rows > 0, "{profile}: {}", f.text());

        let report = apply(&f.dir, &["fix"], &f.record, false);
        assert_eq!(report["status"], "applied", "{profile}: {report}");
        assert_eq!(unlogged(&report), Value::Null, "{profile}: {report}");
        assert_eq!(log_rows(&f.text()), rows + 1, "{profile}: {}", f.text());
    }
}

/// The commands beside `fix --apply`, on a record whose type needs no log: an
/// attested write keeps its row by starting a log, and one that cannot, or that
/// the type does not declare, is refused and changes nothing.
#[test]
fn a_record_with_no_log_takes_or_refuses_every_other_writing_command() {
    let without: Vec<Fixture> = built_in_profiles()
        .iter()
        .map(|p| fixture(p))
        .filter(|f| f.written["revision_log"]["required"] == false)
        .collect();
    assert!(!without.is_empty(), "no built-in profile writes no log");
    for f in without {
        let name = &f.record;
        let report = apply(&f.dir, &["fix"], name, false);
        assert_eq!(report["status"], "applied", "{name}: {report}");
        assert_eq!(unlogged(&report), json!([name]), "{name}: {report}");
        commit_all(&f.dir, 0);
        let bare = f.text();
        assert!(!bare.contains(LOG), "{name}: {bare}");

        let report = apply(&f.dir, &["reverify"], name, true);
        assert_eq!(report["status"], "partial-failure", "{name}: {report}");
        let why = report["failed"][0]["error"].as_str().unwrap();
        assert!(why.contains("no Revision log section"), "{name}: {why}");
        assert_eq!(f.text(), bare, "{name}: a refusal writes nothing");

        let other = run(&f.dir, &["new", &f.profile, "y"]);
        let other = other["path"].as_str().unwrap();
        commit_all(&f.dir, 0);
        let report = run(&f.dir, &["supersede", name, "--with", other]);
        assert_eq!(report["status"], "not-run", "{name}: {report}");
        let why = report["error"].as_str().unwrap();
        assert!(why.contains("statuses.superseded"), "{name}: {why}");
        assert_eq!(f.text(), bare, "{name}: a refusal writes nothing");

        let report = apply(&f.dir, &["fix", "--pin"], name, true);
        assert_eq!(report["status"], "applied", "{name}: {report}");
        assert_eq!(report["records"][0]["creates_revision_log"], true, "{name}");
        let pinned = f.text();
        assert_eq!(log_rows(&pinned), 1, "{name}: {pinned}");
        commit_all(&f.dir, 0);

        // The same record as if its first pin had been written by hand.
        let (body, _) = pinned.split_once(&format!("\n> {LOG}")).unwrap();
        std::fs::write(f.dir.join(name), body).unwrap();
        let hand_pinned = with_a_fresh_history(&f, "fn a() { }\n");
        let report = apply(&hand_pinned.dir, &["fix", "--rebaseline"], name, true);
        assert_eq!(report["status"], "applied", "{name}: {report}");
        assert_eq!(log_rows(&hand_pinned.text()), 1, "{name}");
        commit_all(&hand_pinned.dir, 0);

        let report = apply(&hand_pinned.dir, &["reverify"], name, true);
        assert_eq!(report["status"], "applied", "{name}: {report}");
        let renewed = hand_pinned.text();
        assert!(renewed.contains("\nLast-audited: "), "{name}: {renewed}");
        assert_eq!(log_rows(&renewed), 2, "{name}: {renewed}");
    }
}

/// `f`'s files in a repository whose history never held a log (a log once
/// committed is restored, never replaced), then `a.rs` changed to `source`.
fn with_a_fresh_history(f: &Fixture, source: &str) -> Fixture {
    let dir = repo("restarted");
    for file in [".urzua/config.yaml", "a.rs", f.record.as_str()] {
        let to = dir.join(file);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(f.dir.join(file), to).unwrap();
    }
    commit_all(&dir, 0);
    let restarted = Fixture {
        dir,
        profile: f.profile.clone(),
        record: f.record.clone(),
        written: f.written.clone(),
    };
    restarted.write_source(source);
    restarted
}
