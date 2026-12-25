//! `rerun-no-runner.yml` names the workflows it recovers. A renamed workflow
//! would leave it waiting for runs that never come, with nothing red to say so.

use std::collections::BTreeSet;
use std::path::PathBuf;

use yaml_serde::Value;

fn workflows() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../.github/workflows")
}

fn read(path: PathBuf) -> Value {
    yaml_serde::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn every_workflow_the_rerun_waits_for_exists_by_that_name() {
    let rerun = read(workflows().join("rerun-no-runner.yml"));
    let waited = rerun["on"]["workflow_run"]["workflows"].as_sequence();
    let waited: BTreeSet<&str> = waited.unwrap().iter().filter_map(Value::as_str).collect();
    assert!(!waited.is_empty());
    let named: Vec<Value> = std::fs::read_dir(workflows())
        .unwrap()
        .map(|f| read(f.unwrap().path())["name"].clone())
        .collect();
    let condition = rerun["jobs"]["rerun"]["if"].as_str().unwrap();
    for name in waited {
        assert!(named.iter().any(|n| n == name), "no workflow named {name}");
        assert!(
            condition.contains(&format!("workflow_run.name == '{name}'")),
            "{name} is waited for and never re-run"
        );
    }
}
