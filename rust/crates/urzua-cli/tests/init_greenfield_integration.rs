//! `urzua init --types` (SPEC-5, MILE-114): greenfield mode, built-in profiles
//! written out as visible config, starter templates, and the report of record-
//! shaped files nothing governs.
//!
//! Verifies: SPEC-5

mod common;

use std::io::Write;
use std::path::Path;

fn repo(label: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-greenfield-{label}"));
    common::git(&dir, &["init", "-q"]);
    common::git(&dir, &["config", "user.email", "test@example.com"]);
    common::git(&dir, &["config", "user.name", "test"]);
    write(dir.path(), "README.md", "# project\n");
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "fixture"]);
    dir
}

fn write(dir: &Path, rel: &str, body: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

fn run(dir: &Path, args: &[&str]) -> (Option<i32>, serde_json::Value, String) {
    let out = common::urzua()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("urzua binary should run");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let value = serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("not JSON: {e}\n{stdout}"));
    (out.status.code(), value, stdout)
}

fn config(dir: &Path) -> String {
    std::fs::read_to_string(dir.join(".urzua/config.yaml")).expect("config written")
}

#[test]
fn types_writes_a_config_and_templates_for_each_selected_profile() {
    let dir = repo("write");
    let (code, report, _) = run(dir.path(), &["init", "--types", "adr,rfc,spec,prd"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["status"], "ok");
    assert_eq!(report["written"], true);
    let names: Vec<&str> = report["proposed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["adr", "rfc", "spec", "prd"]);
    assert_eq!(report["proposed"][0]["dir"], "docs/adr");
    assert_eq!(report["proposed"][0]["prefix"], "ADR");
    assert_eq!(report["templates"].as_array().unwrap().len(), 4);
    for t in ["adr", "rfc", "spec", "prd"] {
        assert!(dir
            .path()
            .join(format!(".urzua/templates/{t}.md"))
            .is_file());
    }
}

/// The profile is written out as visible lines, never referenced by name.
#[test]
fn the_profiles_are_materialized_as_visible_rules_in_the_config() {
    let dir = repo("visible");
    run(dir.path(), &["init", "--types", "adr,rfc,spec,prd"]);
    let parsed = urzua_core::config::parse(&config(dir.path())).expect("config loads");
    for (name, field) in [
        ("adr", "Deciders"),
        ("rfc", "Author"),
        ("spec", "Subject"),
        ("prd", "Owner"),
    ] {
        let ty = parsed.record_types.get(name).expect(name);
        assert!(ty.required_fields.iter().any(|f| f == field), "{name}");
        assert!(
            ty.required_fields.iter().any(|f| f == "Stable-Id"),
            "{name}"
        );
        let statuses = ty.status_decl().expect("statuses written out");
        assert!(!statuses.values.is_empty(), "{name}");
    }
    let text = config(dir.path());
    assert!(!text.contains("profile:"), "no by-name reference: {text}");
    // The lifecycle is written out as visible config.
    let value: yaml_serde::Value = yaml_serde::from_str(&text).unwrap();
    let transitions = |t: &str| value["record_types"][t]["statuses"]["transitions"].clone();
    let list = |v: &yaml_serde::Value, from: &str| -> Vec<String> {
        v[from]
            .as_sequence()
            .map(|s| s.iter().map(|x| x.as_str().unwrap().to_string()).collect())
            .unwrap_or_default()
    };
    let adr = transitions("adr");
    assert_eq!(list(&adr, "Proposed"), ["Accepted", "Rejected"]);
    assert_eq!(list(&adr, "Accepted"), ["Superseded"]);
    let prd = transitions("prd");
    assert_eq!(list(&prd, "Draft"), ["Review"]);
    assert_eq!(list(&prd, "Review"), ["Approved", "Rejected"]);
    assert_eq!(list(&prd, "Approved"), ["Superseded"]);
    assert_eq!(
        list(&transitions("rfc"), "Discussion"),
        ["Accepted", "Rejected"]
    );
    assert_eq!(list(&transitions("spec"), "Accepted"), ["Shipped"]);
}

/// MILE-114 Done: the config greenfield init writes passes `check` with no finding,
/// over the records `new` scaffolds from its profiles, and every shipped type's
/// `new` writes the Stable-Id it requires.
#[test]
fn the_written_config_passes_check_and_new_writes_a_stable_id_for_every_type() {
    let dir = repo("check");
    run(dir.path(), &["init", "--types", "adr,rfc,spec,prd"]);
    for t in ["adr", "rfc", "spec", "prd"] {
        let new = common::urzua()
            .args(["new", t, "First thing", "--by", "tester"])
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert_eq!(
            new.status.code(),
            Some(0),
            "{t}: {}",
            String::from_utf8_lossy(&new.stdout)
        );
        let text = std::fs::read_dir(dir.path().join(format!("docs/{t}")))
            .unwrap()
            .filter_map(|e| {
                let path = e.unwrap().path();
                (path.extension().is_some_and(|x| x == "md")).then_some(path)
            })
            .map(|p| std::fs::read_to_string(p).unwrap())
            .next()
            .unwrap();
        assert!(text.contains("Stable-Id: "), "{t}: {text}");
    }
    common::git(&dir, &["add", "-A"]);
    // The scaffolded records hold the template's blank `Deciders` and `Owner`,
    // the only things left to fill in before `check` passes.
    let (code, report, _) = run(dir.path(), &["check"]);
    assert_eq!(code, Some(1), "{report}");
    assert_eq!(report["findings"].as_array().unwrap().len(), 2, "{report}");
    assert_eq!(rules_on(&report, "field.quality"), 2, "{report}");
    for (t, field) in [("adr", "Deciders"), ("prd", "Owner")] {
        let name = format!("docs/{t}/{}-1-first-thing.md", t.to_uppercase());
        let path = dir.path().join(name);
        let text = std::fs::read_to_string(&path).unwrap();
        let filled = text.replace(&format!("\n{field}:"), &format!("\n{field}: ana"));
        std::fs::write(&path, filled).unwrap();
    }
    let (code, report, _) = run(dir.path(), &["check"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["blocking"], false, "{report}");
}

/// Review finding 6.1 and 9.5: on an empty repository `init`, `doctor` and `check`
/// each pass, and `check` finds nothing. `check` over no record is `ok` with a
/// notice saying nothing was examined, never `not-run`, which is for a run that
/// could not look.
#[test]
fn on_an_empty_repository_init_doctor_and_check_all_pass_with_zero_findings() {
    let dir = repo("empty");
    let (code, init, _) = run(dir.path(), &["init", "--types", "adr,rfc"]);
    assert_eq!(code, Some(0), "{init}");
    common::git(&dir, &["add", "-A"]);

    let (code, doctor, _) = run(dir.path(), &["doctor"]);
    assert_eq!(code, Some(0), "{doctor}");
    let errors: Vec<&serde_json::Value> = doctor["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["status"] == "error")
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    // The authority block init wrote is a posture, not a forgotten gate.
    let authority = doctor["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["check"] == "authority-host")
        .expect("an authority-host check");
    assert_eq!(authority["status"], "ok", "{authority}");

    let (code, check, _) = run(dir.path(), &["check"]);
    assert_eq!(code, Some(0), "{check}");
    assert_eq!(check["status"], "ok", "{check}");
    assert_eq!(check["findings"], serde_json::json!([]), "{check}");
    assert_eq!(check["files_examined"], 0, "{check}");
    // Distinguishable from a pass over records: the notice says nothing was read.
    let notice = check["notices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["subject"] == "empty-corpus")
        .unwrap_or_else(|| panic!("no empty-corpus notice: {check}"));
    assert!(notice["message"]
        .as_str()
        .unwrap()
        .contains("no record exists yet"));
}

/// The directories `init` creates carry a `.gitkeep`, so a clone of the commit
/// still has them and `doctor` and `check` pass there too.
#[test]
fn the_declared_directories_exist_in_a_clone_of_the_first_commit() {
    let dir = repo("clone-source");
    let (_, init, _) = run(dir.path(), &["init", "--types", "adr,rfc"]);
    let states: Vec<(String, String)> = init["directories"]
        .as_array()
        .unwrap_or_else(|| panic!("no directories in the report: {init}"))
        .iter()
        .map(|d| {
            (
                d["path"].as_str().unwrap().to_string(),
                d["state"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(
        states,
        [
            ("docs/adr".to_string(), "written".to_string()),
            ("docs/rfc".to_string(), "written".to_string())
        ]
    );
    assert!(dir.path().join("docs/adr/.gitkeep").is_file());
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "init urzua"]);

    let clone = common::TempDir::new("urzua-greenfield-clone");
    let target = clone.path().join("copy");
    let source = dir.path().to_string_lossy().to_string();
    common::git(&clone, &["clone", "-q", &source, "copy"]);
    let (code, doctor, _) = run(&target, &["doctor"]);
    assert_eq!(code, Some(0), "{doctor}");
    let (code, check, _) = run(&target, &["check"]);
    assert_eq!(code, Some(0), "{check}");
    assert_eq!(check["findings"], serde_json::json!([]), "{check}");
}

#[test]
fn a_directory_that_exists_is_kept_and_a_dry_run_creates_none() {
    let dir = repo("dirs");
    write(dir.path(), "docs/adr/notes.txt", "mine\n");
    let (_, dry, _) = run(dir.path(), &["init", "--types", "adr,rfc", "--dry-run"]);
    let state = |report: &serde_json::Value, ty: &str| -> String {
        report["directories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["type"] == ty)
            .unwrap_or_else(|| panic!("{ty} absent: {report}"))["state"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(state(&dry, "adr"), "kept");
    assert_eq!(state(&dry, "rfc"), "would-write");
    assert!(!dir.path().join("docs/rfc").exists());
    let (_, real, _) = run(dir.path(), &["init", "--types", "adr,rfc"]);
    assert_eq!(state(&real, "adr"), "kept");
    assert_eq!(state(&real, "rfc"), "written");
    assert!(!dir.path().join("docs/adr/.gitkeep").exists());
    assert!(dir.path().join("docs/rfc/.gitkeep").is_file());
}

/// Review finding 6.5: the `spec` profile declares `revision_log.version_bump`, so
/// `revision-log.version-bump-required` has a declaration to read and is proposed;
/// a selection with no versioned type still names it as withheld.
#[test]
fn the_spec_profile_proposes_the_version_bump_rule_and_other_selections_withhold_it() {
    const RULE: &str = "revision-log.version-bump-required";
    let with = repo("bump-spec");
    let (_, report, _) = run(with.path(), &["init", "--types", "spec"]);
    assert!(
        config(with.path()).contains(RULE),
        "{}",
        config(with.path())
    );
    let withheld = |report: &serde_json::Value| -> String {
        report["notices"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n["subject"] == "rule-applicability")
            .map(|n| n["message"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert!(!withheld(&report).contains(RULE), "{}", withheld(&report));

    let without = repo("bump-adr");
    let (_, report, _) = run(without.path(), &["init", "--types", "adr"]);
    assert!(!config(without.path()).contains(RULE));
    let text = withheld(&report);
    assert!(
        text.contains(RULE) && text.contains("revision_log.version_bump"),
        "{text}"
    );
}

/// Review finding 6.2: every rule greenfield proposes examines a record of the
/// corpus it was written for: four types with one scaffolded record each, and a
/// second that names the first.
#[test]
fn every_rule_greenfield_proposes_examines_a_record() {
    let dir = repo("zero-examined");
    run(dir.path(), &["init", "--types", "adr,rfc,spec,prd"]);
    for t in ["adr", "rfc", "spec", "prd"] {
        let new = common::urzua()
            .args(["new", t, "First thing", "--by", "tester"])
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert_eq!(new.status.code(), Some(0), "{t}");
    }
    // A pointer rule reads a link, and only a replacement writes the first one.
    let (_, new, _) = run(
        dir.path(),
        &["new", "adr", "Second thing", "--by", "tester"],
    );
    let second = dir.path().join(new["path"].as_str().unwrap());
    let text = std::fs::read_to_string(&second).unwrap();
    std::fs::write(
        &second,
        text.replace("\nSupersedes:", "\nSupersedes: ADR-1"),
    )
    .unwrap();
    common::git(&dir, &["add", "-A"]);
    let (_, report, _) = run(dir.path(), &["check"]);
    let idle: Vec<String> = report["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["status"] == "ran" && r["population"]["examined"] == 0)
        .map(|r| r["rule"].as_str().unwrap().to_string())
        // A rule on for every configuration is not one init proposes; here it
        // finds no evidence pin to examine.
        .filter(|rule| urzua_core::rules::default_on(rule).is_none())
        .collect();
    assert!(idle.is_empty(), "ran over zero records: {idle:?}");
}

#[test]
fn dir_sets_the_layout_root() {
    let dir = repo("dir");
    let (code, report, _) = run(dir.path(), &["init", "--types", "adr", "--dir", "handbook"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["proposed"][0]["dir"], "handbook/adr");
    assert!(config(dir.path()).contains("handbook/adr"));
}

#[test]
fn an_unknown_type_is_refused_by_name_and_nothing_is_written() {
    let dir = repo("unknown");
    let (code, report, _) = run(dir.path(), &["init", "--types", "adr,widget"]);
    assert_eq!(code, Some(2));
    let msg = report["error"].as_str().unwrap();
    assert!(msg.contains("widget") && msg.contains("prd"), "{msg}");
    assert!(!dir.path().join(".urzua").exists());
}

#[test]
fn a_type_listed_twice_is_refused() {
    let dir = repo("dup");
    let (code, report, _) = run(dir.path(), &["init", "--types", "adr,adr"]);
    assert_eq!(code, Some(2), "{report}");
    assert!(!dir.path().join(".urzua").exists());
}

#[test]
fn a_dir_that_leaves_the_repository_is_refused() {
    let dir = repo("escape");
    for bad in ["../x", "/abs", ".hidden"] {
        let (code, _, _) = run(dir.path(), &["init", "--types", "adr", "--dir", bad]);
        assert_eq!(code, Some(2), "{bad}");
    }
    assert!(!dir.path().join(".urzua").exists());
}

#[test]
fn dry_run_matches_the_real_run_byte_for_byte_and_writes_nothing() {
    let dir = repo("dry");
    let (code, dry, _) = run(dir.path(), &["init", "--types", "adr,rfc", "--dry-run"]);
    assert_eq!(code, Some(0));
    assert_eq!(dry["written"], false);
    assert!(!dir.path().join(".urzua").exists());
    run(dir.path(), &["init", "--types", "adr,rfc"]);
    assert_eq!(dry["config_yaml"].as_str().unwrap(), config(dir.path()));
}

/// SPEC-5 success criterion: a re-run that would write the same config is a
/// no-op exiting 0; one that would write a different config is refused.
#[test]
fn a_rerun_with_the_same_selection_is_a_no_op_and_a_different_one_is_refused() {
    let dir = repo("rerun");
    run(dir.path(), &["init", "--types", "adr,rfc"]);
    let before = config(dir.path());
    write(dir.path(), ".urzua/templates/adr.md", "# mine\n");
    let (code, report, _) = run(dir.path(), &["init", "--types", "adr,rfc"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["written"], false);
    assert_eq!(config(dir.path()), before);
    assert_eq!(
        std::fs::read_to_string(dir.path().join(".urzua/templates/adr.md")).unwrap(),
        "# mine\n",
        "a hand-edited template is never overwritten"
    );
    let (code, _, _) = run(dir.path(), &["init", "--types", "adr,rfc,spec"]);
    assert_eq!(code, Some(2));
}

/// SPEC-5 success criterion: unclassified files are reported, not errored.
#[test]
fn record_shaped_files_outside_the_selected_types_are_reported_not_errored() {
    let dir = repo("unclassified");
    write(
        dir.path(),
        "notes/0001-x.md",
        "---\nStatus: Draft\n---\n# x\n",
    );
    write(dir.path(), "0002-y.md", "---\nStatus: Draft\n---\n# y\n");
    write(
        dir.path(),
        "docs/adr/ADR-1-z.md",
        "---\nStatus: Proposed\n---\n# z\n",
    );
    common::git(&dir, &["add", "-A"]);
    let (code, report, _) = run(dir.path(), &["init", "--types", "adr"]);
    assert_eq!(code, Some(0), "{report}");
    let notices = report["notices"].to_string();
    assert!(notices.contains("notes/0001-x.md"), "{notices}");
    assert!(notices.contains("0002-y.md"), "{notices}");
    assert!(!notices.contains("ADR-1-z.md"), "{notices}");
    assert_eq!(report["proposed"][0]["record_count"], 1);
}

#[test]
fn greenfield_touches_only_the_urzua_directory() {
    let dir = repo("touched");
    run(dir.path(), &["init", "--types", "adr,rfc"]);
    let out = std::process::Command::new("git")
        .args(["status", "--porcelain", "-uall"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let status = String::from_utf8_lossy(&out.stdout).to_string();
    // The config, the templates, and each record directory's `.gitkeep`.
    for line in status.lines() {
        assert!(
            line.starts_with("?? .urzua/")
                || line == "?? docs/adr/.gitkeep"
                || line == "?? docs/rfc/.gitkeep",
            "{status}"
        );
    }
}

#[test]
fn dir_without_types_is_refused_instead_of_ignored() {
    let dir = repo("dir-alone");
    write(
        dir.path(),
        "docs/adr/ADR-1-x.md",
        "---\nStatus: Accepted\n---\n# x\n",
    );
    common::git(&dir, &["add", "-A"]);
    let (code, report, _) = run(dir.path(), &["init", "--dir", "docs"]);
    assert_eq!(code, Some(2), "{report}");
    assert!(!dir.path().join(".urzua").exists());
}

/// Without `--types` and without a terminal, an empty repository gets the same
/// refusal adopt always gave: no prompt is attempted.
#[test]
fn with_no_types_and_no_terminal_an_empty_repository_is_refused_not_prompted() {
    let dir = repo("noprompt");
    let (code, report, _) = run(dir.path(), &["init"]);
    assert_eq!(code, Some(2));
    assert!(report["error"]
        .as_str()
        .unwrap()
        .contains("nothing to adopt"));
}

/// MILE-114: adopt reports a record-shaped file it cannot classify by path
/// (one at the repository root has no directory to name a type) as a notice.
#[test]
fn adopt_reports_a_root_level_record_it_could_not_classify() {
    let dir = repo("adopt-root");
    write(
        dir.path(),
        "docs/adr/ADR-1-x.md",
        "---\nStatus: Accepted\n---\n# x\n",
    );
    write(
        dir.path(),
        "0007-stray.md",
        "---\nStatus: Draft\n---\n# s\n",
    );
    common::git(&dir, &["add", "-A"]);
    let (code, report, _) = run(dir.path(), &["init"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["written"], true);
    assert!(report["notices"].to_string().contains("0007-stray.md"));
}

/// MILE-366: `init` never reads a terminal. Run once with standard input a pipe
/// and once under `script`, which gives the binary a pseudo terminal, it prints
/// the same report; the binary's standard output is redirected to a file inside
/// `script`, so the transcript holds anything shown on the terminal.
#[test]
#[cfg_attr(
    target_os = "macos",
    ignore = "BUG-287: the test drives util-linux `script`; the BSD `script` takes different arguments"
)]
fn init_prints_the_same_report_with_and_without_a_terminal() {
    let dir = repo("menu");
    let (_, piped, _) = run(dir.path(), &["init"]);
    let binary = common::urzua().get_program().to_os_string();
    let stdout_file = dir.path().join("..").join(format!(
        "urzua-menu-stdout-{}.json",
        dir.path().file_name().unwrap().to_string_lossy()
    ));
    let mut script = std::process::Command::new("script");
    script
        .args([
            "-qec",
            &(format!(
                "{} init > {}",
                binary.to_string_lossy(),
                stdout_file.display()
            )),
            "/dev/null",
        ])
        .env("PATH", common::path_with_stub_gh())
        .current_dir(dir.path())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped());
    let mut child = script
        .spawn()
        .expect("`script` (util-linux) is needed for this test");
    // The temporary handle drops at the end of the statement, closing the input.
    child
        .stdin
        .take()
        .unwrap()
        .write_all("adr, 3\n".as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let transcript = String::from_utf8_lossy(&out.stdout).to_string();
    let stdout = std::fs::read_to_string(&stdout_file).unwrap();
    let _ = std::fs::remove_file(&stdout_file);
    let on_terminal: serde_json::Value =
        serde_json::from_str(stdout.trim()).expect("standard output is the JSON report only");
    assert_eq!(on_terminal, piped, "transcript: {transcript}");
    // The terminal echoes the typed input back; nothing else may appear.
    assert!(
        transcript.replace("adr, 3", "").trim().is_empty(),
        "nothing is shown: {transcript}"
    );
    assert!(!dir.path().join(".urzua").exists());
}

/// `MILE-376`: the milestone profile writes the type out whole, `new` makes a
/// record from its template that `check` passes, and the type's own rules fire
/// on a planted violation.
#[test]
fn the_milestone_profile_declares_the_type_and_check_judges_a_record_of_it() {
    let dir = repo("milestone");
    let (code, report, _) = run(
        dir.path(),
        &["init", "--types", "adr,milestone", "--dir", "docs"],
    );
    assert_eq!(code, Some(0), "{report}");
    let cfg = config(dir.path());
    for line in [
        "pointer_fields:",
        "narrative_fields:",
        "- Blocked-on",
        "prefix: MILE\n",
        "- name: Done means",
        "WontDo",
        "values:\n      - Planned\n      - InProgress\n      - Done\n      - WontDo",
    ] {
        assert!(cfg.contains(line), "missing {line:?} in\n{cfg}");
    }
    assert!(dir.path().join(".urzua/templates/milestone.md").is_file());
    assert!(dir.path().join("docs/milestone").is_dir());

    let (_, new, _) = run(
        dir.path(),
        &[
            "new",
            "milestone",
            "Plan the first release",
            "--by",
            "tester",
        ],
    );
    let path = new["path"].as_str().unwrap_or_else(|| panic!("{new}"));
    common::git(&dir, &["add", "-A"]);
    let (code, checked, _) = run(dir.path(), &["check", "docs/"]);
    assert_eq!(code, Some(0), "{checked}");
    assert_eq!(checked["findings"], serde_json::json!([]), "{checked}");
    assert_eq!(checked["examined"]["files"], 1, "{checked}");

    let text = std::fs::read_to_string(dir.path().join(path)).unwrap();
    let planted = text.replace("## Done means", "## Scope").replacen(
        "---\n# ",
        "Implements: see the other one, it is related\n---\n# ",
        1,
    );
    std::fs::write(dir.path().join(path), planted).unwrap();
    let (_, checked, _) = run(dir.path(), &["check", "docs/"]);
    let rules: Vec<&str> = checked["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["file"].as_str() == Some(path))
        .filter_map(|f| f["rule"].as_str())
        .collect();
    assert!(rules.contains(&"section.required"), "{rules:?}\n{checked}");
    assert!(
        rules.contains(&"header.pointer-field-clean"),
        "{rules:?}\n{checked}"
    );
}

#[test]
fn init_help_and_the_adopt_guide_list_the_milestone_profile() {
    let out = common::urzua().args(["init", "--help"]).output().unwrap();
    let help = String::from_utf8_lossy(&out.stdout);
    assert!(help.contains("prd, milestone"), "{help}");
    let guide = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/reference/adopt.md");
    let guide = std::fs::read_to_string(guide).unwrap();
    assert!(guide.contains("`prd`, `milestone`"), "adopt.md");
}

fn new_milestone(dir: &Path, title: &str) -> (String, String) {
    let (_, new, _) = run(dir, &["new", "milestone", title, "--by", "tester"]);
    let path = new["path"].as_str().unwrap_or_else(|| panic!("{new}"));
    let id = std::path::Path::new(path)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .split('-')
        .take(2)
        .collect::<Vec<_>>()
        .join("-");
    (path.to_string(), id)
}

fn rules_on(checked: &serde_json::Value, rule: &str) -> usize {
    checked["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"].as_str() == Some(rule))
        .count()
}

/// `MILE-376`: the milestone profile declares the sequencing pair, so a
/// dependency cycle and a dangling `Depends-on` are findings, not an `ok`.
#[test]
fn the_milestone_profile_enables_the_sequence_rules_and_a_cycle_is_reported() {
    let dir = repo("milestone-sequence");
    let (code, _, _) = run(dir.path(), &["init", "--types", "milestone"]);
    assert_eq!(code, Some(0));
    let cfg = config(dir.path());
    for (rule, level) in [
        ("sequence.cycle", "error"),
        ("sequence.unresolved-blocker", "error"),
        ("sequence.status-agreement", "warn"),
    ] {
        assert!(
            cfg.contains(&format!("{rule}: {level}")),
            "{rule} missing in\n{cfg}"
        );
    }
    let (a, a_id) = new_milestone(dir.path(), "First");
    let (b, b_id) = new_milestone(dir.path(), "Second");
    for (path, other) in [(&a, &b_id), (&b, &a_id)] {
        let text = std::fs::read_to_string(dir.path().join(path)).unwrap();
        let text = text.replacen("---\n# ", &format!("Depends-on: {other}\n---\n# "), 1);
        std::fs::write(dir.path().join(path), text).unwrap();
    }
    common::git(&dir, &["add", "-A"]);
    let (_, checked, _) = run(dir.path(), &["check", "docs/"]);
    assert_eq!(rules_on(&checked, "sequence.cycle"), 2, "{checked}");

    let text = std::fs::read_to_string(dir.path().join(&a)).unwrap();
    std::fs::write(
        dir.path().join(&a),
        text.replace(&format!("Depends-on: {b_id}"), "Depends-on: MILE-9999"),
    )
    .unwrap();
    let (_, checked, _) = run(dir.path(), &["check", "docs/"]);
    assert_eq!(rules_on(&checked, "sequence.cycle"), 0, "{checked}");
    assert_eq!(rules_on(&checked, "pointer.resolution"), 1, "{checked}");
}

/// `MILE-376`: what the profile declares for a milestone's lifecycle and log is
/// held by a check, so removing either from the profile turns a test red.
#[test]
fn the_milestone_profile_declares_its_lifecycle_and_revision_log() {
    let dir = repo("milestone-lifecycle");
    run(dir.path(), &["init", "--types", "milestone"]);
    let cfg = config(dir.path());
    for line in [
        "initial:\n      - Planned\n      - Done\n",
        "progress:\n      - InProgress\n      - Done\n",
        "Done:\n        - Planned\n        - InProgress\n",
        "revision_log:\n      marker: '**Revision log**'\n      required: true\n",
    ] {
        assert!(cfg.contains(line), "missing {line:?} in\n{cfg}");
    }
    assert!(!cfg.contains("version_bump"), "{cfg}");

    let (path, _) = new_milestone(dir.path(), "Log");
    common::git(&dir, &["add", "-A"]);
    let text = std::fs::read_to_string(dir.path().join(&path)).unwrap();
    let at = text
        .find("**Revision log**")
        .expect("template carries a log");
    std::fs::write(dir.path().join(&path), &text[..at]).unwrap();
    let (_, checked, _) = run(dir.path(), &["check", "docs/"]);
    assert_eq!(
        rules_on(&checked, "revision-log.change-class-required"),
        1,
        "{checked}"
    );
}

/// `SPEC-6`: a milestone may be filed `Done` by the PR that delivers it, and
/// is reopened from `Done` to `Planned`; `Done` back to `Done` is not a move.
#[test]
fn a_milestone_filed_done_is_allowed_and_a_done_milestone_cannot_move_to_wontdo() {
    let dir = repo("milestone-done");
    run(dir.path(), &["init", "--types", "milestone"]);
    let (path, _) = new_milestone(dir.path(), "Delivered");
    let text = std::fs::read_to_string(dir.path().join(&path)).unwrap();
    assert!(text.contains("Status: Planned"), "{text}");
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "plan"]);
    let done = text.replace("Status: Planned", "Status: Done");
    std::fs::write(dir.path().join(&path), &done).unwrap();
    common::git(&dir, &["add", "-A"]);
    let (_, checked, _) = run(dir.path(), &["check", "docs/", "--base", "HEAD"]);
    assert_eq!(
        rules_on(&checked, "status.transition-allowed"),
        0,
        "{checked}"
    );
    common::git(&dir, &["commit", "-q", "-m", "done"]);
    std::fs::write(
        dir.path().join(&path),
        done.replace("Status: Done", "Status: WontDo"),
    )
    .unwrap();
    common::git(&dir, &["add", "-A"]);
    let (_, checked, _) = run(dir.path(), &["check", "docs/", "--base", "HEAD"]);
    assert_eq!(
        rules_on(&checked, "status.transition-allowed"),
        1,
        "{checked}"
    );

    let (second, _) = new_milestone(dir.path(), "Filed done");
    let t2 = std::fs::read_to_string(dir.path().join(&second)).unwrap();
    std::fs::write(
        dir.path().join(&second),
        t2.replace("Status: Planned", "Status: Done"),
    )
    .unwrap();
    common::git(&dir, &["add", "-A"]);
    let (_, checked, _) = run(dir.path(), &["check", "docs/", "--base", "HEAD"]);
    let on_second: Vec<_> = checked["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["file"].as_str() == Some(second.as_str()))
        .filter(|f| f["rule"].as_str() == Some("status.transition-allowed"))
        .collect();
    assert!(on_second.is_empty(), "{checked}");
}

/// A rule a profile turns on that no type of the profile declares a key for
/// examines nothing, which `check` reports as `config.scope-matches-nothing`.
#[test]
fn no_profile_enables_a_rule_that_examines_no_record_it_declares() {
    for profile in [
        "adr",
        "rfc",
        "spec",
        "prd",
        "milestone",
        "skill",
        "command",
        "adr,rfc,spec,prd,milestone,skill,command",
    ] {
        let dir = repo(&format!("scope-{}", profile.replace(',', "-")));
        let (code, report, _) = run(dir.path(), &["init", "--types", profile]);
        assert_eq!(code, Some(0), "{profile}: {report}");
        common::git(&dir, &["add", "-A"]);
        let (_, checked, _) = run(dir.path(), &["check"]);
        let idle: Vec<&str> = checked["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["rule"] == "config.scope-matches-nothing")
            .filter_map(|f| f["message"].as_str())
            .collect();
        assert!(idle.is_empty(), "{profile}: {idle:?}\n{checked}");
    }
}

/// `ADR-117` part 5: a profile with a status that means replaced declares both
/// link fields, the pair they form and the key, and a selection without one
/// writes none of it.
#[test]
fn a_profile_that_can_be_superseded_declares_its_links_and_its_status() {
    let dir = repo("superseded-config");
    run(
        dir.path(),
        &["init", "--types", "adr,rfc,prd,spec,milestone"],
    );
    let parsed = urzua_core::config::parse(&config(dir.path())).expect("config loads");
    for (name, ty) in &parsed.record_types {
        let replaceable = ["adr", "rfc", "prd"].contains(&name.as_str());
        let superseded = ty.status_decl().and_then(|d| d.superseded);
        assert_eq!(superseded.is_some(), replaceable, "{name}");
        let template =
            std::fs::read_to_string(dir.path().join(format!(".urzua/templates/{name}.md")))
                .unwrap();
        for field in ["Supersedes", "Superseded-by"] {
            assert_eq!(
                ty.known_fields.as_ref().unwrap().iter().any(|f| f == field),
                replaceable,
                "{name}"
            );
            assert_eq!(
                ty.pointer_fields
                    .as_ref()
                    .is_some_and(|p| p.iter().any(|f| f == field)),
                replaceable,
                "{name}"
            );
            assert_eq!(
                template.contains(&format!("\n{field}:")),
                replaceable,
                "{name}"
            );
        }
    }
    let pair = parsed
        .relation_pairs
        .iter()
        .find(|p| p.name == "supersession")
        .expect("the pair");
    assert_eq!(pair.types.as_deref().unwrap(), ["adr", "rfc", "prd"]);
    assert!(!pair.cross_type);

    let without = repo("superseded-none");
    run(without.path(), &["init", "--types", "spec,milestone"]);
    let text = config(without.path());
    assert!(!text.contains("supersession"), "{text}");
}

/// The first replacement in a freshly initialised repository, end to end: filed,
/// linked, accepted, completed, and clean at each step a person would commit.
#[test]
fn a_decision_is_superseded_end_to_end_in_a_fresh_repository() {
    for (kind, accepted, extra) in [
        ("adr", "Accepted", "Deciders"),
        ("rfc", "Accepted", ""),
        ("prd", "Approved", "Owner"),
    ] {
        let dir = repo(&format!("supersede-{kind}"));
        let at = dir.path();
        run(at, &["init", "--types", kind]);
        let id = |n: u32| format!("{}-{n}", kind.to_uppercase());
        let file_new = |title: &str| -> std::path::PathBuf {
            let (code, new, _) = run(at, &["new", kind, title, "--by", "tester"]);
            assert_eq!(code, Some(0), "{new}");
            let path = at.join(new["path"].as_str().unwrap());
            let text = std::fs::read_to_string(&path).unwrap();
            let filled = if extra.is_empty() {
                text
            } else {
                text.replace(&format!("\n{extra}:"), &format!("\n{extra}: ana"))
            };
            std::fs::write(&path, filled).unwrap();
            common::git(&dir, &["add", "-A"]);
            path
        };
        let set_status = |path: &std::path::Path, status: &str| {
            let text = std::fs::read_to_string(path).unwrap();
            let line = text.lines().find(|l| l.starts_with("Status:")).unwrap();
            std::fs::write(path, text.replacen(line, &format!("Status: {status}"), 1)).unwrap();
        };
        let clean = |step: &str| {
            let (code, report, _) = run(at, &["check", "--fail-on", "warning"]);
            assert_eq!(code, Some(0), "{kind}, {step}: {report}");
        };
        let supersede = |step: &str, writes: usize| {
            let (code, report, _) = run(
                at,
                &[
                    "supersede",
                    &id(1),
                    "--with",
                    &id(2),
                    "--apply",
                    "--by",
                    "tester",
                    "--reason",
                    "asked for on Monday",
                ],
            );
            assert_eq!(code, Some(0), "{kind}, {step}: {report}");
            assert_eq!(
                report["writes"].as_array().unwrap().len(),
                writes,
                "{kind}, {step}: {report}"
            );
        };

        let first = file_new("First choice");
        clean("the first record is filed");
        set_status(&first, accepted);
        clean("the first record is accepted");
        let second = file_new("Second choice");
        supersede("the proposal names what it replaces", 1);
        clean("the replacement is a proposal");
        set_status(&second, accepted);
        let (code, report, _) = run(at, &["check"]);
        assert_eq!(
            code,
            Some(1),
            "{kind}: a forgotten second half blocks: {report}"
        );
        supersede("the accepted replacement completes it", 1);
        clean("superseded");
        let text = std::fs::read_to_string(&first).unwrap();
        assert!(text.contains("\nStatus: Superseded\n"), "{text}");
        assert!(
            text.contains(&format!("\nSuperseded-by: {}\n", id(2))),
            "{text}"
        );
        let (code, doctor, _) = run(at, &["doctor"]);
        assert_eq!(code, Some(0), "{doctor}");
        let notes: Vec<&serde_json::Value> = doctor["checks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["check"] == "superseded-status-undeclared")
            .collect();
        assert!(notes.is_empty(), "{notes:?}");
    }
}
