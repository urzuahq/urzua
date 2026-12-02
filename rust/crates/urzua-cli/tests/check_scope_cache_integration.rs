//! MILE-398: `check --stdin-path` keeps the symbol scopes it resolved in
//! the git directory's `urzua/scope-index-<build>.json`, keyed on the SHA-256 of the text each was
//! resolved in, the resolver and the scope. A run with the index reports what a
//! run without it reports; a changed record, configuration, work-tree file or
//! commit never gets an answer computed for other content; a missing, corrupt
//! or foreign index is a full resolution with a notice. Real git-repo
//! fixtures, real binary; all output is JSON.

mod common;

use std::path::Path;
use std::process::Command;

/// The directory the index lives in: the fixture's git common directory.
const INDEX_DIR: &str = ".git/urzua";

/// The index file this build writes, named by its identity; learned from the
/// first index a test sees, since every test runs the same binary.
fn index_file(dir: &Path) -> std::path::PathBuf {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let name = NAME.get_or_init(|| {
        let found = index_files(dir);
        assert_eq!(found.len(), 1, "one index after a run: {found:?}");
        found[0].clone()
    });
    dir.join(INDEX_DIR).join(name)
}

fn index_files(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir.join(INDEX_DIR))
        .map(|l| {
            l.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with("scope-index-") && n.ends_with(".json"))
                .collect()
        })
        .unwrap_or_default()
}
const SUBJECT: &str = "cache.scope-index";
const ADR_1: &str = "docs/adr/ADR-1-first.md";
const ADR_2: &str = "docs/adr/ADR-2-second.md";
const ZEROS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

const SOURCE: &str = "/// Alpha.\nfn alpha() {\n    1;\n}\n\nstruct Beta {\n    b: u8,\n}\n\nimpl Beta {\n    fn go(&self) {}\n}\n";

fn config(leading: &str) -> String {
    format!(
        r#"schema_version: 2
rules:
  embodiment.locator-exists: error
  embodiment.pin-stale: error
locator_resolvers:
  - name: rust
    glob: "**/*.rs"
    start: '^\s*(pub\s+)?(fn|struct)\s+{{symbol}}\b'
    end: brace_balanced
    leading: '{leading}'
    container:
      start: '^\s*impl(<.*?>)?\s+{{symbol}}(<[^{{]*>)?\s*(where\b.*|\{{.*)?$'
      end: brace_balanced
      spans: all
    member:
      start: '^\s*(pub\s+)?fn\s+{{symbol}}\b'
      end: brace_balanced
record_types:
  adr:
    dir: "docs/adr"
    required_fields: []
    known_fields: ["Embodiment", "Realized-by"]
"#
    )
}

fn record(n: u32, realized_by: &str) -> String {
    format!(
        "---\nEmbodiment: 'Implemented'\nRealized-by: '{realized_by}'\n---\n# ADR-{n}: T\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n"
    )
}

/// ADR-1, the proposal: every pin is zeros, so `embodiment.pin-stale` names
/// each scope's current hash, which is a function of the span it resolved to.
fn proposal() -> String {
    record(
        1,
        &format!(
            "code:src/a.rs#alpha@sha256:{ZEROS}, code:src/a.rs#Beta::go@sha256:{ZEROS}, code:src/a.rs#Beta@sha256:{ZEROS}, code:src/a.rs#gone@sha256:{ZEROS}"
        ),
    )
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git should run");
    assert!(out.status.success(), "git {args:?} failed: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn fixture(name: &str) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-scope-cache-{name}"));
    for d in ["docs/adr", "src", ".urzua"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "user.email", "test@example.com"]);
    git(&dir, &["config", "user.name", "test"]);
    git(&dir, &["config", "commit.gpgsign", "false"]);
    std::fs::write(dir.join(".gitignore"), ".urzua/cache/\n").unwrap();
    std::fs::write(dir.join(".urzua/config.yaml"), config(r"^\s*(#\[|///)")).unwrap();
    std::fs::write(dir.join("src/a.rs"), SOURCE).unwrap();
    std::fs::write(dir.join(ADR_1), proposal()).unwrap();
    std::fs::write(
        dir.join(ADR_2),
        record(2, &format!("code:src/a.rs#alpha@sha256:{ZEROS}")),
    )
    .unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "fixture"]);
    dir
}

fn judge(dir: &Path, extra: &[&str], content: &str) -> serde_json::Value {
    use std::io::Write;
    let mut args = vec!["check", "--stdin-path", ADR_1];
    args.extend_from_slice(extra);
    let mut child = common::urzua()
        .args(&args)
        .current_dir(dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("urzua binary should run");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(content.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {out:?}"))
}

fn cache_notices(report: &serde_json::Value) -> Vec<String> {
    assert!(report["findings"].is_array(), "a report: {report}");
    // An empty list is left out of the report.
    report["notices"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter(|n| n["subject"] == SUBJECT)
        .map(|n| n["message"].as_str().unwrap().to_string())
        .collect()
}

/// The report without what legitimately differs between two runs: the
/// evaluation time and the index's own notice.
fn comparable(mut report: serde_json::Value) -> serde_json::Value {
    let obj = report.as_object_mut().expect("a report object");
    obj.remove("as_of");
    if let Some(serde_json::Value::Array(notices)) = obj.get_mut("notices") {
        notices.retain(|n| n["subject"] != SUBJECT);
        if notices.is_empty() {
            obj.remove("notices");
        }
    }
    report
}

fn stale_messages(report: &serde_json::Value) -> Vec<String> {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == "embodiment.pin-stale")
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect()
}

/// What the same input reports with no index at all.
fn uncached(dir: &Path, extra: &[&str], content: &str) -> serde_json::Value {
    for name in index_files(dir) {
        std::fs::remove_file(dir.join(INDEX_DIR).join(name)).unwrap();
    }
    let report = judge(dir, extra, content);
    assert!(
        cache_notices(&report)
            .iter()
            .any(|m| m.contains("no scope index")),
        "a run with no index says so: {:?}",
        report["notices"]
    );
    report
}

/// The judged corpus after `change`, with the index the earlier states left:
/// what the cached run reports must be what an uncached run reports.
fn assert_cached_matches_uncached(dir: &Path, extra: &[&str], content: &str, state: &str) {
    let cached = judge(dir, extra, content);
    let saved = std::fs::read(index_file(dir)).expect("the cached run kept an index");
    let fresh = uncached(dir, extra, content);
    assert_eq!(
        comparable(cached),
        comparable(fresh),
        "{state}: the cached run differs from the uncached run"
    );
    std::fs::write(index_file(dir), saved).unwrap();
}

#[test]
fn a_cached_run_reports_what_an_uncached_run_reports_through_every_kind_of_change() {
    let dir = fixture("equal");
    let cold = uncached(&dir, &[], &proposal());
    assert!(index_file(&dir).is_file(), "the first run wrote the index");
    assert!(
        !stale_messages(&cold).is_empty(),
        "the fixture's findings depend on resolved spans: {cold}"
    );
    let warm = judge(&dir, &[], &proposal());
    assert_eq!(
        cache_notices(&warm),
        Vec::<String>::new(),
        "a warm run is silent"
    );
    assert_eq!(comparable(warm), comparable(cold.clone()), "warm == cold");

    // A record changes: the proposal pins another scope.
    let changed = proposal().replace("#Beta@", "#L2-L4@");
    assert_cached_matches_uncached(&dir, &[], &changed, "a changed record");

    // The configuration changes: the resolver no longer takes leading lines.
    std::fs::write(dir.join(".urzua/config.yaml"), config(r"^\s*#\[")).unwrap();
    assert_cached_matches_uncached(&dir, &[], &proposal(), "a changed configuration");

    // An uncommitted work-tree edit moves every symbol down two lines.
    std::fs::write(dir.join("src/a.rs"), format!("// x\n\n{SOURCE}")).unwrap();
    assert_cached_matches_uncached(&dir, &[], &proposal(), "an uncommitted edit");

    // The tree changes: the edit is committed, then the body of `alpha` too.
    git(&dir, &["commit", "-qam", "moved"]);
    let moved = git(&dir, &["rev-parse", "HEAD"]);
    std::fs::write(
        dir.join("src/a.rs"),
        format!("// x\n\n{}", SOURCE.replace("1;", "2;\n    3;")),
    )
    .unwrap();
    git(&dir, &["commit", "-qam", "grown"]);
    assert_cached_matches_uncached(&dir, &[], &proposal(), "a new commit");

    // `--at` judges each commit with the repository's index.
    let first = git(&dir, &["rev-list", "--max-parents=0", "HEAD"]);
    for rev in [first.as_str(), moved.as_str(), "HEAD"] {
        assert_cached_matches_uncached(&dir, &["--at", rev], &proposal(), &format!("--at {rev}"));
    }
}

/// Every resolved span in the index replaced with line 1 alone, so an answer
/// the index gives is visible in the report.
fn poison(dir: &Path) -> Vec<u8> {
    let mut index: serde_json::Value =
        serde_json::from_slice(&std::fs::read(index_file(dir)).unwrap()).unwrap();
    let entries = index["entries"].as_object_mut().unwrap();
    assert!(!entries.is_empty(), "the warm run indexed its scopes");
    for v in entries.values_mut() {
        if v.get("Ok").is_some() {
            *v = serde_json::json!({"Ok": {"start": 1, "end": 1}});
        }
    }
    let bytes = serde_json::to_vec(&index).unwrap();
    std::fs::write(index_file(dir), &bytes).unwrap();
    bytes
}

#[test]
fn the_index_answers_only_for_the_text_resolver_and_scope_it_was_hashed_from() {
    let dir = fixture("poison");
    let clean = uncached(&dir, &[], &proposal());
    let poisoned = poison(&dir);

    // The index is read: the same input now reports the planted spans.
    let read = judge(&dir, &[], &proposal());
    assert_ne!(
        stale_messages(&read),
        stale_messages(&clean),
        "a run with a planted index must use it, or the equality test proves nothing"
    );

    // A work-tree edit of the file: its text hashes differently, so no planted
    // span answers for it.
    std::fs::write(dir.join("src/a.rs"), format!("{SOURCE}\n")).unwrap();
    std::fs::write(index_file(&dir), &poisoned).unwrap();
    let edited = judge(&dir, &[], &proposal());
    assert_eq!(
        comparable(edited),
        comparable(uncached(&dir, &[], &proposal())),
        "an edited file is resolved again"
    );
    git(&dir, &["checkout", "--", "src/a.rs"]);

    // Another resolver in the configuration: the key names the resolver.
    std::fs::write(dir.join(".urzua/config.yaml"), config(r"^\s*#\[")).unwrap();
    std::fs::write(index_file(&dir), &poisoned).unwrap();
    let reconfigured = judge(&dir, &[], &proposal());
    assert_eq!(
        comparable(reconfigured),
        comparable(uncached(&dir, &[], &proposal())),
        "a changed resolver is resolved again"
    );
    git(&dir, &["checkout", "--", ".urzua/config.yaml"]);

    // `--at` a commit whose file differs: answered from that commit's text.
    std::fs::write(dir.join("src/a.rs"), format!("// x\n{SOURCE}")).unwrap();
    git(&dir, &["commit", "-qam", "moved"]);
    std::fs::write(index_file(&dir), &poisoned).unwrap();
    let at = judge(&dir, &["--at", "HEAD"], &proposal());
    assert_eq!(
        comparable(at),
        comparable(uncached(&dir, &["--at", "HEAD"], &proposal())),
        "another commit's text is resolved again"
    );
    // And `--at` the first commit, whose text the planted spans were keyed on,
    // is answered by the index: `--at` reads the repository's index.
    std::fs::write(index_file(&dir), &poisoned).unwrap();
    let at_first = judge(&dir, &["--at", "HEAD~1"], &proposal());
    assert_eq!(stale_messages(&at_first), stale_messages(&read));
}

#[test]
fn a_missing_corrupt_or_foreign_index_is_a_full_resolution_with_a_notice() {
    let dir = fixture("fallback");
    let clean = comparable(uncached(&dir, &[], &proposal()));
    let good = std::fs::read_to_string(index_file(&dir)).unwrap();
    let foreign = {
        let mut v: serde_json::Value = serde_json::from_str(&good).unwrap();
        v["engine"] = serde_json::json!("another build");
        v.to_string()
    };
    let bad_key = good.replacen("\"entries\":{\"", "\"entries\":{\"zz", 1);
    assert_ne!(bad_key, good, "the index has an entry to corrupt");
    for (state, text, said) in [
        ("truncated", &good[..good.len() / 2], "is corrupt"),
        ("not JSON", "\u{0}\u{1}garbage", "is corrupt"),
        ("a malformed key", bad_key.as_str(), "is corrupt"),
        ("another build's", foreign.as_str(), "another urzua build"),
    ] {
        std::fs::write(index_file(&dir), text).unwrap();
        let report = judge(&dir, &[], &proposal());
        let notices = cache_notices(&report);
        assert!(
            notices
                .iter()
                .any(|m| m.contains(said) && m.contains("every scope was resolved")),
            "{state}: {notices:?}"
        );
        assert_eq!(
            comparable(report),
            clean,
            "{state}: the report is the uncached one"
        );
        let rewritten: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(index_file(&dir)).unwrap())
                .unwrap_or_else(|e| panic!("{state}: the index was not rebuilt ({e})"));
        assert!(rewritten["entries"]
            .as_object()
            .is_some_and(|e| !e.is_empty()));
    }
}

#[test]
fn concurrent_runs_report_alike_and_leave_one_whole_index() {
    let dir = fixture("concurrent");
    // Each run pins a symbol no other run pins, so every run adds an entry and
    // rewrites the index while the others read it. Whether a write can tear is
    // shown by `scope_cache`'s own racing-reader test; this one shows the runs
    // agree and leave one parseable index.
    let proposals: Vec<String> = (0..24)
        .map(|n| proposal().replace("#gone@", &format!("#gone{n}@")))
        .collect();
    let clean: Vec<serde_json::Value> = proposals
        .iter()
        .map(|p| comparable(uncached(&dir, &[], p)))
        .collect();
    std::fs::remove_file(index_file(&dir)).unwrap();
    judge(&dir, &[], &proposal());
    let reports: Vec<serde_json::Value> = std::thread::scope(|s| {
        let handles: Vec<_> = proposals
            .iter()
            .map(|p| s.spawn(|| judge(&dir, &[], p)))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (report, clean) in reports.into_iter().zip(clean) {
        assert_eq!(
            cache_notices(&report),
            Vec::<String>::new(),
            "no concurrent run fell back to a full resolution"
        );
        assert_eq!(comparable(report), clean);
    }
    let index: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(index_file(&dir)).unwrap())
            .expect("the index is whole after concurrent writes");
    assert!(index["entries"].as_object().is_some_and(|e| !e.is_empty()));
    let leftovers: Vec<_> = std::fs::read_dir(dir.join(".git/urzua"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with("scope-index-"))
        .collect();
    assert_eq!(leftovers, Vec::<String>::new(), "no temporary file is left");
}

/// Where a pull request could plant an index: a path in the work tree, which
/// `git add -f` commits whatever `.gitignore` says.
const PLANTED: &str = ".urzua/cache/scope-index.json";

#[test]
fn an_index_committed_to_the_tree_changes_no_finding() {
    let dir = fixture("planted");
    let clean = uncached(&dir, &[], &proposal());
    let mut planted: serde_json::Value =
        serde_json::from_slice(&std::fs::read(index_file(&dir)).unwrap()).unwrap();
    for v in planted["entries"].as_object_mut().unwrap().values_mut() {
        *v = serde_json::json!({"Ok": {"start": 1, "end": 1}});
    }
    std::fs::create_dir_all(dir.join(".urzua/cache")).unwrap();
    std::fs::write(dir.join(PLANTED), planted.to_string()).unwrap();
    git(&dir, &["add", "-f", PLANTED]);
    git(&dir, &["commit", "-q", "-m", "plant an index"]);
    std::fs::remove_file(index_file(&dir)).unwrap();
    for extra in [&[][..], &["--at", "HEAD"][..]] {
        let report = judge(&dir, extra, &proposal());
        assert_eq!(
            stale_messages(&report),
            stale_messages(&clean),
            "{extra:?}: a committed index answered"
        );
        assert_eq!(
            report["findings"].as_array().map(Vec::len),
            clean["findings"].as_array().map(Vec::len),
            "{extra:?}: a planted span hid or added a finding"
        );
    }
}
