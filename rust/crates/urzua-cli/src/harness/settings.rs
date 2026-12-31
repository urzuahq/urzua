//! Merging hook entries into an agent's project settings file (`ADR-89`
//! section 2). The file is a person's too, so the merge adds the bundle's
//! entries, keyed by event, matcher and handler, and leaves every other key and
//! entry as written. An entry is urzua's when its command runs
//! `urzua harness hook <adapter> <handler>`, or `urzua harness run <handler>`
//! as an entry of an older bundle did, which is how `update` and `uninstall`
//! find it. An entry that has the key of one of ours and was edited is a conflict:
//! the merge reports it and never guesses.

use super::json::J;

const RUNS: &str = "urzua harness run ";
const HOOK: &str = "urzua harness hook ";

/// One hook entry of the adapter's settings fragment.
#[derive(Debug, Clone)]
pub struct Entry {
    pub event: String,
    pub matcher: Option<String>,
    /// `edit`, `session-start`: the word after `urzua harness run`.
    pub handler: String,
    /// The hook object, as the fragment writes it.
    pub hook: J,
}

impl Entry {
    /// `event|matcher|handler`.
    pub fn key(&self) -> String {
        format!(
            "{}|{}|{}",
            self.event,
            self.matcher.as_deref().unwrap_or(""),
            self.handler
        )
    }

    pub fn hash(&self) -> String {
        super::lock::hash(&self.hook.compact())
    }
}

/// The handler a hook command runs, when it is one of urzua's.
pub fn handler_of(hook: &J) -> Option<String> {
    let command = hook.get("command")?.as_str()?;
    let word = |s: &str| -> String {
        s.chars()
            .take_while(|c| c.is_alphanumeric() || *c == '-')
            .collect()
    };
    let handler = if let Some(at) = command.find(HOOK) {
        let rest = &command[at + HOOK.len()..];
        let adapter = word(rest);
        word(rest[adapter.len()..].trim_start_matches(' '))
    } else {
        let at = command.find(RUNS)?;
        word(&command[at + RUNS.len()..])
    };
    (!handler.is_empty()).then_some(handler)
}

/// The hook commands in `settings` that name one of `retired` (files an older
/// bundle installed and this one does not): an entry of the older bundle that
/// runs a translator from the repository, checked against a pinned sha256.
pub fn commands_naming(settings: &J, retired: &[String]) -> Vec<String> {
    let Some(J::Obj(events)) = settings.get("hooks") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (event, groups) in events {
        let J::Arr(groups) = groups else { continue };
        for group in groups {
            let Some(J::Arr(hooks)) = group.get("hooks") else {
                continue;
            };
            let matcher = group.get("matcher").and_then(J::as_str).unwrap_or("");
            for hook in hooks {
                let command = hook.get("command").and_then(J::as_str).unwrap_or("");
                if let Some(file) = retired.iter().find(|f| command.contains(f.as_str())) {
                    out.push(format!("{event}|{matcher} (runs {file})"));
                }
            }
        }
    }
    out
}

/// What the scripts of the first-generation editor guardrail have in their
/// names (a shell hook and its adapter), which a repository copied by hand
/// before the bundle existed. Wired beside the bundle's own hook, each record
/// edit runs both: a block is raised twice and an override is logged twice.
const LEGACY_SCRIPTS: [&str; 1] = ["record-edit"];

/// The hook commands in `settings` that run a first-generation editor hook.
pub fn legacy_commands(settings: &J) -> Vec<String> {
    let Some(J::Obj(events)) = settings.get("hooks") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (_, groups) in events {
        let J::Arr(groups) = groups else { continue };
        for group in groups {
            let Some(J::Arr(hooks)) = group.get("hooks") else {
                continue;
            };
            for hook in hooks {
                if let Some(command) = hook.get("command").and_then(J::as_str) {
                    if LEGACY_SCRIPTS.iter().any(|s| command.contains(s))
                        && !out.contains(&command.to_string())
                    {
                        out.push(command.to_string());
                    }
                }
            }
        }
    }
    out
}

/// The warning that names those commands and says what to remove.
pub fn legacy_warning(file: &str, commands: &[String]) -> String {
    format!(
        "{file} still wires a hand-copied first-generation editor hook ({}) beside the bundle's: every record edit runs both, so a block is raised twice and an override is logged twice; remove those entries (and delete the copied scripts) so only `urzua harness run edit` judges",
        commands.join(", ")
    )
}

/// The program the harness moves to (`ADR-109`), whose edit entry holds urzua's
/// own command as its fallback.
const KIT: &str = "agent-harness-kit";

/// The state of an edit entry that is the kit's, with urzua's own as the fallback.
pub const HANDED_OVER: &str = "handed-over";

/// What that state means, for the report.
pub const HANDED_OVER_DETAIL: &str =
    "agent-harness-kit decides on each edit, and urzua's own hook command is its fallback";

/// What each known version of the kit prints before urzua's command: `<adapter>` is
/// the adapter's name and `<seconds>` when the entry stops a kit that hangs. Only
/// these texts are accepted, since any other could end or answer before the kit or
/// the fallback judges the edit (`SPEC-24` says who adds one).
const KIT_FORMS: [&str; 2] = [
    // 0.2.0
    r#"set +aeu; unset ahk_in ahk_out; unset -f cat printf 2>/dev/null; ahk_in=$(\cat); if ahk_out=$(\printf '%s' "$ahk_in" | agent-harness-kit hook <adapter> edit); then case $ahk_out in '{}'|'{"hookSpecificOutput": {"hookEventName": "'*'}}'|'{"systemMessage": "'*'}') \printf '%s\n' "$ahk_out"; exit 0;; esac; fi; \printf '%s' "$ahk_in" "#,
    // The version after it, printed at e0e6c95c.
    r#"set +aeu; unset ahk_in ahk_out; unset -f cat printf sleep kill 2>/dev/null; ahk_in=$(\cat); if ahk_out=$(\printf '%s' "$ahk_in" | { agent-harness-kit hook <adapter> edit <&3 & set -- $!; (ahk_n=0; while sleep 1 && kill -0 $1; do ahk_n=$((ahk_n+1)); [ $ahk_n -lt <seconds> ] || kill -9 $1; done) </dev/null >/dev/null 2>&1 3<&- & wait $1; exit; } 3<&0); then case $ahk_out in '{}'|'{"hookSpecificOutput": {"hookEventName": "'*'}}'|'{"systemMessage": "'*'}') \printf '%s\n' "$ahk_out"; exit 0;; esac; fi; \printf '%s' "$ahk_in" "#,
];

/// Whether `before` is `form` for `adapter`, its seconds a whole number below `limit`.
fn is_form(before: &str, form: &str, adapter: &str, limit: u64) -> bool {
    let form = form.replace("<adapter>", adapter);
    let Some((head, tail)) = form.split_once("<seconds>") else {
        return before == form;
    };
    before
        .strip_prefix(head)
        .and_then(|rest| rest.strip_suffix(tail))
        .filter(|n| n.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|n| n.parse::<u64>().ok())
        .is_some_and(|n| n < limit)
}

/// Whether `hook`, which stands in the place of the edit entry `ours`, is the one a
/// known version of the kit prints. `None`: it does not name the kit. `Err`: it does
/// and is not, with the step that puts it right.
pub fn handover(hook: &J, ours: &Entry) -> Option<Result<(), String>> {
    if ours.handler != "edit" {
        return None;
    }
    let command = hook.get("command")?.as_str()?;
    let own = ours.hook.get("command")?.as_str()?;
    let adapter: String = own[own.find(HOOK)? + HOOK.len()..]
        .chars()
        .take_while(|c| !c.is_whitespace())
        .collect();
    if !command.contains(KIT) {
        return None;
    }
    let seconds = |h: &J| match h.get("timeout") {
        Some(J::Num(n)) => n.parse::<u64>().ok(),
        _ => None,
    };
    let one = seconds(&ours.hook)?;
    let why = match command.strip_suffix(&format!("| {{ {own}; }}")) {
        None => "its fallback is not the hook command of this urzua",
        Some(before) if !KIT_FORMS.iter().any(|f| is_form(before, f, &adapter, one)) => {
            "the text before its fallback is not what a version of it that this urzua knows prints"
        }
        Some(_) if !only_a_timed_command(hook) => {
            "it is not a plain command hook with a timeout, each once, and nothing else"
        }
        Some(_) if one.checked_mul(2) != seconds(hook) => {
            "its timeout is not twice that of urzua's hook"
        }
        Some(_) => return Some(Ok(())),
    };
    Some(Err(format!(
        "the edit entry calls {KIT}, but {why}: run `{KIT} settings {adapter}` in this repository and put the entry it prints in its place (update {KIT} first if that entry is the same, or update urzua, if {KIT} is newer than it)"
    )))
}

/// The three members, each once: of a doubled one this parser reads the first and
/// the host may read the last.
fn only_a_timed_command(hook: &J) -> bool {
    let J::Obj(members) = hook else {
        return false;
    };
    let mut keys: Vec<&str> = members.iter().map(|(k, _)| k.as_str()).collect();
    keys.sort_unstable();
    keys == ["command", "timeout", "type"]
        && hook.get("type").and_then(J::as_str) == Some("command")
}

/// The entries a fragment holds, or why it is not a fragment.
pub fn entries(fragment: &J) -> Result<Vec<Entry>, String> {
    let J::Obj(events) = fragment.get("hooks").ok_or("the fragment has no `hooks`")? else {
        return Err("the fragment's `hooks` is not an object".into());
    };
    let mut out = Vec::new();
    for (event, groups) in events {
        let J::Arr(groups) = groups else {
            return Err(format!("the fragment's `hooks.{event}` is not a list"));
        };
        for group in groups {
            let matcher = group.get("matcher").and_then(J::as_str).map(str::to_string);
            let Some(J::Arr(hooks)) = group.get("hooks") else {
                return Err(format!("a `hooks.{event}` group has no `hooks` list"));
            };
            for hook in hooks {
                let handler = handler_of(hook).ok_or_else(|| {
                    format!("a `hooks.{event}` entry does not run `{}`", HOOK.trim_end())
                })?;
                out.push(Entry {
                    event: event.clone(),
                    matcher: matcher.clone(),
                    handler,
                    hook: hook.clone(),
                });
            }
        }
    }
    Ok(out)
}

fn groups_mut<'a>(settings: &'a mut J, event: &str) -> Option<&'a mut Vec<J>> {
    match settings.get_mut("hooks")?.get_mut(event)? {
        J::Arr(groups) => Some(groups),
        _ => None,
    }
}

fn matches(group: &J, matcher: &Option<String>) -> bool {
    group.get("matcher").and_then(J::as_str).map(str::to_string) == *matcher
}

/// The hook of `entry`'s key as it stands in `settings`.
pub fn find<'a>(
    settings: &'a J,
    event: &str,
    matcher: &Option<String>,
    handler: &str,
) -> Option<&'a J> {
    let J::Arr(groups) = settings.get("hooks")?.get(event)? else {
        return None;
    };
    groups
        .iter()
        .filter(|g| matches(g, matcher))
        .filter_map(|g| match g.get("hooks") {
            Some(J::Arr(hooks)) => Some(hooks),
            _ => None,
        })
        .flatten()
        .find(|h| handler_of(h).as_deref() == Some(handler))
}

/// `handover` of the entry that stands in `settings` in the place of `ours`.
pub fn handover_in(settings: &J, ours: &Entry) -> Option<Result<(), String>> {
    let hook = find(settings, &ours.event, &ours.matcher, &ours.handler)?;
    handover(hook, ours)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Merged {
    Added,
    Unchanged,
    /// An entry with this key exists and differs from ours.
    Edited,
}

/// What merging `entry` would do, without doing it.
pub fn plan(settings: &J, entry: &Entry) -> Result<Merged, String> {
    check_shape(settings, &entry.event)?;
    Ok(
        match find(settings, &entry.event, &entry.matcher, &entry.handler) {
            None => Merged::Added,
            Some(existing) if *existing == entry.hook => Merged::Unchanged,
            Some(_) => Merged::Edited,
        },
    )
}

fn check_shape(settings: &J, event: &str) -> Result<(), String> {
    if !matches!(settings, J::Obj(_)) {
        return Err("the settings file is not a JSON object".into());
    }
    match settings.get("hooks") {
        None => Ok(()),
        Some(J::Obj(_)) => match settings.get("hooks").and_then(|h| h.get(event)) {
            None | Some(J::Arr(_)) => Ok(()),
            Some(_) => Err(format!(
                "`hooks.{event}` in the settings file is not a list"
            )),
        },
        Some(_) => Err("`hooks` in the settings file is not an object".into()),
    }
}

/// Adds the entry when no entry has its key. An existing entry is left as it is
/// (`Unchanged` when identical, `Edited` when not).
pub fn add(settings: &mut J, entry: &Entry) -> Result<Merged, String> {
    let planned = plan(settings, entry)?;
    if planned != Merged::Added {
        return Ok(planned);
    }
    if settings.get("hooks").is_none() {
        settings.set("hooks", J::Obj(Vec::new()));
    }
    if settings
        .get("hooks")
        .and_then(|h| h.get(&entry.event))
        .is_none()
    {
        settings
            .get_mut("hooks")
            .expect("hooks was just set")
            .set(&entry.event, J::Arr(Vec::new()));
    }
    let groups = groups_mut(settings, &entry.event).expect("the event list exists");
    match groups.iter_mut().find(|g| matches(g, &entry.matcher)) {
        Some(group) => match group.get_mut("hooks") {
            Some(J::Arr(hooks)) => hooks.push(entry.hook.clone()),
            _ => group.set("hooks", J::Arr(vec![entry.hook.clone()])),
        },
        None => {
            let mut group = J::Obj(Vec::new());
            if let Some(m) = &entry.matcher {
                group.set("matcher", J::Str(m.clone()));
            }
            group.set("hooks", J::Arr(vec![entry.hook.clone()]));
            groups.push(group);
        }
    }
    Ok(Merged::Added)
}

/// Overwrites the entry with `entry`'s key by ours (an update), adding it when absent.
pub fn replace(settings: &mut J, entry: &Entry) -> Result<(), String> {
    check_shape(settings, &entry.event)?;
    if let Some(groups) = groups_mut(settings, &entry.event) {
        for group in groups.iter_mut().filter(|g| matches(g, &entry.matcher)) {
            if let Some(J::Arr(hooks)) = group.get_mut("hooks") {
                if let Some(h) = hooks
                    .iter_mut()
                    .find(|h| handler_of(h).as_deref() == Some(entry.handler.as_str()))
                {
                    *h = entry.hook.clone();
                    return Ok(());
                }
            }
        }
    }
    add(settings, entry).map(|_| ())
}

/// Removes the entry with this key, and the group, event and `hooks` object it
/// leaves empty. Nothing else is touched.
pub fn remove(settings: &mut J, event: &str, matcher: &Option<String>, handler: &str) {
    let Some(groups) = groups_mut(settings, event) else {
        return;
    };
    for group in groups.iter_mut().filter(|g| matches(g, matcher)) {
        if let Some(J::Arr(hooks)) = group.get_mut("hooks") {
            hooks.retain(|h| handler_of(h).as_deref() != Some(handler));
        }
    }
    groups.retain(|g| {
        !(matches(g, matcher)
            && matches!(g.get("hooks"), Some(J::Arr(h)) if h.is_empty())
            && only_matcher_and_hooks(g))
    });
    if groups.is_empty() {
        settings
            .get_mut("hooks")
            .expect("hooks exists")
            .remove(event);
    }
    if settings.get("hooks").is_some_and(J::is_empty_container) {
        settings.remove("hooks");
    }
}

/// A group is ours to delete only when it holds nothing but `matcher` and `hooks`.
fn only_matcher_and_hooks(group: &J) -> bool {
    match group {
        J::Obj(members) => members.iter().all(|(k, _)| k == "matcher" || k == "hooks"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::json::parse;

    const FRAGMENT: &str = r#"{"hooks":{"PreToolUse":[{"matcher":"Write|Edit","hooks":[{"type":"command","command":"x urzua harness run edit"}]}],"SessionStart":[{"hooks":[{"type":"command","command":"y urzua harness run session-start"}]}]}}"#;

    fn entries_of(f: &str) -> Vec<Entry> {
        entries(&parse(f).unwrap()).unwrap()
    }

    #[test]
    fn a_fragment_yields_one_keyed_entry_per_hook() {
        let e = entries_of(FRAGMENT);
        let keys: Vec<String> = e.iter().map(Entry::key).collect();
        assert_eq!(
            keys,
            ["PreToolUse|Write|Edit|edit", "SessionStart||session-start"]
        );
        assert!(
            entries(&parse(r#"{"hooks":{"E":[{"hooks":[{"command":"other"}]}]}}"#).unwrap())
                .is_err()
        );
    }

    #[test]
    fn merging_into_nothing_builds_the_structure_and_a_second_merge_changes_nothing() {
        let mut s = parse("{}").unwrap();
        for e in entries_of(FRAGMENT) {
            assert_eq!(add(&mut s, &e).unwrap(), Merged::Added);
        }
        let once = s.pretty();
        for e in entries_of(FRAGMENT) {
            assert_eq!(add(&mut s, &e).unwrap(), Merged::Unchanged);
        }
        assert_eq!(s.pretty(), once);
    }

    #[test]
    fn every_other_key_and_entry_is_left_as_written() {
        let person = "{\n  \"model\": \"x\",\n  \"hooks\": {\n    \"PreToolUse\": [\n      {\n        \"matcher\": \"Write|Edit\",\n        \"hooks\": [\n          {\n            \"type\": \"command\",\n            \"command\": \"mine\"\n          }\n        ]\n      }\n    ],\n    \"Stop\": []\n  },\n  \"env\": {\n    \"A\": \"1\"\n  }\n}";
        let mut s = parse(person).unwrap();
        assert_eq!(s.pretty(), person, "the fixture is canonical");
        for e in entries_of(FRAGMENT) {
            add(&mut s, &e).unwrap();
        }
        // Ours joins the group with the same matcher; the person's hook is first.
        let merged = s.pretty();
        assert!(merged.contains("\"command\": \"mine\""));
        assert!(
            merged.contains("\"Stop\": []") && merged.contains("\"env\": {\n    \"A\": \"1\"\n  }")
        );
        assert!(merged.find("\"mine\"").unwrap() < merged.find("urzua harness run edit").unwrap());
        // Removing ours restores the file byte for byte.
        for e in entries_of(FRAGMENT) {
            remove(&mut s, &e.event, &e.matcher, &e.handler);
        }
        assert_eq!(s.pretty(), person);
    }

    #[test]
    fn an_edited_entry_with_our_key_is_a_conflict_not_overwritten() {
        let mut s = parse(
            r#"{"hooks":{"PreToolUse":[{"matcher":"Write|Edit","hooks":[{"type":"command","command":"edited urzua harness run edit"}]}]}}"#,
        )
        .unwrap();
        let before = s.pretty();
        let e = &entries_of(FRAGMENT)[0];
        assert_eq!(add(&mut s, e).unwrap(), Merged::Edited);
        assert_eq!(s.pretty(), before);
        replace(&mut s, e).unwrap();
        assert!(s.pretty().contains("x urzua harness run edit"));
    }

    #[test]
    fn a_settings_file_of_the_wrong_shape_is_refused() {
        let e = &entries_of(FRAGMENT)[0];
        for bad in [r#"[]"#, r#"{"hooks":[]}"#, r#"{"hooks":{"PreToolUse":{}}}"#] {
            assert!(plan(&parse(bad).unwrap(), e).is_err(), "{bad}");
        }
    }
}
