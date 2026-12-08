//! BUG-260: AGENTS.md asks a milestone and a bug to set `Implements`, so the
//! scaffolds `urzua new` writes from this repository's own templates carry it,
//! and a record that sets it is not a `header.scaffold-mismatch`.

mod common;

use std::path::Path;

/// A git repository holding this repository's own config and templates,
/// committed and tagged `base`.
fn own_repo() -> common::TempDir {
    let dir = common::TempDir::new("urzua-scaffold-implements");
    let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.urzua");
    std::fs::create_dir_all(dir.join(".urzua/templates")).unwrap();
    std::fs::copy(own.join("config.yaml"), dir.join(".urzua/config.yaml")).unwrap();
    for entry in std::fs::read_dir(own.join("templates")).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(
            entry.path(),
            dir.join(".urzua/templates").join(entry.file_name()),
        )
        .unwrap();
    }
    common::git(&dir, &["init", "-q"]);
    common::git(&dir, &["config", "user.email", "test@example.com"]);
    common::git(&dir, &["config", "user.name", "test"]);
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "fixture"]);
    common::git(&dir, &["tag", "base"]);
    dir
}

/// The one record `urzua new <kind>` wrote under `sub`, with `Implements` set
/// the way AGENTS.md asks: the scaffold's blank line filled, or, where the
/// scaffold has none, a line added after `after`, where this corpus writes it.
fn new_record_with_implements(dir: &Path, kind: &str, sub: &str, after: &str, target: &str) {
    let out = common::urzua()
        .args(["new", kind, "A scaffolded record"])
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let path = std::fs::read_dir(dir.join(sub))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|x| x == "md"))
        .expect("urzua new wrote a record");
    let text = std::fs::read_to_string(&path).unwrap();
    let filled = if text.lines().any(|l| l == "Implements:") {
        text.replacen("\nImplements:\n", &format!("\nImplements: {target}\n"), 1)
    } else {
        let line = text
            .lines()
            .find(|l| l.starts_with(&format!("{after}:")))
            .expect("the scaffold writes the anchor field")
            .to_string();
        text.replacen(
            &format!("\n{line}\n"),
            &format!("\n{line}\nImplements: {target}\n"),
            1,
        )
    };
    std::fs::write(&path, filled).unwrap();
}

#[test]
fn a_milestone_and_a_bug_that_set_implements_match_the_scaffold() {
    let dir = own_repo();
    new_record_with_implements(&dir, "milestone", "docs/milestones", "Track", "BUG-1");
    new_record_with_implements(&dir, "bug", "docs/bugs", "Realized-by", "MILE-1");
    common::git(&dir, &["add", "-A"]);
    let out = common::urzua()
        .args(["check", "docs/", "--base", "base"])
        .current_dir(&dir)
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON on stdout");
    let mismatches: Vec<&serde_json::Value> = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == "header.scaffold-mismatch")
        .collect();
    assert!(mismatches.is_empty(), "{mismatches:#?}");
    let ran = report["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule"] == "header.scaffold-mismatch")
        .expect("the rule ran");
    assert_eq!(ran["population"]["examined"], 2, "{ran}");
}
