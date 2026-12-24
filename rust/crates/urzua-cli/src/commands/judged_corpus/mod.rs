//! A repository built so that every rule that reads records of a type has
//! one to read, run once, and what each rule examined read back by type.

#[cfg(test)]
mod tests {
    use crate::commands::check;
    use crate::session::Session;
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};

    /// A record type and the declarations it makes beyond a `dir` and `prefix`.
    pub(crate) const TYPES: &[(&str, &str)] = &[
    ("bare", ""),
    ("nohdr", "    header_shape: none\n"),
    ("req", "    required_fields: [Status]\n"),
    ("known", "    known_fields: [Status, Date, Accepted-on, Ref, Parent, Follows, Followed-by, Embodiment, Realized-by, Version, \"Supersedes / Superseded-by\"]\n"),
    ("ptr", "    known_fields: [Status, Parent]\n    pointer_fields: [Parent]\n    narrative_fields: []\n"),
    ("narr", "    known_fields: [Status, Ref]\n    pointer_fields: []\n    narrative_fields: [Ref]\n"),
    ("fv", "    known_fields: [Status, Embodiment]\n    field_values: {Embodiment: [Planned]}\n"),
    ("ff", "    known_fields: [Status, Date]\n    field_formats: {Date: {max_length: 10}}\n"),
    ("sched", "    known_fields: [Status, Date]\n    schedule: {target: Date}\n    statuses: {values: [Open, Done], success: [Done]}\n"),
    ("schedreq", "    known_fields: [Status, Priority]\n    schedule: {priority: Priority, require_priority: [Done]}\n    statuses: {values: [Open, Done], success: [Done]}\n"),
    ("schedcap", "    known_fields: [Status, Priority]\n    schedule: {priority: Priority, priority_order: [P0], max_in: {P0: 1}}\n    statuses: {values: [Open, Done, Closed], failure: [Closed]}\n"),
    ("revlog", "    revision_log: {marker: \"**Revision log**\", classes: [substantive, structural], class_column: Class, date_column: Date}\n"),
    ("vbump", "    known_fields: [Status, Version]\n    revision_log: {version_bump: {field: Version, classes: [substantive]}}\n"),
    ("secreq", "    sections: {from: headings, depth: 2, required: [{name: What}]}\n"),
    ("secuniq", "    sections: {from: headings, depth: 2, unique_headings: true}\n"),
    ("secskip", "    sections: {from: headings, depth: 2, no_skipped_levels: true}\n"),
    ("secord", "    sections: {from: headings, depth: 2, order: {from: template}}\n"),
    ("stval", "    known_fields: [Status]\n    statuses: {values: [Open, Done]}\n"),
    ("streq", "    known_fields: [Status, Ref]\n    statuses: {values: [Open, Done], require: [{when: [Done], fields: [Ref]}]}\n"),
    ("stforbid", "    known_fields: [Status, Parent]\n    statuses: {values: [Open, Done], forbid: [{when: [Open], fields: [Parent]}]}\n"),
    ("sttrans", "    known_fields: [Status]\n    statuses: {values: [Open, Done], initial: [Open], transitions: {Open: [Done]}}\n"),
    ("stdeliv", "    known_fields: [Status, Embodiment, Realized-by]\n    statuses: {values: [Open, Done], success: [Done], delivery: {delivered_tiers: [Implemented], unevidenced_tiers: [\"Not started\"], not_done: [Open], set_status: Done}}\n"),
    ("stprog", "    known_fields: [Status]\n    statuses: {values: [Open, Done], progress: [Done]}\n"),
    ("secshape", "    sections: {from: headings, depth: 2, required: [{name: What, shape: table-min-rows, min_rows: 1}]}\n"),
    ("ptrt", "    known_fields: [Status, Parent]\n    pointer_fields: [{name: Parent, targets: [ptrt]}]\n    narrative_fields: []\n"),
    ("part", "    known_fields: [Status, Parent]\n    pointer_fields: [{name: Parent, targets: [part], part_of: true}]\n    narrative_fields: []\n    statuses: {values: [Open, Done], success: [Done]}\n"),
    ("items", "    known_fields: [Status, Embodiment, Realized-by]\n    statuses: {values: [Open, Done], success: [Done], delivery: {delivered_tiers: [Implemented], unevidenced_tiers: [\"Not started\"], not_done: [Open], set_status: Done, items: {section: \"Done means\", clause_separator: \" — \", evidence_marker: \"evidence:\", waiver_marker: \"waived:\", partial_status: Open, resolving_tiers: [Implemented]}}}\n    sections: {from: headings, depth: 2, required: [{name: \"Done means\"}]}\n"),
    ("fold", "    layout: folder\n    entry: README.md\n"),
    ("waiv", "    role: suppression\n    effective_requires: [Reason]\n    required_fields: [Rule, Scope, Reason]\n    header_shape: yaml-frontmatter\n"),
    ("stsup", "    known_fields: [Status, \"Supersedes / Superseded-by\"]\n    statuses: {values: [Open, Done, Replaced], success: [Done], superseded: Replaced}\n"),
    ("stsucc", "    known_fields: [Status]\n    statuses: {values: [Open, Done], success: [Done]}\n"),
];

    pub(crate) struct Corpus {
        pub dir: PathBuf,
    }

    impl Drop for Corpus {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn prefix(name: &str) -> String {
        name.to_uppercase()
    }

    fn config_text(rule_options: &str) -> String {
        let mut out = String::from("schema_version: 2\n");
        out.push_str(rule_options);
        out.push_str("record_types:\n");
        for (name, extra) in TYPES {
            out.push_str(&format!(
                "  {name}:\n    dir: docs/{name}\n    prefix: {}\n{extra}",
                prefix(name)
            ));
        }
        out
    }

    fn record_text(name: &str, n: usize, declared: &BTreeSet<String>) -> String {
        let other = 3 - n;
        let id = prefix(name);
        let body = format!(
        "# {n} — X\n\n## What\n\nSee {id}-{other}.\n\n## Other\n\nA body.\n\n## References\n\n- `docs/claims/c.md`\n- #1\n\n## Done means\n\n- An item. — evidence: code:src/a.rs\n\n> **Revision log**\n>\n> | Date | Change | Class |\n> |---|---|---|\n> | 2026-01-01 | Initial. | **structural** |\n"
    );
        if name == "nohdr" {
            return body;
        }
        let status = if n == 1 { "Open" } else { "Done" };
        let values = [
        ("Date", "2026-01-01".to_string()),
        ("Accepted-on", "2026-01-02".to_string()),
        ("Parent", format!("{id}-{other}")),
        ("Ref", format!("{id}-{other}")),
        ("Embodiment", "Planned".to_string()),
        (
            "Realized-by",
            "code:src/a.rs@sha256:0000000000000000000000000000000000000000000000000000000000000000"
                .to_string(),
        ),
        ("Supersedes / Superseded-by", format!("{id}-{other}")),
        ("Follows", format!("{id}-{other}")),
        ("Followed-by", format!("{id}-{other}")),
        ("Version", "1".to_string()),
        ("Priority", "P0".to_string()),
    ];
        let mut header = format!("Status: {status}\n");
        for (field, value) in values {
            if declared.contains(field) {
                header.push_str(&format!("{field}: {value}\n"));
            }
        }
        if name == "waiv" {
            header.push_str("Rule: header.required-fields\nScope: docs/req/REQ-1-x.md\nReason: a reason\nExpires: 2999-01-01\n");
        }
        format!("---\n{header}---\n{body}")
    }

    fn git(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(dir)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.com")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.com")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    }

    pub(crate) fn build(label: &str, rule_options: &str) -> Corpus {
        build_under(&std::env::temp_dir(), label, rule_options)
    }

    fn build_under(parent: &Path, label: &str, rule_options: &str) -> Corpus {
        let dir = parent.join(format!("urzua-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".urzua")).unwrap();
        git(&dir, &["init", "-q"]);
        let text = config_text(rule_options);
        std::fs::write(dir.join(".urzua/config.yaml"), &text).unwrap();
        let declared: BTreeMap<String, BTreeSet<String>> = urzua_core::config::parse(&text)
            .unwrap()
            .record_types
            .iter()
            .map(|(name, t)| {
                let fields = t
                    .declared_fields()
                    .iter()
                    .map(|f| f.as_str().to_string())
                    .collect();
                (name.clone(), fields)
            })
            .collect();
        for (name, _) in TYPES {
            std::fs::create_dir_all(dir.join("docs").join(name)).unwrap();
            for n in 1..=2 {
                let (file, text) = match *name {
                    "fold" => {
                        let folder = dir.join(format!("docs/fold/FOLD-{n}-x"));
                        std::fs::create_dir_all(&folder).unwrap();
                        std::fs::write(folder.join("note.md"), "an attachment\n").unwrap();
                        (
                            folder.join("README.md"),
                            record_text(name, n, &declared[*name]) + "\n[note](note.md)\n",
                        )
                    }
                    "waiv" => (
                        dir.join(format!("docs/waiv/WAIV-{n}-x.md")),
                        record_text(name, n, &declared[*name]),
                    ),
                    _ => (
                        dir.join(format!("docs/{name}/{}-{n}-x.md", prefix(name))),
                        record_text(name, n, &declared[*name]),
                    ),
                };
                std::fs::write(file, text).unwrap();
            }
        }
        std::fs::write(
        dir.join(".urzua/known-refs.json"),
        "{\"schema_version\": 1, \"repository\": \"o/r\", \"generated_at\": \"2026-01-01\", \"issues\": [1], \"pulls\": []}\n",
    )
    .unwrap();
        std::fs::create_dir_all(dir.join(".urzua/templates")).unwrap();
        std::fs::write(
            dir.join(".urzua/templates/secord.md"),
            "---\nStatus: Open\n---\n# N — T\n\n## What\n\nx\n\n## Other\n\nx\n",
        )
        .unwrap();
        std::fs::create_dir_all(dir.join("docs/claims")).unwrap();
        std::fs::write(dir.join("docs/claims/c.md"), "claims\n").unwrap();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/a.rs"), "fn a() {}\n").unwrap();
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-qm", "corpus"]);
        change_every_record(&dir);
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-qm", "change"]);
        git(&dir, &["update-ref", "refs/urzua/pr/1", "HEAD~1"]);
        Corpus { dir }
    }

    /// The second commit: every record's body changes, its first record moves
    /// Open to Done and gains a revision row, so the rules that judge a change
    /// have one to judge.
    fn change_every_record(dir: &Path) {
        for (name, _) in TYPES {
            for n in 1..=2 {
                let path = match *name {
                    "fold" => dir.join(format!("docs/fold/FOLD-{n}-x/README.md")),
                    _ => dir.join(format!("docs/{name}/{}-{n}-x.md", prefix(name))),
                };
                let mut text = std::fs::read_to_string(&path).unwrap();
                if n == 1 {
                    text = text.replacen("Status: Open", "Status: Done", 1);
                }
                text.push_str("\nAn added line.\n");
                text = text.replacen("> | 2026-01-01 | Initial. | **structural** |", "> | 2026-01-01 | Initial. | **structural** |\n> | 2026-01-02 | Changed. | **substantive** |", 1);
                text = text.replace("sha256:0000", "sha256:1111");
                if n == 1 {
                    let added = path.with_file_name(format!("{}-3-new.md", prefix(name)));
                    if *name == "fold" {
                        let folder = dir.join("docs/fold/FOLD-3-new");
                        std::fs::create_dir_all(&folder).unwrap();
                        std::fs::write(folder.join("README.md"), text.clone()).unwrap();
                    } else {
                        std::fs::write(added, text.clone()).unwrap();
                    }
                }
                std::fs::write(path, text).unwrap();
            }
        }
    }

    /// Every rule's examined record types in one run over `dir`.
    pub(crate) fn examined_by_rule(
        dir: &Path,
        base: Option<&str>,
    ) -> BTreeMap<String, BTreeSet<String>> {
        let session = Session::open_with(
            &[dir.to_path_buf()],
            Some(dir.join(".urzua/config.yaml")),
            |_, _, _| Ok(()),
        )
        .map_err(|e| e.to_string())
        .unwrap();
        let type_of: BTreeMap<PathBuf, String> = session
            .records
            .iter()
            .map(|r| (r.path.clone(), r.record_type.clone()))
            .collect();
        let report = match base {
            None => check::execute_on(session)
                .map_err(|e| e.to_string())
                .unwrap(),
            Some(base) => {
                drop(session);
                check::execute(
                    Some(dir.join(".urzua/config.yaml")),
                    check::CheckArgs {
                        paths: vec![dir.to_path_buf()],
                        base: Some(base.to_string()),
                        ..Default::default()
                    },
                )
                .map_err(|e| e.to_string())
                .unwrap()
            }
        };
        report
            .rules_executed
            .iter()
            .map(|e| {
                let types = e
                    .examined_records
                    .iter()
                    .filter_map(|p| type_of.get(p).cloned())
                    .collect();
                (e.rule.clone(), types)
            })
            .collect()
    }

    fn rule_options() -> String {
        rule_options_with(&[])
    }

    fn rule_options_with(overrides: &[(&str, &str)]) -> String {
        let mut s = String::from(
            "override_log: .urzua/override-log.md\nauthority:\n  deciders:\n    m: {logins: [a]}\n  gates:\n    - {paths: [\"docs/claims\"], by: m}\nrelation_pairs:\n  - {name: follow, forward: Follows, inverse: Followed-by, reciprocity: required, cross_type: false, acyclic: true}\nroadmap:\n  pairs: [follow]\nrules:\n",
        );
        for id in urzua_core::rules::ALL_RULES {
            let setting = overrides
                .iter()
                .find(|(rule, _)| rule == id)
                .map_or_else(|| setting(id), |(_, s)| s);
            s.push_str(&format!("  {id}: {setting}\n"));
        }
        s
    }

    fn setting(id: &str) -> &'static str {
        match id {
            "claim.status-agreement" => "{level: warn, claim_paths: [\"docs/claims\"], closed_statuses: [\"Done\"]}",
            "narrative-field.stale" => "{level: warn, terminal_statuses: [\"Done\"]}",
            "pointer.target-status" => "{level: warn, not_in: [\"Done\"]}",
            "boundary.published-path-reference" => "{level: warn, published_paths: [\"docs/claims\"]}",
            "index.freshness" => "{level: warn, indexes: [{path: \"docs/claims/c.md\", type: known, format: \"{id}\"}]}",
            "diff.source-requires-record" => "{level: warn, source_paths: [\"src\"]}",
            "diff.source-and-records-mixed" => "{level: warn, application_paths: [\"src\"]}",
            "embodiment.back-pointer-resolution"
            | "embodiment.back-pointer-decision-accepted"
            | "embodiment.locator-on-back-pointer-path" => "{level: warn, back_pointer_paths: [\"docs/claims\"]}",
            "code.dangling-bug-reference" => "{level: warn, back_pointer_paths: [\"docs/claims\"], extensions: [\"md\"]}",
            "document.resolution" => "{level: warn, documents: [\"docs/claims/c.md\"]}",
            "date.field-valid" => "{level: warn, date_fields: [\"Date\"]}",
            "evidence.accepted-uncited" => "{level: warn, tiers: [test]}",
            "embodiment.claim-expired" => "{level: warn, anchor_field: Date, periods: [{type: known, days: 30}]}",
            "section.decided-body-changed" => "{level: warn, decision_types: {known: [Done]}, appendable_sections: [\"^Amendment\"]}",
            "section.amendment-dated" => "{level: warn, decision_types: {known: [Done]}, amendment_marker: [\"^Amendment\"], appendable_sections: [\"^Amendment\"]}",
            "date.field-order" => "{level: warn, date_order: [{earlier: Date, later: Accepted-on}]}",
            "citation.path-exists" => "{level: warn, reference_sections: [\"References\"]}",
            "citation.issue-exists" => "{level: warn, reference_sections: [\"References\"], issue_refs: {snapshot: \".urzua/known-refs.json\", repository: \"o/r\", forms: [number]}}",
            _ => "warn",
        }
    }

    /// Every rule judges exactly the record types whose records it examines,
    /// on a corpus where each type holds a record with what the rule reads:
    /// plain for what a `check` reads, and `--base` for what only a change
    /// reaches. Reads each rule's own answer (`RuleDef::judged_types`) against
    /// the records it reported examining (`RuleExecution::examined_records`).
    #[test]
    fn every_rule_judges_exactly_the_types_whose_records_it_examines() {
        assert_judges_what_it_examines(&build("judged-types", &rule_options()));
    }

    /// The same under a temporary directory that is a symlink, as macOS's is:
    /// the configuration and the repository root are then spelled differently
    /// (BUG-312).
    #[cfg(unix)]
    #[test]
    fn every_rule_judges_the_same_types_under_a_symlinked_temporary_directory() {
        let real = Corpus {
            dir: std::env::temp_dir().join(format!("urzua-judged-real-{}", std::process::id())),
        };
        let link = Corpus {
            dir: std::env::temp_dir().join(format!("urzua-judged-link-{}", std::process::id())),
        };
        std::fs::create_dir_all(&real.dir).unwrap();
        let _ = std::fs::remove_file(&link.dir);
        std::os::unix::fs::symlink(&real.dir, &link.dir).unwrap();
        let corpus = build_under(&link.dir, "judged-types", &rule_options());
        assert_judges_what_it_examines(&corpus);
        std::fs::remove_file(&link.dir).unwrap();
    }

    fn assert_judges_what_it_examines(corpus: &Corpus) {
        let plain = examined_by_rule(&corpus.dir, None);
        let base = examined_by_rule(&corpus.dir, Some("HEAD~1"));
        let config = urzua_core::config::parse(
            &std::fs::read_to_string(corpus.dir.join(".urzua/config.yaml")).unwrap(),
        )
        .unwrap();
        let mut failures = Vec::new();
        for def in urzua_core::rules::RULE_TABLE {
            let answer = urzua_core::rules::judged_types(&config, def);
            if answer.iter().any(|t| t.declared_by.is_empty()) {
                failures.push(format!("{}: a judged type names no declaration", def.id));
            }
            if urzua_core::rules::types_refusal(def.id).is_none() && answer.is_empty() {
                failures.push(format!("{}: takes `types:` but judges no type", def.id));
            }
            let names =
                |keep: &dyn Fn(&urzua_core::rules::JudgedType) -> bool| -> BTreeSet<String> {
                    answer
                        .iter()
                        .filter(|t| keep(t))
                        .map(|t| t.record_type.clone())
                        .collect()
                };
            let mut runs = vec![(
                "a plain run",
                names(&|t| !t.only_under_base),
                &plain[def.id],
            )];
            if answer.iter().any(|t| t.only_under_base) {
                runs.push(("a --base run", names(&|_| true), &base[def.id]));
            }
            for (label, judged, examined) in runs {
                if &judged != examined {
                    failures.push(format!(
                        "{} on {label}: judges {judged:?}, examines {examined:?}",
                        def.id
                    ));
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// A rule's own options change what it judges, and its answer follows: the
    /// `fields` of `pointer.target-status`, and the `types:` and `scope:` of a
    /// rule that takes them.
    #[test]
    fn a_rule_option_that_narrows_a_rule_narrows_its_answer_to_what_it_examines() {
        let overrides = [
            (
                "pointer.target-status",
                "{level: warn, not_in: [\"Done\"], fields: [Parent]}",
            ),
            ("field.quality", "{level: warn, types: [req]}"),
            ("header.required-fields", "{level: warn, types: [narr]}"),
            ("embodiment.pin-stale", "{level: warn, types: [req]}"),
            (
                "embodiment.locator-promotion-candidate",
                "{level: warn, scope: changed}",
            ),
        ];
        let corpus = build("judged-options", &rule_options_with(&overrides));
        let plain = examined_by_rule(&corpus.dir, None);
        let base = examined_by_rule(&corpus.dir, Some("HEAD~1"));
        let config = urzua_core::config::parse(
            &std::fs::read_to_string(corpus.dir.join(".urzua/config.yaml")).unwrap(),
        )
        .unwrap();
        let names = |rule: &str, base_run: bool| -> BTreeSet<String> {
            let def = urzua_core::rules::rule_def(rule).unwrap();
            urzua_core::rules::judged_types(&config, def)
                .into_iter()
                .filter(|t| base_run || !t.only_under_base)
                .map(|t| t.record_type)
                .collect()
        };
        let status = "pointer.target-status";
        assert_eq!(names(status, false), plain[status]);
        assert!(!plain[status].contains("narr"), "{:?}", plain[status]);
        assert_eq!(names("field.quality", false), plain["field.quality"]);
        assert_eq!(
            names("field.quality", false),
            BTreeSet::from(["req".to_string()])
        );
        for (rule, only) in [
            ("header.required-fields", "narr"),
            ("embodiment.pin-stale", "req"),
        ] {
            let allowed = BTreeSet::from([only.to_string()]);
            assert!(names(rule, false).is_subset(&allowed), "{rule}");
            assert!(
                plain[rule].is_subset(&names(rule, false)),
                "{rule}: {:?}",
                plain[rule]
            );
        }
        assert_eq!(
            names("header.required-fields", false),
            plain["header.required-fields"]
        );
        let case = "embodiment.locator-promotion-candidate";
        assert!(names(case, false).is_empty() && plain[case].is_empty());
        assert_eq!(names(case, true), base[case]);
        assert!(!base[case].is_empty());
    }

    /// On this repository's own configuration, no rule examines a record of a
    /// type the capability does not list for it. The other direction is not
    /// asserted: a rule that reads a citation, a revision log or a field a
    /// record may leave out lists every type that can carry it, and a type
    /// whose records here carry none is listed and examined by nothing.
    #[test]
    fn no_rule_examines_a_type_of_ours_that_the_capability_does_not_list() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let root = root.canonicalize().unwrap();
        let by_rule = examined_by_rule(&root, None);
        let config = urzua_core::config::parse(
            &std::fs::read_to_string(root.join(".urzua/config.yaml")).unwrap(),
        )
        .unwrap();
        let mut failures = Vec::new();
        for def in urzua_core::rules::RULE_TABLE {
            let listed: BTreeSet<String> = urzua_core::rules::judged_types(&config, def)
                .into_iter()
                .map(|t| t.record_type)
                .collect();
            for name in &by_rule[def.id] {
                if !listed.contains(name) {
                    failures.push(format!(
                        "{} examines {name}, which it does not list",
                        def.id
                    ));
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}
