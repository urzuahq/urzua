//! BUG-312: a path that reaches the repository through a symbolic link is the
//! repository's own path. A pull request that adds its author to a decider
//! group is judged by the base revision's table whatever spelling names the
//! configuration, a base table that cannot be read refuses the run, and only a
//! file no link in the repository leads to is taken as the caller's own.
//! Real git-repo fixtures and the real binary.
#![cfg(unix)]

mod common;

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const CONFIG: &str = ".urzua/config.yaml";
const ADR: &str = "docs/adr/ADR-1-a.md";
const GROUP: &str = "status.decider-group-needed";
const DECIDER: &str = "diff.decider-required";
const SWAPPED: &str = "the directory urzua runs in can be reached through it";
const VOUCHED: &str = "taken as the caller's copy and not the change's own file";

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git should run");
    assert!(out.status.success(), "git {args:?} failed: {out:?}");
}

fn record(status: &str) -> String {
    format!("---\nStatus: {status}\n---\n# ADR-1: T\n\nprose\n")
}

const TYPES: &str = "schema_version: 2\nrules:\n  header.required-fields: error\n  diff.decider-required: error\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    required_fields: [\"Status\"]\n    statuses:\n      values: [Proposed, Accepted, Rejected]\n";

/// `TYPES` for a repository that gates nothing.
fn ungated() -> String {
    TYPES.replace("  diff.decider-required: error\n", "")
}

fn config(mode: &str, logins: &str) -> String {
    format!("{TYPES}authority:\n{mode}  deciders:\n    maintainers: {{logins: [{logins}]}}\n  gates:\n    - {{type: adr, to: [Accepted, Rejected], by: maintainers}}\n")
}

const BASE_MODE: &str = "  decider_table: base\n";

/// `tmp/real/repo`, reached also as `tmp/link/repo`. HEAD, the base revision,
/// holds a proposed record and whatever `lay` writes.
struct Repo {
    tmp: common::TempDir,
}

impl Repo {
    fn new(name: &str, lay: impl FnOnce(&Repo)) -> Repo {
        let repo = Repo {
            tmp: common::TempDir::new(&format!("urzua-config-symlink-{name}")),
        };
        let root = repo.root();
        for d in ["docs/adr", ".urzua"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        symlink(repo.tmp.join("real"), repo.tmp.join("link")).unwrap();
        git(&root, &["init", "-q"]);
        git(&root, &["config", "user.email", "t@example.com"]);
        git(&root, &["config", "user.name", "t"]);
        repo.write(ADR, &record("Proposed"));
        lay(&repo);
        git(&root, &["add", "-A"]);
        git(&root, &["commit", "-q", "-m", "base"]);
        repo
    }

    fn root(&self) -> PathBuf {
        self.tmp.join("real/repo")
    }

    fn linked(&self) -> PathBuf {
        self.tmp.join("link/repo")
    }

    fn write(&self, rel: &str, text: &str) {
        let at = self.root().join(rel);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }

    fn outside(&self, name: &str, text: &str) -> PathBuf {
        let at = self.tmp.join(name);
        std::fs::write(&at, text).unwrap();
        at
    }

    fn replace_with_link(&self, rel: &str, target: impl AsRef<Path>) {
        let at = self.root().join(rel);
        if at.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            std::fs::remove_dir_all(&at).unwrap();
        } else {
            let _ = std::fs::remove_file(&at);
        }
        symlink(target, at).unwrap();
    }

    fn run_in(&self, cwd: &Path, args: &[&str], stdin: &str) -> Output {
        use std::io::Write;
        let mut child = common::urzua()
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
        child.wait_with_output().unwrap()
    }

    /// The pull request accepts the record as `who` and is checked against the
    /// base from `cwd`, with `--config` when one is named.
    fn check(&self, cwd: &Path, config: Option<&str>, who: &str) -> (serde_json::Value, i32) {
        self.write(ADR, &record("Accepted"));
        let actors = self.outside(
            "actors.json",
            &serde_json::json!({"schema": 1, "pr_author": who, "approvers": []}).to_string(),
        );
        let mut args = Vec::new();
        if let Some(c) = config {
            args.extend(["--config", c]);
        }
        let actors = actors.to_str().unwrap();
        common::pushed(&self.root(), |base| {
            let mut args = args.clone();
            args.extend(["check", "--base", base, "--actors", actors]);
            report(&self.run_in(cwd, &args, ""))
        })
    }
}

fn report(out: &Output) -> (serde_json::Value, i32) {
    let v = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {out:?}"));
    (v, out.status.code().unwrap())
}

fn findings<'a>(v: &'a serde_json::Value, rule: &str) -> Vec<&'a serde_json::Value> {
    v["findings"]
        .as_array()
        .unwrap_or_else(|| panic!("no findings: {v}"))
        .iter()
        .filter(|f| f["rule"] == rule)
        .collect()
}

fn said(v: &serde_json::Value, text: &str) -> bool {
    v["notices"].as_array().is_some_and(|n| {
        n.iter()
            .any(|n| n["message"].as_str().is_some_and(|m| m.contains(text)))
    })
}

/// Mallory's change is refused by the base's table, which names Alice alone,
/// and the group rule reads the same table.
fn assert_judged_by_the_base(label: &str, (v, code): (serde_json::Value, i32)) {
    assert_eq!(code, 1, "{label}: {v}");
    let gated = findings(&v, DECIDER);
    assert!(!gated.is_empty(), "{label}: {v}");
    let message = gated[0]["message"].as_str().unwrap();
    assert!(
        message.contains("the base revision's table"),
        "{label}: {message}"
    );
    let needs = findings(&v, GROUP);
    assert_eq!(needs.len(), 1, "{label}: {v}");
    assert_eq!(needs[0]["detail"]["logins"], serde_json::json!(["Alice"]));
    let ran = v["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule"] == GROUP)
        .unwrap();
    assert_eq!(ran["status"], "ran", "{label}: {ran}");
    assert_eq!(ran["population"]["examined"], 1, "{label}: {ran}");
}

const REPAIR: &str = "Repair the configuration on the base branch";

fn assert_refused(label: &str, got: (serde_json::Value, i32), cause: &str) {
    assert_refused_with(label, got, cause, REPAIR);
}

fn assert_refused_with(label: &str, (v, code): (serde_json::Value, i32), cause: &str, fix: &str) {
    assert_eq!(code, 2, "{label}: {v}");
    assert_eq!(v["status"], "not-run", "{label}: {v}");
    let error = v["error"].as_str().unwrap();
    assert!(error.contains(cause), "{label}: {error}");
    assert!(
        error.contains("The change's own configuration is not used in its place")
            && error.contains(fix)
            && (fix == REPAIR) == error.contains(REPAIR),
        "{label}: {error}"
    );
}

fn plain_base(repo: &Repo) {
    repo.write(CONFIG, &config(BASE_MODE, "Alice"));
}

fn add_mallory(repo: &Repo, file: &str) {
    repo.write(file, &config(BASE_MODE, "Alice, mallory"));
}

#[test]
fn a_configuration_named_from_outside_the_repository_is_judged_by_the_base() {
    let repo = Repo::new("spelled", plain_base);
    add_mallory(&repo, CONFIG);
    let (root, linked) = (repo.root(), repo.linked());
    let spelled = |p: &Path| p.to_str().unwrap().to_string();
    let to_file = repo.tmp.join("c.yaml");
    symlink(root.join(CONFIG), &to_file).unwrap();
    let cases = [
        ("the root, plain", &root, None),
        ("the root through a link", &linked, None),
        (
            "a symlinked parent",
            &root,
            Some(spelled(&linked.join(CONFIG))),
        ),
        (
            "both sides through a link",
            &linked,
            Some(spelled(&linked.join(CONFIG))),
        ),
        (
            "the resolved root while the caller stands at the link",
            &linked,
            Some(spelled(&root.join(CONFIG))),
        ),
        (
            "a dot-dot under a symlinked parent",
            &root,
            Some(spelled(&linked.join("docs/../.urzua/config.yaml"))),
        ),
        (
            "a dot-dot out of the repository and back",
            &root,
            Some("../../link/repo/.urzua/config.yaml".to_string()),
        ),
        (
            "a link outside to the file itself",
            &root,
            Some(spelled(&to_file)),
        ),
    ];
    for (label, cwd, config) in cases {
        assert_judged_by_the_base(label, repo.check(cwd, config.as_deref(), "mallory"));
    }
    let through = spelled(&linked.join(CONFIG));
    let (v, code) = repo.check(&root, Some(&through), "alice");
    assert_eq!((code, findings(&v, DECIDER).len()), (0, 0), "{v}");
}

#[test]
fn a_configuration_behind_a_link_the_repository_tracks_is_judged_by_the_base() {
    let file = Repo::new("tracked-file-link", |r| {
        r.write("conf/urzua.yaml", &config(BASE_MODE, "Alice"));
        r.replace_with_link(CONFIG, "../conf/urzua.yaml");
    });
    add_mallory(&file, "conf/urzua.yaml");
    assert_judged_by_the_base("a file link", file.check(&file.root(), None, "mallory"));

    let dir = Repo::new("tracked-dir-link", |r| {
        plain_base(r);
        r.replace_with_link("conf", ".urzua");
    });
    add_mallory(&dir, CONFIG);
    let got = dir.check(&dir.root(), Some("conf/config.yaml"), "mallory");
    assert_judged_by_the_base("a directory link", got);
}

#[test]
fn a_change_that_puts_a_link_where_the_configuration_was_is_judged_by_the_base() {
    let own = Repo::new("retarget-inside", plain_base);
    add_mallory(&own, "mine.yaml");
    own.replace_with_link(CONFIG, "../mine.yaml");
    assert_judged_by_the_base("to its own file", own.check(&own.root(), None, "mallory"));

    let out = Repo::new("retarget-outside", plain_base);
    let file = out.outside("mine.yaml", &config(BASE_MODE, "Alice, mallory"));
    out.replace_with_link(CONFIG, file);
    assert_judged_by_the_base("to a file outside", out.check(&out.root(), None, "mallory"));

    let dir = Repo::new("retarget-dir-outside", plain_base);
    let elsewhere = dir.tmp.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::write(
        elsewhere.join("config.yaml"),
        config(BASE_MODE, "Alice, mallory"),
    )
    .unwrap();
    dir.replace_with_link(".urzua", &elsewhere);
    let got = dir.check(&dir.root(), None, "mallory");
    assert_judged_by_the_base("its directory to one outside", got);
}

#[test]
fn a_link_of_the_repository_to_a_file_outside_it_is_not_the_callers_own_file() {
    let repo = Repo::new("leaves", |_| {});
    let file = repo.outside("mine.yaml", &config(BASE_MODE, "Alice, mallory"));
    repo.replace_with_link(CONFIG, &file);
    let through = repo.linked().join(CONFIG);
    for config in [None, through.to_str()] {
        let got = repo.check(&repo.root(), config, "mallory");
        assert!(!said(&got.0, VOUCHED), "{}", got.0);
        assert_refused("a link out", got, "a symbolic link inside the repository");
    }
}

#[test]
fn a_file_outside_the_repository_is_judged_and_the_report_says_who_vouches_for_it() {
    let repo = Repo::new("outside", plain_base);
    add_mallory(&repo, CONFIG);
    let copy = repo.outside("base-config.yaml", &config(BASE_MODE, "Alice"));
    let alias = repo.tmp.join("alias.yaml");
    symlink(&copy, &alias).unwrap();
    for file in [
        copy.to_str().unwrap(),
        alias.to_str().unwrap(),
        "../../base-config.yaml",
    ] {
        let (v, code) = repo.check(&repo.root(), Some(file), "mallory");
        assert_eq!((code, findings(&v, DECIDER).len()), (1, 1), "{file}: {v}");
        assert!(said(&v, VOUCHED), "{file}: {v}");
        let (v, code) = repo.check(&repo.root(), Some(file), "alice");
        assert_eq!((code, findings(&v, DECIDER).len()), (0, 0), "{file}: {v}");
    }
}

#[test]
fn a_base_table_that_cannot_be_read_refuses_the_run() {
    let broken = |name: &str, base: &str, head: &str, cause: &str| {
        let repo = Repo::new(name, |r| r.write(CONFIG, base));
        repo.write(CONFIG, head);
        assert_refused(name, repo.check(&repo.root(), None, "mallory"), cause);
    };
    let head = config(BASE_MODE, "Alice, mallory");
    let bad_section = format!("{TYPES}authority:\n  colour: blue\n");
    broken("section", &bad_section, &head, "does not load");
    broken("yaml", "authority: [\n", &head, "does not parse as YAML");
    let undeclared = config("", "Alice, mallory");
    broken("mode-head", &bad_section, &undeclared, "does not load");
    broken("head-drops-it", &bad_section, &ungated(), "does not load");

    let linked = |name: &str, target: &str, cause: &str| {
        let repo = Repo::new(name, |r| r.replace_with_link(CONFIG, target));
        std::fs::remove_file(repo.root().join(CONFIG)).unwrap();
        repo.write(CONFIG, &head);
        assert_refused(name, repo.check(&repo.root(), None, "mallory"), cause);
    };
    linked("base-link-out", "../../../x.yaml", "leads outside");
    let dangling = Repo::new("base-link-dangling", |r| {
        r.replace_with_link(CONFIG, "gone.yaml")
    });
    dangling.write(".urzua/gone.yaml", &head);
    git(&dangling.root(), &["add", "-A"]);
    assert_refused_with(
        "base-link-dangling",
        dangling.check(&dangling.root(), None, "mallory"),
        "has no such configuration",
        "Name the new file by its own path",
    );
    linked("base-link-loop", "config.yaml", "form a loop");
}

#[test]
fn a_base_configuration_that_cannot_be_read_refuses_whatever_the_head_declares() {
    let out = Repo::new("present-out", |r| {
        r.replace_with_link(CONFIG, "../../../shared.yaml")
    });
    std::fs::remove_file(out.root().join(CONFIG)).unwrap();
    out.write(CONFIG, &ungated());
    let got = out.check(&out.root(), None, "mallory");
    assert_refused("a link out", got, "leads outside");

    let module = Repo::new("present-submodule", |r| {
        let sub = r.root().join("shared");
        std::fs::create_dir_all(&sub).unwrap();
        git(&sub, &["init", "-q"]);
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let commit = ["commit", "-q", "--allow-empty", "-m", "s"];
        git(&sub, &[&who[..], &commit[..]].concat());
        r.replace_with_link(CONFIG, "../shared/config.yaml");
    });
    std::fs::remove_file(module.root().join(CONFIG)).unwrap();
    module.write(CONFIG, &ungated());
    let (v, code) = module.check(&module.root(), None, "mallory");
    assert_eq!(code, 2, "{v}");
}

#[test]
fn a_run_that_judges_no_change_by_the_base_table_is_not_refused() {
    let repo = Repo::new("not-the-gate", |r| {
        r.write(CONFIG, &format!("{TYPES}authority:\n  colour: blue\n"))
    });
    plain_base(&repo);
    let root = repo.root();
    let narrowed = [
        "check",
        "--base",
        "HEAD",
        "--rules",
        "header.required-fields",
    ];
    let (v, code) = report(&repo.run_in(&root, &narrowed, ""));
    assert_eq!(code, 0, "{v}");
    let edit = ["check", "--stdin-path", ADR];
    let (v, code) = report(&repo.run_in(&root, &edit, &record("Proposed")));
    assert_eq!(code, 0, "{v}");

    let none = Repo::new("no-authority", |r| r.write(CONFIG, "record_types: [\n"));
    none.write(CONFIG, &ungated());
    let (v, code) = report(&none.run_in(&none.root(), &["check", "--base", "HEAD"], ""));
    assert_eq!(code, 0, "{v}");
}

#[test]
fn a_proposed_record_is_placed_through_a_symlinked_parent() {
    let repo = Repo::new("stdin", plain_base);
    for rel in [ADR, "docs/adr/ADR-2-new.md"] {
        let at = repo.linked().join(rel);
        let args = ["check", "--stdin-path", at.to_str().unwrap()];
        let text = record("Proposed").replace("ADR-1", if rel == ADR { "ADR-1" } else { "ADR-2" });
        let (v, code) = report(&repo.run_in(&repo.root(), &args, &text));
        assert_eq!(code, 0, "{rel}: {v}");
        assert_eq!(v["files_examined"], 1, "{rel}: {v}");
    }
}

#[test]
fn a_record_that_is_a_link_is_still_refused_when_named_through_a_symlinked_parent() {
    let repo = Repo::new("record-link", |r| {
        plain_base(r);
        r.write("notes/x.md", &record("Proposed"));
        r.replace_with_link("docs/adr/ADR-2-b.md", "../../notes/x.md");
    });
    let at = repo.linked().join("docs/adr/ADR-2-b.md");
    let args = ["check", "--stdin-path", at.to_str().unwrap()];
    let (v, code) = report(&repo.run_in(&repo.root(), &args, &record("Proposed")));
    assert_eq!(code, 1, "{v}");
    let found = findings(&v, "identity.record-symlink-escapes");
    assert_eq!(found.len(), 1, "{v}");
    assert_eq!(found[0]["file"], "docs/adr/ADR-2-b.md");
}

#[test]
fn a_finding_on_the_configuration_names_it_from_the_root_through_a_symlinked_parent() {
    let repo = Repo::new("finding", |r| {
        r.write(
            CONFIG,
            "schema_version: 2\nrules: {config.pointer-declaration-missing: error}\nrecord_types:\n  adr:\n    dir: \"docs/adr\"\n    known_fields: [Status, Parent]\n    pointer_fields: [Parent]\n",
        )
    });
    let file = repo.linked().join(CONFIG);
    let args = ["--config", file.to_str().unwrap(), "check"];
    let (v, _) = report(&repo.run_in(&repo.root(), &args, ""));
    let found = findings(&v, "config.pointer-declaration-missing");
    assert_eq!(found.len(), 1, "{v}");
    assert_eq!(found[0]["file"], CONFIG);
}

#[test]
fn an_agents_edit_through_a_symlinked_parent_meets_the_gates_of_the_path_it_names() {
    let gated = format!(
        "{TYPES}authority:\n  deciders:\n    maintainers: {{logins: [Alice]}}\n  gates:\n    - {{paths: [\"ci\", \"{CONFIG}\"], by: maintainers}}\nharness:\n  guardrails:\n    protected-paths: {{enabled: true}}\n    editor-hook: {{enabled: true}}\n"
    );
    let repo = Repo::new("edit", |r| {
        r.write(CONFIG, &gated);
        r.write("ci/gate.yml", "a: 1\n");
        r.write("notes/x.yml", "a: 1\n");
        r.replace_with_link("ci/linked.yml", "../notes/x.yml");
    });
    for rel in ["ci/gate.yml", "ci/new.yml", "ci/linked.yml", CONFIG] {
        let path = repo.linked().join(rel);
        let request = serde_json::json!({
            "paths": [path], "content": "a: 2\n", "actor": "agent", "cwd": repo.root()
        });
        let args = ["harness", "run", "edit"];
        let (v, code) = report(&repo.run_in(&repo.root(), &args, &request.to_string()));
        assert_eq!(
            (v["verdict"].as_str(), code),
            (Some("block"), 1),
            "{rel}: {v}"
        );
    }
}

/// Every way a change can make the caller's path miss the file the merge base
/// has: what it does to the checkout, then the paths and the directories a
/// caller might use, each of which named the configuration before the change.
/// The author is in no group of the merge base, so no pair may pass.
#[test]
fn no_change_to_the_checkout_makes_the_base_look_as_if_it_had_no_configuration() {
    type Change = fn(&Repo, &str);
    fn hide(r: &Repo, text: &str) {
        let away = r.root().join("tools/moved");
        std::fs::rename(r.root().join(".urzua"), away).unwrap();
        r.write("tools/moved/config.yaml", text);
        r.replace_with_link(".urzua", "tools/moved");
    }
    let changes: &[(&str, Change)] = &[
        ("edit", |r, t| r.write(CONFIG, t)),
        ("scripts-to-tools", |r, t| {
            r.replace_with_link("scripts", "tools/lib");
            r.write("tools/.urzua/config.yaml", t);
            r.write(CONFIG, t);
        }),
        ("deep-to-tools", |r, t| {
            r.replace_with_link("pkg/deep", "../tools/lib");
            r.write("tools/.urzua/config.yaml", t);
            r.write(".urzua/config.yaml", t);
        }),
        ("directory-moved-behind-a-link", hide),
        ("directory-swapped", |r, t| {
            r.write("tools/lib/config.yaml", t);
            r.write("tools/.urzua/config.yaml", t);
            r.replace_with_link(".urzua", "tools/lib");
        }),
        ("scripts-gone", |r, t| {
            std::fs::remove_dir_all(r.root().join("scripts")).unwrap();
            r.replace_with_link("scripts", "tools");
            r.write(CONFIG, t);
        }),
    ];
    let spellings = [
        ".urzua/config.yaml",
        "scripts/../.urzua/config.yaml",
        ".urzua/../.urzua/config.yaml",
        "pkg/deep/../../.urzua/config.yaml",
        "scripts/../pkg/../.urzua/config.yaml",
        "../repo/scripts/../.urzua/config.yaml",
        "scripts/../../repo/.urzua/config.yaml",
    ];
    let heads = [
        config(BASE_MODE, "Alice, mallory"),
        config("", "mallory"),
        ungated(),
    ];
    let mut judged = 0;
    for (label, change) in changes {
        for (n, head) in heads.iter().enumerate() {
            let repo = Repo::new(&format!("hide-{label}-{n}"), |r| {
                plain_base(r);
                for d in ["scripts", "tools/lib", "pkg/deep"] {
                    r.write(&format!("{d}/keep"), "");
                }
            });
            change(&repo, head);
            let mut tries = vec![(repo.root(), None)];
            for s in spellings {
                tries.push((repo.root(), Some(s.to_string())));
                for at in [repo.root(), repo.linked()] {
                    let abs = format!("{}/{s}", at.display());
                    tries.push((repo.tmp.join("real/repo"), Some(abs)));
                }
            }
            for sub in ["scripts", "pkg/deep"] {
                let up = "../".repeat(sub.split('/').count());
                tries.push((repo.root().join(sub), Some(format!("{up}{CONFIG}"))));
            }
            for (cwd, spelled) in tries {
                let file = spelled.as_ref().map(|s| cwd.join(s));
                if file.is_some_and(|f| !f.is_file()) {
                    continue;
                }
                judged += 1;
                let (v, code) = repo.check(&cwd, spelled.as_deref(), "mallory");
                assert_ne!(code, 0, "{label} {n} {spelled:?} from {cwd:?}: {v}");
            }
        }
    }
    assert!(judged > 200, "{judged}");
}

#[test]
fn a_configuration_the_base_has_nowhere_is_judged_by_the_bases_default_and_its_own() {
    let repo = Repo::new("elsewhere", plain_base);
    std::fs::remove_file(repo.root().join(CONFIG)).unwrap();
    for (text, who, want) in [
        (config(BASE_MODE, "Alice, mallory"), "mallory", 1),
        (config(BASE_MODE, "mallory"), "alice", 1),
        (config(BASE_MODE, "Alice, mallory"), "alice", 0),
    ] {
        repo.write("new.yaml", &text);
        let (v, code) = repo.check(&repo.root(), Some("new.yaml"), who);
        assert_eq!(code, want, "{who}: {v}");
    }
    repo.write("new.yaml", &ungated());
    let (v, code) = repo.check(&repo.root(), Some("new.yaml"), "mallory");
    assert_eq!(code, 1, "{v}");
}

#[test]
fn a_working_directory_the_change_moved_refuses_a_relative_path() {
    let repo = Repo::new("cwd", |r| {
        plain_base(r);
        r.write("sub/keep", "");
        r.write("tools/lib/keep", "");
        r.write("tools/.urzua/config.yaml", &ungated());
    });
    repo.replace_with_link("sub", "tools/lib");
    let from = repo.root().join("sub");
    let relative = format!("../{CONFIG}");
    let got = repo.check(&from, Some(&relative), "mallory");
    assert_refused_with("swapped", got, SWAPPED, "Give --config an absolute path");
    let absolute = repo.root().join("sub").join(&relative);
    let got = repo.check(&from, absolute.to_str(), "mallory");
    assert_eq!(got.1, 1, "{}", got.0);
}

/// A path that reaches the repository through a link, and whose `..` a link inside
/// it changes, says one place and writes another: it is not judged as either.
#[test]
fn an_edit_whose_text_and_place_differ_is_not_judged_as_one_of_them() {
    let strict = format!(
        "{}harness:\n  guardrails:\n    editor-hook: {{enabled: true, on_unjudged: deny}}\n",
        ungated()
    );
    let repo = Repo::new("edit-apart", |r| {
        r.write(CONFIG, &strict);
        r.write("tools/lib/keep", "");
        r.write("pkg/keep", "");
        r.replace_with_link("sub", "tools/lib");
    });
    for (path, verdict) in [
        ("pkg/../docs/adr/ADR-1-a.md", "allow"),
        ("sub/../docs/adr/ADR-1-a.md", "block"),
    ] {
        let request = serde_json::json!({
            "paths": [format!("{}/{path}", repo.linked().display())],
            "content": record("Proposed"), "actor": "agent", "cwd": repo.root()
        });
        let args = ["harness", "run", "edit"];
        let (v, _) = report(&repo.run_in(&repo.root(), &args, &request.to_string()));
        assert_eq!(v["verdict"], verdict, "{path}: {v}");
    }
}

/// Every spelling of a gated path is refused, whichever of its names a link in
/// the checkout changes: as text, as the kernel walks it, and at its end.
#[test]
fn an_agents_edit_is_refused_by_any_name_a_gated_path_has() {
    let gated = format!(
        "{TYPES}authority:\n  deciders:\n    maintainers: {{logins: [Alice]}}\n  gates:\n    - {{paths: [\"ci\", \"{CONFIG}\"], by: maintainers}}\n    - {{type: adr, to: [Accepted], by: maintainers}}\nharness:\n  guardrails:\n    protected-paths: {{enabled: true, on_unjudged: deny}}\n    acceptance: {{enabled: true}}\n"
    );
    let repo = Repo::new("edit-names", |r| {
        r.write(CONFIG, &gated);
        r.write("ci/g.yml", "a: 1\n");
        r.write("tools/lib/keep", "");
        r.write("ci/in/keep", "");
        r.replace_with_link("sub", "tools/lib");
        r.replace_with_link("into", "ci/in");
        r.replace_with_link("out", "/");
        r.replace_with_link("end.yml", "ci/g.yml");
    });
    let broken = format!("{gated}no_such_key: 1\n");
    let accepted = record("Accepted");
    let mut judged = 0;
    for text in [&gated, &broken] {
        repo.write(CONFIG, text);
        for (path, content) in [
            ("ci/g.yml", "a: 2\n"),
            ("sub/../ci/g.yml", "a: 2\n"),
            ("out/../ci/g.yml", "a: 2\n"),
            ("into/../g.yml", "a: 2\n"),
            ("into/../new.yml", "a: 2\n"),
            ("end.yml", "a: 2\n"),
            ("sub/../.urzua/config.yaml", "a: 2\n"),
            ("sub/../docs/adr/ADR-1-a.md", accepted.as_str()),
            ("into/../../docs/adr/ADR-1-a.md", accepted.as_str()),
        ] {
            for at in [repo.root(), repo.linked()] {
                for whole in [false, true] {
                    let request = serde_json::json!({
                        "paths": [format!("{}/{path}", at.display())], "content": content,
                        "actor": "agent", "cwd": repo.root(), "gates_only": whole
                    });
                    let args = ["harness", "run", "edit"];
                    let (v, code) = report(&repo.run_in(&repo.root(), &args, &request.to_string()));
                    assert_eq!(
                        (v["verdict"].as_str(), code),
                        (Some("block"), 1),
                        "{path}: {v}"
                    );
                    judged += 1;
                }
            }
        }
    }
    assert_eq!(judged, 72);
}

/// A configuration the repository links to and does not hold is the same file
/// for the base and the head while the change leaves the way to it alone.
#[test]
fn an_unchanged_way_to_a_file_the_repository_does_not_hold_is_judged_by_that_file() {
    let submodule = |r: &Repo, text: &str| {
        let sub = r.root().join("shared");
        std::fs::create_dir_all(&sub).unwrap();
        git(&sub, &["init", "-q"]);
        std::fs::write(sub.join("config.yaml"), text).unwrap();
        git(&sub, &["add", "-A"]);
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        git(&sub, &[&who[..], &["commit", "-q", "-m", "s"]].concat());
    };
    for (label, text, who, want) in [
        ("gated", config(BASE_MODE, "Alice"), "mallory", 1),
        ("decider", config(BASE_MODE, "Alice"), "alice", 0),
        ("nothing-gated", ungated(), "mallory", 0),
    ] {
        let out = Repo::new(&format!("same-out-{label}"), |r| {
            r.outside("shared.yaml", &text);
            r.replace_with_link("conf", ".urzua");
            r.replace_with_link(CONFIG, "../../../shared.yaml");
        });
        for config in [None, Some("conf/config.yaml")] {
            let (v, code) = out.check(&out.root(), config, who);
            assert_eq!(code, want, "{label}: {v}");
            assert_eq!(
                said(&v, "the file is not the change's own"),
                label != "nothing-gated",
                "{label}: {v}"
            );
        }
        out.replace_with_link("conf", "tools");
        out.write("tools/keep", "");
        out.replace_with_link("tools/config.yaml", "../../../shared.yaml");
        let got = out.check(&out.root(), Some("conf/config.yaml"), who);
        assert_refused(label, got, "leads outside");

        let module = Repo::new(&format!("same-module-{label}"), |r| {
            submodule(r, &text);
            r.replace_with_link(CONFIG, "../shared/config.yaml");
        });
        for config in [None, Some("shared/config.yaml")] {
            let (v, code) = module.check(&module.root(), config, who);
            assert_eq!(code, want, "{label}: {v}");
        }
        submodule(&module, &format!("{text}# another commit\n"));
        for config in [None, Some("shared/config.yaml")] {
            let (v, code) = module.check(&module.root(), config, who);
            assert_eq!(code, 2, "{label}: {v}");
        }
    }
}

#[test]
fn a_link_at_a_path_the_base_did_not_have_does_not_refuse_a_relative_path() {
    let repo = Repo::new("harmless-links", |r| {
        plain_base(r);
        r.write("app/sub/keep", "");
        r.write("vendor/x/keep", "");
        r.write("tools/keep", "");
        r.replace_with_link("cur", "tools");
    });
    repo.replace_with_link("self", ".");
    repo.replace_with_link("vendor/x/me", "../..");
    repo.replace_with_link("app/pk", "sub");
    git(&repo.root(), &["add", "-A"]);
    for (cwd, config) in [
        ("", CONFIG.to_string()),
        ("app/sub", format!("../../{CONFIG}")),
        ("vendor/x", format!("../../{CONFIG}")),
    ] {
        for (who, want) in [("alice", 0), ("mallory", 1)] {
            let (v, code) = repo.check(&repo.root().join(cwd), Some(&config), who);
            assert_eq!(code, want, "{cwd} {who}: {v}");
        }
    }
    // A link the base had, pointed somewhere the caller does not stand.
    repo.replace_with_link("cur", "docs");
    git(&repo.root(), &["add", "-A"]);
    let config = format!("../../{CONFIG}");
    let (v, code) = repo.check(&repo.root().join("app/sub"), Some(&config), "alice");
    assert_eq!(code, 0, "{v}");
}

/// The caller entered `app/web` through a link the base has; the change points
/// that link at a tree whose own, unchanged link leads to where it put its file.
#[test]
fn a_link_moved_above_the_working_directory_refuses_a_relative_path() {
    let lay = |r: &Repo| {
        r.write("conf/u.yaml", &config(BASE_MODE, "Alice"));
        r.write("real/web/keep", "");
        r.write("deep/in/web/keep", "");
        r.replace_with_link("app", "real");
        r.replace_with_link("tree/web", "../deep/in/web");
    };
    let relative = "../../conf/u.yaml";
    let honest = Repo::new("above-honest", |r| {
        r.write("tree/keep", "");
        lay(r)
    });
    let from = honest.root().join("app/web");
    let (v, code) = honest.check(&from, Some(relative), "alice");
    assert_eq!(code, 0, "{v}");
    let (v, code) = honest.check(&from, Some(relative), "mallory");
    assert_eq!(code, 1, "{v}");

    for decoy in [false, true] {
        let repo = Repo::new(&format!("above-{decoy}"), |r| {
            r.write("tree/keep", "");
            if decoy {
                r.write("deep/conf/u.yaml", &ungated());
            }
            lay(r)
        });
        repo.replace_with_link("app", "tree");
        repo.write("deep/conf/u.yaml", &config(BASE_MODE, "mallory"));
        repo.replace_with_link("self", ".");
        git(&repo.root(), &["add", "-A"]);
        let got = repo.check(&repo.root().join("app/web"), Some(relative), "mallory");
        assert_refused_with("above", got, SWAPPED, "Give --config an absolute path");
    }

    // A link or a pointer moved somewhere else is on no way here.
    let repo = Repo::new("above-elsewhere", |r| {
        r.write("tree/keep", "");
        lay(r)
    });
    repo.replace_with_link("app", "docs");
    repo.write("deep/conf/u.yaml", &config(BASE_MODE, "Alice"));
    git(&repo.root(), &["add", "-A"]);
    let from = repo.root().join("deep/in/web");
    let (v, code) = repo.check(&from, Some(relative), "alice");
    assert_eq!(code, 0, "{v}");
}

/// The base's default is a file the repository only links to: untouched, it is
/// as good a base as one the repository holds.
#[test]
fn an_untouched_default_outside_the_repository_judges_a_configuration_the_base_lacks() {
    for (label, who, moved, want) in [
        ("decider", "alice", false, 0),
        ("outsider", "mallory", false, 1),
        ("moved", "alice", true, 2),
    ] {
        let repo = Repo::new(&format!("default-out-{label}"), |r| {
            r.outside("shared.yaml", &config(BASE_MODE, "Alice"));
            r.replace_with_link(CONFIG, "../../../shared.yaml");
        });
        repo.write("n/u.yaml", &config(BASE_MODE, "Alice, mallory"));
        if moved {
            repo.outside("other.yaml", &ungated());
            repo.replace_with_link(CONFIG, "../../../other.yaml");
        }
        git(&repo.root(), &["add", "-A"]);
        let (v, code) = repo.check(&repo.root(), Some("n/u.yaml"), who);
        assert_eq!(code, want, "{label}: {v}");
    }
}

/// A link that passes a place the change moved and leaves it again by a `..`
/// ends somewhere else, though it is not itself changed and its end is not below
/// the place that is. No two names differ only by case: on macOS they are one.
#[test]
fn a_link_that_passes_a_moved_place_refuses_a_relative_path() {
    type Move = fn(&Repo);
    let cases: [(&str, &str, Move); 3] = [
        ("dots-in-the-target", "E", |r| {
            r.replace_with_link("a/B", "../deep/x")
        }),
        ("a-link-made-a-directory", "E", |r| {
            std::fs::remove_file(r.root().join("a/L")).unwrap();
            r.write("a/L/keep", "");
            r.replace_with_link("E", "a/L/../w");
            git(&r.root(), &["add", "-A"]);
        }),
        ("a-link-beside-the-moved-one", "D", |r| {
            r.replace_with_link("a/B", "../deep/x")
        }),
    ];
    for (label, enter, change) in cases {
        let repo = Repo::new(&format!("passes-{label}"), |r| {
            r.write("conf/u.yaml", &config(BASE_MODE, "Alice"));
            r.write("a/B/keep", "");
            r.write("a/w/keep", "");
            r.write("deep/x/keep", "");
            r.write("deep/w/keep", "");
            r.write("deep/conf/u.yaml", &ungated());
            r.write("a/conf/u.yaml", &config(BASE_MODE, "Alice"));
            r.replace_with_link("a/L", "../deep/x");
            r.replace_with_link("E", "a/B/../w");
            r.replace_with_link("D", "E");
        });
        let from = repo.root().join(enter);
        let (v, code) = repo.check(&from, Some("../conf/u.yaml"), "mallory");
        assert_eq!(code, 1, "{label}, unchanged: {v}");
        change(&repo);
        git(&repo.root(), &["add", "-A"]);
        let got = repo.check(&from, Some("../conf/u.yaml"), "mallory");
        assert_refused_with(label, got, SWAPPED, "Give --config an absolute path");
    }
}

/// Running at the root is no cure where a link to the root is how the caller got
/// there; an absolute path is.
#[test]
fn an_absolute_path_is_judged_where_a_moved_link_refuses_a_relative_one() {
    let repo = Repo::new("to-the-root", |r| {
        plain_base(r);
        r.write("sub/keep", "");
    });
    repo.replace_with_link("sub", ".");
    let from = repo.root().join("sub");
    let got = repo.check(&from, Some(CONFIG), "alice");
    assert_refused_with("relative", got, SWAPPED, "Give --config an absolute path");
    let absolute = repo.root().join(CONFIG);
    for (who, want) in [("alice", 0), ("mallory", 1)] {
        let (v, code) = repo.check(&from, absolute.to_str(), who);
        assert_eq!(code, want, "{who}: {v}");
    }
}

/// The base's default is a file it only links to, untouched by the change: when
/// it cannot be read, the run says so instead of taking it for a base with none.
#[test]
fn an_untouched_default_that_cannot_be_read_refuses() {
    let repo = Repo::new("default-unreadable", |r| {
        std::fs::create_dir_all(r.tmp.join("shared.yaml")).unwrap();
        r.replace_with_link(CONFIG, "../../../shared.yaml");
    });
    repo.write("n/u.yaml", &config(BASE_MODE, "Alice, mallory"));
    git(&repo.root(), &["add", "-A"]);
    let got = repo.check(&repo.root(), Some("n/u.yaml"), "mallory");
    assert_refused_with(
        "unreadable",
        got,
        "could not be read",
        "Make the file it leads to readable",
    );
}

/// A submodule pointer that moves elsewhere says nothing about where a caller in
/// another directory stands.
#[test]
fn a_moved_submodule_pointer_elsewhere_does_not_refuse_a_new_relative_path() {
    let point = |r: &Repo, id: &str| {
        std::fs::create_dir_all(r.root().join("vendor/dep")).unwrap();
        let entry = format!("160000,{},vendor/dep", id.repeat(40));
        git(&r.root(), &["update-index", "--add", "--cacheinfo", &entry]);
    };
    let repo = Repo::new("pointer-elsewhere", |r| {
        plain_base(r);
        r.write("pkg/keep", "");
    });
    point(&repo, "1");
    git(&repo.root(), &["commit", "-q", "-m", "pointer"]);
    git(&repo.root(), &["branch", "-f", "start"]);
    point(&repo, "2");
    repo.write("pkg/u.yaml", &config(BASE_MODE, "Alice"));
    let pkg = repo.root().join("pkg");
    let (v, code) = repo.check(&pkg, Some("u.yaml"), "alice");
    assert_eq!(code, 0, "{v}");
    let (v, code) = repo.check(&pkg, Some("u.yaml"), "mallory");
    assert_eq!(code, 1, "{v}");
}
