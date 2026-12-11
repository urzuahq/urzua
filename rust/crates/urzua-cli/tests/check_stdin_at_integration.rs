//! MILE-399: `urzua check --stdin-path PATH --at REV` judges one record's
//! proposed content against commit REV: the configuration, the `authority`
//! table, the record's previous version and the records it links to are REV's,
//! never the work tree's. Real git-repo fixtures, real binary; all output is JSON.

mod common;

use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git should run");
    assert!(out.status.success(), "git {args:?} failed: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn run_stdin(dir: &Path, args: &[&str], stdin: &str) -> std::process::Output {
    run_stdin_with(common::urzua(), dir, args, stdin)
}

fn run_stdin_with(
    mut cmd: Command,
    dir: &Path,
    args: &[&str],
    stdin: &str,
) -> std::process::Output {
    use std::io::Write;
    let mut child = cmd
        .args(args)
        .current_dir(dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("urzua binary should run");
    // A refusal exits before reading stdin, so a broken pipe is not a failure.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    child.wait_with_output().unwrap()
}

fn json(out: &std::process::Output) -> serde_json::Value {
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {out:?}"))
}

fn config(required: &str, authority: bool) -> String {
    let mut c = format!(
        "schema_version: 2\nrules: {{header.required-fields: error, relation.supersession-reciprocity: error, status.transition-allowed: error}}\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: [{required}]\n    known_fields: [\"Supersedes / Superseded-by\"]\n    statuses: {{values: [Proposed, Accepted], initial: [Proposed], transitions: {{Proposed: [Accepted], Accepted: []}}}}\n"
    );
    if authority {
        c.push_str("authority:\n  deciders:\n    maintainers: {logins: [Alice]}\n  gates:\n    - {paths: [\"docs/adr/ADR-1-a.md\"], by: maintainers}\n");
    }
    c
}

const ADR_1: &str = "docs/adr/ADR-1-a.md";
const ADR_2: &str = "docs/adr/ADR-2-b.md";

fn adr(n: u32, status: &str, extra: &str) -> String {
    format!("---\nStatus: {status}\n{extra}---\n# ADR-{n}: T\n\nprose\n")
}

/// Two commits and a dirty work tree, each with its own answer:
/// - `base`: `Date` is required, no `authority`, ADR-2 does not exist.
/// - `tip`: only `Status` is required, `authority` protects ADR-1, ADR-2 is
///   committed `Accepted`.
/// - the work tree (HEAD is `tip`): `Owner` is required, ADR-1 names ADR-2
///   back, ADR-2 is `Proposed` on disk.
///
/// Returns the directory and the two commit ids.
fn fixture(name: &str) -> (common::TempDir, String, String) {
    let dir = common::TempDir::new(&format!("urzua-check-stdin-at-{name}"));
    std::fs::create_dir_all(dir.join("docs/adr")).unwrap();
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["config", "user.name", "test"]);
    let write = |p: &str, s: &str| std::fs::write(dir.join(p), s).unwrap();
    write(".urzua/config.yaml", &config("\"Status\", \"Date\"", false));
    write(ADR_1, &adr(1, "Accepted", ""));
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "base"]);
    let base = git(&dir, &["rev-parse", "HEAD"]);
    write(".urzua/config.yaml", &config("\"Status\"", true));
    write(ADR_2, &adr(2, "Accepted", ""));
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "tip"]);
    let tip = git(&dir, &["rev-parse", "HEAD"]);
    write(
        ".urzua/config.yaml",
        &config("\"Status\", \"Owner\"", false),
    );
    write(
        ADR_1,
        &adr(1, "Accepted", "Supersedes / Superseded-by: ADR-2\n"),
    );
    write(ADR_2, &adr(2, "Proposed", ""));
    (dir, base, tip)
}

/// ADR-2 proposed `Proposed`, superseding ADR-1, with neither `Date` nor `Owner`.
fn proposal() -> String {
    adr(2, "Proposed", "Supersedes / Superseded-by: ADR-1\n")
}

fn findings(v: &serde_json::Value) -> Vec<(String, String)> {
    v["findings"]
        .as_array()
        .unwrap_or_else(|| panic!("a report: {v}"))
        .iter()
        .map(|f| {
            (
                f["rule"].as_str().unwrap().to_string(),
                f["message"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn has(found: &[(String, String)], rule: &str, needle: &str) -> bool {
    found.iter().any(|(r, m)| r == rule && m.contains(needle))
}

#[test]
fn the_same_proposal_is_judged_against_each_commit_and_not_the_work_tree() {
    let (dir, base, tip) = fixture("three-answers");
    let judge = |extra: &[&str]| {
        let mut args = vec!["check", "--stdin-path", ADR_2];
        args.extend_from_slice(extra);
        findings(&json(&run_stdin(&dir, &args, &proposal())))
    };

    // The base commit: its config requires Date, its ADR-1 does not name ADR-2
    // back and no authority protects ADR-1; ADR-2 is new there.
    let at_base = judge(&["--at", &base]);
    assert!(
        has(&at_base, "header.required-fields", "'Date'"),
        "{at_base:?}"
    );
    assert!(
        has(
            &at_base,
            "relation.supersession-reciprocity",
            "urzua fix --apply"
        ),
        "{at_base:?}"
    );
    assert_eq!(at_base.len(), 2, "{at_base:?}");

    // The tip commit: only Status is required, its authority protects ADR-1, and
    // its copy of ADR-2 is Accepted, from which Proposed is not an edge.
    let at_tip = judge(&["--at", &tip]);
    assert!(
        has(
            &at_tip,
            "relation.supersession-reciprocity",
            "is a protected path"
        ),
        "{at_tip:?}"
    );
    assert!(
        has(&at_tip, "status.transition-allowed", "Accepted"),
        "{at_tip:?}"
    );
    assert_eq!(at_tip.len(), 2, "{at_tip:?}");

    // The work tree's own answer is a third one: Owner is required and ADR-1 on
    // disk names ADR-2 back.
    let work_tree = judge(&[]);
    assert!(
        has(&work_tree, "header.required-fields", "'Owner'"),
        "{work_tree:?}"
    );
    assert!(
        !work_tree
            .iter()
            .any(|(r, _)| r == "relation.supersession-reciprocity"),
        "{work_tree:?}"
    );
}

#[test]
fn the_scope_names_the_commit_judged_against() {
    let (dir, base, _) = fixture("scope");
    git(&dir, &["tag", "the-base", &base]);
    let v = json(&run_stdin(
        &dir,
        &["check", "--stdin-path", ADR_2, "--at", "the-base"],
        &proposal(),
    ));
    assert_eq!(v["scope"]["source"], "stdin", "{v}");
    assert_eq!(v["scope"]["at"], base, "{v}");
    assert_eq!(v["files_examined"], 1, "{v}");
}

#[test]
fn without_at_the_scope_has_no_commit() {
    let (dir, _, _) = fixture("no-at");
    let v = json(&run_stdin(
        &dir,
        &["check", "--stdin-path", ADR_2],
        &proposal(),
    ));
    assert!(v["scope"].get("at").is_none(), "{v}");
}

#[test]
fn the_run_leaves_no_checkout_behind_and_writes_nothing() {
    let (dir, base, _) = fixture("cleanup");
    let before = git(&dir, &["status", "--porcelain"]);
    let out = run_stdin(
        &dir,
        &["check", "--stdin-path", ADR_2, "--at", &base],
        &proposal(),
    );
    assert!(json(&out).get("error").is_none(), "{out:?}");
    assert_eq!(git(&dir, &["status", "--porcelain"]), before);
    assert_eq!(
        git(&dir, &["worktree", "list", "--porcelain"])
            .matches("worktree ")
            .count(),
        1
    );
}

#[test]
fn at_needs_stdin_path_and_refuses_base_and_config() {
    let (dir, base, _) = fixture("refused");
    let cases: [(&[&str], &str); 4] = [
        (&["check", "--at", &base], "needs --stdin-path"),
        (&["check", "--at", &base, ADR_1], "needs --stdin-path"),
        (
            &["check", "--at", &base, "--base", &base],
            "needs --stdin-path",
        ),
        (
            &[
                "--config",
                ".urzua/config.yaml",
                "check",
                "--stdin-path",
                ADR_2,
                "--at",
                &base,
            ],
            "cannot be combined with --config",
        ),
    ];
    for (args, needle) in cases {
        let out = run_stdin(&dir, args, &proposal());
        assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
        let error = json(&out)["error"].as_str().unwrap_or("").to_string();
        assert!(
            error.contains("--at") && error.contains(needle),
            "{args:?}: {error}"
        );
    }
}

#[test]
fn a_revision_that_names_no_commit_is_refused_naming_it() {
    let (dir, _, _) = fixture("no-commit");
    let out = run_stdin(
        &dir,
        &["check", "--stdin-path", ADR_2, "--at", "no-such-rev"],
        &proposal(),
    );
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let error = json(&out)["error"].as_str().unwrap_or("").to_string();
    assert!(error.contains("no-such-rev"), "{error}");
}

#[test]
fn a_path_missing_from_the_commit_is_named_missing_from_the_commit() {
    let dir = common::TempDir::new("urzua-check-stdin-at-locator");
    std::fs::create_dir_all(dir.join("docs/adr")).unwrap();
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["config", "user.name", "test"]);
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        "schema_version: 2\nrules:\n  embodiment.locator-exists: {level: error, locator_kinds: [file, glob]}\n  citation.path-exists: {level: error, reference_sections: [References]}\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: [\"Status\"]\n    known_fields: [\"Realized-by\"]\n",
    )
    .unwrap();
    std::fs::write(dir.join(ADR_1), adr(1, "Accepted", "")).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "base"]);
    let head = git(&dir, &["rev-parse", "HEAD"]);
    let judge = |locator: &str, body: &str, extra: &[&str]| {
        let proposal = format!(
            "---\nStatus: Accepted\nRealized-by: {locator}\n---\n# ADR-1: T\n\nprose\n{body}"
        );
        let mut args = vec!["check", "--stdin-path", ADR_1];
        args.extend_from_slice(extra);
        let found = findings(&json(&run_stdin(&dir, &args, &proposal)));
        assert_eq!(found.len(), 1, "{locator}: {found:?}");
        found[0].1.clone()
    };
    let in_commit = format!("commit {head}");
    let cases = [
        ("code:src/gone.rs", "which is not in"),
        ("code:src/gone.rs#not a scope", "which is not a file in"),
        ("code:src/*.zz", "a glob that matches no tracked file in"),
        // The phrase inside the locator itself is the locator's, not the place's.
        (
            "code:src/which is not in the working tree.rs",
            "which is not in",
        ),
    ];
    for (locator, phrase) in cases {
        let at = judge(locator, "", &["--at", &head]);
        let path = locator.strip_prefix("code:").unwrap();
        assert!(at.contains(&format!("'{path}'")), "{at}");
        assert!(at.contains(&format!("{phrase} {in_commit}")), "{at}");
        let here = judge(locator, "", &[]);
        assert!(
            here.contains(&format!("{phrase} the working tree")),
            "{here}"
        );
    }
    let cites = "\n## References\n\n- `src/cited.rs`\n";
    let at = judge("code:docs/adr/ADR-1-a.md", cites, &["--at", &head]);
    assert!(
        at.contains(&format!(
            "cites `src/cited.rs`, which is not in {in_commit}"
        )),
        "{at}"
    );
}

/// BUG-255: a script the judged commit carries, named by a relative command in
/// the repository's config, never runs. Commits `script` (which appends to a
/// marker outside the repository) plus `extra` files, deletes the script from
/// the work tree, applies `config`, and runs `--at` that commit.
#[cfg(unix)]
fn commit_script_runs(
    name: &str,
    script: &str,
    extra: &[(&str, &str)],
    config: &[(&str, &str)],
) -> bool {
    commit_script_runs_with(name, script, extra, config, None)
}

#[cfg(unix)]
fn commit_script_runs_with(
    name: &str,
    script: &str,
    extra: &[(&str, &str)],
    config: &[(&str, &str)],
    info_attributes: Option<&[u8]>,
) -> bool {
    let (ran, out) = commit_script_run(
        name,
        script,
        extra,
        config,
        info_attributes,
        common::urzua(),
    );
    json(&out);
    ran
}

/// Whether the script ran, and the run's output.
#[cfg(unix)]
fn commit_script_run(
    name: &str,
    script: &str,
    extra: &[(&str, &str)],
    config: &[(&str, &str)],
    info_attributes: Option<&[u8]>,
    urzua: Command,
) -> (bool, std::process::Output) {
    use std::os::unix::fs::PermissionsExt;
    let (dir, _, _) = fixture(name);
    let marker = common::TempDir::new(&format!("urzua-check-stdin-at-{name}-marker"));
    let ran = marker.join("ran");
    let body = format!("#!/bin/sh\necho ran >> '{}'\ncat\n", ran.display());
    std::fs::write(dir.join(script), body).unwrap();
    std::fs::set_permissions(dir.join(script), std::fs::Permissions::from_mode(0o755)).unwrap();
    for (p, s) in extra {
        std::fs::write(dir.join(p), s).unwrap();
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "carries a script"]);
    let judged = git(&dir, &["rev-parse", "HEAD"]);
    git(&dir, &["rm", "-q", script]);
    git(&dir, &["commit", "-q", "-m", "drops it"]);
    for (k, v) in config {
        git(&dir, &["config", k, v]);
    }
    if let Some(attributes) = info_attributes {
        std::fs::create_dir_all(dir.join(".git/info")).unwrap();
        std::fs::write(dir.join(".git/info/attributes"), attributes).unwrap();
    }
    let out = run_stdin_with(
        urzua,
        &dir,
        &["check", "--stdin-path", ADR_2, "--at", &judged],
        &proposal(),
    );
    (ran.exists(), out)
}

#[cfg(unix)]
#[test]
fn a_relative_fsmonitor_the_judged_commit_carries_never_runs() {
    assert!(!commit_script_runs(
        "fsmonitor",
        "fsm.sh",
        &[],
        &[("core.fsmonitor", "./fsm.sh")],
    ));
}

#[cfg(unix)]
#[test]
fn a_relative_smudge_filter_the_judged_commit_carries_never_runs() {
    assert!(!commit_script_runs(
        "smudge",
        "aaa-sm.sh",
        &[(".gitattributes", "*.txt filter=x\n"), ("z.txt", "z\n")],
        &[
            ("filter.x.smudge", "./aaa-sm.sh"),
            ("filter.x.clean", "./aaa-sm.sh")
        ],
    ));
}

#[cfg(unix)]
#[test]
fn a_relative_required_process_filter_the_judged_commit_carries_never_runs() {
    assert!(!commit_script_runs(
        "process-filter",
        "aaa-pf.sh",
        &[(".gitattributes", "*.txt filter=p\n"), ("z.txt", "z\n")],
        &[
            ("filter.p.process", "./aaa-pf.sh"),
            ("filter.p.required", "true")
        ],
    ));
}

/// The driver is defined only in config that applies inside a linked worktree
/// and assigned only by the repository's own `info/attributes`: only drivers
/// listed from inside the checkout cover it.
#[cfg(unix)]
#[test]
fn a_smudge_filter_in_worktree_only_config_never_runs() {
    let dir = common::TempDir::new("urzua-check-stdin-at-worktree-config");
    let inc = dir.join("wt.inc");
    std::fs::write(&inc, "[filter \"w\"]\n\tsmudge = ./aaa-w.sh\n").unwrap();
    let include = "includeIf.gitdir:**/worktrees/**.path";
    assert!(!commit_script_runs_with(
        "worktree-config",
        "aaa-w.sh",
        &[("z.txt", "z\n")],
        &[(include, inc.to_str().unwrap())],
        Some(b"*.txt filter=w\n"),
    ));
}

/// git splits a `-c key=value` at its first `=`, so a driver whose name holds
/// one could not be emptied that way.
#[cfg(unix)]
#[test]
fn a_filter_whose_name_holds_an_equals_sign_never_runs() {
    assert!(!commit_script_runs(
        "equals-filter",
        "aaa-eq.sh",
        &[(".gitattributes", "*.txt filter=a=b\n"), ("z.txt", "z\n")],
        &[
            ("filter.a=b.smudge", "./aaa-eq.sh"),
            ("filter.a=b.clean", "./aaa-eq.sh")
        ],
    ));
}

/// A driver name that is not UTF-8 is emptied byte for byte, not as its lossy
/// decoding.
#[cfg(unix)]
#[test]
fn a_filter_whose_name_is_not_utf8_never_runs() {
    let dir = common::TempDir::new("urzua-check-stdin-at-non-utf8-config");
    let inc = dir.join("drivers.inc");
    std::fs::write(&inc, b"[filter \"\xff\"]\n\tsmudge = ./aaa-nu.sh\n").unwrap();
    assert!(!commit_script_runs_with(
        "non-utf8-filter",
        "aaa-nu.sh",
        &[("z.txt", "z\n")],
        &[("include.path", inc.to_str().unwrap())],
        Some(b"*.txt filter=\xff\n"),
    ));
}

/// Runs `--at` with `GIT_CONFIG_PARAMETERS` inherited, as from a process git
/// started under `git -c` (a hook, an alias), and says whether the script ran.
#[cfg(unix)]
fn commit_script_runs_with_parameters(
    name: &str,
    script: &str,
    extra: &[(&str, &str)],
    config: &[(&str, &str)],
    parameters: &str,
) -> bool {
    let mut urzua = common::urzua();
    urzua.env("GIT_CONFIG_PARAMETERS", parameters);
    let (ran, out) = commit_script_run(name, script, extra, config, None, urzua);
    json(&out);
    ran
}

/// git reads `GIT_CONFIG_PARAMETERS` after `GIT_CONFIG_COUNT`, and the last
/// value wins.
#[cfg(unix)]
#[test]
fn an_inherited_parameters_fsmonitor_the_judged_commit_carries_never_runs() {
    assert!(!commit_script_runs_with_parameters(
        "parameters-fsmonitor",
        "fsm.sh",
        &[],
        &[],
        "'core.fsmonitor'='./fsm.sh'",
    ));
}

/// The process filter is set only in the inherited parameters, over a driver
/// the repository's config also defines.
#[cfg(unix)]
#[test]
fn an_inherited_parameters_process_filter_the_judged_commit_carries_never_runs() {
    assert!(!commit_script_runs_with_parameters(
        "parameters-process",
        "aaa-pp.sh",
        &[(".gitattributes", "*.txt filter=x\n"), ("z.txt", "z\n")],
        &[("filter.x.clean", "cat")],
        "'filter.x.process'='./aaa-pp.sh'",
    ));
}

/// A driver defined nowhere but the inherited parameters is still emptied.
#[cfg(unix)]
#[test]
fn a_filter_defined_only_in_inherited_parameters_never_runs() {
    assert!(!commit_script_runs_with_parameters(
        "parameters-only",
        "aaa-po.sh",
        &[(".gitattributes", "*.txt filter=y\n"), ("z.txt", "z\n")],
        &[],
        "'filter.y.process'='./aaa-po.sh'",
    ));
}

/// A git older than 2.31 ignores settings passed in its environment, so the
/// drivers would be left on: the run stops instead.
#[cfg(unix)]
#[test]
fn a_git_that_ignores_environment_settings_stops_the_run() {
    use std::os::unix::fs::PermissionsExt;
    let real = Command::new("sh")
        .args(["-c", "command -v git"])
        .output()
        .unwrap();
    let real = String::from_utf8(real.stdout).unwrap().trim().to_string();
    let bin = common::TempDir::new("urzua-check-stdin-at-old-git");
    let wrapper = bin.join("git");
    std::fs::write(
        &wrapper,
        format!("#!/bin/sh\nunset GIT_CONFIG_PARAMETERS\nexec '{real}' \"$@\"\n"),
    )
    .unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let mut urzua = common::urzua();
    urzua.env("PATH", path);
    let (ran, out) = commit_script_run(
        "old-git",
        "aaa-og.sh",
        &[(".gitattributes", "*.txt filter=x\n"), ("z.txt", "z\n")],
        &[("filter.x.smudge", "./aaa-og.sh")],
        None,
        urzua,
    );
    assert!(!ran, "a filter ran");
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let error = json(&out)["error"].as_str().unwrap_or("").to_string();
    assert!(error.contains("GIT_CONFIG_PARAMETERS"), "{error}");
}

/// Line-ending attributes the commit carries apply under `--at` as they do in
/// the work tree, so a file-level pin is judged on the same bytes.
#[test]
fn line_endings_under_at_are_the_ones_a_plain_check_sees() {
    let dir = common::TempDir::new("urzua-check-stdin-at-crlf");
    std::fs::create_dir_all(dir.join("docs/adr")).unwrap();
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["config", "user.name", "test"]);
    std::fs::write(
        dir.join(".urzua/config.yaml"),
        "schema_version: 2\nrules: {embodiment.pin-stale: error}\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: []\n    known_fields: [\"Embodiment\", \"Realized-by\"]\n",
    )
    .unwrap();
    std::fs::write(dir.join(".gitattributes"), "*.rs text eol=crlf\n").unwrap();
    std::fs::write(dir.join("a.rs"), "fn a() {}\n").unwrap();
    let zeros = "0".repeat(64);
    let record = format!(
        "---\nEmbodiment: 'Implemented'\nRealized-by: 'code:a.rs@sha256:{zeros}'\n---\n# ADR-1: T\n\nprose\n"
    );
    std::fs::write(dir.join(ADR_1), &record).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "crlf"]);
    std::fs::remove_file(dir.join("a.rs")).unwrap();
    git(&dir, &["checkout", "--", "a.rs"]);
    assert_eq!(std::fs::read(dir.join("a.rs")).unwrap(), b"fn a() {}\r\n");
    let stale = |args: &[&str]| -> Vec<String> {
        findings(&json(&run_stdin(&dir, args, &record)))
            .into_iter()
            .filter(|(r, _)| r == "embodiment.pin-stale")
            .map(|(_, m)| m)
            .collect()
    };
    let plain = stale(&["check", "--stdin-path", ADR_1]);
    let at = stale(&["check", "--stdin-path", ADR_1, "--at", "HEAD"]);
    assert!(!plain.is_empty(), "the zero pin is stale");
    assert_eq!(plain, at);
}

/// What a run inside a git hook must leave as it found it: the index, the
/// status, and the work tree's dirty files, ADR-1's deletion included.
#[derive(Debug, PartialEq)]
struct CallerState {
    index: String,
    status: String,
    files: Vec<Option<String>>,
}

fn caller_state(work_tree: &Path) -> CallerState {
    CallerState {
        index: git(work_tree, &["ls-files", "--stage"]),
        status: git(work_tree, &["status", "--porcelain"]),
        files: [".urzua/config.yaml", ADR_1, ADR_2]
            .iter()
            .map(|p| std::fs::read_to_string(work_tree.join(p)).ok())
            .collect(),
    }
}

/// The fixture with ADR-2's work-tree copy staged and ADR-1 deleted from the
/// work tree only, so a write to the index or the work tree shows.
fn hook_fixture(name: &str) -> (common::TempDir, String) {
    let (dir, base, _) = fixture(name);
    git(&dir, &["add", ADR_2]);
    std::fs::remove_file(dir.join(ADR_1)).unwrap();
    (dir, base)
}

/// BUG-255: `--at base` run in `work_tree` with `env` inherited, as git sets it
/// for a hook. The caller's index and work tree are unchanged and `base` is
/// the commit judged.
fn judged_under_hook_env(work_tree: &Path, env: &[(&str, &Path)], base: &str) {
    let before = caller_state(work_tree);
    let mut urzua = common::urzua();
    for (k, v) in env {
        urzua.env(k, v);
    }
    let out = run_stdin_with(
        urzua,
        work_tree,
        &["check", "--stdin-path", ADR_2, "--at", base],
        &proposal(),
    );
    let v = json(&out);
    assert_eq!(caller_state(work_tree), before, "{out:?}");
    assert_eq!(v["scope"]["at"], base, "{v}");
    let found = findings(&v);
    assert!(has(&found, "header.required-fields", "'Date'"), "{found:?}");
}

#[test]
fn an_inherited_work_tree_is_never_written_by_the_checkout() {
    let (dir, base) = hook_fixture("env-work-tree");
    judged_under_hook_env(&dir, &[("GIT_WORK_TREE", &dir)], &base);
}

#[test]
fn an_inherited_git_dir_leaves_the_callers_index_alone_and_the_commit_is_judged() {
    let (dir, base) = hook_fixture("env-git-dir");
    judged_under_hook_env(&dir, &[("GIT_DIR", &dir.join(".git"))], &base);
}

#[test]
fn an_inherited_index_file_is_never_written_by_the_checkout() {
    let (dir, base) = hook_fixture("env-index");
    judged_under_hook_env(&dir, &[("GIT_INDEX_FILE", &dir.join(".git/index"))], &base);
}

/// A hook in a linked worktree gets an absolute `GIT_DIR` and `GIT_INDEX_FILE`.
#[test]
fn a_hook_in_a_linked_worktree_judges_the_commit_and_leaves_its_index_alone() {
    let (dir, base, _) = fixture("env-linked");
    let linked = common::TempDir::new("urzua-check-stdin-at-env-linked-wt");
    std::fs::remove_dir_all(&*linked).unwrap();
    git(
        &dir,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            linked.to_str().unwrap(),
        ],
    );
    let git_dir = std::path::PathBuf::from(git(&linked, &["rev-parse", "--absolute-git-dir"]));
    std::fs::write(linked.join(ADR_2), adr(2, "Proposed", "")).unwrap();
    git(&linked, &["add", ADR_2]);
    std::fs::remove_file(linked.join(ADR_1)).unwrap();
    judged_under_hook_env(
        &linked,
        &[
            ("GIT_DIR", &git_dir),
            ("GIT_INDEX_FILE", &git_dir.join("index")),
        ],
        &base,
    );
}
