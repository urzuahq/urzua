//! `urzua init --types X` where a configuration exists and declares none of the
//! selected types (`MILE-442`, SPEC-5): the types and the rules that judge only
//! them are inserted into the file as text, and every other line stays as it is.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use urzua_core::config::Config;
use urzua_core::harness::{limits::SYMLINK_HOPS, Limits};
use urzua_core::report::{
    CouldNotRun, DetailValue, FailureKind, Notice, NoticeSeverity, ReportStatus,
};
use yaml_serde::{Mapping, Value};

use crate::commands::init::{
    proposed_rules_mapping, InitContext, InitReport, ProposedRecordType, NOTICE_INIT_SCAN,
};
use crate::commands::init_greenfield::{
    all_writable, declared, governs_no_record, no_suppression_notice, raise_defect_rules,
    sequencing_config, supersession_pair, template_path, type_mapping, unclassified_notice,
    write_directories, write_templates, Profile,
};
use crate::emit;
use crate::repo_path;

type Layouts = [(&'static Profile, PathBuf)];

/// A configuration that loads, and its text.
pub(crate) struct Existing {
    text: String,
    config: Config,
}

/// The existing configuration, when it loads and declares none of `profiles`.
pub(crate) fn existing_without(ctx: &InitContext, profiles: &[&Profile]) -> Option<Existing> {
    if !ctx.config_exists {
        return None;
    }
    let text = std::fs::read_to_string(ctx.config_path).ok()?;
    let config = urzua_core::config::parse(&text).ok()?;
    (!profiles
        .iter()
        .any(|p| config.record_types.contains_key(p.name)))
    .then_some(Existing { text, config })
}

/// Why the configuration at `path` cannot be read or does not load.
pub(crate) fn load_error(path: &Path) -> Option<String> {
    let shown = path.display();
    match std::fs::read_to_string(path) {
        Err(e) => Some(format!("{shown} could not be read: {e}")),
        Ok(text) => urzua_core::config::parse(&text)
            .err()
            .map(|e| format!("{shown} does not load: {e}")),
    }
}

/// Why `--types` changes nothing in the configuration that exists, and what to
/// do: it cannot be read, or declares some of `profiles`.
pub(crate) fn left_as_it_is(
    ctx: &InitContext,
    profiles: &[&Profile],
    dir: Option<&Path>,
) -> CouldNotRun {
    if let Some(why) = load_error(ctx.config_path) {
        return CouldNotRun::new(
            FailureKind::Config,
            format!("{why}. It was left as it is; correct the file, then run this again"),
        );
    }
    let config = std::fs::read_to_string(ctx.config_path)
        .ok()
        .and_then(|text| urzua_core::config::parse(&text).ok());
    let (held, missing): (Vec<&str>, Vec<&str>) =
        profiles.iter().map(|p| p.name).partition(|name| {
            config
                .as_ref()
                .is_some_and(|c| c.record_types.contains_key(*name))
        });
    let why = format!(
        "{} already declares the type(s) {}, and init never changes a type that is declared, so it was left as it is. To change one, edit its entry under `record_types`",
        ctx.config_path.display(),
        held.join(", "),
    );
    if missing.is_empty() {
        return CouldNotRun::new(FailureKind::Environment, why);
    }
    let mut argv = add_argv(
        &missing.join(","),
        ctx.explicit_config.then_some(ctx.config_path),
    );
    if let Some(dir) = dir {
        argv.extend(["--dir".to_string(), dir.to_string_lossy().to_string()]);
    }
    let command = urzua_core::report::shell_command(&argv);
    CouldNotRun::new(
        FailureKind::Environment,
        format!("{why}; to add the other(s), run `{command}`"),
    )
    .with_next_action(
        argv,
        "adds only the types the configuration does not declare",
    )
}

/// The command that adds `types` to the configuration at `config`, or the
/// default one.
pub(crate) fn add_argv(types: &str, config: Option<&Path>) -> Vec<String> {
    let mut argv: Vec<String> = ["urzua", "init", "--types", types]
        .map(str::to_string)
        .to_vec();
    if let Some(path) = config {
        argv.push("--config".to_string());
        argv.push(path.to_string_lossy().to_string());
    }
    argv
}

/// The file with the types and rules inserted, and what was inserted.
struct Added {
    text: String,
    config: Config,
    rules: Vec<String>,
}

pub(crate) fn run(
    ctx: &InitContext,
    existing: &Existing,
    layouts: &Layouts,
    proposed: Vec<ProposedRecordType>,
) -> ExitCode {
    let added = match refusal(ctx, existing, layouts)
        .map_or(Ok(()), Err)
        .and_then(|()| add(ctx, existing, layouts, &proposed))
    {
        Ok(added) => added,
        Err(why) => {
            return emit(&CouldNotRun::new(
                FailureKind::Environment,
                format!(
                    "{} was left as it is: {why}. To add it by hand, put this under `record_types:`\n{}",
                    ctx.config_path.display(),
                    by_hand(layouts)
                ),
            ))
        }
    };
    let profiles: Vec<&'static Profile> = layouts.iter().map(|(p, _)| *p).collect();
    let written = write_templates(ctx.repo_root, &profiles, ctx.dry_run).and_then(|templates| {
        let directories = write_directories(ctx.repo_root, layouts, ctx.dry_run)?;
        if !ctx.dry_run {
            crate::commands::init::write_config(
                ctx.repo_root,
                ctx.config_path,
                ctx.explicit_config,
                &added.text,
            )?;
        }
        Ok((templates, directories))
    });
    let (templates, directories) = match written {
        Ok(pair) => pair,
        Err(why) => return emit(&CouldNotRun::new(FailureKind::Environment, why)),
    };
    let covered: Vec<PathBuf> = added
        .config
        .record_types
        .values()
        .flat_map(|t| t.all_dirs().map(PathBuf::from))
        .collect();
    let mut notices = vec![added_notice(ctx, &profiles, &added.rules)];
    notices.extend(unclassified_notice(ctx.discovered, &covered));
    notices.extend(no_suppression_notice(ctx, &added.config));
    emit(&InitReport {
        status: ReportStatus::Ok,
        dry_run: ctx.dry_run,
        config_path: ctx.relative_config_path(),
        proposed,
        written: !ctx.dry_run,
        config_yaml: ctx.dry_run.then_some(added.text),
        templates,
        directories,
        notices,
    })
}

fn added_notice(ctx: &InitContext, profiles: &[&Profile], rules: &[String]) -> Notice {
    let types: Vec<String> = profiles.iter().map(|p| p.name.to_string()).collect();
    let verb = if ctx.dry_run { "would gain" } else { "gained" };
    let mut notice = Notice::new(
        NoticeSeverity::Info,
        NOTICE_INIT_SCAN,
        format!(
            "{} {verb} the type(s) {} and the rule(s) that judge only them: {}; every other line is unchanged, and a rule that would also judge a type already there is yours to enable",
            ctx.config_path.display(),
            types.join(", "),
            if rules.is_empty() { "none".to_string() } else { rules.join(", ") }
        ),
    );
    notice.detail = Some(BTreeMap::from([
        ("types".to_string(), DetailValue::List(types)),
        ("rules".to_string(), DetailValue::List(rules.to_vec())),
    ]));
    notice
}

/// Why these types cannot be added to this configuration, before any text is
/// built.
fn refusal(ctx: &InitContext, existing: &Existing, layouts: &Layouts) -> Option<String> {
    for (p, _) in layouts {
        if p.structure.superseded.is_some() || p.structure.sequencing.is_some() {
            return Some(format!(
                "the type '{}' also needs an entry under `relation_pairs`, which init writes only into a new configuration",
                p.name
            ));
        }
        let held = existing.config.suppression_type();
        if !p.structure.suppression.is_empty() && existing.config.record_types.contains_key(held) {
            return Some(format!(
                "the type '{held}' already holds waivers, and a configuration has one such type"
            ));
        }
    }
    let in_repo = layouts
        .iter()
        .flat_map(|(p, dir)| [template_path(p), dir.join(".gitkeep")])
        .map(|rel| ctx.repo_root.join(rel));
    let authority = existing.config.authority.as_ref();
    std::iter::once(ctx.config_path.to_path_buf())
        .chain(in_repo)
        .flat_map(|path| names_written(ctx.repo_root, &path))
        .find_map(|rel| urzua_core::authority::path_gate_refusal(authority, &rel, None))
        .or_else(|| all_writable(ctx, layouts, true).err())
}

/// The names a gate is asked about for a write to `path`: as given, and as the
/// file its links lead to, whether or not that exists yet.
fn names_written(root: &Path, path: &Path) -> Vec<PathBuf> {
    let mut names = repo_path::names(root, path);
    let hops = Limits::default().get_usize(SYMLINK_HOPS);
    let real = std::env::current_dir()
        .ok()
        .and_then(|cwd| repo_path::follow(&cwd.join(path), hops))
        .and_then(|real| repo_path::enter(root, &real));
    names.extend(real.filter(|r| !names.contains(r)));
    names
}

/// What a person pastes: each type's entry, and the pair it needs.
fn by_hand(layouts: &Layouts) -> String {
    let mut out = String::new();
    for (p, dir) in layouts {
        out.push_str(&entry_text(
            p.name,
            Value::Mapping(type_mapping(p, dir)),
            2,
            "\n",
        ));
    }
    let replaceable: Vec<&str> = layouts
        .iter()
        .filter(|(p, _)| p.structure.superseded.is_some())
        .map(|(p, _)| p.name)
        .collect();
    let sequencing = layouts.iter().find_map(|(p, _)| p.structure.sequencing);
    if !replaceable.is_empty() || sequencing.is_some() {
        out.push_str("and this at the top level\nrelation_pairs:\n");
    }
    if !replaceable.is_empty() {
        out.push_str(&supersession_pair(&replaceable));
    }
    if let Some((forward, inverse)) = sequencing {
        out.push_str(&sequencing_config(forward, inverse));
    }
    out
}

fn add(
    ctx: &InitContext,
    existing: &Existing,
    layouts: &Layouts,
    proposed: &[ProposedRecordType],
) -> Result<Added, String> {
    let mut want: Value = yaml_serde::from_str(&existing.text).map_err(|e| e.to_string())?;
    let mut text = existing.text.clone();
    for (p, dir) in layouts {
        let entry = Value::Mapping(type_mapping(p, dir));
        text = insert(&text, &mut want, "record_types", p.name, entry)?;
    }
    let with_types = urzua_core::config::parse(&text)
        .map_err(|e| format!("with the type added it would not load ({e})"))?;
    let fresh = governs_no_record(ctx.repo_root, &with_types, ctx.discovered);
    let mut rules = Vec::new();
    for (rule, level) in rules_for(layouts, proposed, &with_types, fresh) {
        text = insert(&text, &mut want, "rules", &rule, level)?;
        rules.push(rule);
    }
    let got: Value = yaml_serde::from_str(&text).map_err(|e| e.to_string())?;
    if got != want {
        return Err("init could not place the entry without changing something else".to_string());
    }
    let config = urzua_core::config::parse(&text)
        .map_err(|e| format!("with the type added it would not load ({e})"))?;
    Ok(Added {
        text,
        config,
        rules,
    })
}

/// The rules a new configuration would carry for these types, less any the file
/// already names and any that would also judge a type already there.
fn rules_for(
    layouts: &Layouts,
    proposed: &[ProposedRecordType],
    config: &Config,
    fresh: bool,
) -> Vec<(String, Value)> {
    let profiles: Vec<&Profile> = layouts.iter().map(|(p, _)| *p).collect();
    let mut rules: Mapping = proposed_rules_mapping(proposed, &declared(&profiles));
    if fresh {
        raise_defect_rules(&mut rules);
    }
    rules
        .into_iter()
        .filter_map(|(rule, level)| Some((rule.as_str()?.to_string(), level)))
        .filter(|(rule, _)| !config.rules.contains_key(rule.as_str()))
        .filter(|(rule, _)| {
            urzua_core::rules::rule_def(rule).is_some_and(|def| {
                let judged = urzua_core::rules::judged_types(config, def);
                def.reads_declaration.is_some()
                    && !judged.is_empty()
                    && judged
                        .iter()
                        .all(|t| profiles.iter().any(|p| p.name == t.record_type))
            })
        })
        .collect()
}

fn entry_text(name: &str, value: Value, indent: usize, eol: &str) -> String {
    let entry = Mapping::from_iter([(Value::from(name), value)]);
    let yaml = yaml_serde::to_string(&Value::Mapping(entry))
        .expect("an entry built from strings serializes");
    yaml.lines()
        .map(|line| format!("{}{line}{eol}", " ".repeat(indent)))
        .collect()
}

/// `text` with `name: value` as the last entry of the top-level mapping `key`,
/// and the same entry put into `want`, which the caller compares the result to.
fn insert(
    text: &str,
    want: &mut Value,
    key: &str,
    name: &str,
    value: Value,
) -> Result<String, String> {
    let root = want
        .as_mapping_mut()
        .ok_or("the configuration is not a mapping")?;
    let section = root
        .entry(Value::from(key))
        .or_insert_with(|| Value::Mapping(Mapping::new()));
    if section.is_null() {
        *section = Value::Mapping(Mapping::new());
    }
    section
        .as_mapping_mut()
        .ok_or_else(|| format!("`{key}` is not a mapping"))?
        .insert(Value::from(name), value.clone());

    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_string).collect();
    if let Some(last) = lines.last_mut().filter(|l| !l.ends_with('\n')) {
        last.push_str(eol);
    }
    let Some(at) = lines
        .iter()
        .position(|l| l.strip_prefix(key).is_some_and(|r| r.starts_with(':')))
    else {
        lines.push(format!("{key}:{eol}"));
        lines.push(entry_text(name, value, 2, eol));
        return Ok(lines.concat());
    };
    let rest = lines[at][key.len() + 1..].trim();
    if let Some(comment) = rest.strip_prefix("{}") {
        lines[at] = format!("{key}:{comment}{eol}");
    } else if !rest.is_empty() && !rest.starts_with('#') {
        return Err(format!(
            "`{key}` is written on one line, where init does not insert"
        ));
    }
    let (after, indent) = last_entry(&lines, at);
    lines.insert(after, entry_text(name, value, indent, eol));
    Ok(lines.concat())
}

/// The line after the last one of the block opened at `at`, and the indent of
/// its entries. A comment below the block but outside its indent belongs to
/// what follows.
fn last_entry(lines: &[String], at: usize) -> (usize, usize) {
    let indent_of = |l: &str| l.len() - l.trim_start_matches(' ').len();
    let mut indent = None;
    let mut after = at + 1;
    for (i, line) in lines.iter().enumerate().skip(at + 1) {
        let body = line.trim();
        if body.is_empty() {
            continue;
        }
        let here = indent_of(line);
        let comment = body.starts_with('#');
        if here == 0 && !comment {
            break;
        }
        if indent.is_none() && !comment {
            indent = Some(here);
        }
        if indent.is_some_and(|n| here >= n) {
            after = i + 1;
        }
    }
    (after, indent.unwrap_or(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inserted(text: &str) -> String {
        let mut want: Value = yaml_serde::from_str(text).unwrap();
        let out = insert(text, &mut want, "rules", "a.b", Value::from("warn")).unwrap();
        assert_eq!(yaml_serde::from_str::<Value>(&out).unwrap(), want, "{out}");
        out
    }

    #[test]
    fn an_entry_goes_last_in_its_block_whatever_surrounds_it() {
        for (text, expected) in [
            ("x: 1", "x: 1\nrules:\n  a.b: warn\n"),
            (
                "rules: {}  # none\nx: 1\n",
                "rules:  # none\n  a.b: warn\nx: 1\n",
            ),
            ("rules:\nx: 1\n", "rules:\n  a.b: warn\nx: 1\n"),
            (
                "rules:\n    c: off\n    # of c\n\n# of x\nx: 1\n",
                "rules:\n    c: off\n    # of c\n    a.b: warn\n\n# of x\nx: 1\n",
            ),
            (
                "rules:\r\n  c: off\r\nx: 1\r\n",
                "rules:\r\n  c: off\r\n  a.b: warn\r\nx: 1\r\n",
            ),
        ] {
            assert_eq!(inserted(text), expected);
        }
    }

    #[test]
    fn a_block_written_on_one_line_is_not_guessed_at() {
        let mut want: Value = yaml_serde::from_str("rules: {c: off}").unwrap();
        let out = insert(
            "rules: {c: off}\n",
            &mut want,
            "rules",
            "a.b",
            Value::from("warn"),
        );
        assert!(out.unwrap_err().contains("one line"));
    }
}
