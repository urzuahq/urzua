//! A newcomer's first waiver (`MILE-442`): a repository with no waiver type is
//! told the command that adds one, the command adds it to the configuration that
//! exists, and the waiver it then drafts is honoured once a person fills it in.
//!
//! Verifies: SPEC-5, SPEC-10, SPEC-25

mod common;

use serde_json::{json, Value};
use std::path::Path;

fn repo(label: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-first-waiver-{label}"));
    common::git(&dir, &["init", "-q"]);
    common::git(&dir, &["config", "user.email", "test@example.com"]);
    common::git(&dir, &["config", "user.name", "test"]);
    common::git(&dir, &["commit", "-q", "--allow-empty", "-m", "start"]);
    dir
}

fn run(dir: &Path, args: &[&str]) -> (Option<i32>, Value) {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("urzua binary should run");
    assert!(out.stderr.is_empty(), "{args:?} wrote on stderr");
    let report: Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{args:?}: not JSON: {e}"));
    common::assert_next_action_agrees(&report);
    (out.status.code(), report)
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn config(dir: &Path) -> String {
    std::fs::read_to_string(dir.join(".urzua/config.yaml")).unwrap()
}

const BROKEN: &str = "---\nStatus: Accepted\n---\n# 9 — A title whose number is wrong\n";

const HAND_WRITTEN: &str = "# Ours, with comments.
schema_version: 2
fail_on: warning   # the whole backlog is waived

record_types:
    # Decisions.
    adr:
        dir: docs/adr
        prefix: ADR
        header_shape: yaml-frontmatter
        required_fields: [Status]   # nothing else yet

# What is held.
rules:
    header.required-fields: error
    filename.title-consistency: warn # since the rename

authority: {decider_table: base}
";

fn adopted(label: &str, config: &str) -> common::TempDir {
    let dir = repo(label);
    write(dir.path(), "docs/adr/ADR-1-x.md", BROKEN);
    write(dir.path(), ".urzua/config.yaml", config);
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "adopt"]);
    dir
}

/// Drafts, fills in and applies the one waiver, from the refusal on.
fn waive_the_backlog(dir: &common::TempDir) -> Value {
    let at = dir.path();
    let (code, refused) = run(at, &["waive", "--from-report"]);
    assert_eq!(code, Some(2), "{refused}");
    assert_eq!(
        refused["next_action_argv"],
        json!(["urzua", "init", "--types", "waiver"]),
        "{refused}"
    );
    let argv: Vec<String> = serde_json::from_value(refused["next_action_argv"].clone()).unwrap();
    let args: Vec<&str> = argv[1..].iter().map(String::as_str).collect();
    let (code, added) = run(at, &args);
    assert_eq!(code, Some(0), "{added}");
    assert_eq!(added["written"], true, "{added}");
    common::git(dir, &["add", "-A"]);

    let (code, drafted) = run(at, &["waive", "--from-report", "--apply"]);
    assert_eq!(code, Some(0), "{drafted}");
    assert_eq!(drafted["drafts"].as_array().unwrap().len(), 1, "{drafted}");
    let draft = drafted["drafts"][0]["path"].as_str().unwrap();
    common::git(dir, &["add", "-A"]);
    let (_, pending) = run(at, &["check"]);
    assert!(
        waived(&pending).is_empty(),
        "a draft hides nothing: {pending}"
    );

    let text = std::fs::read_to_string(at.join(draft)).unwrap();
    let filled = text.replace(
        "Reason: Pending\n",
        "Reason: The title is quoted elsewhere\nExpires: 2999-01-01\n",
    );
    assert_ne!(text, filled, "{text}");
    std::fs::write(at.join(draft), filled).unwrap();
    let (code, honoured) = run(at, &["check"]);
    assert_eq!(code, Some(0), "{honoured}");
    assert_eq!(waived(&honoured), ["filename.title-consistency"]);
    honoured
}

fn waived(report: &Value) -> Vec<&str> {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| !f["waived"].is_null())
        .filter_map(|f| f["rule"].as_str())
        .collect()
}

#[test]
fn a_hand_written_configuration_gains_the_type_and_honours_the_filled_in_waiver() {
    let dir = adopted("hand-written", HAND_WRITTEN);
    let honoured = waive_the_backlog(&dir);
    let open: Vec<&Value> = honoured["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["waived"].is_null())
        .collect();
    assert!(open.is_empty(), "the waiver itself is clean: {open:?}");

    // Every line that was there is still there, in order.
    let after = config(dir.path());
    let mut lines = after.lines();
    for line in HAND_WRITTEN.lines() {
        assert!(lines.any(|l| l == line), "lost {line:?} in\n{after}");
    }
    let parsed: Value = yaml_serde::from_str(&after).unwrap();
    assert_eq!(parsed["record_types"]["waiver"]["role"], "suppression");
    assert_eq!(parsed["rules"]["waiver.matches-nothing"], "warn");
    assert!(
        parsed["rules"]["field.quality"].is_null(),
        "a rule that would also judge a type already there is the person's to add: {after}"
    );
    assert!(dir.path().join(".urzua/templates/waiver.md").is_file());
}

#[test]
fn a_repository_init_adopted_gains_the_type_and_honours_the_filled_in_waiver() {
    let dir = repo("adopt");
    write(dir.path(), "docs/adr/ADR-1-x.md", BROKEN);
    common::git(&dir, &["add", "-A"]);
    let (code, report) = run(dir.path(), &["init"]);
    assert_eq!(code, Some(0), "{report}");
    let path = dir.path().join(".urzua/config.yaml");
    let level = "filename.title-consistency: ";
    let raised = config(dir.path()).replace(&format!("{level}warn"), &format!("{level}error"));
    assert!(raised.contains(&format!("{level}error")));
    std::fs::write(&path, raised).unwrap();
    common::git(&dir, &["add", "-A"]);
    waive_the_backlog(&dir);
}

#[test]
fn the_waiver_profile_is_written_with_the_others_and_drafts() {
    let dir = repo("profile");
    let (code, report) = run(dir.path(), &["init", "--types", "adr,waiver"]);
    assert_eq!(code, Some(0), "{report}");
    assert!(no_waiver_notice(&report).is_none(), "{report}");
    write(dir.path(), "docs/adr/ADR-1-x.md", BROKEN);
    common::git(&dir, &["add", "-A"]);
    let (code, drafted) = run(dir.path(), &["waive", "--from-report"]);
    assert_eq!(code, Some(0), "{drafted}");
    assert!(!drafted["drafts"].as_array().unwrap().is_empty());
}

fn no_waiver_notice(report: &Value) -> Option<Value> {
    report["notices"]
        .as_array()?
        .iter()
        .find(|n| n["subject"] == "no-waiver-type")
        .cloned()
}

#[test]
fn init_says_it_wrote_no_waiver_type_and_names_the_command() {
    let fresh = repo("notice-fresh");
    let (_, report) = run(fresh.path(), &["init", "--types", "adr"]);
    let adopt = repo("notice-adopt");
    write(adopt.path(), "docs/adr/ADR-1-x.md", BROKEN);
    common::git(&adopt, &["add", "-A"]);
    let (_, adopted) = run(adopt.path(), &["init"]);
    for report in [report, adopted] {
        let notice = no_waiver_notice(&report).unwrap_or_else(|| panic!("no notice: {report}"));
        assert_eq!(notice["severity"], "info");
        assert_eq!(notice["detail"]["command"], "urzua init --types waiver");
    }
}

#[test]
fn a_dry_run_shows_the_file_the_real_run_writes_and_writes_nothing() {
    let dir = adopted("dry", HAND_WRITTEN);
    let (code, dry) = run(dir.path(), &["init", "--types", "waiver", "--dry-run"]);
    assert_eq!(code, Some(0), "{dry}");
    assert_eq!(config(dir.path()), HAND_WRITTEN);
    run(dir.path(), &["init", "--types", "waiver"]);
    assert_eq!(dry["config_yaml"].as_str().unwrap(), config(dir.path()));
}

/// What cannot be added is refused with the configuration untouched, and the
/// refusal carries the entry to paste.
#[test]
fn a_type_that_cannot_be_added_is_refused_and_nothing_is_written() {
    let flow = "schema_version: 2\nrecord_types: {adr: {dir: docs/adr, header_shape: yaml-frontmatter}}\nrules: {header.case-variant-key: warn}\n";
    let gated = format!(
        "{}\n",
        HAND_WRITTEN.trim_end().replace(
            "authority: {decider_table: base}",
            "authority: {decider_table: base, waivable: never, deciders: {leads: {logins: [ana]}}, gates: [{paths: [.urzua/config.yaml], by: leads}]}"
        )
    );
    let role = HAND_WRITTEN.replace(
        "\n# What is held.",
        "    exemption:\n        dir: docs/exemption\n        role: suppression\n\n# What is held.",
    );
    for (label, text, types, needle) in [
        ("flow", flow, "waiver", "effective_requires"),
        ("gated", gated.as_str(), "waiver", "effective_requires"),
        ("role", role.as_str(), "waiver", "exemption"),
        ("declared", HAND_WRITTEN, "adr", "already"),
        ("pairs", HAND_WRITTEN, "rfc", "relation_pairs"),
    ] {
        let dir = adopted(label, text);
        let (code, report) = run(dir.path(), &["init", "--types", types]);
        assert_eq!(code, Some(2), "{label}: {report}");
        let error = report["error"].as_str().unwrap();
        assert!(error.contains(needle), "{label}: {error}");
        assert_eq!(config(dir.path()), text, "{label}");
        assert!(!dir.path().join(".urzua/templates").exists(), "{label}");
        assert!(!dir.path().join("docs/waiver").exists(), "{label}");
    }
}

fn gating(path: &str) -> String {
    HAND_WRITTEN.replace(
        "authority: {decider_table: base}",
        &format!("authority: {{decider_table: base, waivable: never, deciders: {{leads: {{logins: [ana]}}}}, gates: [{{paths: [{path}], by: leads}}]}}"),
    )
}

/// Every path below `dir` outside `.git`, links not followed.
#[cfg(unix)]
fn tree(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
        if entry.file_name() == ".git" {
            continue;
        }
        out.push(entry.path());
        if entry.file_type().unwrap().is_dir() {
            out.extend(tree(&entry.path()));
        }
    }
    out.sort();
    out
}

/// A gate on the file a link leads to covers the link, whichever of the files
/// `init` writes is reached through one.
#[cfg(unix)]
#[test]
fn a_gate_on_the_file_a_link_leads_to_refuses_the_type() {
    use std::os::unix::fs::symlink;
    for (label, link, target) in [
        ("config", ".urzua/config.yaml", "../shared/config.yaml"),
        ("config-parent", ".urzua", "shared"),
        ("template-parent", ".urzua/templates", "../shared/templates"),
        ("directory-parent", "docs", "shared/docs"),
        (
            "template",
            ".urzua/templates/waiver.md",
            "../../shared/w.md",
        ),
    ] {
        let text = gating("shared");
        let dir = adopted(&format!("linked-{label}"), &text);
        let (at, link) = (dir.path(), dir.path().join(link));
        let real = link.parent().unwrap().join(target);
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::fs::create_dir_all(at.join("shared")).unwrap();
        if link.exists() {
            if label == "config-parent" {
                std::fs::remove_dir(&real).unwrap();
            }
            std::fs::rename(&link, &real).unwrap();
        } else if label == "template-parent" {
            std::fs::create_dir_all(&real).unwrap();
        }
        symlink(target, &link).unwrap();
        let before = tree(at);
        for extra in [&[][..], &["--dry-run"]] {
            let args = [&["init", "--types", "waiver"][..], extra].concat();
            let (code, report) = run(at, &args);
            assert_eq!(code, Some(2), "{label}: {report}");
            let error = report["error"].as_str().unwrap();
            assert!(error.contains("'shared/"), "{label}: {error}");
            assert!(error.contains("path gate"), "{label}: {error}");
            assert_eq!(config(at), text, "{label}");
            assert_eq!(tree(at), before, "{label}");
        }
    }
}

/// A configuration named with `--config` from a subdirectory is judged as the
/// file it is, not by the words used for it.
#[test]
fn a_gated_configuration_named_from_a_subdirectory_is_refused() {
    let text = gating(".urzua/config.yaml");
    let dir = adopted("subdirectory", &text);
    let args = [
        "init",
        "--types",
        "waiver",
        "--config",
        "../.urzua/config.yaml",
    ];
    let (code, report) = run(&dir.path().join("docs"), &args);
    assert_eq!(code, Some(2), "{report}");
    assert!(report["error"].as_str().unwrap().contains("path gate"));
    assert_eq!(config(dir.path()), text);
}

/// Under `--config` the gates of the repository's own configuration hold too, and
/// a gate on one file leaves none written.
#[test]
fn adding_a_type_to_another_configuration_meets_the_gates_of_both() {
    for (gate, refused) in [
        ("other.yaml", true),
        (".urzua/templates", true),
        ("docs/waiver", true),
        ("elsewhere", false),
    ] {
        for in_default in [true, false] {
            let (default, other) = match in_default {
                true => (gating(gate), HAND_WRITTEN.to_string()),
                false => (HAND_WRITTEN.to_string(), gating(gate)),
            };
            let label = format!("both-{in_default}");
            let dir = adopted(&label, &default);
            let at = dir.path();
            write(at, "other.yaml", &other);
            let args = ["--config", "other.yaml", "init", "--types", "waiver"];
            let (code, report) = run(at, &args);
            assert_eq!(code, Some(if refused { 2 } else { 0 }), "{gate}: {report}");
            assert_eq!(report.to_string().contains("path gate"), refused, "{gate}");
            let text = std::fs::read_to_string(at.join("other.yaml")).unwrap();
            assert_eq!(text == other, refused, "{gate}");
            assert_eq!(at.join("docs/waiver").exists(), !refused, "{gate}");
            assert_eq!(at.join(".urzua/templates").exists(), !refused, "{gate}");
            assert_eq!(config(at), default, "{gate}");
        }
    }
}

/// A dry run over a configuration that stays as it is writes nothing, so a gate
/// does not keep it from showing what it would propose.
#[test]
fn a_dry_run_over_a_gated_configuration_still_shows_the_proposal() {
    let text = gating(".urzua");
    let dir = adopted("dry-gated", &text);
    let (code, report) = run(dir.path(), &["init", "--types", "adr", "--dry-run"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["templates"][0]["state"], "would-write", "{report}");
    assert_eq!(config(dir.path()), text);
}

/// What cannot be written is found before anything is.
#[cfg(unix)]
#[test]
fn a_run_that_cannot_write_one_file_writes_none() {
    use std::os::unix::fs::symlink;
    let outside = common::TempDir::new("urzua-first-waiver-outside");
    let away = outside.path().join("config.yaml");
    for (label, exists) in [("linked-out", true), ("dangling", false)] {
        let dir = adopted(label, HAND_WRITTEN);
        let path = dir.path().join(".urzua/config.yaml");
        std::fs::remove_file(&path).unwrap();
        if exists {
            std::fs::write(&away, HAND_WRITTEN).unwrap();
        } else {
            std::fs::remove_file(&away).unwrap();
        }
        symlink(&away, &path).unwrap();
        let before = tree(dir.path());
        for args in [
            &["init", "--types", "waiver"][..],
            &["init", "--types", "waiver", "--dry-run"],
            &[
                "init",
                "--types",
                "waiver",
                "--config",
                ".urzua/config.yaml",
            ],
        ] {
            if exists && args.contains(&"--config") {
                continue;
            }
            let (code, report) = run(dir.path(), args);
            assert_eq!(code, Some(2), "{label} {args:?}: {report}");
            assert_eq!(tree(dir.path()), before, "{label} {args:?}");
        }
        assert_eq!(away.exists(), exists, "{label}");
        if exists {
            assert_eq!(std::fs::read_to_string(&away).unwrap(), HAND_WRITTEN);
        }
    }

    let dir = adopted("directory-is-a-file", HAND_WRITTEN);
    write(dir.path(), "docs/waiver", "a file\n");
    let before = tree(dir.path());
    let (code, report) = run(dir.path(), &["init", "--types", "waiver"]);
    assert_eq!(code, Some(2), "{report}");
    assert_eq!(tree(dir.path()), before);
    assert_eq!(config(dir.path()), HAND_WRITTEN);
}

/// A run that changes nothing says what is wrong with the configuration that is
/// there, and never to delete it.
#[test]
fn a_run_over_a_configuration_it_leaves_says_why_and_what_to_do() {
    let broken = HAND_WRITTEN.replace("schema_version: 2", "schema_version: 2\nrecord_typos: {}");
    let adopt: &[&str] = &["init"];
    let waiver: &[&str] = &["init", "--types", "waiver"];
    let adr: &[&str] = &["init", "--types", "adr"];
    let both: &[&str] = &["init", "--types", "adr,waiver", "--dir", "records"];
    for (label, text, args, needles) in [
        (
            "second",
            HAND_WRITTEN,
            adr,
            &["already declares", "adr"][..],
        ),
        ("some", HAND_WRITTEN, both, &["already declares", "adr"]),
        (
            "unloadable",
            &broken,
            waiver,
            &["does not load", "record_typos"],
        ),
        ("empty", "", waiver, &["does not load"]),
        ("adopt", HAND_WRITTEN, adopt, &["already exists", "--types"]),
        (
            "adopt-broken",
            &broken,
            adopt,
            &["does not load", "record_typos"],
        ),
    ] {
        let dir = adopted(&format!("left-{label}"), text);
        let (code, report) = run(dir.path(), args);
        assert_eq!(code, Some(2), "{label}: {report}");
        let error = report["error"].as_str().unwrap();
        for needle in needles {
            assert!(error.contains(needle), "{label}: {error}");
        }
        assert!(!error.contains("remove"), "{label}: {error}");
        assert_eq!(config(dir.path()), text, "{label}");
        if label == "some" {
            assert_eq!(
                report["next_action_argv"],
                json!(["urzua", "init", "--types", "waiver", "--dir", "records"])
            );
        }
        if args.contains(&"--types") {
            let dry = [args, &["--dry-run"]].concat();
            let (code, report) = run(dir.path(), &dry);
            assert_eq!(code, Some(0), "{label}: {report}");
            let notices = report["notices"].to_string();
            assert!(notices.contains(needles[0]), "{label}: {notices}");
        }
    }
}

#[test]
fn a_dry_run_over_the_configuration_it_would_write_says_nothing_would_change() {
    let dir = repo("same");
    run(dir.path(), &["init", "--types", "adr"]);
    let (code, report) = run(dir.path(), &["init", "--types", "adr", "--dry-run"]);
    assert_eq!(code, Some(0), "{report}");
    let notices = report["notices"].to_string();
    assert!(notices.contains("nothing to change"), "{notices}");
    assert!(!notices.contains("refused"), "{notices}");
}

/// The steps of `adopt.md`: what was adopted only warns, so there is nothing to
/// waive, and the run says so.
#[test]
fn a_run_that_drafts_nothing_because_nothing_blocks_says_so() {
    let dir = repo("warn-only");
    write(dir.path(), "docs/adr/ADR-1-x.md", BROKEN);
    common::git(&dir, &["add", "-A"]);
    run(dir.path(), &["init"]);
    run(dir.path(), &["init", "--types", "waiver"]);
    common::git(&dir, &["add", "-A"]);

    let rule = "filename.title-consistency";
    let notice = |args: &[&str]| {
        let args = [&["waive", "--from-report"], args].concat();
        let (code, report) = run(dir.path(), &args);
        assert_eq!(code, Some(0), "{report}");
        let found = report["notices"].as_array().and_then(|all| {
            all.iter()
                .find(|n| n["subject"] == "waive.below-fail-on")
                .cloned()
        });
        (found, report)
    };
    let (found, report) = notice(&[]);
    assert_eq!(report["drafts"], json!([]));
    let found = found.unwrap_or_else(|| panic!("no notice: {report}"));
    let message = found["message"].as_str().unwrap();
    for needle in [rule, "`error`", "fail_on: warning"] {
        assert!(message.contains(needle), "{message}");
    }
    assert!(found["detail"]["rules"]
        .as_array()
        .unwrap()
        .contains(&json!(rule)));
    assert!(notice(&["--rule", rule]).0.is_some());
    assert!(
        notice(&["--rule", "header.required-fields"]).0.is_none(),
        "a filter that leaves no finding has nothing to explain"
    );

    let level = format!("{rule}: ");
    let raised = config(dir.path()).replace(&format!("{level}warn"), &format!("{level}error"));
    std::fs::write(dir.path().join(".urzua/config.yaml"), raised).unwrap();
    let (found, report) = notice(&[]);
    assert_eq!(report["drafts"].as_array().unwrap().len(), 1, "{report}");
    assert!(found.is_none(), "{report}");
}

/// What stands in the way of one file a run writes.
#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Gated,
    LinkedOut,
}

/// Puts `way` on `rel`; a gate goes into the repository's own configuration.
#[cfg(unix)]
fn obstruct(at: &Path, outside: &Path, rel: &str, way: Way) {
    if way == Way::Gated {
        return write(at, ".urzua/config.yaml", &gating(rel));
    }
    let link = at.join(rel);
    std::fs::create_dir_all(link.parent().unwrap()).unwrap();
    let target = outside.join("moved");
    if link.exists() {
        std::fs::rename(&link, &target).unwrap();
    }
    std::os::unix::fs::symlink(target, link).unwrap();
}

/// The dry run and the real run of `args` are refused alike, and neither writes.
#[cfg(unix)]
fn assert_refused_alike(at: &Path, args: &[&str], label: &str) {
    let before = tree(at);
    let (dry_code, dry) = run(at, &[args, &["--dry-run"]].concat());
    assert_eq!(tree(at), before, "{label}: the dry run wrote");
    let (code, real) = run(at, args);
    assert_eq!(tree(at), before, "{label}: the refused run wrote");
    assert_eq!(code, Some(2), "{label}: {real}");
    assert_eq!(dry_code, code, "{label}: {dry}");
    assert_eq!(dry["error"], real["error"], "{label}");
}

#[cfg(unix)]
#[test]
fn a_dry_run_is_refused_wherever_the_real_run_is() {
    const OTHER: &str = "other.yaml";
    let adopt: &[&str] = &["--config", OTHER, "init"];
    let fresh: &[&str] = &["--config", OTHER, "init", "--types", "rfc"];
    let adding: &[&str] = &["init", "--types", "waiver"];
    let own = ".urzua/config.yaml";
    for (mode, args, files) in [
        ("adopt", adopt, &[OTHER][..]),
        (
            "fresh",
            fresh,
            &[OTHER, ".urzua/templates/rfc.md", "docs/rfc"],
        ),
        ("again", fresh, &[".urzua/templates/rfc.md", "docs/rfc"]),
        (
            "adding",
            adding,
            &[own, ".urzua/templates/waiver.md", "docs/waiver"],
        ),
    ] {
        for rel in files {
            for way in [Way::Gated, Way::LinkedOut] {
                let label = format!("{mode} {rel} {way:?}");
                let outside = common::TempDir::new("urzua-first-waiver-away");
                let dir = adopted(&format!("alike-{mode}"), HAND_WRITTEN);
                let at = dir.path();
                if mode == "again" {
                    let (code, first) = run(at, args);
                    assert_eq!(code, Some(0), "{label}: {first}");
                    std::fs::remove_file(at.join(".urzua/templates/rfc.md")).unwrap();
                    std::fs::remove_dir_all(at.join("docs/rfc")).unwrap();
                }
                obstruct(at, outside.path(), rel, way);
                assert_refused_alike(at, args, &label);
            }
        }
    }
}

/// A run over exactly the configuration it would write still writes what is
/// missing beside it, and both runs name it.
#[test]
fn a_run_over_its_own_configuration_names_what_is_missing() {
    let dir = repo("missing");
    let at = dir.path();
    run(at, &["init", "--types", "adr"]);
    std::fs::remove_file(at.join(".urzua/templates/adr.md")).unwrap();
    for (args, state) in [
        (&["init", "--types", "adr", "--dry-run"][..], "would-write"),
        (&["init", "--types", "adr"], "written"),
    ] {
        let (code, report) = run(at, args);
        assert_eq!(code, Some(0), "{report}");
        assert_eq!(report["templates"][0]["state"], state, "{report}");
        let notices = report["notices"].to_string();
        assert!(!notices.contains("nothing to change"), "{notices}");
        assert!(notices.contains("stays as it is"), "{notices}");
        assert!(notices.contains(".urzua/templates/adr.md"), "{notices}");
    }
    let (_, report) = run(at, &["init", "--types", "adr"]);
    assert!(report["notices"].to_string().contains("nothing to change"));
}

#[test]
fn an_adopting_dry_run_over_a_configuration_says_the_real_run_is_refused() {
    let dir = adopted("adopt-dry", HAND_WRITTEN);
    let (code, real) = run(dir.path(), &["init"]);
    assert_eq!(code, Some(2), "{real}");
    let (code, dry) = run(dir.path(), &["init", "--dry-run"]);
    assert_eq!(code, Some(0), "{dry}");
    let said = dry["notices"].as_array().unwrap().iter().any(|n| {
        let message = n["message"].as_str().unwrap();
        message.contains("refused") && message.contains(real["error"].as_str().unwrap())
    });
    assert!(said, "{dry}");
}
