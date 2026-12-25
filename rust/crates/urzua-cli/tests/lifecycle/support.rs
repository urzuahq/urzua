//! Shared by `lifecycle_model.rs` and `lifecycle_conform.rs` (MILE-382): where
//! the spec lives, how everystate is found and run, and how the spec's declared
//! tables are read back for the agreement test.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const EVERYSTATE_VERSION: &str = "0.4.5";
/// Set to `skip` to let an everystate test return without everystate. Without it a
/// missing or different everystate fails the test, so a pass always means it ran.
pub const OPT_OUT: &str = "URZUA_LIFECYCLE_EVERYSTATE";

pub fn spec_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lifecycle")
}

pub fn spec_path() -> PathBuf {
    spec_dir().join("Lifecycle.tla")
}

pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .expect("repository root")
}

/// The scopes the spec is checked at: one `.cfg` each, beside the spec.
pub const SCOPES: &[&str] = &[
    "adr",
    "rfc",
    "spec",
    "milestone",
    "bug",
    "condition",
    "blocked-decisions",
    "blocked-work",
    "adr-gated",
    "rfc-gated",
    "blocked-decisions-gated",
];

/// The type gates the fixture declares (`FixtureGated` in the spec). This
/// repository declares none (ADR-89, amendment of 2026-12-11), so the agent gate
/// is exercised against these instead.
const FIXTURE_GATES: &[(&str, &[&str])] = &[
    ("adr", &["Accepted", "Rejected", "Superseded", "Retired"]),
    ("rfc", &["Accepted", "Rejected", "Superseded"]),
];

/// `real` with the fixture's type gates added to its `authority` and the
/// `acceptance` guardrail on, as this repository had them before 2026-12-11.
pub fn with_fixture_gates(real: &str) -> String {
    use yaml_serde::{Mapping, Value as Y};
    let k = |s: &str| Y::String(s.to_string());
    let mut v: Y = yaml_serde::from_str(real).expect("config parses as YAML");
    let root = v.as_mapping_mut().expect("config is a mapping");
    let authority = root
        .get_mut("authority")
        .and_then(Y::as_mapping_mut)
        .expect("the config declares authority");
    let gates = authority
        .get_mut("gates")
        .and_then(Y::as_sequence_mut)
        .expect("authority declares gates");
    for (ty, to) in FIXTURE_GATES {
        let mut gate = Mapping::new();
        gate.insert(k("type"), k(ty));
        gate.insert(k("to"), Y::Sequence(to.iter().map(|s| k(s)).collect()));
        gate.insert(k("by"), k("maintainers"));
        gates.push(Y::Mapping(gate));
    }
    let guardrails = root
        .get_mut("harness")
        .and_then(|h| h.get_mut("guardrails"))
        .and_then(Y::as_mapping_mut)
        .expect("harness declares guardrails");
    let mut acceptance = Mapping::new();
    acceptance.insert(k("enabled"), Y::Bool(true));
    acceptance.insert(k("in_session"), k("ask"));
    guardrails.insert(k("acceptance"), Y::Mapping(acceptance));
    yaml_serde::to_string(&v).expect("serialise the gated config")
}

/// Every disagreement between the spec's `FixtureGated` and the gates `config`
/// declares; a fixture that gates no status is one too.
pub fn fixture_gate_disagreements(tla: &str, config: &urzua_core::config::Config) -> Vec<String> {
    let spec = declared_table(tla, "FixtureGated");
    let declared = &config_tables(config)["Gated"];
    let mut problems = Vec::new();
    if declared.values().all(Vec::is_empty) {
        problems.push("the fixture config gates no status".to_string());
    }
    for (ty, entries) in declared {
        let modelled: BTreeSet<&String> = spec.get(ty).into_iter().flatten().collect();
        if entries.iter().collect::<BTreeSet<_>>() != modelled {
            problems.push(format!(
                "FixtureGated[{ty}]: the fixture declares {entries:?}, the spec {modelled:?}"
            ));
        }
    }
    problems
}

/// Every disagreement between the literals `GateNames` spells out and the
/// spec's own `FixtureGated`, which the agreement test ties to the fixture.
pub fn gate_names_disagreements(tla: &str) -> Vec<String> {
    let mut named = Table::new();
    for line in tla
        .lines()
        .skip_while(|l| !l.starts_with("GateNames(t, s) =="))
        .skip(1)
        .take_while(|l| !l.trim().is_empty())
        .filter(|l| l.contains("t = \""))
    {
        let mut literals = string_literals(line);
        let ty = literals.remove(0);
        named.insert(ty, literals);
    }
    let mut fixture = declared_table(tla, "FixtureGated");
    fixture.retain(|_, statuses| !statuses.is_empty());
    let mut problems = Vec::new();
    if named.is_empty() {
        problems.push("GateNames names no type".to_string());
    }
    for ty in named.keys().chain(fixture.keys()).collect::<BTreeSet<_>>() {
        let a: BTreeSet<&String> = named.get(ty).into_iter().flatten().collect();
        let b: BTreeSet<&String> = fixture.get(ty).into_iter().flatten().collect();
        if a != b {
            problems.push(format!("GateNames[{ty}] names {a:?}, FixtureGated {b:?}"));
        }
    }
    problems
}

pub struct Everystate {
    program: PathBuf,
}

/// The pinned everystate, or `None` when it is absent and the opt-out is set.
/// Absent without the opt-out is a failure, never a silent pass.
pub fn everystate() -> Option<Everystate> {
    let program = PathBuf::from("everystate");
    let found = Command::new(&program)
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    let wanted = format!("everystate {EVERYSTATE_VERSION}");
    if found.as_deref() == Some(wanted.as_str()) {
        return Some(Everystate { program });
    }
    let line = match &found {
        None => format!("NOT RUN: everystate {EVERYSTATE_VERSION} not on PATH"),
        Some(other) => {
            format!("NOT RUN: everystate {EVERYSTATE_VERSION} not on PATH (found `{other}`)")
        }
    };
    if std::env::var(OPT_OUT).as_deref() == Ok("skip") {
        eprintln!("{line} ({OPT_OUT}=skip)");
        println!("{line} ({OPT_OUT}=skip)");
        return None;
    }
    panic!(
        "{line}. Install it with `cargo install everystate --version {EVERYSTATE_VERSION} --locked`, or set {OPT_OUT}=skip to opt out."
    );
}

pub struct Run {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Run {
    /// The last line of stdout parsed as JSON (everystate's `-json` result).
    pub fn json(&self) -> serde_json::Value {
        let last = self
            .stdout
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('{'));
        serde_json::from_str(last.unwrap_or("null")).unwrap_or_else(|e| {
            panic!(
                "everystate printed no JSON ({e}):\n{}\n{}",
                self.stdout, self.stderr
            )
        })
    }
}

impl Everystate {
    pub fn run(&self, args: &[&str]) -> Run {
        let out = Command::new(&self.program)
            .args(args)
            .current_dir(spec_dir())
            .output()
            .expect("run everystate");
        Run {
            code: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).to_string(),
            stderr: String::from_utf8_lossy(&out.stderr).to_string(),
        }
    }

    /// A model check of `Lifecycle.tla` under the configuration at `cfg`.
    pub fn check(&self, cfg: &Path) -> Run {
        let cfg = cfg.to_string_lossy().to_string();
        let spec = spec_path().to_string_lossy().to_string();
        self.run(&["-json", "-workers", "auto", "-config", &cfg, &spec])
    }

    /// `everystate conform` of the trace at `trace` under `cfg`.
    pub fn conform(&self, cfg: &Path, trace: &Path, extra: &[&str]) -> Run {
        let cfg = cfg.to_string_lossy().to_string();
        let trace = trace.to_string_lossy().to_string();
        let spec = spec_path().to_string_lossy().to_string();
        let mut args = vec!["conform", "-json", "-trace", &trace, "-config", &cfg];
        args.extend_from_slice(extra);
        args.push(&spec);
        self.run(&args)
    }
}

pub fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// A scope's `.cfg` with constants replaced and its invariants set to `invariants`.
pub fn cfg_with(base: &str, constants: &[(&str, &str)], invariants: &[&str]) -> String {
    let mut out = String::new();
    let mut in_invariants = false;
    for line in base.lines() {
        if line.starts_with("INVARIANTS") {
            in_invariants = true;
            out.push_str("INVARIANTS\n");
            for inv in invariants {
                out.push_str(&format!("  {inv}\n"));
            }
            continue;
        }
        if in_invariants {
            if line.starts_with("  ") {
                continue;
            }
            in_invariants = false;
        }
        let replaced = constants.iter().find_map(|(name, value)| {
            let key = format!("  {name} =");
            line.starts_with(&key)
                .then(|| format!("  {name} = {value}"))
        });
        out.push_str(&replaced.unwrap_or_else(|| line.to_string()));
        out.push('\n');
    }
    out
}

/// One constant of a `.cfg`, as written.
pub fn cfg_constant(cfg: &str, name: &str) -> Option<String> {
    let key = format!("  {name} = ");
    cfg.lines()
        .find_map(|l| l.strip_prefix(&key))
        .map(|v| v.trim().to_string())
}

/// The model values a set constant names: `{a1, a2}` is `[a1, a2]`.
pub fn cfg_set(cfg: &str, name: &str) -> Vec<String> {
    let value = cfg_constant(cfg, name).unwrap_or_else(|| panic!("constant {name} missing"));
    value
        .trim_matches(|c| c == '{' || c == '}')
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// A declared table of the spec: type -> its string entries, in order. A
/// transitions table yields `from`, `to`, `from`, `to`, ...
pub type Table = BTreeMap<String, Vec<String>>;

/// Reads `Name == [ type |-> ..., ... ]` blocks of `Lifecycle.tla`, one type per line.
pub fn declared_table(tla: &str, name: &str) -> Table {
    let header = format!("{name} == [");
    let mut lines = tla.lines().skip_while(|l| l.trim_end() != header);
    assert!(
        lines.next().is_some(),
        "Lifecycle.tla declares no table `{name}`"
    );
    let mut table = Table::new();
    for line in lines {
        let line = line.trim();
        if line.starts_with(']') {
            return table;
        }
        let (key, value) = line
            .split_once("|->")
            .unwrap_or_else(|| panic!("`{name}`: unreadable line `{line}`"));
        table.insert(key.trim().to_string(), string_literals(value));
    }
    panic!("`{name}` is not closed with `]`")
}

pub fn string_literals(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

pub fn pairs(entries: &[String]) -> BTreeSet<(String, String)> {
    entries
        .chunks(2)
        .map(|c| (c[0].clone(), c[1].clone()))
        .collect()
}

/// The tables `.urzua/config.yaml` declares, in the spec's shape, for the
/// types that declare `statuses.values`.
pub fn config_tables(config: &urzua_core::config::Config) -> BTreeMap<&'static str, Table> {
    let mut out: BTreeMap<&'static str, Table> = BTreeMap::new();
    for (name, rt) in &config.record_types {
        let Some(decl) = rt.status_decl().filter(|d| !d.values.is_empty()) else {
            continue;
        };
        let mut transitions = Vec::new();
        for (from, tos) in &decl.transitions {
            for to in tos {
                transitions.extend([from.clone(), to.clone()]);
            }
        }
        let gated: Vec<String> = config
            .authority
            .as_ref()
            .map(|a| {
                a.gates
                    .iter()
                    .filter(|g| g.record_type.as_deref() == Some(name.as_str()))
                    .flat_map(|g| g.to.clone())
                    .collect()
            })
            .unwrap_or_default();
        let superseded: Vec<String> = decl
            .delivery
            .iter()
            .filter_map(|d| d.items.as_ref()?.superseded.as_ref())
            .map(|s| s.status.clone())
            .collect();
        let narrative = rt.narrative_fields.clone().unwrap_or_default();
        for (table, entries) in [
            ("Values", decl.values.clone()),
            ("Initial", decl.initial.clone()),
            ("Success", decl.success.clone()),
            ("Failure", decl.failure.clone()),
            ("Transitions", transitions),
            ("SupersededStatus", superseded),
            ("Gated", gated),
            ("NarrativeTypes", narrative),
        ] {
            out.entry(table).or_default().insert(name.clone(), entries);
        }
    }
    out
}

/// Every disagreement between the spec's declared tables and the config's.
pub fn disagreements(tla: &str, config: &urzua_core::config::Config) -> Vec<String> {
    let mut problems = Vec::new();
    for (table, declared) in config_tables(config) {
        let spec = declared_table(tla, table);
        let spec_types: BTreeSet<&String> = spec.keys().collect();
        let config_types: BTreeSet<&String> = declared.keys().collect();
        if spec_types != config_types {
            problems.push(format!(
                "{table}: the spec models types {spec_types:?}, the config declares statuses for {config_types:?}"
            ));
        }
        for (ty, entries) in &declared {
            let Some(modelled) = spec.get(ty) else {
                continue;
            };
            let same = if table == "Transitions" {
                pairs(entries) == pairs(modelled)
            } else {
                entries.iter().collect::<BTreeSet<_>>() == modelled.iter().collect::<BTreeSet<_>>()
            };
            if !same {
                problems.push(format!(
                    "{table}[{ty}]: the config declares {entries:?}, the spec {modelled:?}"
                ));
            }
        }
    }
    problems
}
