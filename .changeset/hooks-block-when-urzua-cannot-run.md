---
default: minor
closes: []
---

A git hook that cannot get a verdict from urzua now stops the commit or push. The hooks `urzua hooks install` writes (the managed block, the one-line form it offers, and the pre-commit framework's `entry`) exit 2 when urzua is not installed, cannot start, is a release without `hooks run`, the configuration does not load, or the check ends without a report, and print one `not-run` report and nothing else, carrying `schema_version` as urzua's own reports do. A blocking run prints urzua's report alone and exits 1; a clean run prints nothing (the report with `hooks.print_success: true`). Run `urzua hooks install` again to rewrite a block an older release wrote; `urzua hooks status` reports it `stale-block`.

`hooks.on_not_run` and `URZUA_HOOKS_ON_NOT_RUN` are removed with no replacement: a configuration that still names `hooks.on_not_run` no longer loads. Upgrade in this order: delete the key and run `urzua hooks install` again, then upgrade the binary. A block an older release wrote under `on_not_run: warn` lets a commit through on any exit but 1 and 3, so with the key still in place the upgraded binary's configuration error (exit 2) lets every commit through unchecked. `git commit --no-verify` remains git's own way past a hook.

Without urzua, the agent editor hook now refuses every edit in a session a `.urzua/config.yaml` governs (found at or above the session's directory, `CLAUDE_PROJECT_DIR`, or an absolute path the call names), with the `not-run` report as the refusal's reason, even where the configuration lets an unjudged edit through. A session with no configuration stays silent. The post-command check states what it cannot judge as the `not-run` report. Run `urzua harness update` to rewrite the installed hook commands.
