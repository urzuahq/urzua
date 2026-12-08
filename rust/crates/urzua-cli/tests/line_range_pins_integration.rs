//! MILE-352: no record pins a line range for want of a symbol that names the
//! span. Every live `#Lx-Ly` locator in a record (a `Realized-by` value or a
//! Done means item's evidence clause, not a revision-log row) is resolved
//! against the declared `locator_resolvers`, trying each name in the range as a
//! plain symbol and as a member of each container the file declares, with and
//! without each member kind. A symbol whose span is exactly the range is a
//! finding: the record should pin the symbol.
//!
//! Verifies: MILE-352

mod common;

use std::path::{Path, PathBuf};

use urzua_core::locator::{
    realized_by_locators, resolve_scope, select_resolver, LocatorResolver, Scope, Segment, Span,
};

const NAME: &str = "([A-Za-z_][A-Za-z0-9_]*)";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// The locator text of every live pin in a record: a `Realized-by:` header
/// value and each Done means item's evidence clause. Revision-log rows (`>`)
/// are history, not pins.
fn live_locator_values(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('>'))
        .filter_map(|l| {
            l.strip_prefix("Realized-by:")
                .or_else(|| l.split_once(" — evidence: ").map(|(_, e)| e))
        })
        .collect()
}

fn records(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            records(&path, out);
        } else if path.extension().is_some_and(|e| e == "md") {
            out.push(path);
        }
    }
}

fn names_matching(template: &str, text: &str) -> Vec<String> {
    let pattern = template.replacen("{symbol}", "(?P<urzua_name>[A-Za-z_][A-Za-z0-9_]*)", 1);
    let Ok(re) = regex::Regex::new(&pattern) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|l| re.captures(l)?.name("urzua_name"))
        .map(|m| m.as_str().to_string())
        .collect()
}

/// Every symbol scope that could name a span of `range_text` in `text`.
fn candidate_scopes(resolver: &LocatorResolver, text: &str, range_text: &str) -> Vec<Scope> {
    let word = regex::Regex::new(NAME).unwrap();
    let mut names: Vec<String> = word
        .find_iter(range_text)
        .map(|m| m.as_str().to_string())
        .collect();
    names.sort();
    names.dedup();
    let mut containers = resolver
        .container
        .as_ref()
        .map(|c| names_matching(&c.start, text))
        .unwrap_or_default();
    containers.sort();
    containers.dedup();
    let kinds: Vec<Option<String>> = std::iter::once(None)
        .chain(
            resolver
                .members
                .iter()
                .filter_map(|m| m.kind.clone())
                .map(Some),
        )
        .collect();
    let mut scopes = Vec::new();
    for name in &names {
        scopes.push(Scope::Symbol {
            segments: vec![Segment::Name(name.clone())],
            kind: None,
        });
        for container in &containers {
            for kind in &kinds {
                scopes.push(Scope::Symbol {
                    segments: vec![
                        Segment::Name(container.clone()),
                        Segment::Name(name.clone()),
                    ],
                    kind: kind.clone(),
                });
            }
        }
    }
    scopes
}

/// What a corpus pass examined, and each range a symbol names exactly.
struct Pass {
    ranges: usize,
    resolvable: usize,
    named: Vec<String>,
}

fn range_pins_a_symbol_names(repo: &Path) -> Pass {
    let config = std::fs::read_to_string(repo.join(".urzua/config.yaml")).unwrap();
    let resolvers = urzua_core::config::parse(&config)
        .unwrap()
        .locator_resolvers;
    let mut files = Vec::new();
    records(&repo.join("docs"), &mut files);
    files.sort();
    let mut pass = Pass {
        ranges: 0,
        resolvable: 0,
        named: Vec::new(),
    };
    for record in files {
        let text = std::fs::read_to_string(&record).unwrap();
        for value in live_locator_values(&text) {
            for entry in realized_by_locators(value) {
                let Ok(locator) = entry.parsed else { continue };
                let Some(Scope::Range { start, end }) = locator.scope else {
                    continue;
                };
                pass.ranges += 1;
                let Ok(Some(resolver)) = select_resolver(&resolvers, &locator.path) else {
                    continue;
                };
                let Ok(source) = std::fs::read_to_string(repo.join(&locator.path)) else {
                    continue;
                };
                pass.resolvable += 1;
                let range = Span { start, end };
                let range_text = urzua_core::locator::span_text(&source, range);
                for scope in candidate_scopes(resolver, &source, &range_text) {
                    if resolve_scope(&source, Some(resolver), &scope) == Ok(range) {
                        pass.named.push(format!(
                            "{}: {}#{} is {}#{scope}",
                            record.strip_prefix(repo).unwrap_or(&record).display(),
                            locator.path,
                            Scope::Range { start, end },
                            locator.path,
                        ));
                    }
                }
            }
        }
    }
    pass
}

#[test]
fn no_own_record_pins_a_line_range_a_symbol_names() {
    let pass = range_pins_a_symbol_names(&root());
    assert!(
        pass.resolvable > 0,
        "no live range pin in a file a resolver covers was examined ({} ranges in all)",
        pass.ranges
    );
    assert!(
        pass.named.is_empty(),
        "pin the symbol instead: {:#?}",
        pass.named
    );
}

const PLANTED_CONFIG: &str = "schema_version: 2
locator_resolvers:
  - name: rust
    glob: \"**/*.rs\"
    start: '^\\s*(pub\\s+)?(fn|struct)\\s+{symbol}\\b'
    end: brace_balanced
    leading: '^\\s*(#\\[|///)'
    container:
      start: '^\\s*(impl\\s+|(pub\\s+)?struct\\s+){symbol}\\s*\\{'
      end: brace_balanced
      spans: all
    member:
      - {start: '^\\s*(pub\\s+)?fn\\s+{symbol}\\b', end: brace_balanced, kind: fn}
      - {start: '^\\s*(pub\\s+)?{symbol}\\s*:', end: indent, kind: field}
record_types:
  milestone:
    dir: docs/milestones
";

const PLANTED_SOURCE: &str = "pub struct Population {
    unreadable: usize,
}

impl Population {
    /// How many were unreadable.
    pub fn unreadable(&self) -> usize {
        self.unreadable
    }
}
";

#[test]
fn a_range_over_a_method_that_shares_a_field_name_is_reported_as_the_kinded_symbol() {
    let repo = common::TempDir::new("urzua-range-pins");
    for (path, body) in [
        (".urzua/config.yaml", PLANTED_CONFIG.to_string()),
        ("src/report.rs", PLANTED_SOURCE.to_string()),
        (
            "docs/milestones/MILE-1-m.md",
            "---\nStatus: Done\nRealized-by: code:src/report.rs#L6-L9\n---\n# 1 — m\n\n> | 2026-01-01 | moved from `code:src/report.rs#L1-L3` | **evidence** |\n"
                .to_string(),
        ),
    ] {
        std::fs::create_dir_all(repo.join(path).parent().unwrap()).unwrap();
        std::fs::write(repo.join(path), body).unwrap();
    }
    let pass = range_pins_a_symbol_names(&repo);
    assert_eq!((pass.ranges, pass.resolvable), (1, 1));
    // The method is the file's only top-level-pattern `fn unreadable`, so the
    // plain name names it too; the member needs its kind against the field.
    assert_eq!(
        pass.named,
        [
            "docs/milestones/MILE-1-m.md: src/report.rs#L6-L9 is src/report.rs#unreadable",
            "docs/milestones/MILE-1-m.md: src/report.rs#L6-L9 is src/report.rs#Population::unreadable[fn]",
        ]
    );
}
