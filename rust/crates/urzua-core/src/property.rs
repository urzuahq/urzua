//! `SPEC-4`'s acceptance suite, first slice (`MILE-101`).
//!
//! One property, generated over a curated alphabet, run twice: against the
//! matcher the rules use and against a deliberately narrowed one that must
//! fail it. The mutation is a *parameter*, never an edit to shipping code, so
//! the suite proves it can fail without anyone having to remember to break the
//! engine by hand and put it back.
//!
//! This is a slice, not the milestone. `SPEC-4` also specifies fixture corpora
//! and a `manifest.yaml`; neither is here. What is here is the shape the rest
//! should follow: a stated property, an input space wide enough to contain the
//! cases a real corpus has, and a demonstration that a wrong implementation is
//! caught.
//!
//! The generator is hand-rolled rather than drawn from a property-testing
//! library. A dependency needs an ADR under the `ADR-17`/`ADR-21` precedent,
//! and a library's main value here would be shrinking, which a fixed alphabet
//! and short strings do not need. The trigger for revisiting that is the first
//! case whose counterexample is too large to read.

use std::collections::HashSet;

/// Characters chosen because each one has broken a case-insensitive comparison
/// somewhere: a Latin letter with an accent in both cases, the German sharp s
/// (whose uppercase is two characters), the Turkish dotted capital I (whose
/// lowercase is two code points), a CJK character with no case at all, a
/// combining mark that makes two visually identical strings differ, and an RTL
/// character that reorders display without changing bytes.
const ALPHABET: &[char] = &[
    'a', 'B', 'z', '-', '_', 'é', 'É', 'ß', 'İ', '漢', '\u{0301}', '\u{05D0}',
];

/// A deterministic, seeded generator. Reproducibility matters more than
/// statistical quality here: a failing case has to be re-runnable from its seed
/// alone, or the report is not evidence.
struct Gen(u64);

impl Gen {
    fn next(&mut self) -> u64 {
        // xorshift64*. Small, no dependency, and adequate for picking indices.
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn field_name(&mut self) -> String {
        let len = 1 + self.below(6);
        (0..len)
            .map(|_| ALPHABET[self.below(ALPHABET.len())])
            .collect()
    }

    /// A path segment drawn from the same alphabet, filtered to characters
    /// that survive as a filesystem component on every platform this project
    /// runs on (no `/`, which `ALPHABET` never contains anyway, but kept
    /// explicit as the property this generator exists to hold).
    fn path_segment(&mut self) -> String {
        let mut s = self.field_name();
        s.retain(|c| c != '/');
        if s.is_empty() {
            s.push('x');
        }
        s
    }

    /// A record's own file-name stem, excluding a leading `_` -- the
    /// generator's job is the ownership property, and `ALPHABET` includes
    /// `_`, which names a template and is excluded from candidacy before
    /// ownership is even asked (a different rule than the one under test).
    fn file_stem(&mut self) -> String {
        let s = self.path_segment();
        s.trim_start_matches('_').to_string()
    }
}

/// The property, stated once and checked against whatever matcher is passed in.
///
/// > A field name matches the declaration when it is the same name, and only
/// > then. A different spelling is a different field.
///
/// Comparing loosely would be the engine guessing which two spellings are
/// really one name, which `ADR-57` decided is not its call to make.
///
/// Returns the first counterexample rather than panicking, so the same function
/// serves the passing check and the mutation check.
fn first_counterexample(
    matcher: impl Fn(&str, &HashSet<String>) -> bool,
    cases: usize,
    seed: u64,
) -> Option<(String, String)> {
    let mut gen = Gen(seed);

    for _ in 0..cases {
        let declared = gen.field_name();
        let allowed: HashSet<String> = [declared.clone()].into_iter().collect();

        // Half the cases write the declared name back exactly and must match.
        // The other half change its case, which is a different name under exact
        // comparison and must not match: accepting it is how `Maße` and `Masse`
        // become one field.
        let same_case = gen.below(2) == 0;
        let written = if same_case {
            declared.clone()
        } else {
            declared.to_uppercase()
        };

        let matched = matcher(&written, &allowed);
        // An uppercase form that is byte-identical (no cased characters at all,
        // e.g. `漢-漢`) is the same name, not a counterexample.
        let expected = same_case || written == declared;
        if matched != expected {
            return Some((declared, written));
        }
    }
    None
}

/// The mutation the property must reject. A suite that cannot tell this from
/// exact comparison is not testing anything.
fn case_insensitive_matcher(key: &str, allowed: &HashSet<String>) -> bool {
    allowed
        .iter()
        .any(|d| d.to_lowercase() == key.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::field_is_declared;

    /// The mutation, run as a parameter rather than as an edit to `rules.rs`.
    /// If this ever passes, the property has stopped discriminating and every
    /// other assertion in this file is worthless.
    #[test]
    fn the_property_rejects_a_case_insensitive_matcher() {
        let found = first_counterexample(case_insensitive_matcher, 500, 0xC0FFEE);
        assert!(
            found.is_some(),
            "a case-insensitive matcher must fail the property -- it accepts a \
             spelling the adopter did not declare"
        );
    }

    /// The same property against the matcher the rules actually use.
    #[test]
    fn a_field_name_matches_its_declaration_exactly_and_only_exactly() {
        let matcher = |key: &str, allowed: &HashSet<String>| {
            let key = crate::values::FieldName::from(key);
            let allowed: std::collections::BTreeSet<crate::values::FieldName> = allowed
                .iter()
                .map(|s| crate::values::FieldName::from(s.as_str()))
                .collect();
            field_is_declared(&key, &allowed)
        };
        if let Some((declared, written)) = first_counterexample(matcher, 500, 0xC0FFEE) {
            panic!(
                "type declared {declared:?}, record wrote {written:?}, and the \
                 matcher disagreed with exact comparison"
            );
        }
    }

    /// The generator has to actually reach the characters the property exists
    /// for. A curated alphabet that never emits its interesting half would make
    /// every assertion above pass for the wrong reason.
    #[test]
    fn the_generator_reaches_its_non_ascii_alphabet() {
        let mut gen = Gen(0xC0FFEE);
        let produced: String = (0..500).map(|_| gen.field_name()).collect();
        for ch in ['é', 'É', 'ß', 'İ', '漢', '\u{0301}', '\u{05D0}'] {
            assert!(
                produced.contains(ch),
                "the generator never produced {ch:?} in 500 names"
            );
        }
    }

    /// The plan for this slice stated the property as *"any generated field
    /// name is accepted as declared or reported as undeclared; never neither"*.
    /// At the matcher level that is vacuous -- a `bool` is one or the other by
    /// construction -- so it only has content against the rule, where "neither"
    /// means the field was silently dropped from the report.
    ///
    /// Kept alongside the exact-match property rather than instead of it: this one
    /// catches a field going missing, the other catches it being misjudged, and
    /// neither implies the other.
    ///
    /// The first version of this asserted `accepted || reported`, which are
    /// exact complements -- a tautology that could not fail, inside the suite
    /// built to catch exactly that. It predicts the finding count from the declared
    /// name and holds the parser to recovering the key.
    #[test]
    fn every_field_a_record_carries_is_either_accepted_or_reported() {
        use crate::config::{Config, RecordTypeConfig};
        use crate::rules::header_field_set_consistency;

        let mut gen = Gen(0xA11CE);
        for _ in 0..200 {
            let declared = gen.field_name();
            let written = gen.field_name();

            let config = Config {
                schema_version: 2,
                roadmap: Default::default(),
                relation_pairs: Vec::new(),
                fail_on: Default::default(),
                check: Default::default(),
                embodiment: Default::default(),
                locator_resolvers: Default::default(),
                upgraded_from: None,
                pointer_targets: Default::default(),
                part_of: Default::default(),
                export: Default::default(),
                declared_status_entries: Default::default(),
                override_log: None,
                block_on: None,
                attestation: Default::default(),
                new: Default::default(),
                waive: Default::default(),
                migrate: Default::default(),
                discovery: Default::default(),
                harness: None,
                authority: None,
                hooks: Default::default(),
                rules: std::collections::BTreeMap::new(),
                record_types: [(
                    "note".to_string(),
                    RecordTypeConfig {
                        exclude_files: Vec::new(),
                        dir: "docs/notes".to_string(),
                        extra_dirs: Vec::new(),
                        recursive: false,
                        layout: Default::default(),
                        entry: None,
                        identity: None,
                        fields: None,
                        sections: None,
                        statuses: None,
                        required_fields: Vec::new(),
                        header_shape: Default::default(),
                        prefix: None,
                        known_fields: Some(vec![declared.clone()]),
                        pointer_fields: None,
                        narrative_fields: None,
                        field_values: None,
                        field_formats: None,
                        schedule: None,
                        spec: None,
                        relation_fields: None,
                        companion_fields: None,
                        revision_log: None,
                        role: None,
                        effective_requires: None,
                        permanent: None,
                        rejected_values: None,
                        waiver_fields: None,
                    },
                )]
                .into_iter()
                .collect(),
            };

            // Quoted: a generated name may be `-` or a bare combining mark, which
            // a plain YAML key cannot be.
            let body = format!("---\n'{written}': x\n---\n");
            let record = crate::record::Record {
                path: std::path::PathBuf::from("docs/notes/0001-x.md"),
                record_type: "note".to_string(),
                type_prefix: "NOTE".to_string(),
                header: crate::header::parse(&body),
                identity: None,
                items: None,
                folder: None,
            };

            // The parser must recover the key before the rule can be held to
            // anything about it. Excusing the unparsed case instead is what
            // made the first version of this assertion unfailable.
            assert_eq!(
                record.header.fields.len(),
                1,
                "declared {declared:?}, wrote {written:?}: the parser did not \
                 recover the generated field"
            );
            assert_eq!(record.header.fields[0].key.as_str(), written);

            let (_, findings) = header_field_set_consistency(&[record], &config);

            // Predicted from the declaration, not from the rule's own
            // output: a prediction the rule cannot influence is the only kind
            // that can catch it doing nothing.
            let expected = usize::from(written != declared);
            assert_eq!(
                findings.len(),
                expected,
                "declared {declared:?}, wrote {written:?}: expected {expected} finding(s)"
            );
        }
    }

    /// **Every `Record`- or `Field`-unit rule must be able to report a gap.**
    ///
    /// `eligible` is the candidate list's length, built by the runner, so a rule
    /// cannot influence it. `examined` is body-reported and cannot be
    /// recomputed -- the design says so explicitly and claims assertability for
    /// `eligible` only. Nothing enforced the boundary it drew: `field.quality`
    /// and `field.pending` returned `Examined` unconditionally, so their
    /// populations were pinned to 100% and reported nothing, for as long as they
    /// had populations at all.
    ///
    /// A population that can never show a gap is not a measurement, and it is
    /// invisible to `MILE-106`, whose signal is `eligible > 0 && examined == 0`.
    /// This is the test-time half of that check: `MILE-106` asks whether a rule
    /// *did* judge nothing; this asks whether it *could* ever report having
    /// judged less than it was handed.
    ///
    /// `RecordType` rules are excluded deliberately: a declaration cannot be
    /// missing from the table it *is*, so `eligible == examined` is correct
    /// there rather than tautological. `Path` is excluded for the same reason --
    /// a filename is judged without opening anything, so every candidate gets a
    /// verdict.
    ///
    /// One adversarial record serves every rule: a filename carrying no number,
    /// a header that does not parse, and therefore no field of any kind. Each
    /// rule's type declares the fields it needs, so `eligible > 0` throughout
    /// and every gap comes from the record, never from an empty population.
    #[test]
    fn every_record_and_field_rule_can_report_examined_below_eligible() {
        use crate::config::{Config, RecordTypeConfig};
        use crate::rules;
        use std::collections::HashMap;

        let path = std::path::PathBuf::from("docs/notes/no-number-here.md");
        let body = "this is not a header at all\n";
        let record = crate::record::Record {
            path: path.clone(),
            record_type: "note".to_string(),
            type_prefix: "NOTE".to_string(),
            header: crate::header::parse(body),
            identity: None,
            items: None,
            folder: None,
        };
        let records = [record];
        let record_index = rules::build_normalized_index(&records);

        let fields =
            |names: &[&str]| -> Vec<String> { names.iter().map(|s| s.to_string()).collect() };
        let declared = fields(&[
            "Status",
            "Embodiment",
            "Realized-by",
            "Supersedes / Superseded-by",
            "Derives-from",
            "Blocked-on",
            "Follows",
            "Followed-by",
        ]);

        let config = Config {
            schema_version: 2,
            fail_on: Default::default(),
            check: Default::default(),
            embodiment: Default::default(),
            locator_resolvers: Default::default(),
            roadmap: Default::default(),
            upgraded_from: None,
            pointer_targets: Default::default(),
            part_of: Default::default(),
            export: Default::default(),
            declared_status_entries: Default::default(),
            override_log: None,
            block_on: None,
            attestation: Default::default(),
            new: Default::default(),
            waive: Default::default(),
            migrate: Default::default(),
            discovery: Default::default(),
            harness: None,
            authority: None,
            hooks: Default::default(),
            relation_pairs: vec![crate::config::RelationPair {
                name: "follow".to_string(),
                forward: "Follows".to_string(),
                inverse: "Followed-by".to_string(),
                reciprocity: crate::config::PairReciprocity::Required,
                cross_type: false,
                provisional: None,
            types: None,
                acyclic: true,
                target_types: None,
            }],
            rules: std::collections::BTreeMap::new(),
            record_types: [(
                "note".to_string(),
                RecordTypeConfig {
                    exclude_files: Vec::new(),
                    dir: "docs/notes".to_string(),
                    extra_dirs: Vec::new(),
                    recursive: false,
                    layout: Default::default(),
                    entry: None,
                    identity: None,
                    fields: None,
                    sections: None,
                    statuses: Some(
                        yaml_serde::from_str(
                            "{values: [Open, Done, Replaced], success: [Done], superseded: Replaced, progress: [Open], delivery: {delivered_tiers: [Implemented], unevidenced_tiers: [\"Not started\"], not_done: [Open], set_status: Done}, require: [{when: [Done], fields: [Derives-from]}], forbid: [{when: [Open], fields: [Blocked-on]}]}",
                        )
                        .unwrap(),
                    ),
                    required_fields: declared.clone(),
                    header_shape: Default::default(),
                    prefix: None,
                    known_fields: Some(declared.clone()),
                    pointer_fields: Some(fields(&["Derives-from"])),
                    narrative_fields: Some(fields(&["Blocked-on"])),
                    field_values: None,
                    field_formats: None,
                    schedule: None,
                    spec: None,
                    relation_fields: None,
                    companion_fields: None,
                    // A type that does not require a log leaves a record without
                    // one eligible and unexamined (BUG-50); one that does judges it.
                    revision_log: Some(crate::config::RevisionLogDecl {
                        marker: None,
                        heading: None,
                        required: Some(false),
                        version_bump: None,
                        classes: None,
                        class_column: None,
                        date_column: None,
                        tool_class: None,
                        evidence_class: None,
                        narrative_column: None,
                    }),
                    role: None,
                    effective_requires: None,
                    permanent: None,
                    rejected_values: None,
                    waiver_fields: None,
                },
            )]
            .into_iter()
            .collect(),
        };

        let full_text: HashMap<std::path::PathBuf, String> =
            [(path.clone(), body.to_string())].into_iter().collect();

        let cases: Vec<(
            &str,
            (crate::report::RuleExecution, Vec<crate::report::Finding>),
        )> = vec![
            (
                "header.required-fields",
                rules::header_required_fields(&records, &config),
            ),
            (
                "header.field-set-consistency",
                rules::header_field_set_consistency(&records, &config),
            ),
            (
                "header.pointer-field-clean",
                rules::header_pointer_field_clean(&records, &config),
            ),
            (
                "field.quality",
                rules::field_quality(&records, &config, &Default::default()),
            ),
            ("field.pending", rules::field_pending(&records, &config)),
            (
                "field.untrimmed-value",
                rules::field_untrimmed_value(&records, &config),
            ),
            (
                "header.field-case-mismatch",
                rules::header_field_case_mismatch(&records, &config),
            ),
            (
                "filename.title-consistency",
                rules::filename_title_consistency(
                    &records,
                    &full_text,
                    &crate::config::Config::default(),
                ),
            ),
            (
                "revision-log.change-class-required",
                rules::revision_log_change_class(&records, &config, &full_text),
            ),
            (
                "status.undeclared-value",
                rules::status_undeclared_value(&records, &config),
            ),
            (
                "status.required-field-missing",
                rules::status_required_field_missing(&records, &config),
            ),
            (
                "status.forbidden-field-present",
                rules::status_forbidden_field_present(&records, &config),
            ),
            (
                "status.delivery-agreement",
                rules::LocatorEnv::without_files(&config, |env| {
                    rules::status_delivery_agreement(&records, &config, &Default::default(), env)
                }),
            ),
            (
                "identity.collision",
                rules::identity_collision(
                    &records,
                    &rules::build_index_reporting_collisions(&records).1,
                ),
            ),
            (
                "pointer.resolution",
                rules::pointer_resolution(&records, &config, &record_index, &Default::default()),
            ),
            (
                "pointer.target-status",
                rules::pointer_target_status(&records, &config, &[], None, &record_index),
            ),
            (
                "narrative-field.stale",
                rules::narrative_field_stale(&records, &config, &[], &record_index),
            ),
            (
                "relation.supersession-reciprocity",
                rules::supersession_reciprocity(
                    &records,
                    &config,
                    &record_index,
                    &Default::default(),
                ),
            ),
            (
                "relation.supersession-status",
                rules::supersession_status(&records, &config, &record_index),
            ),
            (
                "relation.pair-reciprocity",
                rules::relation_pair_reciprocity(
                    &records,
                    &config,
                    &record_index,
                    &Default::default(),
                ),
            ),
            (
                "relation.cross-type-disallowed",
                rules::relation_cross_type_disallowed(&records, &config, &record_index),
            ),
            (
                "sequence.cycle",
                rules::sequence_cycle(&records, &config, &record_index),
            ),
            (
                "sequence.unresolved-blocker",
                rules::sequence_unresolved_blocker(
                    &records,
                    &config,
                    &record_index,
                    &Default::default(),
                ),
            ),
            (
                "sequence.status-agreement",
                rules::LocatorEnv::without_files(&config, |env| {
                    rules::sequence_status_agreement(
                        &records,
                        &config,
                        &record_index,
                        &Default::default(),
                        env,
                    )
                }),
            ),
            (
                "embodiment.consistency",
                rules::embodiment_consistency(
                    &records,
                    &config,
                    &Default::default(),
                    &Default::default(),
                    &Default::default(),
                    &Default::default(),
                ),
            ),
            (
                "embodiment.locator-exists",
                rules::embodiment_locator_exists(
                    &records,
                    &config,
                    &[],
                    &|_| true,
                    &crate::locator::no_file_text,
                    &|_| false,
                ),
            ),
            (
                "embodiment.locator-promotion-candidate",
                rules::embodiment_locator_promotion_candidate(&records, &config, None),
            ),
        ];

        let mut tautological = Vec::new();
        for (id, (exec, _)) in cases {
            let population = exec
                .population
                .unwrap_or_else(|| panic!("{id} reported no population"));
            assert!(
                population.eligible() > 0,
                "{id}: the fixture must hand it candidates, or the gap below is vacuous"
            );
            if population.examined() >= population.eligible() {
                tautological.push(format!(
                    "{id} ({}/{})",
                    population.eligible(),
                    population.examined()
                ));
            }
        }

        assert!(
            tautological.is_empty(),
            "these rules judged every candidate of a record with no parseable header, \
             no filename number and no fields -- their populations cannot report a gap, \
             so MILE-106 can never see them: {tautological:?}"
        );
    }

    /// A seed reproduces its counterexample exactly, or a failure report is not
    /// evidence anyone can act on.
    #[test]
    fn a_seed_reproduces_its_counterexample() {
        let a = first_counterexample(case_insensitive_matcher, 500, 0xC0FFEE);
        let b = first_counterexample(case_insensitive_matcher, 500, 0xC0FFEE);
        assert_eq!(a, b);
        assert!(a.is_some());
    }

    /// A record directly inside a declared dir is owned; one nested any
    /// deeper is not (`RFC-35`) -- generated over synthetic path segments
    /// rather than the one fixture a human happened to write, because the
    /// shipped defect this catches was a boolean inverted while rewriting a
    /// loop into a census closure: a mistake inspection missed and the one
    /// hand-written integration test happened to catch, not one the property
    /// was built to find. It is here so the next inversion does not need the
    /// same luck.
    #[test]
    fn a_record_is_owned_only_when_directly_inside_its_declared_dir() {
        use crate::config::{Config, RecordTypeConfig};
        use crate::rules::type_record_outside_declared_dir;
        use std::path::PathBuf;

        let mut gen = Gen(0xF00D);
        for _ in 0..300 {
            let dir_name = gen.path_segment();
            let dir = format!("docs/{dir_name}");

            let config = Config {
                schema_version: 2,
                roadmap: Default::default(),
                relation_pairs: Vec::new(),
                fail_on: Default::default(),
                check: Default::default(),
                embodiment: Default::default(),
                locator_resolvers: Default::default(),
                upgraded_from: None,
                pointer_targets: Default::default(),
                part_of: Default::default(),
                export: Default::default(),
                declared_status_entries: Default::default(),
                override_log: None,
                block_on: None,
                attestation: Default::default(),
                new: Default::default(),
                waive: Default::default(),
                migrate: Default::default(),
                discovery: Default::default(),
                harness: None,
                authority: None,
                hooks: Default::default(),
                rules: std::collections::BTreeMap::new(),
                record_types: [(
                    "note".to_string(),
                    RecordTypeConfig {
                        exclude_files: Vec::new(),
                        dir: dir.clone(),
                        extra_dirs: Vec::new(),
                        recursive: false,
                        layout: Default::default(),
                        entry: None,
                        identity: None,
                        fields: None,
                        sections: None,
                        statuses: None,
                        required_fields: Vec::new(),
                        header_shape: Default::default(),
                        prefix: None,
                        known_fields: None,
                        pointer_fields: None,
                        narrative_fields: None,
                        field_values: None,
                        field_formats: None,
                        schedule: None,
                        spec: None,
                        relation_fields: None,
                        companion_fields: None,
                        revision_log: None,
                        role: None,
                        effective_requires: None,
                        permanent: None,
                        rejected_values: None,
                        waiver_fields: None,
                    },
                )]
                .into_iter()
                .collect(),
            };

            let file_name = format!("{}x.md", gen.file_stem());
            let directly_owned = gen.below(2) == 0;
            let path = if directly_owned {
                PathBuf::from(format!("{dir}/{file_name}"))
            } else {
                let nested = gen.path_segment();
                PathBuf::from(format!("{dir}/{nested}/{file_name}"))
            };

            let (_, findings) = type_record_outside_declared_dir(&config, &[path.clone()]);
            let reported = findings.iter().any(|f| f.file == path);
            assert_eq!(
                reported, !directly_owned,
                "dir={dir:?} path={path:?} directly_owned={directly_owned}:                  reported must be the opposite of directly-owned"
            );
        }
    }
}
