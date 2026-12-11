use super::*;

/// Why `rule` refuses the `types:` option, or `None` when it takes it. Decided
/// by what the rule judges, never per rule: a rule whose findings sit on a
/// loaded record takes it; one that judges the configuration, files that are
/// not records, a diff's paths, the run itself or a type's directory has no
/// record of a type to narrow to, so `types:` there would do nothing.
pub fn types_refusal(rule: &str) -> Option<&'static str> {
    let def = rule_def(rule)?;
    match (def.scope, def.anchor) {
        (Scope::Config, _) => Some("it judges the configuration, not records of a type"),
        (Scope::Files, _) => Some("it judges files that are not records"),
        (Scope::Diff, _) => Some("it judges a diff's changed paths, not records of a type"),
        (Scope::Run, _) => Some("it judges the run's other rules and findings, not records"),
        (Scope::Records, Anchor::Record | Anchor::RecordOrDeclaredFile(_)) => None,
        (Scope::Records, _) => {
            Some("its findings sit on a type's directory or a path, not on a record")
        }
    }
}

/// The notice subject of a `types:` entry naming a type the rule can never
/// judge.
pub const NOTICE_RULE_TYPES_NEVER_JUDGED: &str = "rule-types-never-judged";

/// Each enabled rule's `types:` entries that name a type the rule can never
/// judge however its records are edited, with why. Read from the rule's own
/// answer to which types it judges (`RuleDef::judged_types`), so an entry whose
/// type has no records yet is not reported: a corpus that has not written one
/// is not a configuration that cannot.
pub fn rule_types_never_judged(config: &Config) -> Vec<(&'static str, String, &'static str)> {
    let mut out = Vec::new();
    for (rule, setting) in &config.rules {
        let (Some(types), Some(def)) = (&setting.types, rule_def(rule)) else {
            continue;
        };
        if effective_level(config, def.id) == crate::config::RuleLevel::Off {
            continue;
        }
        let judged = (def.judged_types)(config);
        for name in types {
            if config.record_types.contains_key(name)
                && !judged.iter().any(|j| &j.record_type == name)
            {
                out.push((def.id, name.clone(), NEVER_JUDGED_REASON));
            }
        }
    }
    out
}

const NEVER_JUDGED_REASON: &str = "none of the declarations it reads is on that type, so none of its records is judged (`urzua explain --type` lists the rules that judge a type)";

/// One warning naming every `types:` entry that can never be judged, so the
/// setting is never silently a no-op; nothing when there is none.
pub fn rule_types_notices(config: &Config) -> Vec<Notice> {
    let never = rule_types_never_judged(config);
    if never.is_empty() {
        return Vec::new();
    }
    let entries: Vec<String> = never
        .iter()
        .map(|(rule, record_type, why)| format!("{rule} lists '{record_type}', but {why}"))
        .collect();
    vec![Notice {
        severity: NoticeSeverity::Warning,
        subject: NOTICE_RULE_TYPES_NEVER_JUDGED.to_string(),
        message: format!(
            "a rule's `types:` names a record type the rule never judges, so that entry does nothing: {}",
            entries.join("; ")
        ),
        detail: None,
    }]
}
