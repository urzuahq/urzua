//! The hook commands this adapter registers, in the repository's settings file
//! (`urzua harness install`) and in the plugin's hooks file alike: both are
//! rendered from the one settings fragment, so they cannot drift.

/// The configurations that govern the session, found without the binary: from
/// `CLAUDE_PROJECT_DIR` and from the working directory, each resolved to its
/// physical path first (a symlinked session directory is the directory it
/// points to), the nearest `.urzua/config.yaml` at or above it. `found` is set
/// when either finds one. The walk ends at the root whatever `dirname` returns
/// there (busybox gives `//` for `//`), so it always terminates; nothing it
/// reads comes from the payload.
///
const FIND_CONFIG: &str = r##"found=""; for s in "${CLAUDE_PROJECT_DIR:-}" "$PWD"; do [ -n "$s" ] || continue; d=$(cd "$s" 2>/dev/null && pwd -P); [ -n "$d" ] || d=$s; while [ -n "$d" ]; do if [ -e "$d/.urzua/config.yaml" ]; then found=1; break; fi; n=$(dirname "$d"); [ "$n" = "$d" ] && break; d=$n; done; done; "##;

const FIX: &str = "Install urzua (https://github.com/urzuahq/urzua/blob/main/docs/reference/install.md), then run: urzua harness status";

/// The hook command for `event`, or `None` for an event this adapter has no
/// hook for.
///
/// It runs `urzua harness hook claude-code <event>`, which reads the event on
/// stdin and exits 0 with its whole answer on stdout. Its stdout is captured
/// and printed only when it exits 0, so a failed run can never leave half an
/// answer in front of the fallback's. The fallback runs when the binary did not
/// answer: urzua is not on PATH (127), it is a release without `harness hook`
/// (exit 2 from its argument parser), or it was killed. Then nothing judged the
/// call, and nothing can load the configuration or read the payload, so the
/// fallback decides from the session alone. With no `.urzua/config.yaml` at or
/// above the session's directory nothing is governed and every hook exits
/// quietly. With one, an edit goes through with the agent CLI contract's
/// `not-run` report (`ADR-114` item 1): a hook that cannot run urzua reports
/// and does not block, and CI's gate still judges the change. The
/// post-command and session-start hooks only ever report. `$w` holds no quote
/// or backslash, so it is safe inside the JSON.
pub fn hook_command(event: &str) -> Option<String> {
    let find_only = FIND_CONFIG;
    let report = crate::commands::hooks::not_run_report(
        "urzua harness: the editor hook could NOT run (WHY), so this edit was NOT judged and goes ahead; CI will judge the change. Install or upgrade urzua, then run: urzua harness status",
    )
    .replace('\\', "\\\\")
    .replace('"', "\\\"")
    .replace("WHY", "'\"$w\"'");
    // `command -v` finds the binary without running it, so a missing one
    // writes nothing to stderr. The fallback reads the payload only to drain
    // it, so the host's write never meets a closed pipe.
    let run = format!(
        "if command -v urzua >/dev/null 2>&1 && o=$(urzua harness hook {} {event}); then [ -z \"$o\" ] || printf '%s\\n' \"$o\"; exit 0; else c=$?; fi; cat >/dev/null 2>&1; ",
        super::NAME
    );
    let why = r#"if command -v urzua >/dev/null 2>&1; then w="urzua exited $c: it may be a release older than urzua harness hook"; else w="urzua is not on PATH"; fi; "#;
    let tail = match event {
        "edit" => format!(
            r#"{find_only}[ -n "$found" ] || exit 0; printf '%s\n' '{{"systemMessage":"{report}"}}'; exit 0"#
        ),
        "post-command" => format!(
            r#"{find_only}[ -n "$found" ] || exit 0; printf '%s\n' '{{"systemMessage":"urzua harness: the post-command check could NOT run ('"$w"'). {FIX}"}}'; exit 0"#
        ),
        "session-start" => format!(
            r#"{find_only}[ -n "$found" ] || exit 0; printf '%s\n' '{{"systemMessage":"urzua harness: the session-start check could NOT run ('"$w"'), so no guardrail can judge an edit in this session. {FIX}","hookSpecificOutput":{{"hookEventName":"SessionStart","additionalContext":"urzua harness: urzua could not run ('"$w"'); no edit is judged in this session. {FIX}"}}}}'; exit 0"#
        ),
        // Without the binary no question is marked as asked, so no answer
        // can record an approval: the edit stays refused, and nothing to say.
        "question" | "answer" => "exit 0".to_string(),
        _ => return None,
    };
    Some(format!("{run}{why}{tail}"))
}
