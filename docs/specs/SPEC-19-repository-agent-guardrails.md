---
Stable-Id: 01M20SH9CXA18HFPABZJQY795D
Status: Accepted
Date: 2026-09-08
Version: '0.55'
Author: beauwilliams
Subject: 'Repository agent guardrails -- mechanisms that constrain or guide an AI agent working in this repo; today, `AGENTS.md` and the drafting commands in `.claude/commands/`.'
Implements: MILE-36
Parent: —
---
# SPEC-19 — Repository agent guardrails

## Purpose

This spec governs this repository's own agent-guardrail mechanisms — whatever constrains or guides
an AI agent working in this repo, as opposed to `urzua`-the-product's own schema or CLI. **Today
that's exactly one mechanism: `AGENTS.md`.** If a second mechanism is ever added (a CI check
enforcing something `AGENTS.md` states, a second instructions file, a hook), it gets documented here
too, under its own section, rather than spinning up a new spec per mechanism — the same "coherent
feature area" reasoning `ADR-41` already applies to record types, applied here to the different
question of what governs an *agent's* behavior in this repo rather than what governs a *record*.

`AGENTS.md` itself was written directly by
[MILE-36](../milestones/MILE-36-write-agents-md-capturing-this-session-s-practices.md) with no
preceding RFC or ADR, the same "no decision point existed" situation as `doctor` (`SPEC-15`): it was
named as worth writing, not debated into existence. This spec exists to give that already-built
artifact the same governed home every other feature area has, going from the milestone straight to a
spec — skipping the ADR stage is legitimate when, as here, there was no real decision to record
(`RFC-4`'s own "common path, not the only path" already established this).

Distinct from a `spec`-the-record-type instance in one respect: `AGENTS.md` itself is not a governed
record (`urzua check` doesn't validate it — it has no `.urzua/config.yaml` entry, no header, no
`Status`). This spec is the governance layer *about* that file: what belongs in it, how it's
maintained, and a place for `Why` to accumulate as it changes, since `AGENTS.md`'s own prose doesn't
carry a revision log the way a record does.

No `Parent`: this spec doesn't narrow or split off from `SPEC-1` (the v0 CLI's own scope) — its
subject is a different axis entirely (agent behavior, not the product), and its real lineage is
already stated via `Implements: MILE-36`.

## The `AGENTS.md` mechanism: what belongs in it

Its own opening line draws the boundary already: `CONTRIBUTING.md` is the human-facing equivalent;
`AGENTS.md` states what that file doesn't need to. As of this spec's `Version: 0.46`, `AGENTS.md` holds
only what an agent needs every session, in at most 60 lines (a limit the user set), each rule short and
pointing at where its full text lives. Nothing was dropped to fit: every rule's full text moved, word
for word, to one of three homes:

- **`docs/reference/agent-rules.md`** — the full text of every rule `AGENTS.md` states in short form:
  what urzua is and refuses to be, the record-type workflow, the git workflow, the review loop, use the
  tool on itself, verify before trusting, never silently rewrite an Accepted decision, a record's Status
  and who sets it, findings, levels and the editor hook (re-pinning included), don't build speculative
  capability, the harness freeze, don't patch around a finding, and before calling anything done. It
  binds exactly as `AGENTS.md` does.
- **This spec, "Who accepts a record in this repository, and the accepted risk"** — the `authority`
  table as this repository configures it, the narrowed edit-time refusal and the accepted-risk list.
- **`docs/reference/mcp.md`, "Reading records over MCP in this repository"** — the optional MCP
  paragraph.

`AGENTS.md` itself keeps seven short sections, grouped by what kind of guardrail they are:

- **What urzua is, and what it refuses to be** — the tool's own founding constraints, restated from
  `SPEC-1` so an agent has the project's actual engineering goals in view, not just process rules:
  config-driven over hardcoded, no silent no-op, three distinct field states, structural presence is
  not content-scope correctness, replacement (not coexistence) as the real success bar.
- **The record-type workflow** — the seven types and the spec that defines each, what each is for,
  and the "use the tool on itself" rules: track multi-step work as a `milestone`/`bug` via `urzua new`,
  not scratch notes; offer the drafting commands; `urzua new`'s assigned number is provisional, not
  reserved (`MILE-89`); check declared config before hand-writing a header or field.
- **Git workflow and the review loop** — never commit directly to `main`; branch from an up-to-date
  `origin/main` and PR every change; never force-push; the five review steps and who may merge.
- **Verify before trusting, and before calling anything done** — run the actual command against real
  input; a new rule needs an observed-failing planted-violation test; don't build speculative
  capability; don't patch around a finding; `make ci` passes locally and a changeset exists for
  anything a person installing `urzua` would care about, per `ADR-29`.
- **Status, acceptance and Accepted decisions** — never silently rewrite an Accepted decision (a dated
  Amendment or a new narrowing/superseding record); filing a record isn't deciding it, and an ADR's or
  RFC's `Status` is the maintainer's decision, which an agent writes only when the maintainer has asked
  for that move (the maintainer, 2026-12-11); the PR that fully delivers a milestone sets its
  `Realized-by` and `Done` itself (`MILE-183`); a bug fixed in the PR that files it is filed `Fixed`
  there (`ADR-84`, `MILE-117`); who accepts and the accepted risk, by pointer to this spec; findings,
  the editor hook and re-pinning, by pointer to the rules page.
- **The agent harness is frozen while it moves out** — `ADR-109`: no new harness feature until
  `MILE-395`.
- **The `urzua harness` block** — written between its markers by `urzua harness install` and kept
  byte for byte.

## How it's maintained

Edited in place, like a spec — not append-only the way an ADR's Decision text is frozen. Unlike a
`spec`-type record, there's no mechanical enforcement of this (no `Version`/revision-log fields on
`AGENTS.md` itself to check); this spec's own revision log is where the "why this changed" history
actually lives, since the file being governed can't carry it.

**Every PR that changes `AGENTS.md` substantively adds a matching entry to this spec's own revision
log, in the same PR** — not as a follow-up. This is the mechanism for "track what's happening with
`AGENTS.md` over time" that the file itself can't provide on its own; skipping it here is exactly
the kind of gap this project's own history keeps finding elsewhere (a decision landing without the
spec describing its mechanism getting updated in the same pass — see `MILE-90`'s own `Why` for the
same pattern applied to a different feature area).

## The installable harness bundle (`ADR-89`, `MILE-198`)

The mechanisms above are this repository's own. `urzua harness` ships the same kind of mechanism to a
repository that adopts urzua, as one versioned bundle embedded in the binary, with the guardrail logic in
the engine and an adapter per agent that only translates. The contract is `SPEC-24`; the configuration is
`SPEC-3` ("The agent harness").

- **Commands.** `urzua harness install [--adapter NAME] [--dry-run]` writes the adapter's files, merges
  its hook entries into the agent's project settings file, writes the marked block into
  `harness.instructions_file` and writes `.urzua/harness.lock`. `status` compares the lock with the files,
  the merged entries, the block and the binary (missing, modified, out-of-date) and exits 1 on any drift,
  so a CI step can run it; it is a separate step and not part of `urzua check`. `update` rewrites an item
  whose hash still matches the lock and reports, without overwriting, one a person changed unless
  `--force`. `uninstall` removes what matches the lock, takes only urzua's hook entries and the marked
  block out of the shared files, reports and leaves what a person changed, and deletes the lock last.
  `adapters` lists the adapter directories of the bundle. An install that finds a conflicting file or
  entry writes nothing and exits 2; its items then read `would-create`, `would-merge` and `would-write`
  as `--dry-run` does, and the advice is to move or delete the file and install again. A settings entry
  whose command names a script with `record-edit` in its name, the hand-copied
  first-generation editor hook and its adapter, is named in a warning by `install` and by `doctor`
  (`harness-legacy-hook`), because every record edit would run both hooks, raising a block and logging
  an override twice.
- **Shared files are merged, never replaced.** The settings merge adds the bundle's entries, keyed by
  event, matcher and handler, and leaves every other key and entry as written; a second install changes
  nothing. A file that is not valid JSON, or that holds an entry with a key of ours that a person edited,
  is refused (`not-run`, exit 2) and the entry named. A settings file that is not in the two-space JSON
  form is re-indented when written, and the install says so; its keys and entries are unchanged. The local
  settings file and the user-level settings are neither read nor written, and `status` says so.
- **The cores.** `urzua harness run edit` judges a proposed edit to a record as `ADR-69` and `ADR-78`
  describe (every enabled rule that can judge one record, `block_on`, the named override and `override_log`)
  and replaces the `jq`, `bash` and `python3` chain: no binary, no `jq` and an unreadable payload are
  verdicts the engine or the translator states. `urzua harness run session-start` reports, at the start of a
  session, a binary that is not on `PATH`, a bundle older or newer than the binary, a translator
  interpreter that is not on `PATH`, an unset project-directory variable the adapter expects, a hook entry
  that is not wired or is not the one the install wrote, an installed file (the translator) that is gone or
  differs from the lock, a settings key that switches every hook off (`disableAllHooks`) and a git hook that
  is not wired (`urzua doctor`, `MILE-179`), in the layouts `doctor` reads, with the command that wires it
  (`urzua hooks install`, `MILE-220`); a hook declared under `hooks.<hook>.managed: declared` is ready while it is plausible, and any other mention of urzua outside the managed block is reported, since reading a hook cannot prove it runs. While the clone is not pointed at the directory `hooks.path` names, the problem says so and names `urzua hooks install`. The paragraph on `on_unjudged: deny` follows the list only when a listed problem comes from a check other than the git-hook check, since a git hook that does not run cannot make a guardrail refuse an edit. `urzua harness status` lists the same git hooks as warnings.
- **The post-command check.** `urzua harness run post-command`, wired by the adapter as a `PostToolUse` hook on
  `Bash` and on only when `harness.guardrails.post-command` is named (`ADR-78` amendment, `MILE-202`), runs
  `check` on the records `git status` shows as changed after any Bash command, untracked ones included, and
  reports the unwaived findings to the agent as context. It reads no command, stages nothing, never blocks and
  always exits 0; pre-commit and CI remain the hard gate. With `acceptance` enabled it also reports, as an error of
  its own, a changed record whose status is one the `authority` table gates and that `HEAD` did not hold (a
  Bash-made acceptance), and, with `protected-paths` enabled, a changed, created or deleted path under a
  protected-paths gate (a Bash-made write to `.claude` or `.urzua/config.yaml`), as a report only. A command that commits its own
  change is covered too: the commit the last check saw is kept in `.urzua/cache/post-command-head` (seeded at session
  start) and the files changed since it are examined with the working tree's, a record compared with that commit
  rather than `HEAD`. A record failing at `HEAD` is listed as pre-existing,
  a record whose content hash was already reported is not checked again, a deleted record is not judged, and a
  `git` that is absent, a tree git does not know, a configuration that does not load or a `check` that cannot
  run is stated as NOT judged. The request, verdict and memory are in `SPEC-24`. This repository enables it in
  `.urzua/config.yaml` and has the bundle installed.
- **An unset project-directory variable is a stated verdict.** The adapter's command finds the translator
  from `CLAUDE_PROJECT_DIR`, else from the nearest real git working tree at or above the current directory
  that holds `.urzua/config.yaml` and the translator (stepping outward past a nested repository that holds
  neither, so a Bash `cd` into a `git init` below the project still finds it; never the outermost
  configuration, which a file written above the project could supply), the command checks the translator's sha256, which
  `harness install` and `update` write into it, and runs the bytes it checked (a mismatch takes the path of a
  missing translator), and the translator takes the project directory from the request's `cwd` and from where
  it is installed, so the command no longer becomes `python3 -I "/scripts/hooks/..."` and exits 2, which
  blocks every edit with no reason. When urzua cannot run (missing, too old, or dying without an answer), the editor hook's
  command lets the edit through in a governed session and prints the agent CLI contract's `not-run` report
  as the host's message, without reading the configuration (`ADR-114` item 1); CI's merge gate judges the change.
- **Vendor neutrality.** The engine source names no agent vendor. A test scans every `src/` directory for
  vendor names; the bundle directory, where an adapter names its vendor by design, is outside `src/`.
- **Commands (`MILE-199`).** The install generates `.claude/commands/<type>.md` for every record type the
  configuration declares from one generic template (the type name and directory are the only things filled
  in; no command names a field, status or section), and installs `/amend`, `/repin`, `/reverify` and `/done` and the
  helper `.claude/hooks/urzua-record.sh` they call (through `bash`, because the install does not set an executable bit). `/amend` only adds: it refuses any change to the Decision
  text, a removed list item or blank line included, and requires an added `## Amendment (date)` section and
  revision-log row. `/repin` refuses an empty reason, lists the stale pins, runs
  `urzua fix --rebaseline --apply --actor agent` and puts the `Re-pin:` line for the pull request body in its
  report's `pull_request_lines`.
  `/reverify` (`ADR-97`) refuses an empty reason, lists the `urzua reverify` review, runs
  `urzua reverify --apply --actor agent` and puts the `Pinned:` (when it wrote a first pin) and `Re-verified:`
  lines for the pull request body in its report's `pull_request_lines`; each step of `urzua harness record`
  prints one JSON report and nothing on stderr (`MILE-366`, `SPEC-2`); it holds no schema knowledge and a changed pin is still `/repin`'s.
  `/done` runs `urzua fix --apply --actor agent` and never writes a state itself (`ADR-70`, amendment of
  2026-11-05); it stops when the engine computes nothing, and `fix` refuses a state an `authority` gate names.
  A type named like a lifecycle command is refused at install, and `urzua harness status` reports a command
  not yet installed as missing; `update` writes it. This repository runs entirely on the installed bundle
  (`MILE-204`): every command in `.claude/commands/` is generated, including `/adr`, `/rfc` and `/milestone`,
  and `urzua harness status` reports no drift. The guidance those three used to carry by hand lives where
  the engine already reads type-specific text: in the body of the type's template under `.urzua/templates/`
  (the `Decision` section of an ADR says a still-open direction is an RFC, the `Summary` of an RFC says a
  settled choice is an ADR, the `What` and `Done means` sections of a milestone say what a milestone is and
  how its criteria are written), so the generated text stays free of schema knowledge (`ADR-70`).
- **Nothing hand-wired remains.** `scripts/hooks/*` and `scripts/draft-record.sh` are deleted; the tests that
  pinned their verdicts (`record_edit_hook_integration.rs`, `block_on_integration.rs`) run the same planted
  cases against `urzua harness run edit` and the installed translator. The agent-instructions block states
  what an agent must not do and is advisory, only the verdicts bind.

## Who may accept a record: the acceptance guardrail (`ADR-89` section 4, `MILE-200`)

`authority` in `.urzua/config.yaml` (`SPEC-3`, "Who may accept a record") is one table read in two places,
and this section claims only what each place does.

- **Locally, the edit tools are refused.** With `harness.guardrails.acceptance` and `protected-paths`
  enabled, `urzua harness run edit` denies an agent's Write, Edit, MultiEdit or NotebookEdit, or file-writing MCP tool call, that moves an ADR or RFC to
  `Accepted`, `Rejected` or `Superseded` (an ADR also `Retired`), or that writes `.claude`, `.git-hooks`, `.github/workflows`,
  `.urzua/config.yaml` or `.urzua/templates` (the templates shape every new record). With `protected-paths.refuse_at_edit` declared (`SPEC-3`,
  `ADR-114` item 3) only the protected paths it names are refused at edit time, and an edit to any other
  protected path is allowed and reported after it by the post-command check and by `diff.decider-required`
  before merge; the files the harness keeps are refused whatever it says. Paths match case-insensitively with Unicode case folding (`Straße` and `STRASSE` are one name; names are not Unicode-normalised), always, on every
  filesystem, so `.Claude/settings.json` is the protected file on a case-insensitive one; an edit through a symlink is judged as
  the file it resolves to (a link whose target does not exist yet is the target it would create), and on Unix an edit through a hard link is judged as the protected path or gated record it shares an inode with (elsewhere by its own name); and an edit is judged against the session's own repository and every governed repository (a real git working tree with `.urzua/config.yaml`) that holds the file, inner or outer, a deny from any winning and a repository the session did not start in able only to add restrictions, so an edit made from a `cwd` outside it, or from a nested repository with no configuration, is
  still judged, and an outer `.git` and configuration an agent writes above the project gate nothing; with `harness.outside_writes: shared` the file of a linked worktree of the session's repository (one that shares its `git-common-dir`) is also judged by its path in that worktree against the session's gates, and with `deny` an agent's write outside the session's repository is refused except under `harness.allow_paths` (`SPEC-3`) The edit tools are also refused for the files the harness keeps (`.urzua/cache`, `.urzua/harness.lock`, the override log, `.git/hooks`, `.git/config`). The deny cannot be overridden: the override of `ADR-78` is a name in an environment
  variable the agent controls, so it is not accepted for this verdict, and the output says so. A person
  edits outside the agent harness and is not affected; that is also the escape hatch when a denying
  guardrail cannot judge (a broken `authority` table, a missing binary), and `urzua doctor` and the verdict
  say so. An edit the adapter could not hand to the engine (an unreadable payload, an edit whose text the
  translator cannot place, an engine that cannot be run) is refused the same way when `acceptance` or
  `protected-paths` is on with `on_unjudged: deny`, and only then; where the configuration allows, it is allowed with a
  stated notice. An edit whose text the translator cannot place is refused only when its file is a protected path or
  a gated record; for any other file it is allowed with the notice, because the edit tool fails by itself. The Claude Code adapter hands the engine a NotebookEdit as the notebook after the edit, and any MCP tool (`mcp__*`) as the writes it names: every string that can name a file is read, at any depth and in any list (`from`, `source`, `uri`, `files[]`, a `file://` URI), and an object with one path field and a content field is a write of that content; a path of a call that looks like an edit, a move or a delete, or whose notebook cannot be read, is an edit that was not judged and `on_unjudged` applies only when its file is a protected path or a gated record (a path used as a dictionary key, and a `file:` URL in any case, are read; a call is judged gates first and refused at the first block; a call with more than 512 distinct strings or more than 8 files checked as records is an edit that was not judged, never one cut short; the hook's `timeout` is 120 seconds; a tool named for reading is left alone unless the call names an output or carries content, and so is a call with no string that names a file; a path string is trimmed, cut at a NUL and normalised before its length is tested). This repository declares both gates and has the Claude Code bundle installed, so the refusal is
  wired into an agent session here.
- **Or the person is asked, where the configuration says so.** With `acceptance.in_session: ask` (`SPEC-3`,
  `ADR-102` amendment of 2026-11-17) an agent's Write, Edit or MultiEdit that moves one record into a gated status
  is put to the person through the agent host's permission prompt, with a reason the hook writes and a receipt row
  added to the edit, instead of being refused; it stays refused where the person cannot be asked. Nothing is stored.
  The row is unverified text in the record; the pull request check is the control.
- **In CI, the evidence is authorship.** `diff.decider-required` (`SPEC-2`), fed an `--actors` file the gate
  action (`.github/actions/urzua-gate`, input `actors: "true"`) writes from the GitHub API, requires the pull
  request's author, the default `pr-author` evidence, to be in the `maintainers` group for every gated move
  and path. With a single maintainer it proves authorship only: it cannot tell an agent acting under the
  maintainer's token from the maintainer. A local run has no file and reports `info`, so the maintainer,
  working by hand, can still accept a record and commit it.
- **Accepted risk.** The maintainer decided on 2026-11-05: "We just need to clearly document this for now
  and accept the risk", and narrowed it on 2026-11-06 (`ADR-89`). What still gets past the guardrail: (1) a
  Bash command that writes the status (`sed -i`, `python -c`, `cp`, `tee`, a heredoc) or a protected path,
  which the post-command check reports and cannot stop. The report covers a gated status move, a changed
  protected path including a gitignored one (a content hash of every file under a protected path is kept in
  `.urzua/cache/protected-hashes.json`, seeded at session start) and a commit the same command made, and it
  reports a change once: a repeat of a change already reported is silent, by design (a new session forgets what an earlier one was told); a status gate removed or narrowed, or `acceptance` switched off, in the same command as the move is judged against the baseline's gates too, so the move is still reported; it also lists a record hidden with `git update-index --assume-unchanged` or `--skip-worktree`; (2) `git commit
  --no-verify`; (3) a pull request that changes its own workflow, since the gate runs from the head commit's
  workflow, which only `CODEOWNERS` and branch protection (the host's settings) could stop; (4) an agent acting
  as the maintainer, since CI cannot tell them apart; (5) the limits of the editor hook's reading: a hard link
  is resolved on Unix only, names are not Unicode-normalised, an MCP call that names no string a path can be
  read from is not seen as an edit (and a server that resolves a relative path against its own directory is
  judged against the session's), a change made before the session's baseline was taken is not reported, the
  agent's user-level and local settings files are neither protected nor read (a hook or `disableAllHooks`
  set only there is not seen), a link swapped between the judgement and the write is not seen, and an MCP tool that applies a patch or runs a shell command is not judged and not reported; (6) a Bash
  command can write what the edit tools cannot: `.urzua/cache`, the lock, the override log, `.git/hooks`,
  `.git/config` and `.git/urzua`, and that is not reported; (7) without `urzua` on `PATH` (or with a release too old for `urzua harness hook`, or one that dies
  without an answer), the editor hook's command lets every edit through with the `not-run` report, and a git
  hook lets the commit or push through with it (`ADR-114` item 1), so only CI judges that change; with
  `protected-paths.refuse_at_edit` declared, an edit to a protected path it does not name is allowed and
  reported, not refused; (8) a repository the session
  did not start in can add restrictions and never remove them; (9) the `AGENTS.md` instructions block is not a
  protected path; (10) a waiver record is not gated; a commit is seen only on the checked-out branch. The required status check, branch
  protection and `CODEOWNERS` are the host's: `urzua doctor` says so and does not verify them. A distinct
  agent identity with `CODEOWNERS` on the protected paths is a future option and is not configured.
  The section "Who accepts a record in this repository, and the accepted risk" below and the bundle's
  instructions block carry the same statement.

## Who accepts a record in this repository, and the accepted risk

Moved from `AGENTS.md` word for word (only "this file" now reads `AGENTS.md`); it binds an agent in
this repository exactly as `AGENTS.md` does.

`authority` in `.urzua/config.yaml` (`ADR-89` section 4, `SPEC-3`) names the maintainer as the only
decider for the protected paths, the maintainer's always-them list of decision 2607 as decision 4104 narrowed it (the release
workflows `prepare-release.yml`, `publish-release.yml`, `homebrew-tap.yml` and `rerun-no-runner.yml` under `.github/workflows`, `knope.toml`, `rust/release.toml`, `.claude-plugin`, `plugins/*/.claude-plugin`, any `.env`,
`.env.*`, `*.pem` or `*.key` file, and `.gitignore`), the same list as garita's `protected` and `.github/CODEOWNERS`; matched without regard to letter case, with Unicode case folding; and the files the harness keeps for itself: `.urzua/cache`, `.urzua/harness.lock`, the override log, `.git/hooks`, `.git/config`, `.git/urzua`). Through `urzua harness run
edit` the engine refuses an agent's Write, Edit, MultiEdit or NotebookEdit, or a file-writing MCP tool, that writes one (a
file hard-linked to a protected one included, on Unix), and no override lifts it;
a person edits outside the agent harness. In CI `diff.decider-required` checks that the pull request's
author is the maintainer. That is **authorship, not who decided**: agents here run under the
maintainer's token, so it cannot tell an agent from the maintainer.

The edit-time refusal of protected paths is narrowed (`ADR-114` item 3): `protected-paths` names
`refuse_at_edit`, so an agent's edit is refused only at the protected paths under `.github/workflows` and `.github/actions` (since decision 4104, the release workflows), and
the files the harness keeps (the override log, the harness lock and cache, and the git directory). An edit to any other protected path goes through,
and the post-command check, `check` and `diff.decider-required` report it; it is still the maintainer's
to make. A git hook or the editor hook that cannot run urzua lets the action through with the `not-run`
report (`ADR-114` item 1); CI's gate still fails closed.

An ADR or RFC moving to a decided status is not gated (the maintainer, 2026-12-11: "Yeah can we just
remove the agents can't move an ADR or RFC"; `ADR-89` and `ADR-102`, amendments of 2026-12-11): an agent
may make that move when the maintainer has asked for it, and the `acceptance` guardrail is off. The
protected paths, a release, the repository's host settings and any action that cannot be undone stay the
maintainer's. This repository's `.urzua/config.yaml` declares no type gate for `adr` or `rfc`, and its
`acceptance` guardrail is off; its `authority` gates only the protected paths.

**Accepted risk (the maintainer, 2026-11-05: "We just need to clearly document this for now and accept
the risk"; narrowed 2026-11-06, `ADR-89`).** These routes still get past the guardrail, so the rule that you
never touch a guardrail rests on `AGENTS.md` and on the person reading the diff:

- a Bash command that writes a protected path (`sed -i`, `python -c`, `cp`, `tee`, a heredoc).
  The post-command check reports it and cannot stop it. It reports a gated status move, a changed protected
  path (a gitignored one such as `.claude/settings.local.json` included, found by content hash from the
  baseline `session-start` records), a record hidden with `git update-index --assume-unchanged` and a commit
  the same command made on the checked-out branch (a commit on another branch or in a sibling worktree, and a
  push of another ref, are not seen). It reports a change once: the same
  change made again, or one that is still there at the next check, is silent. That is deliberate. An MCP tool
  that runs a shell command is not a Bash call: it is neither judged nor reported;
- skipping the commit hook with `git commit --no-verify`;
- a change to `.github/workflows/checks.yml`, which merges on green checks and an agent's review since decision
  4104, though `publish-release.yml` runs it before a release: it could weaken that check, but it holds no
  secret and cannot publish. The maintainer accepted this on 2026-12-22 (decision 4403, "Leave it ungated, as
  4104");
- a pull request that changes its own workflow, since the gate runs from the head commit's workflow;
- an agent acting under the maintainer's token: CI proves authorship, not who decided. A distinct agent
  identity with `CODEOWNERS` and branch protection is a future option, not configured;
- what the editor hook cannot read: a hard link is resolved on Unix only (elsewhere a write is judged by its
  own name), names are not Unicode-normalised, an MCP tool whose input has no string a path can be read from
  is not an edit it can see, an MCP tool that applies a patch or runs a shell command is an unparsed route, a change made before `session-start` took the protected baseline is not
  reported, the agent's user-level settings (outside the repository) are neither protected nor read, the
  project's `.claude/settings.local.json` is protected as a path under `.claude` but neither read nor wired by
  the install (a hook entry or `disableAllHooks` set only there is not seen by `status`), and a link swapped
  between the judgement and the write is not seen;
- a Bash command that writes what the edit tools cannot: `.urzua/cache`, `.urzua/harness.lock`, the override
  log, `.git/hooks`, `.git/config` and `.git/urzua`. Nothing reports it;
- an edit-tool write to a protected path `refuse_at_edit` does not name: it is reported after the edit, not
  refused;
- without `urzua` on `PATH` (or with a release too old for `urzua harness hook`, or one that dies without an
  answer), the editor hook lets every edit through and a git hook lets the commit or push through, each with
  the `not-run` report, so only CI judges that change;
- a repository the session did not start in can add restrictions, never remove them: an edit is judged by
  the session's repository and by every governed repository that holds the file, and a deny from any wins;
- the agent-instructions block in `AGENTS.md` is not a protected path: an edit tool can remove it with no
  refusal, and only `urzua harness status` reports it modified;
- a waiver record is not gated, so an edit-tool waiver can silence the CI gate for a gated move made by a
  Bash command.
- with `protected-paths` at the default `on_unjudged: allow`, an agent's edit-tool write to the
  configuration, an authority path or a file the harness keeps is not refused while `.urzua/config.yaml`
  fails to load; set `on_unjudged: deny` to keep that refusal.

Do none of these.

## What's deliberately not built

- **Making `AGENTS.md` itself a governed record type** — it would need a home directory, a header,
  and a `Status` that mean something. No single-instance record type exists elsewhere in this
  corpus, so that pattern isn't attempted here; this spec's own revision log is a
  sufficient history for a file this size, at this frequency of change, without inventing a new
  record-type instance for a single file.
- **A `check` rule verifying `AGENTS.md`'s content matches what this spec describes** — would require
  parsing prose for section presence, the same permanent content-scope ceiling SPEC-1 already names
  for structural-vs-content checking generally.

## References

- MILE-36 — wrote `AGENTS.md`; this spec's `Implements` pointer.
- ADR-41 — the "coherent feature area, decided editorially" principle this backfill follows, the
  same one that produced SPEC-6/9/10/16/17/18.
- RFC-4 — "RFC → ADR → Spec: the common path, not the only path" — the precedent for skipping
  the ADR stage when no real decision existed to record.
- SPEC-15 — `doctor`, the other feature area in this corpus with no ADR behind it, for the same
  reason.
- SPEC-1 — the source `AGENTS.md`'s "What urzua is" section restates; read that spec directly for
  the full success criteria and acceptance-suite bug classes this backfill only summarizes.
- MILE-89 — the display-number-race limitation `AGENTS.md` now names explicitly.
- BUG-9 — a real instance of the "flag a stale shim you find, don't just avoid writing new ones"
  guardrail `AGENTS.md` now states as a general rule.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-08 | Initial spec. **Why:** `AGENTS.md` was written directly by MILE-36 with no spec of its own — found live reviewing the dashboard, the same "implemented without any spec" gap ADR-41's review already found for `milestone`/`bug`/`waiver`/`adr`/`rfc`/`spec`, just for a file rather than a record type. | **structural** |
> | 2026-09-09 | `AGENTS.md` gained two sections: "A record's Status is a human decision, not yours to set" and "Don't patch around a finding on your own new work" (plus an extension to "Don't build speculative capability"). **Why:** two real, repeated agent mistakes this session — setting an RFC's `Status` without being asked, and widening `.urzua/config.yaml`'s `known_fields` to silence a warning on a newly-created file instead of fixing the actual gap. | **substantive** |
> | 2026-09-09 | `AGENTS.md` gained "What urzua is, and what it refuses to be" (grounding agent behavior in `SPEC-1`'s own constraints, not just process rules) and "Git workflow" (never commit directly to `main`), and had three existing rules broadened after an adversarial review found real loopholes: Status-ownership now covers decision-proxy fields, not just the literal key; "don't patch around a finding" now covers findings on touched-not-authored code; "don't build speculative capability" now covers discovering an existing stale shim, not just writing new ones. **Why:** the git-workflow gap is exactly how an agent came to edit files directly on `main` earlier the same session; the loopholes were found by deliberately construing the scenario where each rule's prior wording didn't actually stop a slightly-different-shaped version of the mistake it was written for. | **substantive** |
> | 2026-09-09 | A second, independent adversarial review of the previous entry's own changes found a real, self-defeating defect: `AGENTS.md` told agents to check `pointer_fields`/`narrative_fields` in `.urzua/config.yaml` as declared config, but those keys don't exist yet (`RFC-23`/`ADR-44` propose them; `MILE-90` hasn't built them), and `RecordTypeConfig` uses `deny_unknown_fields`, so following the instruction literally would break the build. Corrected to name only the two keys that exist today, with an explicit note on the proposed-not-built third axis. Also replaced an unfalsifiable "check for a PR number collision" instruction with two concrete manual commands, since no automated check exists yet (`MILE-89`). **Why:** this project's own "verify before trusting" discipline applies to `AGENTS.md`'s own claims about the codebase as much as to any other document — this backfill exists partly because that discipline had never been applied to `AGENTS.md` itself until an adversarial review did it after the fact, not before merge. | **substantive** |
> | 2026-09-09 | Backfilled this spec's "What belongs in `AGENTS.md`" section (stale since `Version: 0.1`, describing 3 sections against the file's actual 9) and added the standing rule that every substantive `AGENTS.md` change adds its own entry here, in the same PR — closing the exact gap that let the four rows above accumulate only after the fact, in one backfill, instead of one at a time as each change shipped. | **structural** |
> | 2026-09-09 | Reframed from "`AGENTS.md` agent instructions for this repo" to **"Repository agent guardrails"**: this spec governs this repo's agent-guardrail mechanisms in general, of which `AGENTS.md` is the sole one that exists today, not `AGENTS.md` specifically by name — leaves room for a second mechanism to join this same spec later instead of needing its own. File renamed to match. Added the new `Subject` field (`MILE-91`) and corrected `Parent` to `—` (`BUG-10`): this spec's real lineage is `Implements: MILE-36`, not a narrowing of `SPEC-1`'s v0-CLI scope. | **structural** |
> | 2026-09-09 | `AGENTS.md`'s "check declared config" bullet updated for MILE-90/ADR-44: `pointer_fields`/`narrative_fields` now exist and are checked alongside `header_shape`/`known_fields`, replacing the prior warning not to add those keys before they shipped. **Why:** this spec's own standing rule requires a matching revision-log entry in the same PR as any substantive `AGENTS.md` change. | **substantive** |
> | 2026-09-10 | Added a bullet to "Verify before trusting": when a change invalidates a claim in prose, grep the whole file or corpus for that claim's key phrase before calling the change done, not just the section being actively edited. | **substantive** |
> | 2026-09-10 | Added a bullet to "Use the tool on itself": before hand-writing a field the tool already computes (e.g. `Embodiment`), run `urzua fix --apply` rather than hand-asserting it. **Why:** found live -- `Embodiment: Verified` was hand-written on two ADRs this session (`ADR-44`, `ADR-45`) instead of using the command that exists to derive it correctly. | **substantive** |
> | 2026-09-17 | Config moves from `.urzua/config.toml` to `.urzua/config.yaml` (`ADR-52`, shipped in the same change). The described mechanism changes, not just its rendering. | **substantive** |
> | 2026-09-23 | Added "A narrower rule population is usually policy, not a regression", naming `ADR-53`/`ADR-57`/`ADR-54` by name as the settled decisions a reviewing agent should check before filing a coverage-narrowing or missing-diagnostic finding as a bug. **Why:** three consecutive `/code-review` rounds against this release independently re-flagged the exact same already-decided tradeoffs as defects, each requiring a fresh manual refutation; naming the pattern once, with the specific ADRs to check, is cheaper than refuting it a fourth time. | **substantive** |
> | 2026-09-23 | Removed the section added the same day, above. **Why:** the user rejected a prose fix for a code-review false-positive pattern as insufficient — a reviewer having to consult a policy note is weaker than the code making the distinction self-evident. `RFC-45`/`ADR-63` closed the specific `ADR-60` cross-record instance structurally (a dedicated rule, `relation.target-status-undeclared`, plus `Population`'s new `unreadable` disclosure); the prose stopgap is superseded, not left standing beside its structural replacement (`ADR-54`'s own reasoning, applied to this file). | **substantive** |
> | 2026-09-23 | Added two new sections: "The record-type workflow" (what each of the six record types is for, how they relate, and the pointer-vs-narrative field distinction) and "The review loop" (the fix/file/refute triage for a review finding, the repeating-shape escalation signal, and the branch/PR mechanics), plus a note in "Git workflow" to cut branches from an up-to-date `origin/main`. **Why:** the user asked directly whether `AGENTS.md` actually specified the operational workflow this session had been running, not just scattered pieces of it — it didn't; the record-type taxonomy and the review loop were both real, repeated, load-bearing parts of this project's own process that had never been written down in one place. | **substantive** |
> | 2026-09-23 | Corrected two inaccuracies CodeRabbit's review of the entry above found: the pointer-vs-narrative distinction wrongly implied `pointer.resolution` skips narrative fields (`SPEC-2` already states it covers `pointer_fields ∪ narrative_fields`; the real difference is `header.pointer-field-clean`'s format enforcement and `narrative-field.stale`'s extra check), and "Ship each round as one PR" made a changeset sound required for every PR, contradicting "Before calling anything done"'s own docs-only/CI-config/internal-refactor exemptions two sections later. **Why:** both verified real against `SPEC-2` and this file's own existing text before correcting. | **substantive** |
> | 2026-11-02 | `AGENTS.md`'s "`urzua new`'s assigned display number is provisional" bullet updated for `MILE-89`: `new` now also skips numbers on local branches and remote-tracking refs; the unfetched-remote limit and the manual PR check remain. **Why:** the bullet said the scan was filesystem-only and the check unbuilt. | **substantive** |
> | 2026-11-02 | Added two bullets to `AGENTS.md`. "Verify before trusting" gains "Verify against a real corpus, not only fixtures": changes to how records are read or identified must also run read-only against a real corpus, because an init header-shape fix passed every fixture test yet chose the wrong shape for 444 of 444 records on a real adopter corpus. "Use the tool on itself" gains "Every finding improves both our own workflow configuration and the engine": each gap is recorded as a milestone or bug for both the repo's config and the engine capability. **Why:** both were maintainer-approved after a week of findings showing fixture-only verification and engine-only fixes each left the real gap open. | **substantive** |
> | 2026-11-02 | The "every finding" bullet now asks both questions but records only the follow-ups a yes answer calls for. **Why:** review found the earlier wording required a milestone or bug even when no change is needed, which no record type represents. | **structural** |
> | 2026-11-04 | `AGENTS.md`'s "The review loop" no longer says an agent never merges with no standing exception: with the maintainer's authorization for the session, an agent may squash-merge (or enable squash auto-merge on) a PR once CI is green on the current head and an agent review found nothing blocking; force-push stays forbidden, and without that authorization the human merges as before. **Why:** Maintainer decision, 2026-11-04. | **substantive** |
> | 2026-11-04 | `AGENTS.md`'s "Use the tool on itself" gains the rule that an agent offers `/rfc`, `/adr` or `/milestone` when it notices a proposal, a made decision or decided unbuilt work, and drafts records through those commands. The commands in `.claude/commands/` are a second guardrail mechanism, governed by `ADR-70`: they scaffold through `urzua new`, hold no schema knowledge, and end in `urzua check`. **Why:** `MILE-177`; hand-written records were rejected by `check` for headers `urzua new` would have produced (`MILE-103`). | **substantive** |
> | 2026-11-04 | `AGENTS.md`'s Status rule now says who sets it: the PR that fully delivers a milestone sets its `Realized-by` and `Status: Done` in that PR (`status.delivery-agreement` fails when they disagree), while an ADR's or RFC's `Status` stays the maintainer's; `Version` `0.8` -> `0.9`. **Why:** maintainer decision of 2026-11-04, `MILE-183`: about thirty built milestones still read `Planned` because agents were told never to move a `Status`. | **substantive** |
> | 2026-11-05 | `AGENTS.md`'s "The review loop" now names the REST check-runs endpoint (`gh api repos/{owner}/{repo}/commits/<sha>/check-runs`) for polling CI instead of `gh pr checks`; `Version` `0.10` -> `0.11`. **Why:** `gh pr checks` uses GraphQL, which agent sandboxes can block. | **substantive** |
> | 2026-11-05 | Bumped to `0.12`. `AGENTS.md` catches up with the rules decided since it was last edited: seven record types with `condition` (`SPEC-23`); `Realized-by` as the one evidence field and the retired `Regression-test` (`ADR-84`); permanent waivers with a `Category` (`ADR-86`); the `info` level (`ADR-87`); the editor hook, `block_on`, the override log and never overriding it yourself (`ADR-78`); re-pins with an honest reason listed in the PR body (`SPEC-8`); amending an Accepted decision through a dated `## Amendment` section; and `make ci` runs `make records`, not `urzua check docs/`. **Why:** a review of the agent harness found the file silent on these, so an agent hitting a hook block or a re-pin had no instruction. | **substantive** |
> | 2026-11-06 | Bumped to `0.13`. Documents the installable harness bundle: `urzua harness install`, `status`, `update`, `uninstall` and `adapters`, the settings-merge and instructions-block rules, the `run edit` and `run session-start` cores, the stated verdict for an unset project-directory variable, and the vendor-neutral engine; this repository still runs `scripts/hooks` until `MILE-204`. **Why:** `MILE-198`, decided in `ADR-89`. | **substantive** |
> | 2026-11-06 | Bumped to `0.14`. Documents the post-command check: after any Bash command the harness runs `check` on the records git shows as changed (untracked included) and reports, never blocks; this repository enables it and has the Claude Code bundle installed. The editor hook is wired once, through the installed bundle; `scripts/hooks` stays on disk, unwired, until `MILE-204` deletes it, because both wired at once would block twice and write each override twice. **Why:** `MILE-202`, decided in the `ADR-78` amendment and `ADR-89`. | **substantive** |
> | 2026-11-06 | Bumped to `0.15`. Documents the acceptance and protected-path guardrails (`MILE-200`): the local refusal of an agent's edit-tool move to a gated status or write to a protected path (final, not liftable by the override), `diff.decider-required` fed by the gate action's actors file as authorship evidence only, and the "Accepted risk" statement (the Bash, shell-edited guardrail, self-modifying workflow and shared-token routes, accepted by the maintainer on 2026-11-05). The post-command check also reports a Bash-made move to a gated status, judged against `HEAD`. **Why:** `ADR-89` section 4, accepted by the maintainer. | **substantive** |
> | 2026-11-06 | Bumped to `0.16`. Documents the generated drafting command for every record type, `/amend`, `/repin` and `/done` and the helper they call (`MILE-199`): what each refuses, that `/done` sets a state only through `urzua fix --apply` and `fix` refuses a state an `authority` gate names, and that this repository commits the commands for the types it lacked while `/adr`, `/rfc` and `/milestone` stay hand-written until `MILE-204`. **Why:** `ADR-89` section 1, `ADR-70` amendment of 2026-11-05. | **substantive** |
> | 2026-11-06 | Bumped to `0.17`. This repository runs on the installed bundle: `/adr`, `/rfc` and `/milestone` are generated (their type-specific guidance moved into the type templates), `scripts/hooks` and `scripts/draft-record.sh` are deleted, the protected-path list no longer names `scripts/hooks`, and the commands run the helper through `bash` (a file the install writes carries no executable bit, so the direct call was denied). **Why:** `MILE-204`, `ADR-89` section 6. | **substantive** |
> | 2026-11-06 | Bumped to `0.18`. The post-command check also reports a changed protected path (report only) and covers a commit made inside the command, comparing with the commit the last check saw; the edit gates match paths ASCII case-insensitively, judge a symlink edit as its target, find the repository from the file edited when `cwd` is outside it, and `.urzua/templates` is a protected path here; an adapter failure is refused where `acceptance` or `protected-paths` is on with `on_unjudged: deny`. **Why:** the second-pass review of `MILE-198` to `MILE-204` found the shell route to the guardrails silent, a commit hiding the change, and four ways an edit went unjudged although the configuration said deny. The drafting helper `urzua-record.sh` reads `URZUA_BIN` (as the translator does) and still accepts `URZUA`, and the bundle's instructions say the post-command check reports a shell edit of a guardrail. | **substantive** |
> | 2026-11-06 | Bumped to `0.19`. An edit the translator cannot place is refused only on a protected path or a gated record; any other file is allowed with a notice (`SPEC-24`). **Why:** review of pull request 378: the refusal overreached onto ungated files. | **substantive** |
> | 2026-11-06 | Bumped to `0.20`. `harness install` reports a refused install honestly (every item `would-create`, `would-merge` or `would-write`, nothing `created`, `merged` or `written`) and no longer advises `update --force`, which needs an install; `install` and `doctor` (`harness-legacy-hook`) warn on a settings entry whose command names a hand-copied first-generation editor hook (a script with `record-edit` in its name). **Why:** Phase 0 hardening from a second adopter switchover -- a conflict reported success states for nothing written, and the old and new editor hooks both stayed wired. | **substantive** |
> | 2026-11-06 | Bumped to `0.21`. The editor hook also covers NotebookEdit and any MCP tool whose input carries a file path and content (an MCP call it cannot read is refused under `on_unjudged: deny` only on a protected path or a gated record); gate matching uses Unicode case folding and resolves a hard link to the protected or gated file it shares an inode with (Unix); the post-command check reports a change to a gitignored protected file by content hash. The accepted-risk list is rewritten to what remains, and says a change is reported once. **Why:** the maintainer's decision of 2026-11-06 to close the guardrail gaps left by pull request 378 in Phase 0, under `ADR-89`. | **substantive** |
> | 2026-11-07 | Bumped to `0.22`. The third review of the harness (`ADR-89` amendment of 2026-11-07): the settings command finds the project from `CLAUDE_PROJECT_DIR` or the outermost configuration, not the nearest git repository, and refuses an edit under `on_unjudged: deny` when it cannot run the translator; an edit is judged by the outermost governed repository with symlinks followed to the end, a dangling link included; MCP calls are read for every path-like string; the edit tools are refused for `.urzua/cache`, the lock, the override log and the git hooks; session-start compares the installed files, hook entries and `disableAllHooks` with the lock; the post-command check lists a record hidden with `--assume-unchanged`; the accepted-risk statement gains the Bash write to the harness's own files, the unreadable configuration in the shell fallback and the nested repository with its own configuration. **Why:** the third review found the wrapper failing open outside the project root, a dangling link and a nested repository escaping the gates, and several silent routes. | **substantive** |
> | 2026-11-08 | Bumped to `0.23`. Adds the `/reverify` command and the `reverify` verb of the helper (`ADR-97` section 4, `MILE-129`): it refuses an empty reason, lists the review, passes `--actor agent` and prints the `Pinned:` and `Re-verified:` lines for the pull request body. **Why:** `ADR-97` lists the command beside `/repin`; the engine PR built `urzua reverify` without it. | **substantive** |
> | 2026-11-08 | Bumped to `0.24`. The fourth review of the harness (`ADR-89` amendment of 2026-11-08): an edit is judged against the session's own repository and every governed repository that holds the file, a deny from any winning, and a `.git` counts only when git accepts it; every hook command embeds the translator's sha256 and does not run a translator that differs; a read-named MCP tool is judged when the call names an output or carries content; MCP paths are trimmed, NUL-cut and normalised before the length test; the accepted-risk statement is made exact (commits on the checked-out branch, MCP shell and patch tools, invalid YAML, the unprotected instructions block, ungated waivers); `AGENTS.md`'s accepted-risk list says the same. **Why:** the fourth review found an outer repository minted by two unjudged writes replacing the session's gates, and the translator being its own reporter. | **substantive** |
> | 2026-11-08 | Bumped to `0.25`. With `CLAUDE_PROJECT_DIR` unset the settings command resolves the nearest real git working tree holding the configuration and the translator instead of the outermost configuration; `body`, `data`, `payload` and `value` are content keys for MCP calls (`ADR-89` amendment of 2026-11-08, corrected after review). **Why:** the independent review of pull request 438 found a configuration written above the project taking the wrapper. | **substantive** |
> | 2026-11-09 | Bumped to `0.26`. `urzua harness run edit` also judges a write into a linked worktree of the session's repository against the session's gates when `harness.outside_writes` is `shared`, and refuses a write outside the repository except under `allow_paths` when it is `deny`; `urzua doctor` warns when a guardrail is on and the key is undeclared. **Why:** `ADR-89` amendment of 2026-11-09 (outside writes), accepted by the maintainer: a linked worktree at a commit without gates was an unjudged place to write. | **substantive** |
> | 2026-11-09 | Bumped to `0.27`. The fifth review of the harness (`SPEC-24` `0.24`): the post-command check judges a move against the baseline's status gates and `acceptance` flag as well as the edited configuration's, a new session forgets what an earlier one was told, and the MCP reading gains dictionary keys and `file:` URLs in any case, is bounded by refusal instead of silent truncation, judges gates first and sets a 120 second hook timeout. **Why:** bug fixes against what `ADR-89` promises. | **substantive** |
> | 2026-11-09 | Bumped to `0.28`. The editor hook judges an MCP path that starts with `~` or `$HOME` as the home directory it names and a path nested under a content key such as `payload` or `data`; the acceptance gate treats `.MD` and `.Md` as the record extension `.md` (a case-insensitive filesystem makes them the same file); a write into a linked worktree is compared with that worktree's copy of the record (`SPEC-24` `0.27`). **Why:** the sixth review of the harness and the adopter dry run found each spelling allowed unjudged. | **substantive** |
> | 2026-11-16 | Bumped to `0.29`. The session-start git-hook problem reads husky, the pre-commit framework and `core.hooksPath` layouts and names `urzua hooks install`; `harness status` lists unwired git hooks as warnings. **Why:** `MILE-220`: every session of an adopting repository warned about hooks no command installed. | **substantive** |
> | 2026-11-16 | The session-start git-hook problem reads a declared hook as ready and a hand-written call as unmanaged. **Why:** `MILE-220`'s third review: text proves nothing but the managed block. | **substantive** |
> | 2026-11-16 | Bumped to `0.30`. The session-start git-hook problem names a clone not pointed at `hooks.path`; the `on_unjudged: deny` paragraph appears only when a problem other than a git hook is listed. **Why:** `MILE-309`: the report stated a consequence that git-hook problems alone do not have. | **substantive** |
> | 2026-11-17 | Bumped to `0.31`. The accepted-risk list names `.git/urzua` (the hook's double-registration claims) among what only a Bash command can write, and (7) reads "without `urzua` on `PATH`": the translator script is gone and the hook command calls the binary. **Why:** the harness runs from the binary (`ADR-89`, amendment of 2026-11-17; the move accepted by the maintainer that day, the claims directory decided by the builder, pending maintainer review). | **substantive** |
> | 2026-11-17 | Bumped to `0.32`. (7) The text fallback fails closed: anything it cannot read with certainty is a refusal. **Why:** decided by the orchestrator on 2026-11-17, pending maintainer review, after a review found shapes the binary refuses that the scan allowed. | **substantive** |
> | 2026-11-17 | Bumped to `0.33`. The acceptance guardrail's claim names `in_session: ask`: a gated move put to the person through the agent host, refused where the person cannot be asked, and honoured at commit by a confirmed local approval that CI does not read. The key's name, its values, `approval_minutes` and the permission modes the Claude Code adapter asks in were decided by the builder on 2026-11-17, pending maintainer review. **Why:** `ADR-102`, as amended on 2026-11-17 with the maintainer's acceptance. | **substantive** |
> | 2026-11-17 | Bumped to `0.34`. The claim for `in_session: ask` states that an approval is a local record a shell can forge, reported by the post-command check, and that the pull request check is the control to rely on. Decided by the builder on 2026-11-17, pending maintainer review. **Why:** a security review of the pull request that builds it. | **substantive** |
> | 2026-11-17 | Bumped to `0.35`. The claim for `in_session: ask` describes the mode with nothing stored. **Why:** Removing the stored approval, with the shape stated here (nothing stored; no second hook, no approvals folder, no forgery report; approving writes the file with a revision-log note worded as recorded and not verified; declining writes nothing and leaves nothing behind; hand edits and the commit check as before, except that under a local `require_evidence` the note is honoured at commit as unverified), was accepted by the maintainer on 2026-11-17: "I accept." | **substantive** |
> | 2026-11-18 | Closing note on this pull request's earlier rows: the rows of 2026-11-17 for `0.33` and `0.34` describe intermediate states the merged change does not contain (a stored approval and a report of approvals a shell command wrote); `0.35` describes what ships. **Why:** rows are history and stay; this says which of them never shipped. | **structural** |
> | 2026-11-28 | Bumped to `0.36`. `AGENTS.md`'s list of protected paths names every path `authority.gates` in `.urzua/config.yaml` protects: `.claude-plugin`, `plugins`, `.github/actions`, `.github/scripts` and `knope.toml` are added. The rule is unchanged; the prose had fallen behind the configuration. **Why:** an agent changed `.github/actions/urzua-gate` in pull request 659 while the prose list left that path out. | **structural** |
> | 2026-12-07 | Bumped to `0.37`. The Status claim states the bug case: a bug fixed in the PR that files it is filed `Fixed` there, with its test in `Realized-by`, and the merge is the decision; `AGENTS.md` already says so and is unchanged. **Why:** decision 1177 (org status page, 2026-12-07), the maintainer's answer: "A: confirm ADR-84 and AGENTS.md; add the bug case to SPEC-19 and close MILE-117". | **substantive** |
> | 2026-12-07 | Bumped to `0.38`. Correction to the `0.37` row above: `AGENTS.md` says only that a bug follows the fixed-in-PR convention; that the maintainer's merge is the decision for a bug is stated here, in this claim, not in `AGENTS.md`, which is unchanged. **Why:** the independent review of pull request #728. | **structural** |
> | 2026-12-07 | Bumped to `0.39`. `AGENTS.md`'s list of protected paths follows `authority.gates` in `.urzua/config.yaml`, which now names the same paths as garita's `protected` list and `.github/CODEOWNERS`: `.github` whole, the files the harness keeps (`.urzua/override-log.md`, `.urzua/harness.lock`), the release files, installers, toolchain and supply-chain settings, secret files, `.gitignore`, `.coderabbit.yaml`, `.garita`, `.orch`, `AGENTS.md` and TLA+ and Quint specs. The review loop's merge step says an agent merges its own PR once checks, garita and a fresh independent review pass, and that the maintainer merges a protected path, a decided `Status` and a release. **Why:** the maintainer's decision 1064 of 2026-12-02 ("A": auto-merge guarded; protected stays mine), relayed by central with their words "Let's relax garita policy to allow you to ship without my approval, auto merge"; part 1, garita's `protected` class, merged in #730. | **structural** |
> | 2026-12-08 | Bumped to `0.40`. `/repin` and `/reverify` put their lines for the pull request body in the `pull_request_lines` of the one JSON report `urzua harness record` prints, not on stderr, and `AGENTS.md`'s instruction to list every re-pin and its reason is to name those lines once the maintainer applies that protected-path patch (the edit to `AGENTS.md` and the regenerated `.claude/commands/`); until then it does not. **Why:** `MILE-366` items 5 and 6; the maintainer's decision 1529 on the org status page, 2026-12-08: "a: One wrapper report: status, the child reports in a list, schema_version; refusal is status not-run, exit 2". | **substantive** |
> | 2026-12-09 | Bumped to `0.41`. Which acts are refused and which are reported: with `protected-paths.refuse_at_edit` only the protected paths it names are refused at edit time and the rest are reported after the edit, and the editor hook's fallback when urzua cannot run lets the edit through with the `not-run` report instead of refusing. `AGENTS.md`'s accepted-risk list changes with the maintainer's patch. **Why:** `ADR-114` items 1 and 3, built by `MILE-417`. | **substantive** |
> | 2026-12-11 | Bumped to `0.42`. `AGENTS.md`'s "A record's Status: who sets it" and "Who accepts a record, and the accepted risk" say an agent may move an ADR or RFC to a decided status when the maintainer has asked for it, with a revision row quoting the instruction; `authority` gates only the protected paths, the `acceptance` guardrail is off once the maintainer applies the configuration change, and the protected paths, releases, host settings and irreversible actions stay the maintainer's. The accepted-risk list drops the route of a Bash command writing a status. The installed `urzua harness` block is unchanged, since `harness install` writes it; `MILE-424` plans making it follow the configuration. **Why:** the maintainer, in their chat with the orchestrator on 2026-12-11: "Yeah can we just remove the agents can't move an ADR or RFC"; `ADR-89` and `ADR-102`, amendments of 2026-12-11. | **substantive** |
> | 2026-12-11 | Bumped to `0.43`. `AGENTS.md`'s "Who accepts a record, and the accepted risk" states the configuration as it is: `.urzua/config.yaml` declares no `adr` or `rfc` type gate and the `acceptance` guardrail is off, and `authority` gates only the protected paths, which stay the maintainer's; it no longer says the gates still refuse or ask until the change is applied. **Why:** the maintainer applied the configuration change in #840 (e98903a). | **structural** |
> | 2026-12-15 | Bumped to `0.44`. `AGENTS.md`'s accepted-risk list names that, with `protected-paths` at the default `on_unjudged: allow`, an agent's edit-tool write to the configuration, an authority path or a file the harness keeps is not refused while `.urzua/config.yaml` fails to load, and that `on_unjudged: deny` keeps that refusal. **Why:** `BUG-289`, decision 3813, superseding decision 3778 (the maintainer in chat, 2026-12-15: "Yeah, I think we should have permissive by default, and they can opt in for more strictness."); review of #862. | **substantive** |
> | 2026-12-16 | Bumped to `0.45`. `AGENTS.md` gains "The agent harness is frozen while it moves out": no new harness feature until `MILE-395`, only fixes to shipped behaviour, and other harness work recorded against the kit's milestones. **Why:** `ADR-109`, accepted under decision 3885 (the maintainer in chat, 2026-12-15: "Let's pull the harness kit out. Let's do it. I authorize that."); the extraction plan's phase 0a, accepted by the org orchestrator on 2026-12-15, adds this line. | **substantive** |
> | 2026-12-16 | Bumped to `0.46`. `AGENTS.md` goes down to at most 60 lines (the user's limit) and keeps seven short sections, each pointing at its full text: "The `AGENTS.md` mechanism" describes the new shape and the three homes. The full text of every rule moves word for word to `docs/reference/agent-rules.md`; "Who accepts a record, and the accepted risk" moves to this spec's new section "Who accepts a record in this repository, and the accepted risk" (only "this file" reads `AGENTS.md`); the MCP paragraph moves to `docs/reference/mcp.md`. The `urzua harness` block is unchanged. **Why:** the maintainer's rule, relayed by the org orchestrator on 2026-12-16: "User rule: AGENTS.md stays under 60 lines.", with no rule lost; the `AGENTS.md` change itself is a maintainer-applied patch on this branch. | **substantive** |
> | 2026-12-16 | Bumped to `0.47`. The `0.46` row's **Why** quotes the rule it rests on, as the org orchestrator relayed it on 2026-12-16: "User rule: AGENTS.md stays under 60 lines." **Why:** a row that cites a maintainer decision quotes it; review of #877. | **structural** |
> | 2026-12-16 | Bumped to `0.48`. The merge rule in `docs/reference/agent-rules.md` and in `AGENTS.md` drops "protected configuration included": an agent squash-merges its own PR on green checks and a second agent's clean review of that head, and a PR that touches a protected path is still merged by the maintainer. The two clauses contradicted each other; the org orchestrator settled it on 2026-12-16: "decision 2607 settles it, the always-you list wins. Drop 'protected configuration included' in agent-rules.md". The `AGENTS.md` line changes in the same maintainer-applied patch as the rest of pull request 877's rewrite. **Why:** one rule, not two that disagree. | **substantive** |
> | 2026-12-16 | Bumped to `0.49`. Where the rewrite landed: the `0.46` row's "maintainer-applied patch on this branch" and the `0.48` row's "pull request 877's rewrite" name the branch of pull request 877, but the 57-line `AGENTS.md` lands in pull request 881. Part 1 (the new homes) merged in pull request 877, and the `agent-rules.md` half of the 2607 change in pull request 879; the maintainer's Apply (b143b44) arrived after pull request 879 merged, so pull request 881 carries it. **Why:** a reader following the rows should find the PR that changed the file; review of pull request 881. | **structural** |
> | 2026-12-16 | Bumped to `0.50`. The protected paths `authority` gates name the three release workflows instead of all of `.github/workflows` and `.github/actions`, following decision 4104 (the user, 2026-12-16: "PRs touching workflows or AGENTS.md/agent-rules no longer need the user. Merge them yourself once every required check is green on the head and an independent agent review of that exact head is clean; name reviewer and head in the PR. Still the user's: records moving to Accepted, releases, rulesets, branch protection, secrets."), applied by the user to `.urzua/config.yaml`, `.garita/config.yaml` and `.github/CODEOWNERS` from the status page (task 4204). The edit-time refusal (`refuse_at_edit`) is unchanged. **Why:** the list in this spec named paths the configuration no longer gates. | **substantive** |
> | 2026-12-16 | Bumped to `0.51`. Corrects the `0.50` row: `refuse_at_edit` is unchanged, but it refuses only paths that are protected, so since decision 4104 an agent's edit is refused at the three release workflows and no longer at the other CI workflows or the gate action; the section on the edit-time refusal says so. **Why:** the repository-config test `this_repositorys_templates_are_reported_and_its_config_is_refused_at_edit` failed in CI on this PR, showing the edit-time refusal narrowed with the list. | **substantive** |
> | 2026-12-22 | Bumped to `0.52`. `AGENTS.md` gains the dogfooding text of `ADR-116` before "Use the tool on itself": work is tracked as urzua records and never as GitHub issues, and bot issues are left alone; `docs/reference/agent-rules.md`, "Use the tool on itself", gives the reason. The accepted risks gain one: `checks.yml` runs in front of a release and merges without the maintainer (decision 4403). **Why:** `ADR-116`, accepted by the maintainer in chat on 2026-12-21 (decision 4464, relayed by the org orchestrator), after agents filed GitHub issues because no rule named them. | **substantive** |
> | 2026-12-23 | Bumped to `0.53`. `AGENTS.md` and `docs/reference/agent-rules.md` say a replaced record is recorded with `urzua supersede`, which an agent applies only when the maintainer asked, with their words as the reason. Who may supersede a decision is unchanged. **Why:** `MILE-43`, `ADR-117` parts 2 and 5; the maintainer's decision 4618 (2026-12-22): "We need to be able to supersede decisions. I approve that. I ask for it." | **substantive** |
> | 2026-12-23 | Bumped to `0.54`. The protected paths gain `.github/workflows/rerun-no-runner.yml`. **Why:** it holds `actions: write` and re-runs a release's jobs, so later changes to it stay the maintainer's; they applied the list and the workflow together (task 5002). | **substantive** |
> | 2026-12-24 | Bumped to `0.55`. The `0.50` and `0.51` rows read again as they were written: a replacement meant for the text above had changed "the three release workflows" in them on this branch. **Why:** a log row records what was true that day. | **substantive** |
