//! No release is public before its archives are attached (`BUG-220`). The
//! publish workflow's own shell steps run here against a `gh` that keeps its
//! state in files, so an order or a condition that breaks this fails.
//!
//! Verifies: BUG-220
#![cfg(unix)]

mod common;

use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use yaml_serde::Value;

/// `release` holds `draft` or `public`; `assets/` the uploaded names; `log`
/// what was public after each call. `UPLOAD_FAILS` names an archive to refuse,
/// `UPLOAD_LOST` one to accept and not keep, `PENDING` one whose state is not
/// `uploaded`, `VIEW_FAILS` makes the lookup fail as a network error does, and `EDIT_LOST`
/// accepts an edit and changes nothing.
const GH: &str = r#"#!/bin/bash
set -u
s="$FAKE_GH"
note() { [ "$(cat "$s/release" 2>/dev/null)" = public ] && ls "$s/assets" | wc -l >> "$s/public"; return 0; }
case "$1 $2" in
  "release view") [ -z "${VIEW_FAILS:-}" ] || { echo "HTTP 502" >&2; exit 1; }
    [ -f "$s/release" ] || { echo "release not found" >&2; exit 1; }
    case "$*" in
      *isDraft*) [ "$(cat "$s/release")" = draft ] && echo true || echo false ;;
      *'select(.state == "uploaded")'*) ls "$s/assets" | grep -vx "${PENDING:-}" ;;
      *) ls "$s/assets" ;;
    esac ;;
  "release create") [ ! -f "$s/release" ] || exit 1
    case "$*" in *--draft*) echo draft > "$s/release" ;; *) echo public > "$s/release" ;; esac
    while [ $# -gt 0 ]; do case "$1" in --notes-file) cp "$2" "$s/notes" ;; --title) echo "$2" > "$s/title" ;; esac; shift; done
    echo created >> "$s/created" ;;
  "release upload") n=$(basename "$4"); rm -f "$s/assets/$n"; note; [ "$n" != "${UPLOAD_FAILS:-}" ] || exit 1
    [ "$n" = "${UPLOAD_LOST:-}" ] || cp "$4" "$s/assets/$n" ;;
  "release edit") echo edited >> "$s/edited"; [ -z "${EDIT_LOST:-}" ] || exit 0
    case "$*" in *--draft=false*) echo public > "$s/release" ;; esac
    case "$*" in *--latest=true*) echo true > "$s/latest" ;; *) echo false > "$s/latest" ;; esac ;;
  "api "*) case "$2" in
      */commits/*) [ -f "$s/tag" ] && cat "$s/tag" || exit 1 ;;
      */git/refs) for a in "$@"; do case "$a" in sha=*) echo "${a#sha=}" > "$s/tag" ;; esac; done ;;
      */releases/tags/*) [ "$(cat "$s/release" 2>/dev/null)" = public ] && ls "$s/assets" || exit 1 ;;
    esac ;;
esac || exit 1
note
"#;

struct Publish {
    dir: common::TempDir,
    workflow: Value,
}

impl Publish {
    fn new(name: &str) -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let text = std::fs::read_to_string(root.join(".github/workflows/publish-release.yml"));
        let dir = common::TempDir::new(&format!("urzua-publish-{name}"));
        for d in ["bin", "gh/assets", "rust", "dist"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        std::fs::write(dir.join("bin/gh"), GH).unwrap();
        let mode = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(dir.join("bin/gh"), mode).unwrap();
        std::fs::write(dir.join("rust/Cargo.toml"), "version = \"1.2.3\"\n").unwrap();
        let changelog = "# Changelog\n\n## 1.2.3 (2026-01-02)\n\n### Fixes\n\n- New.\n\n## 1.2.2 (2026-01-01)\n\n- Old.\n";
        std::fs::write(dir.join("CHANGELOG.md"), changelog).unwrap();
        common::git(&dir, &["init", "-q"]);
        common::git(&dir, &["add", "rust", "CHANGELOG.md"]);
        common::git(&dir, &["commit", "-q", "-m", "release"]);
        common::git(&dir, &["tag", "v1.2.3"]);
        let workflow = yaml_serde::from_str(&text.unwrap()).unwrap();
        Self { dir, workflow }
    }

    fn state(&self, file: &str) -> String {
        std::fs::read_to_string(self.dir.join("gh").join(file)).unwrap_or_default()
    }

    /// Runs one job's shell steps in order, as the runner would: the first
    /// failure stops the job.
    fn job(&self, name: &str, env: &[(&str, &str)]) -> bool {
        let job = &self.workflow["jobs"][name];
        let steps = job["steps"].as_sequence().unwrap();
        steps.iter().filter_map(|s| s["run"].as_str()).all(|run| {
            let path = std::env::var("PATH").unwrap();
            let mut c = Command::new("bash");
            c.args(["--noprofile", "--norc", "-eo", "pipefail", "-c", run])
                .current_dir(&self.dir)
                .env("PATH", format!("{}:{path}", self.dir.join("bin").display()))
                .env("FAKE_GH", self.dir.join("gh"))
                .env("GITHUB_OUTPUT", self.dir.join("output"))
                .env("REPO", "o/r")
                .env("TAG", "v1.2.3")
                .env("ARCHIVES", self.archives().join(" "))
                .envs(env.iter().copied());
            c.status().unwrap().success()
        })
    }

    fn archives(&self) -> Vec<String> {
        let names = &self.workflow["jobs"]["publish"]["env"]["ARCHIVES"];
        let names = names.as_str().expect("publish names its archives");
        names.split(' ').map(str::to_string).collect()
    }

    fn build_all(&self) {
        for name in self.archives() {
            std::fs::write(self.dir.join("dist").join(name), "x").unwrap();
        }
    }
}

fn needs(job: &Value) -> BTreeSet<&str> {
    match &job["needs"] {
        Value::Sequence(many) => many.iter().filter_map(Value::as_str).collect(),
        one => one.as_str().into_iter().collect(),
    }
}

#[test]
fn the_jobs_that_can_write_tag_before_the_build_and_publish_after_it() {
    let p = Publish::new("order");
    let w = &p.workflow;
    assert_eq!(
        w["permissions"],
        yaml_serde::from_str::<Value>("contents: read").unwrap()
    );
    let group = w["concurrency"]["group"].as_str().unwrap();
    let own = "${{ github.event.pull_request.head.ref != 'release' && format('-{0}', github.run_id) || '' }}";
    assert_eq!(group, format!("publish-release{own}"));
    for (name, job) in w["jobs"].as_mapping().unwrap() {
        let name = name.as_str().unwrap();
        let writes = !job["permissions"].is_mapping() || job["permissions"]["contents"] == "write";
        assert_eq!(writes, ["tag", "publish"].contains(&name), "{name}");
        assert_eq!(job.get("if").is_some(), name == "verify", "{name}");
    }
    assert_eq!(needs(&w["jobs"]["tag"]), BTreeSet::from(["verify"]));
    assert_eq!(needs(&w["jobs"]["build"]), BTreeSet::from(["tag"]));
    assert_eq!(
        needs(&w["jobs"]["publish"]),
        BTreeSet::from(["tag", "build"])
    );
    let checkout = |job: &str| w["jobs"][job]["steps"][0]["with"]["ref"].as_str().unwrap();
    assert!(checkout("tag").contains("merge_commit_sha"));
    for job in ["build", "publish"] {
        assert_eq!(checkout(job), "refs/tags/${{ needs.tag.outputs.tag }}");
    }
    for (name, job) in w["jobs"].as_mapping().unwrap() {
        let steps = job["steps"].as_sequence();
        let excused = steps
            .into_iter()
            .flatten()
            .chain([job])
            .any(|s| s.get("continue-on-error").is_some());
        assert!(!excused, "{name:?}");
    }
    let download = &w["jobs"]["publish"]["steps"][1]["with"];
    assert_eq!(download["path"], "dist");
    assert_eq!(download["pattern"], "urzua-*");
    assert_eq!(download["merge-multiple"], true);
    let matrix = w["jobs"]["build"]["strategy"]["matrix"]["include"].as_sequence();
    let built = matrix
        .unwrap()
        .iter()
        .map(|t| t["target"].as_str().unwrap());
    let built: BTreeSet<String> = built.map(|t| format!("urzua-{t}.tar.gz")).collect();
    assert_eq!(p.archives().into_iter().collect::<BTreeSet<_>>(), built);
}

#[test]
fn a_release_is_public_only_with_every_archive_and_its_own_notes() {
    let p = Publish::new("whole");
    p.build_all();
    assert!(p.job("tag", &[]));
    assert!(p.state("release").is_empty(), "tagging makes no release");
    assert!(p.job("publish", &[]));
    assert_eq!(p.state("release"), "public\n");
    let count = p.archives().len().to_string();
    let seen = p.state("public");
    assert!(!seen.is_empty() && seen.lines().all(|n| n.trim() == count));
    assert_eq!(p.state("title"), "1.2.3 (2026-01-02)\n");
    assert_eq!(p.state("notes").trim(), "## Fixes\n\n- New.");
    assert_eq!(p.state("latest"), "true\n");
}

#[test]
fn a_missing_archive_makes_no_release() {
    let p = Publish::new("missing");
    p.build_all();
    let last: PathBuf = p.dir.join("dist").join(p.archives().pop().unwrap());
    std::fs::remove_file(last).unwrap();
    assert!(!p.job("publish", &[]));
    assert!(p.state("release").is_empty());
}

#[test]
fn a_failed_upload_leaves_a_draft_that_a_re_run_finishes() {
    let p = Publish::new("upload");
    p.build_all();
    let last = p.archives().pop().unwrap();
    assert!(!p.job("publish", &[("UPLOAD_FAILS", &last)]));
    assert_eq!(p.state("release"), "draft\n");
    assert!(p.job("publish", &[]));
    assert_eq!(p.state("release"), "public\n");
    assert_eq!(p.state("created"), "created\n", "one release, not two");
}

#[test]
fn a_draft_without_every_archive_is_not_published() {
    let p = Publish::new("lost");
    p.build_all();
    let last = p.archives().pop().unwrap();
    assert!(!p.job("publish", &[("UPLOAD_LOST", &last)]));
    assert_eq!(p.state("release"), "draft\n");
    assert!(!p.job("publish", &[("PENDING", &last)]));
    assert_eq!(p.state("release"), "draft\n");
    assert!(!p.job("publish", &[("EDIT_LOST", "1")]), "still a draft");
}

#[test]
fn a_re_run_never_touches_a_public_release() {
    let p = Publish::new("again");
    p.build_all();
    assert!(p.job("publish", &[]));
    let last = p.archives().pop().unwrap();
    std::fs::write(p.dir.join("dist").join(&last), "rebuilt").unwrap();
    assert!(p.job("publish", &[("UPLOAD_FAILS", &last)]));
    assert_eq!(p.state(&format!("assets/{last}")), "x");
    let count = p.archives().len().to_string();
    assert!(p.state("public").lines().all(|n| n.trim() == count));
    assert_eq!(p.state("edited"), "edited\n");
    std::fs::remove_file(p.dir.join("gh/assets").join(&last)).unwrap();
    assert!(!p.job("publish", &[]), "an incomplete public release fails");
}

#[test]
fn a_failed_lookup_is_not_taken_for_no_release() {
    let p = Publish::new("lookup");
    p.build_all();
    assert!(!p.job("publish", &[("VIEW_FAILS", "1")]));
    assert!(p.state("created").is_empty());
}

#[test]
fn a_tag_on_another_commit_stops_the_run_and_an_old_release_is_not_latest() {
    let p = Publish::new("tag");
    assert!(p.job("tag", &[]));
    assert!(p.job("tag", &[]), "a re-run finds its own tag");
    std::fs::write(p.dir.join("gh/tag"), "0000\n").unwrap();
    assert!(!p.job("tag", &[]));
    p.build_all();
    common::git(&p.dir, &["tag", "v1.10.0"]);
    assert!(p.job("publish", &[]));
    assert_eq!(p.state("latest"), "false\n");
}
