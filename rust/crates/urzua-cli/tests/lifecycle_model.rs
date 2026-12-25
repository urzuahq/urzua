//! MILE-382: the record lifecycle as a TLA+ spec (`tests/lifecycle/Lifecycle.tla`),
//! checked exhaustively at the bounds each `tests/lifecycle/*.cfg` states, with
//! everystate pinned at 0.4.5. A pass covers only the spec at those bounds.
//!
//! The agreement test needs no everystate and always runs. Every other test fails
//! when everystate 0.4.5 is not on `PATH`, unless `URZUA_LIFECYCLE_EVERYSTATE=skip`
//! is set, in which case it prints `NOT RUN` and returns.

#[path = "lifecycle/support.rs"]
mod support;

mod common;

use std::collections::BTreeMap;
use support::*;

fn repo_config() -> urzua_core::config::Config {
    let text = read(&repo_root().join(".urzua/config.yaml"));
    urzua_core::config::parse(&text).expect("the repository's config loads")
}

#[test]
fn lifecycle_spec_agrees_with_config() {
    let tla = read(&spec_path());
    let problems = disagreements(&tla, &repo_config());
    assert!(
        problems.is_empty(),
        "Lifecycle.tla and .urzua/config.yaml disagree:\n{}",
        problems.join("\n")
    );
    let gated = urzua_core::config::parse(&with_fixture_gates(&read(
        &repo_root().join(".urzua/config.yaml"),
    )))
    .expect("the gated fixture config loads");
    let problems = fixture_gate_disagreements(&tla, &gated);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    let problems = gate_names_disagreements(&tla);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    let tables = config_tables(&repo_config());
    let types = &tables["Values"];
    assert_eq!(types.len(), 6, "types compared: {:?}", types.keys());
    for ty in types.keys() {
        let cfg = read(&spec_dir().join(format!("{ty}.cfg")));
        let set = match ty.as_str() {
            "adr" => "AdrRecs",
            "rfc" => "RfcRecs",
            "spec" => "SpecRecs",
            "milestone" => "MileRecs",
            "bug" => "BugRecs",
            "condition" => "CondRecs",
            other => panic!("no record set for type {other}"),
        };
        assert!(
            cfg_set(&cfg, set).len() >= 2,
            "{ty}.cfg must model at least two {ty} records"
        );
    }
    println!(
        "compared Values, Initial, Success, Failure, Transitions, SupersededStatus, Gated, FixtureGated and NarrativeTypes for {} types: {:?}",
        types.len(),
        types.keys().collect::<Vec<_>>()
    );
}

/// The agreement test, observed failing: a config whose milestone may no longer
/// be reopened, and a spec that forgets a bug status, are both reported.
#[test]
fn lifecycle_agreement_reports_a_planted_disagreement() {
    let text = read(&repo_root().join(".urzua/config.yaml"));
    let reopen = "        Done: [\"Planned\", \"InProgress\", \"Superseded\"]\n";
    assert!(text.contains(reopen), "the milestone reopen line moved");
    let mutated = urzua_core::config::parse(
        &text.replace(reopen, "        Done: [\"Planned\", \"Superseded\"]\n"),
    )
    .expect("the mutated config loads");
    let tla = read(&spec_path());
    let found = disagreements(&tla, &mutated);
    assert!(
        found
            .iter()
            .any(|p| p.starts_with("Transitions[milestone]")),
        "{found:?}"
    );

    let line = "    milestone |-> {\"Superseded\"},\n";
    assert!(
        tla.contains(line),
        "the SupersededStatus milestone line moved"
    );
    let forgotten = tla.replace(line, "    milestone |-> {},\n");
    let found = disagreements(&forgotten, &repo_config());
    assert!(
        found
            .iter()
            .any(|p| p.starts_with("SupersededStatus[milestone]")),
        "{found:?}"
    );

    let gated = urzua_core::config::parse(&with_fixture_gates(&text)).unwrap();
    let line = "FixtureGated == [\n    adr       |-> {\"Accepted\", \"Rejected\", \"Superseded\", \"Retired\"},";
    assert!(tla.contains(line), "the FixtureGated adr line moved");
    let ungated = tla.replace(line, &line.replace(", \"Retired\"", ""));
    let found = fixture_gate_disagreements(&ungated, &gated);
    assert!(
        found.iter().any(|p| p.starts_with("FixtureGated[adr]")),
        "{found:?}"
    );
    assert!(!fixture_gate_disagreements(&tla, &repo_config()).is_empty());

    let names = "t = \"adr\" /\\ s \\in {\"Accepted\", \"Rejected\", \"Superseded\", \"Retired\"}";
    assert!(tla.contains(names), "the GateNames adr line moved");
    let found = gate_names_disagreements(&tla.replace(names, &names.replace(", \"Retired\"", "")));
    assert!(
        found.iter().any(|p| p.starts_with("GateNames[adr]")),
        "{found:?}"
    );

    let forgotten = tla.replacen(", \"Not a bug\", \"Rejected\"},", ", \"Rejected\"},", 1);
    assert_ne!(forgotten, tla);
    let found = disagreements(&forgotten, &repo_config());
    assert!(
        found.iter().any(|p| p.starts_with("Values[bug]")),
        "{found:?}"
    );
}

#[test]
fn lifecycle_every_scope_passes_every_invariant() {
    let Some(es) = everystate() else { return };
    let mut report = Vec::new();
    for scope in SCOPES {
        let cfg = spec_dir().join(format!("{scope}.cfg"));
        let run = es.check(&cfg);
        let json = run.json();
        assert_eq!(
            run.code, 0,
            "scope {scope}: everystate exit {}:\n{}",
            run.code, run.stdout
        );
        let distinct = json["distinct"].as_u64().unwrap_or(0);
        assert!(
            distinct > 10,
            "scope {scope} explored only {distinct} states"
        );
        let text = read(&cfg);
        let bounds: Vec<String> = [
            "AdrRecs",
            "RfcRecs",
            "SpecRecs",
            "MileRecs",
            "BugRecs",
            "CondRecs",
            "Items",
            "BlockHolders",
        ]
        .iter()
        .map(|c| format!("{c}={}", cfg_constant(&text, c).unwrap_or_default()))
        .collect();
        report.push(format!(
            "{scope}: {distinct} distinct states, depth {}, bounds {}",
            json["depth"],
            bounds.join(" ")
        ));
    }
    println!(
        "everystate {EVERYSTATE_VERSION}; a pass covers only the spec at these bounds\n{}",
        report.join("\n")
    );
}

/// Runs one reachability witness: exit 12 means the status was reached.
fn witness(es: &Everystate, scope: &str, ty: &str, status: &str, invariant: &str) -> i32 {
    let base = read(&spec_dir().join(format!("{scope}.cfg")));
    let cfg = cfg_with(
        &base,
        &[
            ("WitnessType", &format!("\"{ty}\"")),
            ("WitnessStatus", &format!("\"{status}\"")),
        ],
        &[invariant],
    );
    let dir = common::TempDir::new("urzua-lifecycle-witness");
    let path = dir.join("witness.cfg");
    std::fs::write(&path, cfg).unwrap();
    let run = es.check(&path);
    assert!(
        run.code == 0 || run.code == 12,
        "{ty}/{status}: everystate exit {}:\n{}\n{}",
        run.code,
        run.stdout,
        run.stderr
    );
    run.code
}

/// (b) Every declared status is reachable from an initial one, through the
/// modelled checks (invariant negation: `NotReached` must be violated).
#[test]
fn lifecycle_every_declared_status_is_reached() {
    let Some(es) = everystate() else { return };
    let tables = config_tables(&repo_config());
    let mut unreached = Vec::new();
    let mut count = 0;
    for (ty, values) in &tables["Values"] {
        for status in values {
            count += 1;
            if witness(&es, ty, ty, status, "NotReached") != 12 {
                unreached.push(format!("{ty}/{status}"));
            }
        }
    }
    assert!(unreached.is_empty(), "never reached: {unreached:?}");
    assert!(count >= 20, "only {count} statuses examined");
    println!("{count} declared statuses, each reached");
}

/// (f) Every success status is reached with no status.delivery-agreement
/// finding on the record, so a spec that reaches nothing cannot pass.
#[test]
fn lifecycle_every_success_status_is_reached_without_a_finding() {
    let Some(es) = everystate() else { return };
    let tables = config_tables(&repo_config());
    let mut unreached = Vec::new();
    let mut count = 0;
    for (ty, values) in &tables["Success"] {
        for status in values {
            count += 1;
            if witness(&es, ty, ty, status, "NoCleanSuccess") != 12 {
                unreached.push(format!("{ty}/{status}"));
            }
        }
    }
    assert!(unreached.is_empty(), "no clean success: {unreached:?}");
    assert_eq!(count, 8, "success statuses examined");
    println!("{count} success statuses, each reached with no delivery finding");
}

struct Expectation {
    code: i32,
    invariant: String,
}

fn expectation(cfg: &str) -> Expectation {
    let line = cfg
        .lines()
        .find_map(|l| l.strip_prefix("\\* expect: "))
        .expect("a broken variant states `\\* expect: <exit> <invariant>`");
    let (code, invariant) = line.split_once(' ').expect("exit and invariant");
    Expectation {
        code: code.parse().expect("exit code"),
        invariant: invariant.trim().to_string(),
    }
}

/// The part of everystate's result a kept counterexample is compared on.
fn verdict_of(json: &serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "status": json["status"],
        "name": json["name"],
        "trace": json["trace"],
    })
}

/// Each invariant observed failing on a variant that breaks one modelled check
/// (`tests/lifecycle/broken/*.cfg`), with everystate's counterexample kept beside
/// it. For the reachability witnesses (b) and (f) the failure is the absence of
/// a counterexample: exit 0, the status never reached.
#[test]
fn lifecycle_broken_variants_are_caught() {
    let Some(es) = everystate() else { return };
    let dir = spec_dir().join("broken");
    let bless = std::env::var("URZUA_LIFECYCLE_BLESS").is_ok();
    let mut caught: BTreeMap<String, String> = BTreeMap::new();
    let mut cfgs: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "cfg"))
        .collect();
    cfgs.sort();
    for cfg in &cfgs {
        let name = cfg.file_stem().unwrap().to_string_lossy().to_string();
        let want = expectation(&read(cfg));
        let run = es.check(cfg);
        let json = run.json();
        assert_eq!(
            run.code, want.code,
            "variant {name}: everystate exit {}, expected {}:\n{}",
            run.code, want.code, run.stdout
        );
        if want.code == 12 {
            assert_eq!(json["name"], want.invariant.as_str(), "variant {name}");
        }
        let kept = dir.join(format!("{name}.counterexample.json"));
        let got = verdict_of(&json);
        if bless {
            std::fs::write(&kept, serde_json::to_string_pretty(&got).unwrap() + "\n").unwrap();
        }
        let expected: serde_json::Value = serde_json::from_str(&read(&kept)).unwrap();
        assert_eq!(got, expected, "variant {name}: counterexample changed");
        caught.insert(name, format!("exit {} {}", run.code, want.invariant));
    }
    let invariants: std::collections::BTreeSet<&str> = caught
        .values()
        .map(|v| v.rsplit(' ').next().unwrap())
        .collect();
    for inv in [
        "AppliedMovesDeclared",
        "NotReached",
        "AgentNeverGated",
        "AgentNeverLeavesGate",
        "FixWritesDeclaredMoves",
        "FixNeverDowngrades",
        "FixIdempotent",
        "StaleIsReported",
        "SupersessionIsReported",
        "FixMovesToSuperseded",
        "NoCleanSuccess",
    ] {
        assert!(
            invariants.contains(inv),
            "no broken variant shows {inv} failing"
        );
    }
    println!("{caught:#?}");
}
