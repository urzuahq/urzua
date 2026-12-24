//! A push and a review each start the `decider gate` check on one commit, and
//! GitHub counts a cancelled required check as failed beside a later success.
//! So no run of it may cancel another, running or waiting.
//!
//! Verifies: BUG-305

use std::path::Path;

use yaml_serde::Value;

#[test]
fn no_run_of_the_decider_gate_cancels_another() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.github/workflows/decider.yml");
    let workflow: Value = yaml_serde::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(workflow.get("concurrency").is_none(), "{workflow:?}");
    let job = &workflow["jobs"]["decider"];
    assert_eq!(job["name"], "decider gate");
    let concurrency = &job["concurrency"];
    let group = concurrency["group"].as_str().unwrap();
    assert!(
        group.contains("${{ github.run_id }}"),
        "a group two runs share also cancels the one that waits: {group}"
    );
    assert_eq!(concurrency["cancel-in-progress"], false);
}
