//! `MILE-381`: a type's declared `field_formats` (`pattern`, `forbid_pattern`,
//! `max_length`), judged by `field.value-format`, driven end to end through
//! the built binary.

mod common;

use serde_json::Value;

const CONFIG: &str = "schema_version: 2
record_types:
  skill:
    dir: docs/skills
    prefix: SKILL
    required_fields: [Status, name]
    known_fields: [description, tags]
    pointer_fields: []
    narrative_fields: []
    field_formats:
      name: {pattern: '^[a-z0-9]+(-[a-z0-9]+)*$', max_length: 12}
      description: {forbid_pattern: '<[A-Za-z/]', max_length: 40}
      tags: {pattern: '^[a-z]+$'}
    statuses:
      values: [Draft, Active]
";

fn repo(name: &str, config: &str, records: &[(&str, &str)]) -> common::TempDir {
    let dir = common::TempDir::new(&format!("urzua-field-formats-{name}"));
    std::fs::create_dir_all(dir.join(".urzua")).unwrap();
    std::fs::create_dir_all(dir.join("docs/skills")).unwrap();
    std::fs::write(dir.join(".urzua/config.yaml"), config).unwrap();
    for (file, header) in records {
        std::fs::write(
            dir.join("docs/skills").join(file),
            format!("---\n{header}---\n# 1 - X\n"),
        )
        .unwrap();
    }
    common::git(&dir, &["init", "-q"]);
    common::commit_all(&dir, 0);
    dir
}

fn check(dir: &std::path::Path) -> (Option<i32>, Value) {
    let out = common::urzua()
        .arg("check")
        .current_dir(dir)
        .output()
        .unwrap();
    let v = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stdout)));
    (out.status.code(), v)
}

const RULE: &str = "field.value-format";

fn messages(v: &Value, file: &str) -> Vec<String> {
    v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == RULE && f["file"] == format!("docs/skills/{file}"))
        .map(|f| {
            assert_eq!(f["severity"], "error", "{f}");
            f["message"].as_str().unwrap().to_string()
        })
        .collect()
}

fn population(v: &Value) -> Value {
    v["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule"] == RULE)
        .unwrap_or_else(|| panic!("{RULE} absent: {v}"))["population"]
        .clone()
}

#[test]
fn each_declaration_is_a_finding_naming_field_value_and_declaration() {
    let long = "a".repeat(41);
    let dir = repo(
        "each",
        CONFIG,
        &[
            (
                "SKILL-1-ok.md",
                "Status: Draft\nname: pdf-tools\ndescription: Reads PDFs\ntags: [docs, pdf]\n",
            ),
            ("SKILL-2-pattern.md", "Status: Draft\nname: PDF_Tools\n"),
            (
                "SKILL-3-forbid.md",
                "Status: Draft\nname: x\ndescription: Use <b>bold</b>\n",
            ),
            (
                "SKILL-4-length.md",
                &format!("Status: Draft\nname: x\ndescription: {long}\n"),
            ),
        ],
    );
    let (code, v) = check(&dir);
    assert_eq!(code, Some(1), "{v}");
    assert!(messages(&v, "SKILL-1-ok.md").is_empty(), "{v}");
    assert_eq!(
        messages(&v, "SKILL-2-pattern.md"),
        ["field 'name' holds 'PDF_Tools', which does not match `pattern` '^[a-z0-9]+(-[a-z0-9]+)*$' declared in `field_formats.name` for type 'skill'"]
    );
    assert_eq!(
        messages(&v, "SKILL-3-forbid.md"),
        ["field 'description' holds 'Use <b>bold</b>', which matches `forbid_pattern` '<[A-Za-z/]' declared in `field_formats.description` for type 'skill'"]
    );
    assert_eq!(
        messages(&v, "SKILL-4-length.md"),
        [format!("field 'description' holds '{long}', 41 characters long, over `max_length` 40 declared in `field_formats.description` for type 'skill'")]
    );
}

#[test]
fn each_element_of_a_list_or_comma_separated_value_is_judged() {
    let dir = repo(
        "elements",
        CONFIG,
        &[
            (
                "SKILL-1-list.md",
                "Status: Draft\nname: x\ntags: [docs, PDF, ok, Web]\n",
            ),
            (
                "SKILL-2-commas.md",
                "Status: Draft\nname: a, bbbbbbbbbbbbb\n",
            ),
        ],
    );
    let (_, v) = check(&dir);
    assert_eq!(
        messages(&v, "SKILL-1-list.md"),
        ["field 'tags' holds 'PDF', 'Web', which does not match `pattern` '^[a-z]+$' declared in `field_formats.tags` for type 'skill'"]
    );
    assert_eq!(
        messages(&v, "SKILL-2-commas.md"),
        ["field 'name' holds 'bbbbbbbbbbbbb', 13 characters long, over `max_length` 12 declared in `field_formats.name` for type 'skill'"]
    );
}

#[test]
fn a_blank_placeholder_or_pending_value_is_left_to_the_field_rules() {
    let config = CONFIG.replacen(
        "record_types:",
        "rules:\n  field.quality: error\n  field.pending: error\nrecord_types:",
        1,
    );
    let dir = repo(
        "states",
        &config,
        &[
            ("SKILL-1-blank.md", "Status: Draft\nname: \"\"\n"),
            ("SKILL-2-placeholder.md", "Status: Draft\nname: TBD\n"),
            ("SKILL-3-pending.md", "Status: Draft\nname: Pending\n"),
            ("SKILL-4-absent.md", "Status: Draft\n"),
        ],
    );
    let (_, v) = check(&dir);
    for file in [
        "SKILL-1-blank.md",
        "SKILL-2-placeholder.md",
        "SKILL-3-pending.md",
        "SKILL-4-absent.md",
    ] {
        assert!(messages(&v, file).is_empty(), "{file}: {v}");
        let field_rules = v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| {
                f["file"] == format!("docs/skills/{file}")
                    && (f["rule"] == "field.quality"
                        || f["rule"] == "field.pending"
                        || f["rule"] == "header.required-fields")
            })
            .count();
        assert!(
            field_rules > 0,
            "control: {file} is reported elsewhere: {v}"
        );
    }
    let pop = population(&v);
    assert_eq!(pop["examined"], 0, "{pop}");
    assert_eq!(pop["eligible"], 12, "{pop}");
}

#[test]
fn the_population_counts_the_values_examined() {
    let dir = repo(
        "population",
        CONFIG,
        &[
            ("SKILL-1-one.md", "Status: Draft\nname: a\n"),
            (
                "SKILL-2-three.md",
                "Status: Draft\nname: b\ndescription: d\ntags: [t]\n",
            ),
        ],
    );
    let (_, v) = check(&dir);
    assert!(messages(&v, "SKILL-1-one.md").is_empty(), "{v}");
    assert!(messages(&v, "SKILL-2-three.md").is_empty(), "{v}");
    let pop = population(&v);
    assert_eq!(pop["eligible"], 6, "{pop}");
    assert_eq!(pop["examined"], 4, "{pop}");
}

#[test]
fn a_bad_declaration_is_a_load_error_naming_it() {
    for (bad, expect) in [
        (
            "name: {pattern: '^[a-z0-9]+(-[a-z0-9]+)*$', max_length: 12}",
            None,
        ),
        (
            "name: {pattern: '[a-z', max_length: 12}",
            Some("`name.pattern` '[a-z' is not a valid regular expression"),
        ),
        (
            "name: {forbid_pattern: '(', max_length: 12}",
            Some("`name.forbid_pattern` '(' is not a valid regular expression"),
        ),
        (
            "version: {max_length: 12}",
            Some("names 'version', which is in neither `required_fields` nor `known_fields`"),
        ),
    ] {
        let config = CONFIG.replace(
            "name: {pattern: '^[a-z0-9]+(-[a-z0-9]+)*$', max_length: 12}",
            bad,
        );
        let dir = repo("load", &config, &[]);
        let (code, v) = check(&dir);
        match expect {
            None => assert!(v.get("error").is_none(), "{v}"),
            Some(expect) => {
                assert_eq!(code, Some(2), "{v}");
                let e = v["error"].as_str().unwrap();
                assert!(e.contains(expect) && e.contains("field_formats"), "{e}");
            }
        }
    }
}

#[test]
fn a_configuration_declaring_no_format_does_not_enable_the_rule() {
    let config = CONFIG
        .split("    field_formats:\n")
        .next()
        .unwrap()
        .to_string()
        + "    statuses:\n      values: [Draft, Active]\n";
    let dir = repo(
        "off",
        &config,
        &[("SKILL-1-x.md", "Status: Draft\nname: PDF_Tools\n")],
    );
    let (_, v) = check(&dir);
    assert!(
        v.get("error").is_none() && messages(&v, "SKILL-1-x.md").is_empty(),
        "{v}"
    );
    let exec = v["rules_executed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule"] == RULE)
        .unwrap();
    assert_eq!(exec["status"], "not-enabled", "{exec}");
}

#[test]
fn a_value_made_only_of_commas_is_blank_not_examined_clean_observed_failing() {
    let config = CONFIG
        .replacen(
            "record_types:",
            "rules:\n  field.quality: error\nrecord_types:",
            1,
        )
        .replacen(
            "known_fields: [description, tags]",
            "known_fields: [description, tags, kind]\n    field_values:\n      kind: [a, b]",
            1,
        );
    let dir = repo(
        "commas",
        &config,
        &[(
            "SKILL-1-commas.md",
            "Status: Draft\nname: \",,\"\nkind: \" , ,\"\n",
        )],
    );
    let (_, v) = check(&dir);
    let quality: Vec<&str> = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == "field.quality")
        .map(|f| f["message"].as_str().unwrap())
        .collect();
    assert_eq!(
        quality,
        ["field 'name' is empty -- not a real, present value"],
        "{v}"
    );
    for rule in [RULE, "field.value-not-declared"] {
        let pop = v["rules_executed"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["rule"] == rule)
            .unwrap_or_else(|| panic!("{rule} absent: {v}"))["population"]
            .clone();
        assert_eq!(pop["examined"], 0, "{rule}: {pop}");
    }
}

const WHOLE: &str = "schema_version: 2
record_types:
  skill:
    dir: docs/skills
    prefix: SKILL
    required_fields: [Status, name]
    known_fields: [description, summary]
    pointer_fields: []
    narrative_fields: []
    field_formats:
      description: {pattern: '^[A-Z]', max_length: 1024, whole_value: true}
      summary: {pattern: '^[A-Z]', max_length: 1024}
    statuses:
      values: [Draft, Active]
";

#[test]
fn whole_value_judges_the_value_as_one_string_and_other_fields_keep_elements() {
    let long = format!("{}, {}", "a".repeat(600), "b".repeat(500));
    let dir = repo(
        "whole",
        WHOLE,
        &[
            (
                "SKILL-1-long.md",
                &format!("Status: Draft\nname: x\ndescription: A{long}\nsummary: A{long}\n"),
            ),
            (
                "SKILL-2-capital.md",
                "Status: Draft\nname: x\ndescription: Reads PDFs, fast\nsummary: Reads PDFs, fast\n",
            ),
        ],
    );
    let (_, v) = check(&dir);
    let found = messages(&v, "SKILL-1-long.md");
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found
            .iter()
            .any(|m| m.starts_with("field 'description' holds 'A")
                && m.contains("1103 characters long, over `max_length` 1024")),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|m| m.starts_with("field 'summary' holds 'bbb")
                && m.contains("does not match `pattern`")),
        "{found:?}"
    );
    assert_eq!(
        messages(&v, "SKILL-2-capital.md"),
        ["field 'summary' holds 'fast', which does not match `pattern` '^[A-Z]' declared in `field_formats.summary` for type 'skill'"]
    );
}
