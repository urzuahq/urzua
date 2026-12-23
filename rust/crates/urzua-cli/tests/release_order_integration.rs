//! No release is public before its archives are attached (`BUG-220`): the
//! publish workflow builds every target first, and only its last job can write.
//!
//! Verifies: BUG-220

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use yaml_serde::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn workflow() -> Value {
    let text = std::fs::read_to_string(root().join(".github/workflows/publish-release.yml"));
    yaml_serde::from_str(&text.unwrap()).unwrap()
}

fn needs(job: &Value) -> BTreeSet<String> {
    match &job["needs"] {
        Value::String(one) => BTreeSet::from([one.clone()]),
        Value::Sequence(many) => many.iter().map(|n| n.as_str().unwrap().into()).collect(),
        _ => BTreeSet::new(),
    }
}

/// The archives `knope.toml` tells knope to upload before it publishes.
fn declared_archives() -> BTreeSet<String> {
    let text = std::fs::read_to_string(root().join("knope.toml")).unwrap();
    text.lines()
        .filter_map(|l| l.strip_prefix("path = \"dist/")?.strip_suffix('"'))
        .map(str::to_string)
        .collect()
}

fn step_script<'a>(job: &'a Value, name: &str) -> &'a str {
    let steps = job["steps"].as_sequence().unwrap();
    let step = steps.iter().find(|s| s["name"] == name);
    step.unwrap_or_else(|| panic!("no step '{name}'"))["run"]
        .as_str()
        .unwrap()
}

#[test]
fn the_only_job_that_can_publish_runs_after_every_build() {
    let workflow = workflow();
    let jobs = workflow["jobs"].as_mapping().unwrap();
    let writers: Vec<&str> = jobs
        .iter()
        .filter(|(_, job)| job["permissions"]["contents"] == "write")
        .map(|(name, _)| name.as_str().unwrap())
        .collect();
    assert_eq!(writers, ["release"]);
    assert_eq!(
        needs(&workflow["jobs"]["release"]),
        BTreeSet::from(["build".to_string()])
    );
    assert_eq!(
        needs(&workflow["jobs"]["build"]),
        BTreeSet::from(["verify".to_string()])
    );
}

#[test]
fn knope_uploads_one_archive_per_built_target_before_it_publishes() {
    let workflow = workflow();
    let targets = workflow["jobs"]["build"]["strategy"]["matrix"]["include"].as_sequence();
    let built: BTreeSet<String> = targets
        .unwrap()
        .iter()
        .map(|t| format!("urzua-{}.tar.gz", t["target"].as_str().unwrap()))
        .collect();
    assert!(!built.is_empty());
    assert_eq!(declared_archives(), built);
}

fn run_in(dir: &Path, script: &str, path: &str) -> Output {
    Command::new("bash")
        .args(["-c", script])
        .env("PATH", path)
        .env("REPO", "o/r")
        .current_dir(dir)
        .output()
        .unwrap()
}

#[test]
fn a_missing_or_empty_archive_stops_the_release_before_knope_runs() {
    let workflow = workflow();
    let script = step_script(
        &workflow["jobs"]["release"],
        "every archive knope.toml names is here",
    );
    let dir = common::TempDir::new("urzua-release-archives");
    std::fs::copy(root().join("knope.toml"), dir.join("knope.toml")).unwrap();
    std::fs::create_dir(dir.join("dist")).unwrap();
    let path = std::env::var("PATH").unwrap();
    let archives: Vec<String> = declared_archives().into_iter().collect();
    for name in &archives {
        assert!(!run_in(&dir, script, &path).status.success(), "{name}");
        std::fs::write(dir.join("dist").join(name), "x").unwrap();
    }
    assert!(run_in(&dir, script, &path).status.success());
    std::fs::write(dir.join("dist").join(&archives[0]), "").unwrap();
    assert!(!run_in(&dir, script, &path).status.success());
}

#[test]
fn a_release_that_is_not_public_or_lacks_an_archive_fails_the_run() {
    let workflow = workflow();
    let script = step_script(
        &workflow["jobs"]["release"],
        "verify the public release carries its archives",
    );
    let dir = common::TempDir::new("urzua-release-verify");
    std::fs::copy(root().join("knope.toml"), dir.join("knope.toml")).unwrap();
    std::fs::create_dir(dir.join("rust")).unwrap();
    std::fs::write(dir.join("rust/Cargo.toml"), "version = \"1.2.3\"\n").unwrap();
    let archives: Vec<String> = declared_archives().into_iter().collect();
    let gh = |printed: &str| {
        let path = dir.join("gh");
        std::fs::write(&path, format!("#!/bin/sh\nprintf '%s' '{printed}'\n")).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let path = format!("{}:{}", dir.display(), std::env::var("PATH").unwrap());
        run_in(&dir, script, &path).status.success()
    };
    assert!(gh(&(archives.join("\n") + "\n")));
    assert!(!gh(""), "a draft, or a release with no archive");
    assert!(!gh(&archives[0]), "one archive of two");
}
