//! `BUG-267`, `BUG-275` and `BUG-334`: the path an agent takes to change what a
//! record's evidence pins, from the edit through the editor hook to the
//! command, the commit and `urzua check --base`.

mod common;

use std::path::Path;
use std::process::{Command, Output, Stdio};

const CONFIG: &str = r#"schema_version: 2
fail_on: warning
record_types:
  bug:
    dir: docs/bugs
    required_fields: [Status]
    known_fields: [Realized-by]
    statuses:
      values: [Open, Fixed]
      success: [Fixed]
      delivery:
        delivered_tiers: [Implemented, Verified]
        unevidenced_tiers: ["Not started"]
        not_done: [Open]
        set_status: Fixed
  milestone:
    dir: docs/milestones
    required_fields: [Status]
    known_fields: [Realized-by]
    statuses:
      values: [Planned, Done]
      success: [Done]
      delivery:
        delivered_tiers: [Implemented, Verified]
        unevidenced_tiers: ["Not started"]
        not_done: [Planned]
        set_status: Done
        items:
          section: "Done means"
          clause_separator: " — "
          evidence_marker: "evidence:"
          waiver_marker: "waived:"
          partial_status: "Planned"
          resolving_tiers: [Specified, Implemented, Verified]
          waiver_categories:
            - {name: not-applicable}
    sections:
      from: headings
      required:
        - {name: Done means}
rules:
  embodiment.locator-exists:
    level: error
    locator_kinds: [file, directory]
    pinnable: [file, directory]
  status.delivery-agreement: error
harness:
  adapters: [claude-code]
  guardrails:
    editor-hook: {enabled: true}
"#;
const BUG: &str = "docs/bugs/BUG-1-a.md";
const MILE: &str = "docs/milestones/MILE-1-a.md";
const RULE: &str = "diff.pin-changed-unattested";
const V1: &str = "fn f() {\n    1;\n}\n\nfn g() {}\n";
const V2: &str = "fn f() {\n    2;\n}\n\nfn g() {}\n";
const V3: &str = "fn f() {\n    3;\n}\n\nfn g() {}\n";
const MADE_UP: &str = "ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12";

fn bug(status: &str, evidence: &str) -> String {
    format!("---\nStatus: {status}\nRealized-by: {evidence}\n---\n# BUG-1: T\n\n{LOG}")
}

fn milestone(items: &str) -> String {
    format!("---\nStatus: Planned\n---\n# MILE-1: T\n\n## Done means\n\n{items}\n{LOG}")
}

const LOG: &str = "> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n";

fn pinned_row(locator: &str, hash: &str) -> String {
    format!("> | 2026-01-02 | Pinned (attested by ana, identity: asserted, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: {locator}@sha256:{} Reason: it carries the claim. **Why:** w | **structural** |\n", &hash[..12])
}

fn sha256(text: &str) -> String {
    let mut child = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    common::write_stdin(&mut child, text);
    let out = child.wait_with_output().unwrap();
    String::from_utf8(out.stdout).unwrap()[..64].to_string()
}

struct Repo(common::TempDir);

impl Repo {
    /// `files` on `main`, which `origin/HEAD` names, and a branch `work`.
    fn new(name: &str, files: &[(&str, &str)]) -> Repo {
        let repo = Repo(common::TempDir::new(&format!("urzua-pin-rows-{name}")));
        repo.git(&["init", "-q", "-b", "main"]);
        repo.git(&["config", "user.email", "test@example.com"]);
        repo.git(&["config", "user.name", "test"]);
        repo.commit(&[(".urzua/config.yaml", CONFIG), ("src/a.rs", V1)]);
        repo.commit(files);
        repo.git(&["update-ref", "refs/remotes/origin/main", "main"]);
        repo.git(&[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
        ]);
        repo.git(&["checkout", "-q", "-b", "work"]);
        repo
    }

    fn dir(&self) -> &Path {
        &self.0
    }

    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(self.dir())
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    fn write(&self, path: &str, text: &str) {
        let at = self.dir().join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.dir().join(path)).unwrap()
    }

    fn commit(&self, files: &[(&str, &str)]) {
        for (path, text) in files {
            self.write(path, text);
        }
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", "c"]);
    }

    fn urzua(&self, args: &[&str], stdin: &str) -> Output {
        let mut child = common::urzua()
            .args(args)
            .env_remove("URZUA_HOOK_OVERRIDE")
            .current_dir(self.dir())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        common::write_stdin(&mut child, stdin);
        child.wait_with_output().unwrap()
    }

    /// The edit as the editor hook judges it: written when it goes through,
    /// else the message that refuses it.
    fn edit(&self, path: &str, text: &str) -> Result<(), String> {
        let request = serde_json::json!({
            "event": "edit", "tool": "Write", "actor": "agent",
            "cwd": self.dir().to_string_lossy(), "paths": [path], "content": text,
        });
        let out = self.urzua(&["harness", "run", "edit"], &request.to_string());
        let verdict: serde_json::Value =
            serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"));
        if verdict["verdict"] == "block" {
            return Err(verdict["message"].as_str().unwrap().to_string());
        }
        assert!(
            verdict["verdict"].as_str().unwrap().starts_with("allow"),
            "{verdict}"
        );
        self.write(path, text);
        Ok(())
    }

    fn fix(&self, record: &str, args: &[&str]) -> serde_json::Value {
        let mut all = vec!["fix", "--apply", "--ids", record, "--actor", "agent"];
        all.extend(["--by", "ana", "--reason", "this is the code of the claim"]);
        all.extend(args);
        let out = self.urzua(&all, "");
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"))
    }

    fn applied(&self, record: &str, args: &[&str]) {
        let report = self.fix(record, args);
        assert_eq!(report["status"], "applied", "{args:?}: {report}");
    }

    fn refused(&self, record: &str, args: &[&str]) -> (String, serde_json::Value) {
        let before = self.read(record);
        let report = self.fix(record, args);
        assert_eq!(report["status"], "partial-failure", "{args:?}: {report}");
        assert_eq!(self.read(record), before);
        let error = report["failed"][0]["error"].as_str().unwrap().to_string();
        (error, report)
    }

    fn check(&self, base: &str) -> serde_json::Value {
        let out = self.urzua(&["check", "--base", base], "");
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"))
    }

    /// The messages of the pin rule on `check --base main`.
    fn pins_reported(&self) -> Vec<String> {
        reported(&self.check("main"))
    }
}

fn reported(report: &serde_json::Value) -> Vec<String> {
    report["findings"]
        .as_array()
        .unwrap_or_else(|| panic!("{report}"))
        .iter()
        .filter(|f| f["rule"] == RULE)
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect()
}

/// The command between backquotes that `message` names after `start`.
fn command_in(message: &str, start: &str) -> Vec<String> {
    let at = message
        .find(start)
        .unwrap_or_else(|| panic!("no '{start}' in: {message}"));
    let text = message[at..].split('`').next().unwrap();
    let text = text
        .split(" --reason ")
        .next()
        .unwrap()
        .replace("urzua ", "");
    text.split_whitespace()
        .map(|w| w.trim_matches('\'').to_string())
        .collect()
}

#[test]
fn a_scoped_locator_gets_into_an_open_bug_by_the_command_the_hook_names() {
    let repo = Repo::new("add", &[(BUG, &bug("Open", ""))]);
    let refusal = repo
        .edit(BUG, &bug("Fixed", "code:src/a.rs#L1-L3"))
        .unwrap_err();
    assert!(!refusal.contains("does not exist"), "{refusal}");
    assert!(refusal.contains("second edit"), "{refusal}");
    let named = command_in(&refusal, "urzua fix --pin --apply").join(" ");
    assert_eq!(
        named,
        "fix --pin --apply --ids <record> --add code:src/a.rs#L1-L3 --actor agent"
    );
    repo.applied(BUG, &["--pin", "--add", "code:src/a.rs#L1-L3"]);
    let pinned = repo.read(BUG);
    let hash = sha256("fn f() {\n    1;\n}");
    assert!(
        pinned.contains(&format!("code:src/a.rs#L1-L3@sha256:{hash}")),
        "{pinned}"
    );
    repo.edit(BUG, &pinned.replace("Status: Open", "Status: Fixed"))
        .unwrap();
    repo.commit(&[]);
    let report = repo.check("main");
    assert_eq!(report["findings"], serde_json::json!([]), "{report}");
    let notices = report["notices"].to_string();
    assert!(
        notices.contains(&format!(
            "{BUG}: code:src/a.rs#L1-L3@{} pinned first",
            &hash[..12]
        )),
        "{notices}"
    );
}

#[test]
fn a_typed_pin_is_refused_with_a_command_that_runs_as_named() {
    let repo = Repo::new("typed", &[(BUG, &bug("Open", ""))]);
    let typed = bug("Open", &format!("code:src/a.rs@sha256:{}", sha256(V1)));
    let refusal = repo.edit(BUG, &typed).unwrap_err();
    let mut named = command_in(&refusal, "urzua fix --pin --apply");
    named.extend(["--by", "ana", "--reason", "this is the code of the claim"].map(String::from));
    let named: Vec<&str> = named.iter().map(String::as_str).collect();
    let out = repo.urzua(&named, "");
    assert!(out.status.success(), "{named:?}: {out:?}");
    repo.commit(&[]);
    assert_eq!(repo.pins_reported(), Vec::<String>::new());
}

#[test]
fn add_takes_no_hash_and_no_locator_that_names_nothing() {
    let repo = Repo::new("add-refuses", &[(BUG, &bug("Open", ""))]);
    repo.write("src/untracked.rs", V1);
    for (locator, why) in [
        (
            format!("code:src/a.rs@sha256:{}", sha256(V1)),
            "without a pin",
        ),
        ("code:src/a.rs#L90-L99".to_string(), "beyond the end"),
        ("code:src/none.rs".to_string(), "cannot be read"),
        ("code:src/untracked.rs".to_string(), "`git add`"),
        ("src/a.rs".to_string(), "with its category"),
    ] {
        let (error, _) = repo.refused(BUG, &["--pin", "--add", &locator]);
        assert!(error.contains(why), "{locator}: {error}");
    }
    repo.applied(BUG, &["--pin", "--add", "code:src/a.rs"]);
    let (error, _) = repo.refused(BUG, &["--pin", "--add", "code:src/a.rs"]);
    assert!(error.contains("already cites"), "{error}");
}

#[test]
fn add_pins_an_unpinned_locator_where_it_stands() {
    let repo = Repo::new("add-there", &[(BUG, &bug("Open", "code:src/a.rs"))]);
    repo.applied(BUG, &["--pin", "--add", "code:src/a.rs"]);
    let text = repo.read(BUG);
    assert!(
        text.contains(&format!(
            "Realized-by: code:src/a.rs@sha256:{}\n",
            sha256(V1)
        )),
        "{text}"
    );
}

#[test]
fn a_milestone_item_takes_a_scoped_locator_by_the_command_the_hook_names() {
    let before = milestone("- One — evidence: code:src/a.rs\n- Two\n");
    let repo = Repo::new("item", &[(MILE, &before)]);
    let edited = before.replace("- Two", "- Two — evidence: code:src/a.rs#L1-L3");
    let refusal = repo.edit(MILE, &edited).unwrap_err();
    assert!(!refusal.contains("does not exist"), "{refusal}");
    assert!(refusal.contains("`--item 2`"), "{refusal}");
    repo.applied(
        MILE,
        &["--pin", "--add", "code:src/a.rs#L1-L3", "--item", "2"],
    );
    repo.applied(
        MILE,
        &["--pin", "--add", "code:src/a.rs#L5-L5", "--item", "1"],
    );
    let text = repo.read(MILE);
    assert!(
        text.contains("- One — evidence: code:src/a.rs, code:src/a.rs#L5-L5@sha256:"),
        "{text}"
    );
    assert!(
        text.contains("- Two — evidence: code:src/a.rs#L1-L3@sha256:"),
        "{text}"
    );
    repo.commit(&[]);
    assert_eq!(repo.pins_reported(), Vec::<String>::new());
    let (error, _) = repo.refused(MILE, &["--pin", "--add", "code:src/a.rs", "--item", "3"]);
    assert!(error.contains("2 item(s)"), "{error}");
}

#[test]
fn a_replace_of_an_unpinned_locator_names_the_command_that_comes_first() {
    let repo = Repo::new("replace-unpinned", &[(BUG, &bug("Open", "code:src/a.rs"))]);
    let moved = ["--pin", "--replace", "src/a.rs=src/a.rs#L1-L3"];
    let (error, report) = repo.refused(BUG, &moved);
    assert!(error.contains("without a pin"), "{error}");
    let next: Vec<&str> = report["next_action_argv"]
        .as_array()
        .unwrap_or_else(|| panic!("{report}"))
        .iter()
        .skip(1)
        .map(|w| w.as_str().unwrap())
        .map(|w| {
            if w.starts_with('<') {
                "this is the code of the claim"
            } else {
                w
            }
        })
        .collect();
    let out = repo.urzua(&next, "");
    assert!(out.status.success(), "{next:?}: {out:?}");
    repo.applied(BUG, &moved);
    repo.commit(&[]);
    assert_eq!(repo.pins_reported(), Vec::<String>::new());
}

#[test]
fn a_first_pin_moved_on_the_same_branch_is_followed_through_both_rows() {
    for (name, before, commit_between) in [
        ("none-one", "", false),
        ("none-two", "", true),
        ("unpinned-two", "code:src/a.rs", true),
    ] {
        let repo = Repo::new(&format!("moved-{name}"), &[(BUG, &bug("Open", before))]);
        repo.applied(BUG, &["--pin", "--add", "code:src/a.rs"]);
        if commit_between {
            repo.commit(&[]);
        }
        repo.applied(BUG, &["--pin", "--replace", "src/a.rs=src/a.rs#L1-L3"]);
        repo.applied(
            BUG,
            &["--pin", "--replace", "src/a.rs#L1-L3=src/a.rs#L1-L4"],
        );
        repo.commit(&[]);
        assert_eq!(repo.pins_reported(), Vec::<String>::new(), "{name}");
        let text = repo.read(BUG);
        let kept: Vec<&str> = text.lines().filter(|l| !l.contains("| Pinned (")).collect();
        repo.commit(&[(BUG, &(kept.join("\n") + "\n"))]);
        assert_eq!(
            repo.pins_reported().len(),
            1,
            "{name}: without its first row"
        );
    }
}

/// `BUG` pinned to `src/a.rs` and `src/b.rs` on `main`, and `a.rs` changed and
/// pinned again on the branch.
fn re_pinned(name: &str) -> Repo {
    let b = "fn b() {}\n";
    let evidence = format!(
        "'code:src/a.rs@sha256:{}, code:src/b.rs@sha256:{}'",
        sha256(V1),
        sha256(b)
    );
    let repo = Repo::new(name, &[("src/b.rs", b), (BUG, &bug("Fixed", &evidence))]);
    repo.commit(&[("src/a.rs", V2)]);
    repo.applied(BUG, &["--rebaseline"]);
    repo.commit(&[]);
    repo
}

#[test]
fn a_pin_re_pinned_on_the_branch_can_be_removed_or_moved() {
    let repo = re_pinned("removed");
    repo.applied(BUG, &["--pin", "--remove", "src/a.rs"]);
    repo.commit(&[]);
    assert_eq!(repo.pins_reported(), Vec::<String>::new());
    repo.applied(BUG, &["--pin", "--add", "code:src/a.rs"]);
    repo.commit(&[]);
    assert_eq!(repo.pins_reported(), Vec::<String>::new());

    let repo = re_pinned("moved");
    repo.applied(BUG, &["--pin", "--replace", "src/a.rs=src/a.rs#L1-L3"]);
    repo.commit(&[]);
    assert_eq!(repo.pins_reported(), Vec::<String>::new());

    let repo = re_pinned("removed-by-hand");
    let text = repo.read(BUG);
    repo.commit(&[(
        BUG,
        &text.replace(&format!("code:src/a.rs@sha256:{}, ", sha256(V2)), ""),
    )]);
    assert_eq!(repo.pins_reported().len(), 1);
}

#[test]
fn a_made_up_pin_with_a_fitting_row_is_refused_and_a_re_pin_clears_it() {
    let repo = Repo::new("made-up", &[(BUG, &bug("Open", ""))]);
    let typed = format!(
        "{}{}",
        bug("Fixed", &format!("code:src/a.rs@sha256:{MADE_UP}")),
        pinned_row("code:src/a.rs", MADE_UP)
    );
    let refusal = repo.edit(BUG, &typed).unwrap_err();
    assert!(
        refusal.contains("does not match the file as it is"),
        "{refusal}"
    );
    repo.commit(&[(BUG, &typed)]);
    let found = repo.pins_reported();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("matches no version on the branch") && !found[0].contains("made up"),
        "{found:?}"
    );
    repo.applied(BUG, &["--rebaseline"]);
    repo.commit(&[]);
    assert_eq!(repo.pins_reported(), Vec::<String>::new());
}

#[test]
fn a_made_up_pin_in_a_record_new_on_the_branch_is_reported() {
    let repo = Repo::new("made-up-new", &[]);
    let typed = bug("Fixed", &format!("code:src/a.rs@sha256:{MADE_UP}"));
    assert!(repo.edit(BUG, &typed).is_err());
    repo.commit(&[(BUG, &typed)]);
    assert_eq!(repo.pins_reported().len(), 1);
    repo.commit(&[(BUG, &typed.replace(MADE_UP, &sha256(V1)))]);
    assert_eq!(repo.pins_reported(), Vec::<String>::new());
}

#[test]
fn a_pin_of_an_earlier_commit_of_the_branch_stays_a_warning() {
    for (name, locator) in [
        ("file", "code:src/a.rs"),
        ("range", "code:src/a.rs#L1-L3"),
        ("directory", "code:src"),
    ] {
        let repo = Repo::new(&format!("earlier-{name}"), &[(BUG, &bug("Open", ""))]);
        repo.commit(&[("src/a.rs", V2)]);
        repo.applied(BUG, &["--pin", "--add", locator]);
        repo.commit(&[]);
        repo.commit(&[("src/a.rs", V3)]);
        let report = repo.check("main");
        assert_eq!(reported(&report), Vec::<String>::new(), "{name}");
        let stale = report["findings"].to_string();
        assert!(stale.contains("embodiment.pin-stale"), "{name}: {stale}");
        let text = repo.read(BUG);
        let at = text.find("@sha256:").unwrap() + 8;
        let hash = &text[at..at + 64];
        repo.commit(&[(
            BUG,
            &text
                .replace(hash, MADE_UP)
                .replace(&hash[..12], &MADE_UP[..12]),
        )]);
        assert_eq!(repo.pins_reported().len(), 1, "{name}");
    }
}

#[test]
fn cut_history_is_asked_for_and_not_judged() {
    let repo = Repo::new("cut", &[(BUG, &bug("Open", ""))]);
    repo.commit(&[("src/a.rs", V2)]);
    repo.applied(BUG, &["--pin", "--add", "code:src/a.rs"]);
    repo.commit(&[]);
    repo.commit(&[("src/a.rs", V3)]);
    repo.commit(&[("other", "x\n")]);
    let clone = common::TempDir::new("urzua-pin-rows-cut-clone");
    let to = clone.join("c");
    let (from, to_text) = (
        format!("file://{}", repo.dir().display()),
        to.display().to_string(),
    );
    repo.git(&["clone", "-q", "--depth", "2", "-b", "work", &from, &to_text]);
    let base = repo.git(&["rev-parse", "main"]);
    let run = |args: &[&str]| {
        assert!(Command::new("git")
            .args(args)
            .current_dir(&to)
            .status()
            .unwrap()
            .success());
    };
    run(&["fetch", "-q", "--depth", "1", "origin", &base]);
    // The gate's checkout has the base and the head joined by a merge commit.
    run(&["config", "user.email", "test@example.com"]);
    run(&["config", "user.name", "test"]);
    let tree = repo.git(&["rev-parse", "work^{tree}"]);
    let merged = Command::new("git")
        .args(["commit-tree", &tree, "-p", &base, "-p", "HEAD", "-m", "m"])
        .current_dir(&to)
        .output()
        .unwrap();
    run(&[
        "reset",
        "-q",
        "--hard",
        String::from_utf8(merged.stdout).unwrap().trim(),
    ]);
    let check = || -> serde_json::Value {
        let out = common::urzua()
            .args(["check", "--base", &base])
            .current_dir(&to)
            .output()
            .unwrap();
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let report = check();
    assert_eq!(reported(&report), Vec::<String>::new(), "{report}");
    let notices = report["notices"].to_string();
    assert!(notices.contains("git fetch --unshallow"), "{notices}");
    run(&["fetch", "-q", "--unshallow", "origin"]);
    let report = check();
    assert_eq!(reported(&report), Vec::<String>::new(), "{report}");
    let notices = report["notices"].to_string();
    assert!(!notices.contains("were not judged against"), "{notices}");
}

#[test]
fn the_hook_lets_the_bases_own_stale_pin_be_put_back() {
    let stale = bug("Fixed", &format!("code:src/a.rs@sha256:{}", sha256(V1)));
    let repo = Repo::new("put-back", &[(BUG, &stale)]);
    repo.commit(&[("src/a.rs", V2)]);
    repo.commit(&[(BUG, &stale.replace(&sha256(V1), &sha256(V2)))]);
    assert_eq!(repo.pins_reported().len(), 1);
    let other = stale.replace(&sha256(V1), &sha256(V3));
    assert!(repo.edit(BUG, &other).is_err());
    repo.edit(BUG, &stale).unwrap();
    repo.applied(BUG, &["--rebaseline"]);
    repo.commit(&[]);
    assert_eq!(repo.pins_reported(), Vec::<String>::new());
}

#[test]
fn a_pin_merged_in_from_the_base_is_not_the_branchs() {
    let repo = Repo::new("merged", &[(BUG, &bug("Open", ""))]);
    repo.commit(&[("src/c.rs", "fn c() {}\n")]);
    repo.git(&["checkout", "-q", "main"]);
    repo.applied(BUG, &["--pin", "--add", "code:src/a.rs"]);
    repo.commit(&[]);
    repo.commit(&[("src/a.rs", V2)]);
    repo.git(&["checkout", "-q", "work"]);
    repo.git(&["merge", "-q", "--no-commit", "main"]);
    for base in ["MERGE_HEAD", "HEAD"] {
        assert_eq!(
            reported(&repo.check(base)),
            Vec::<String>::new(),
            "against {base}"
        );
    }
}
