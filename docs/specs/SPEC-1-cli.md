---
Stable-Id: 01M6R3NK5AJB7EBVDWVSMCSYZQ
Version: '0.67'
Date: 2026-07-29
Status: Shipped
Embodiment: Verified
Realized-by: code:rust/crates/urzua-cli/src/main.rs#Command@sha256:72dd7e6863408ba9a3c378a11f1d85dfa792c543e77fc223711266cf452da272, code:rust/crates/urzua-cli/src/main.rs#emit@sha256:f71754a09fce6f5b325b57fff4e85cc79325a52d3b3c433bc5dfc0cbd8cef35c, test:rust/crates/urzua-cli/tests/check_integration.rs#help_exits_0_with_plain_text_not_json@sha256:b188b2cc76395b745caae8e5012ca7a91f5d0e52f9a68aabe377b0cd9fc81c3e, test:rust/crates/urzua-cli/tests/check_integration.rs#a_bad_flag_emits_json_not_a_panic@sha256:eb8bfb4d74748038835831064ab072943e8c32648f99c1202940cb169993747a, test:rust/crates/urzua-cli/tests/check_integration.rs#check_exits_0_on_a_clean_corpus@sha256:585cb12f3f55fb534592e1802d0448163e7aa3fa06e5a91709bc32ab641fecb9, test:rust/crates/urzua-cli/tests/check_integration.rs#check_exits_1_on_a_missing_required_field@sha256:95b88e795e9a4ffb4fe1983f76bf57a3a3191dfc5c579f4ff207381a3ff0c307, test:rust/crates/urzua-cli/tests/check_integration.rs#check_exits_2_when_no_config_exists@sha256:ebf81ea1fb85124a9510dd6f7e0f737e8fd55d4532b0907a23eaa7f46152a5b5, test:rust/crates/urzua-cli/tests/export_integration.rs@sha256:2bb508f31a969f0ec5e72fcaddc3df59215a996ecfee3826a7e228a05a1bbfaf
Author: beauwilliams
Subject: 'The `urzua` CLI: its command surface, output contract, and the cross-cutting rules every command obeys -- the parent of the per-command and per-type specs split out from it.'
Implements: ADR-1, ADR-2, ADR-3
Derives-from: RFC-1
---
# SPEC-1 — The `urzua` CLI

## Purpose

Ship the smallest thing that is **genuinely used in real codebases** (its own repository in Phase 0, this repository (Rust) and one adopter, whose primary language is not Rust, by the Phase 1 exit) and proves the founding
claim — one implementation instead of three — with documented bug histories from independently
built tooling as its acceptance test.

**v0 is the substrate, deliberately.** The market wedge is backfill and the moat is drift
detection, and that schema is substrate you never lead with. That's correct for selling and wrong
for dogfooding: the target codebases already have records, so backfill gives them nothing on day
one. The substrate is what you use tomorrow; the wedge is what you sell later. It gets built first
because you cannot sell a decision graph you have never run against a real corpus.

> **This spec is the parent of a sequential set, since 2026-08-20.** It keeps the cross-cutting
> material every other record cites — success criteria, the acceptance-suite bug list, the
> no-silent-no-op rule, and the permanent content-scope ceiling — and the buildable units now have
> their own specs:
>
> | Spec | Covers | Status |
> |---|---|---|
> | **SPEC-2** | `urzua check` — discovery, rules, output contract | **the Phase 0 deliverable** |
> | **SPEC-2** | `urzua rules` — the rule table `check` runs, in execution order | the Phase 0 deliverable |
> | **SPEC-2**, **SPEC-3** | `urzua index` — regenerates the committed record indexes `index.freshness` checks (`indexes` in the config) | Accepted |
> | **SPEC-3** | `.urzua/config.yaml` | needed by SPEC-2 |
> | **SPEC-4** | the corpus acceptance suite | needed by SPEC-2 criterion 3 |
> | **SPEC-5** | `urzua init` — type selection, `.urzua/` layout, the adopt path | the bootstrap surface |
> | **SPEC-6** | the `milestone` record type | Accepted |
> | **SPEC-8** | `urzua fix` — eligibility test, detect/apply | Accepted |
> | **SPEC-9** | the `bug` record type | Accepted |
> | **SPEC-10** | the `waiver` record type | Accepted |
> | **SPEC-11** | `urzua audit` — removed; `urzua check` replaces it (`ADR-79`) | Accepted |
> | **SPEC-12** | `urzua new` | Accepted |
> | **SPEC-13** | `urzua explain` / `urzua graph` | Accepted |
> | **SPEC-14** | `urzua migrate ids` / `urzua migrate filenames` / `urzua migrate schema` / `urzua migrate config` | Accepted |
> | **SPEC-15** | `urzua doctor` | Accepted |
> | **SPEC-15**, **ADR-71** | `urzua hooks install` / `status` / `uninstall` / `run` — wires the git hooks `doctor` reports | Draft |
> | **SPEC-25** | `urzua waive --from-report` | Draft |
> | **SPEC-26** | `urzua mcp` | Draft |
>
> Its number and identity are unchanged deliberately. Roughly thirty-five records, comments and
> source files cite `SPEC-1` for the rules above; renumbering or repurposing it would be the
> reverse-reference blast radius this spec's own acceptance suite records as a bug class. Identity
> is stable, and the split is additive — RFC-11 §6, applied to this document. spec number 7 is vacated
> (retracted into SPEC-6 v0.2, ADR-14) and deliberately not reused for any of the above, per RFC-13's
> principle that a vacated number is a record, not a gap to silently fill.

**Explicitly out of scope for v0:** escalation/paging (blocked on an open question — building
the escalation model before knowing what teams actually do is guessing at the hardest part),
backfill (the market wedge, not the dogfood wedge), any dashboard or service, and LLM-assisted
anything. v0 is mechanical, offline, and deterministic.

## Exit bar

The exit bars below are **the standard**, which is current truth and belongs here. Reaching them is
backlog, which does not -- a spec has no `Status` and no `Blocked-on`, so a completion condition
stored here surfaces nothing, which is how two of them sat unmet and untracked.

Phase 0 has a single exit. Phase 0 is done when, and only when urzua governs its own repository in
CI with zero standing warnings, and reproduces within that repository, configured in its own
`.urzua/config.yaml`, the governance functionality a real adopter environment has, on a solid
codebase. Phase 0 is bootstrapping and capability parity in urzua's own repository; adopting it
elsewhere follows in Phase 1.

Phase 1 is done when, and only when:

0. It replaces one adopter's hand-written linter, which is then deleted. -- `MILE-102`. **This is
   the real bar.** A tool that runs *alongside* the thing it was meant to replace has not replaced
   it.
1. It runs green in **two** real target codebases, this repository (Rust) and the adopter (a primary language other than Rust), each via
   pre-push hook and CI, with zero host-repo runtime added to either. -- `MILE-99` (the pre-push hook of this repository only),
   `MILE-100` (the second codebase, with its own hook and CI).
2. It reproduces **every documented bug** in the acceptance suite against real corpora. Not synthetic
   tests only -- fixtures engineered to exhibit the same variance a real corpus does. -- `MILE-101`.
3. `urzua new` is what people and agents actually invoke, because hand-authoring is now the slower
   path. -- `MILE-103`.

## Commands

### `urzua init`
**Specified in full by SPEC-5.** Adopts an existing corpus in place without moving files, inferring
record types from what's already on disk and writing `.urzua/config.yaml`. For a repository with no
records, `--types adr,rfc,spec,prd` (with `--dir` for the layout root) selects built-in profiles that
are written out into the config, with a starter template per type; without `--types`, `init`
refuses and suggests it (`MILE-366`). Absent from this spec's original command surface — the gap surfaced when the
bootstrap plan needed it.

### `urzua new <type> [title]`
**Specified in full by SPEC-12.** Creates a record from the configured template with a stable ID
assigned, never asking the author to pick a number. The numbers it passed over because a branch, an open
pull request or a sibling worktree already holds them are in the report's `skipped` list, each with its
reason, and not on stderr (`ADR-93`, Amendment of 2026-11-07).

### `urzua mcp`
**Specified in full by SPEC-26.** A read-only MCP server on stdio (`ADR-99`): newline-delimited JSON-RPC on stdin and
stdout, stdout carrying protocol frames only, each tool returning a report this CLI already builds. Tools built:
`urzua_check`, `urzua_list_records`, `urzua_show_record`, `urzua_get_findings_for_path` and `urzua_get_graph`. It has no tool that writes.

### `urzua waive --from-report`
**Specified in full by SPEC-25.** Drafts one pending waiver per rule and file for the current findings
(`ADR-91`): a `Reason` holding the type's pending value and no `Expires`, so a draft suppresses nothing until
a person fills it in. It previews without `--apply` and writes the drafts as waiver records with it (JSON on
stdout; exit 0 when it ran, 2 when it could not, 1 when an `--apply` wrote some drafts and then failed).

### `urzua check [paths...]`
**Specified in full by SPEC-2.** The validator. Exit non-zero on error; stdout is always the JSON
report, unconditionally (ADR-23) — no flag needed for CI or an agent to get structured output.
`urzua check --stdin-path <path>` judges one record's proposed content from stdin against every enabled
rule without writing (`SPEC-2`), the call an editor hook relays (`ADR-78`). With `--at <rev>` it judges
the proposal against that commit's configuration, `authority` table and records instead of the work tree's
(`SPEC-2`, `MILE-399`).
`urzua check --base REF --actors FILE` hands the host's identities for the change (the pull request's
author and current approvers, a JSON file the gate action writes) to `diff.decider-required` (`SPEC-2`).
Covers the rule set documented in the acceptance suite:

- **Field presence with real semantics** — blank ≠ placeholder ≠ pending are three distinct states,
  not one. This is a commonly rediscovered gap in hand-written record linters and is the
  single most-repeated bug class.
- **Status enum validation tolerant of free-text annotation** — a rule written against an assumed
  canonical format can be invalidated by real corpus variance; the rule must be
  tested against a real corpus before it is trusted.
- **Role rules** — Author/Reviewers/Deciders presence requirements per record type and status, with
  self-acknowledgement detection (an author cannot be their own reviewer of record).
- **Filename ↔ title ↔ display-number ↔ stable-ID consistency** (ADR-3).
- **Required-section presence** per profile, including `change_class` on revision entries.

**Non-negotiable: no silent no-op.** A check that finds nothing must be distinguishable from a check
that ran on nothing. `check` reports files examined and rules executed, and exits non-zero if it
matched zero files when paths were given. One source implementation reported "0 errors" while
silently examining an empty set — a zero-error report that isn't evidence the check ran is the
failure mode this tool exists to eliminate, and shipping it would be self-refuting.

### `urzua explain <path>` / `urzua graph`
**Specified in full by SPEC-13.** Read-only relationship queries over data `check` already parses. `urzua explain --rule <rule-id>` is the rule mode: what one rule is, from the rule table `urzua rules` prints, with the level this repository sets. A bare argument is always a path.

### `urzua audit`
**Removed (`ADR-79`, `SPEC-11`).** An unknown command. `urzua check` replaces it, and
`urzua check --rules <id>,...` (`SPEC-2`) selects declared rules for the narrower report `audit` used to
give.

### `urzua fix`
**Specified in full by SPEC-8.** Detects fields whose stated value disagrees with what the tool
computes from evidence already in the record; apply mode writes the computed value back, gated hard.
Without `--apply` nothing is written: `--ids` narrows the report (an entry matching nothing is a failure,
as under `--apply`), and `--force`, `--by` and `--actor` are usage errors (exit 2), never ignored.

### `urzua roadmap`
**Specified in full by SPEC-2** (the roadmap output). The order of work computed from the records:
waves, the ready set, the critical path, what each record blocks and a grouping, over the sequencing
pairs `roadmap.pairs` declares (SPEC-3). Read-only, nothing stored, JSON unless `--format html` is
given. A repository that
declares no pair gets a `no-sequencing-pair` note, not an empty roadmap. Exit 0 whenever it could be
computed; the roadmap reports cycles and records to re-plan in its own output and does not fail on
them. `ADR-82`.

`urzua roadmap --format html` draws the same roadmap as one self-contained page (no script, no
external address; every record value escaped): each wave in the roadmap's order with each record's
id, title, status, priority, target and estimate, the ready set by `roadmap.group_by`, the critical
path and the blocked records with what they wait on. A record whose declared target is before today
while its status is not one its type declares `success` or `failure` is marked `past target`, decided
by `schedule.past-target` itself. A repository with no pair gets a page that says so. `--out <path>`
writes it (default `.urzua/cache/roadmap.html`) and prints `status`, `file`, `bytes`, `record_count`
and `wave_count`; `--serve [--port <n>] [--allowed-host <name>]...` answers it as `urzua board --serve`
does (127.0.0.1 only, `GET` only, the same `Host` check, re-read on every request, `GET /stamp`), without
`/check` or `/record/<id>`. `--out` and `--serve` need `--format html`; stdout stays JSON. `MILE-410`.

`--repo <path>` (repeatable) merges each given repository's roadmap into the current one's, for JSON,
the page and `--serve` alike (the server re-reads every repository on each request). Each is read under
its own configuration. Every id in a merged roadmap is qualified `<name>:<id>`, `<name>` being the
repository's directory name, and each record carries `repository`; two repositories with one name, or
one named twice, are a usage error. A dependency written `<name>:<id>` (`RFC-50`) resolves to that
record when `<name>` is read, and orders waves, the ready set, the critical path and `blocks` across
the repositories, its finished state judged by its own repository's vocabulary; when `<name>` is not
read, the record is absent, or its type is not one the pair carries, it orders nothing and is an
`unresolved-claim` note. The roadmap gains `repositories` (`name`, `records_examined`, `open_work` per
repository read) so a repository that contributed nothing is visible. `MILE-410`.

### `urzua refs refresh`
Rewrites the committed snapshot of the repository's issue and pull request numbers that
`citation.issue-exists` (`SPEC-2`) checks citations against, from the GitHub REST API
(`MILE-143`). The declaration is configuration (`issue_refs`, `SPEC-3`): the command takes no
arguments and reads the snapshot path and repository from it. It is the one command that uses the
network, so `check` stays offline and deterministic and a stale snapshot is a file to refresh and
commit, never a flaky run.

- Requests go through `curl`, which honours the environment's proxy and certificate settings. A
  token is read from `GITHUB_TOKEN`, else `GH_TOKEN`, and sent in an `Authorization` header over
  `curl`'s stdin, never on a command line; with none the request is unauthenticated (a public
  repository answers, with the lower rate limit) and an info notice says so. `URZUA_GITHUB_API`
  replaces the default API origin `https://api.github.com` (GitHub Enterprise, and tests).
- Pages of 100 are requested by `page=N` until the listing's `Link` header has no `rel="next"`; the
  `Link` URL itself is never followed, so the token only goes to the configured origin. When the first
  answer's `Link` also names `rel="last"`, the remaining pages are requested `issue_refs.workers` at a
  time (`SPEC-3`; default 4, 1 to 16) and merged in page order, so the snapshot does not depend on
  which answered first; the last link is a hint, so if its last page still says another follows the
  listing is followed one page at a time from there. Without a `rel="last"` the pages are followed
  one at a time. An entry
  with a `pull_request` key is a pull request, any other an issue.
- Output is the snapshot, `{schema_version, repository, generated_at, issues, pulls}` (`generated_at`
  is the current UTC date), both lists
  ascending and de-duplicated, pretty-printed with a final newline, so the same answers give the
  same bytes and a refresh that learns nothing new on the same UTC day leaves the file untouched
  (`outcome: current`; otherwise `created` or `written`). The file is replaced only after every
  page was fetched.
- Stdout is one JSON report (`status`, `snapshot`, `repository`, `generated_at`, `outcome`,
  `issues`, `pulls`, `newest`) and exit `0`. No network, no `curl`, an exhausted rate limit (the
  error names the reset time), a rejected token, an unknown repository, a malformed answer, or no
  declared `issue_refs` is exit `2` with `status: not-run` and the reason in `error`, and the
  existing snapshot is left as it was.

### `urzua migrate ids` / `urzua migrate filenames` / `urzua migrate schema` / `urzua migrate config`
**Specified in full by SPEC-14.** Backfills stable identifiers onto existing records, renames record files
to the type's declared filename convention and rewrites the citations of the renamed paths (a dry run
unless `--apply`), previews what a newly-required field would break before it's added to config, and
rewrites a config from the previous schema version to the current one.

### `urzua export --format json`
Every record of every configured type as plain JSON data, so tooling reads records through the one
parser `check` uses instead of a second one. Takes no paths: it always exports the whole tracked
corpus. `--format` is required, for `export` and `import` alike: there is no default format, and a
bare `urzua export` exits 2 asking for one. `--format agdr` is not implemented (exit 2). `--no-raw-text` leaves each record's `raw_text` out and changes nothing else; `--no-text` leaves out `raw_text` and each section's `content` too (names, headings, lines, counts and items stay); `--no-checklist-items` skips the per-item evaluation of declared checklists, so `items` is absent from the sections. The exact fields are under "Export contract" below.

### `urzua board`
**Specified in full by `docs/reference/board.md`.** One self-contained HTML page showing every record,
laid out only from what the configuration declares and read from the export's view model: the
page computes nothing a consumer of `urzua export` could not read. `urzua board` writes it to a file
(`--out <path>`, default `.urzua/cache/board.html`) and prints a JSON answer naming the file, the
record count and the `read` stamp. `urzua board --serve [--port N]` answers `GET /`, `GET /stamp` (the commit, the branch and a digest of the record files' and the
configuration's paths, sizes and modification times, which the page polls every 15 seconds while visible to refresh itself), `GET /check` (the `urzua check`
summary, computed for that request; the page links it instead of waiting for it) and each
record's text at `GET /record/<id>` when the page links it on 127.0.0.1 only, re-reading the records
on every request, with `Cache-Control: no-store`, as a foreground process that prints one JSON line
with its address when it listens. It is the one command whose product is a page for a person; its
stdout is still JSON.

### `urzua describe`
**Specified in full by `docs/reference/describe.md`.** One JSON object stating how to call urzua, in
the `describe` shape of the published agent CLI contract (its RFC-4, section 6): `name`, `version`,
`contract_version` (`1.0` until `MILE-370` declares `1.1`), `system` `0`, an empty top-level `args`
(`--config` and `--as-of` are declared on the commands that take them), `env`, `config`, `log` (`null`), and `commands`, one per command that runs,
each with its full-path `name`, `profile`, `safe`, `scopes`, `metrics`, `args`, `stdin`, and an
`example` or a `protocol` where they apply. Every argument is generated from the clap definitions in
`main.rs`; a command missing from `describe`'s own table of profiles is a failing test, and a
`not-run` (exit 2) if it ever ran. It is not a report: no `status`, exit 0, and it reads no
configuration.

### `urzua export --format=agdr` / `urzua import`
AgDR compatibility (ADR-2). Lossy export warns rather than silently dropping fields. Not
implemented; `MILE-21`.

## Output contract

**Every command implements `Report` and prints through one shared `emit()` function (ADR-46).**
Stdout is the only stream, success or failure, every invocation. No stderr for anything this
codebase's own code can structure into JSON, including genuine errors (ADR-26's amendment).

- **`Report` is behavior, not a shared struct.** Each command's report (`CheckReport`, `GraphReport`,
  `ExplainReport`, `ExportReport`, `RoadmapReport`, `NewReport`, `FixReport`, `MigrateSchemaReport`, `MigrateIdsReport`, `InitReport`,
  `DoctorReport`, `MigrateConfigReport`, `CouldNotRun`)
  stays its own fully-typed struct; `Report` only requires `notices()` and `exit_code()`. There is
  no generic envelope wrapping every payload — an earlier design tried that via `#[serde(flatten)]`
  and was killed by a confirmed duplicate-JSON-key bug before it shipped.
- **`Notice` carries a non-fatal observation an agent can pattern-match on** — `severity`
  (`Info`/`Warning`, deliberately never `Error`), `subject` (a per-emitter constant, e.g.
  `"identity"`), `message`. A `notices` field never changes a report's exit code; this is structural
  (the type has no `Error` variant to set), not a convention someone could violate by mistake.
- **Exit code is a channel independent of stdout/stderr content.** `Report::exit_code()` drives it —
  0 clean, 1 blocking findings, 2 could not run — the same contract a CI script gates on (`urzua
  check docs/ || exit 1`) whether output is JSON, plain text, or nothing at all.
- **A could-not-run caused by the config's `schema_version` carries the cause as data.** When the
  version is outside the window the release reads, `CouldNotRun` adds a `schema_version_error` object
  (`found`, `supported`, `current`, `migration`; `SPEC-3`, `ADR-77`) beside the usual `error` sentence,
  and is omitted otherwise.
- **The evaluation date is an input (`ADR-97`, second amendment of 2026-11-08).** A global option
  `--as-of YYYY-MM-DD` fixes the UTC date every date comparison reads: waiver `Expires`, claim age
  (including ages taken from git history, measured to the end of that day), status expiry and the audit
  grace. Without it the date is the machine's UTC date, read once per run, and behaviour is unchanged.
  A report of a command that compares dates (`check`, `fix`, `reverify`) carries a top-level
  `as_of` object, always present: `{"date": "YYYY-MM-DD", "source": "flag" | "clock"}`. A malformed or
  impossible date is a `CouldNotRun` (exit 2). The option is refused, never ignored, by a command that
  compares no dates, and by `fix --apply` and `reverify --apply`, whose revision rows and anchors carry
  the real date; preview with `--as-of` and no `--apply`. The wall clock is read in one place.
- **`--help`/`--version` are the one stated plain-text exception** — clap's own output, never
  JSON-wrapped, matching `cargo`'s own convention that help/version generation is never gated behind
  a machine-format flag.
- **A `not-run` report carries `error_kinds`** (the published agent CLI contract's key, from `v1.1.0-rc.4`): an
  array of the kinds that apply, from `usage`, `config`, `environment` and `internal`. urzua refuses at the first
  cause it meets, so the array holds exactly one kind, and the singular `error_kind` is never printed. A `Failure` is built with its kind where the refusal is made, there is no conversion from a bare message, and
  a `CouldNotRun` is built from one, so a refusal without a kind does not compile and no emitter supplies a default. The `harness` and `hooks` reports that print
  `"status": "not-run"` with `problems` carry the key too. A usage error's `error` is one sentence naming the
  argument, built from the parser's error kind and context, with no `Usage:` block and no line break. A run
  that examined nothing and says `not-run` for that reason is not an error and carries no `error_kinds`.
- **A `std::panic::set_hook` covers the one gap `Report`/`emit()` can't reach**: an unexpected panic
  prints a minimal ad hoc JSON object to stdout, with the text, on one line, under `error` (not `panic`) and `error_kinds`
  `["internal"]`, before the process exits 2, instead of Rust's default
  raw-text-to-stderr behavior. Not routed through `Notice`/`Report` — a panic is a lower-level escape
  hatch, not another instance of the five-command contract.

### Export contract (`urzua export --format json`)

Prints one `ExportReport` object (exit 0; exit 2 with a `CouldNotRun` object if the corpus cannot be
read, as for `graph`). Because `raw_text` publishes file contents, a tracked file in a record
directory that is a symlink, or sits behind one, makes the
export exit 2 with a `CouldNotRun` naming it, rather than reading it; the guard is the shared one every corpus
command applies (`SPEC-2`, "Symlinked records"):

| Field | Type | Meaning |
|---|---|---|
| `status` | `"ok"` | Read-only; no blocking axis. |
| `record_count` | integer | Length of `records`. |
| `types` | array | One entry per configured type, in sorted name order: `type`, `dir`, `records` (the count exported). A type with no records is listed with `0`, so "empty" and "not configured" differ. |
| `type_roles` | object | Per configured type, what it means to a view: `work` (in `roadmap.work_types`; every type when that is absent), `part_of` (the pointer field it declares as containment, or `null`), `value_fields` (the fields with declared `field_values`), `statuses_declared`, `progress_declared` (a `statuses.progress` set, which lets a record be `under-way` or `not-started` rather than `open`), `waits_through` (the forward fields of the `roadmap.pairs` pairs the type carries, which `waiting_on` already lists), and `gated_without_transitions` (an `authority` gate reserves a move to one of its statuses but the type declares no transitions, so the next move cannot be read), and `unplaced_statuses` (for a type that declares statuses and no `statuses.progress`: the declared statuses that are none of `initial`, `success`, `failure` and `paused`, which a progress set would place; empty otherwise, and always empty for a type that declares no `initial`, since without it a start status cannot be told from an in-between one). |
| `read` | object | When and from what the export read: `commit` (`null` outside a repository with one), `branch` (`null` on a detached head), `uncommitted_record_changes` (any file under a record directory modified, staged or new and uncommitted), `uncommitted_config_changes` (the configuration file modified, staged or new and uncommitted; separate, so the first keeps its meaning; `null` when the file cannot be placed inside the repository or git cannot be asked), and `time` (UTC, `YYYY-MM-DDTHH:MM:SSZ`, read through `urzua-io`'s clock afresh at each export; `--as-of` does not move it). The records read are the working tree's. |
| `records` | array | Every record, ordered by `type`, then by the number in its id (so `MILE-2` before `MILE-10`), then `path`. |
| `roadmap` | object | The computed roadmap, the same object `urzua roadmap` prints (SPEC-2). Present only when `roadmap.pairs` is declared (SPEC-3), so a repository that has not opted in sees no new key. |
| `notices` | array | Omitted when empty, as for every report. |

Each `records` entry:

| Field | Type | Meaning |
|---|---|---|
| `type` | string | The configured type name (e.g. `milestone`). |
| `path` | string | Repository-relative path. |
| `id` | string or `null` | The display identifier from the filename under the type's prefix (e.g. `MILE-115`); `null` when the filename yields none. |
| `stable_id` | string or `null` | The `Stable-Id` header value (key matched case-insensitively, as everywhere); `null` when absent. |
| `header_readable` | boolean | `false` when no header region parsed. Then `header` is empty and means "unreadable", not "no fields". A type declaring `header_shape: none` has no header by design, so its records are `true` with an empty `header`. |
| `header` | array | The header as the configured `header_shape` parser (the one `check` uses) read it, in file order: `{ "name", "value", "line" }`. A list, not a map, so a repeated key stays visible. Values are strings exactly as parsed. |
| `raw_text` | string | The file's complete text, unmodified, header included. Absent under `--no-raw-text` and `--no-text`. |
| `title` | string | The title the engine's own title check reads: the first `#` heading without its identifier (`# 7 — Title` and `# ADR-7: Title` both give `Title`). The record's id when it has no recognisable title (see `title_is_fallback`). |
| `title_is_fallback` | boolean | `true` when `title` is the id (or the file stem) because no title was found. |
| `fields` | object | The header as a map. A field is an array when its type declares it in `pointer_fields` or gives it `field_values`, or it was written as a YAML list; otherwise a string. The first of a repeated key is kept; `header` still lists every one. |
| `status` | string or `null` | The value of the type's status field. |
| `state` | string | One of `finished` (the status is in the type's `statuses.success`), `dropped` (in `failure`), `paused` (in `paused`, a role a person writes to park work on purpose), `under-way` (in `progress` and in none of those), `not-started` (the type declares a `progress` set, and the status is in none of it, `paused`, `success` and `failure`), `open` (neither finished nor dropped, and the type declares no `progress` set or the record states no status, so nothing says whether work has begun), `none` (the type declares no statuses). Set for every record. |
| `state_decided_by` | string | Which declaration decided `state`: `record_types.<type>.statuses.success`, `.failure`, `.paused` or `.progress` (`progress` also for `not-started`: the set the status is not in); else `no-progress-declared`, `no-status`, `no-statuses-declared`, or `header-unreadable` (a record whose header could not be read has `state` `none`, no status, waits on nothing, is never ready and has no parent or children). |
| `waiting_on` | array | The ids of the records this one directly depends on, through the pairs `roadmap.pairs` names, that are not in their own type's `success`. Separate from `state`: a record can be under way and waiting. Empty without a pair. The ids are the records' own, as their files name them (`MILE-0007`), where `roadmap` and `graph` print an id as the referring header wrote it, so a link needs no lookup. A free-text wait (a narrative field naming a record) is not a wait: only the declared pairs count. |
| `ready` | boolean | Work someone can pick up: `true` only for a record of a work type whose `state` is `not-started` or `open` (so its type declares statuses) and that waits on nothing. Never `true` for an under-way, paused, finished or dropped record, for a record of a type that declares no statuses, or for one whose header could not be read. It is not `roadmap.ready`: that list holds the open work records the declared pairs reach whose dependencies are all finished and that sit at the first wave, under-way ones included and records no pair reaches left out; `ready` holds every work record that has not begun and waits on nothing, whether or not a pair reaches it, and leaves out those under way. A paused record is in neither list. Neither counts a free-text wait. `urzua board` lists only the ready records that have no children. |
| `gated_moves` | array | `{to, by}` for each move to a status that an `authority.gates` entry for the type reserves, which the type's declared `transitions` allow from the record's status. Always empty for a finished or dropped record. |
| `parent`, `children`, `parent_ambiguous` | string or `null`, array, array | The record this one is part of and the records part of it that have an id (in numeric order), read only from the type's `pointer_fields` entry that declares `part_of: true` (SPEC-3). A record is part of one record: when the field names more than one that exists, `parent` is `null` and `parent_ambiguous` lists them, and none of them lists the record as a child. A configuration without a `part_of` field has no tree. |
| `children_by_state` | object | The count of the records in `children` in each `state`: `finished`, `dropped`, `under-way`, `not-started`, `paused`, `open`, `none`; `paused` is present, including as 0, only when some record type declares `statuses.paused`. |
| `state_disagrees_with_children` | boolean | `true` when the record is `finished` while a child is `under-way`, `not-started`, `paused`, `open` or `none`, or `not-started` while a child is `under-way` or `finished`. Never for `open` or `paused`, and not for a `dropped` record. The opt-in rule `status.children-agreement` (SPEC-2) reports the same two cases in `check`. |
| `refers_to`, `unresolved_refs`, `referred_by` | objects | Per reference field: the ids the record names that exist (the edges `urzua graph` prints, with the target's own id where `graph` prints it as written), the ids it names that no record carries, and the records that name this one through that field. |
| `link` | string | `export.link_prefix` (SPEC-3) followed by the record's path. Present only when the prefix is declared. |
| `evidenced_by` | array | Every test or proof that cites the record, the reverse of `Realized-by` (`MILE-378`): `{path, line?, tier, source}`. `source` is `realized-by` for a locator in the record's own `Realized-by` at a tier the `embodiment` declaration names (`line` is the first line of an `L<n>` range, absent otherwise) and `back-pointer` for a `Verifies:` comment naming the record in a file under `embodiment.back-pointer-resolution`'s `test_paths` (`tier` `test`, `line` the comment's). Locators first, in field order, then comments in scan order. `[]` when nothing cites it; comments are read only while that rule is enabled, and a failure to read them is a notice, not an empty list passed off as clean. |

| `sections` | array or `null` | For a type that declares `sections` (SPEC-3), the record's `##` sections in document order, split by the same parser `section.required` uses; `[]` when the record has none. `null` (the key is present) when the type declares no `sections`, so "this type has no declared document model" is never confused with "declared, but this record has no sections", and a consumer cannot mistake an unread type for an empty one. Each entry: `name` (the declared `required` name when the heading is that name or one of its aliases, otherwise the heading), `heading` (as written), `line` and `end_line` (1-based, file-relative), `content` (the lines after the heading through `end_line`, each ending `\n`), `ticked` and `unticked` (the counts of `- [x]` and `- [ ]` lines outside fenced code) and, for the section a type declares as its checklist (`statuses.delivery.items`), `items`: per item `n`, `line`, `text`, `resolved`, `evidence` (the locators as written, or `null`) and `waived`, as the delivery rule judges them. |
| `preamble` | string or `null` | For a type that declares `sections`, the text between the header and the first section (`""` when none); `null` exactly when `sections` is `null`. |

Every key above beyond the ones the contract had is additive: a consumer written against the earlier
contract reads the new export unchanged. `raw_text` stays beside `sections` and remains the complete file. A record whose header is unreadable
is still split from its first line, since no header region is known.

## Configuration

**Specified in full by SPEC-3**, which moved it to `.urzua/config.yaml`. **Config-driven is the whole thesis** — the same binary must serve a
Python repo and a TypeScript monorepo with different directory layouts, different record types, and
different role requirements, without either forking it. If v0 needs code changes to work in the
second codebase, the founding claim is falsified and that's worth discovering in week two rather
than year two.

Configurable: record types and their directories, required fields per type and status, role
requirements, status enums, back-pointer patterns, and which checks are errors vs. warnings.

## Repository layout

Specified by `SPEC-21`. `ADR-4` decided the layout is language-first; `SPEC-21` records what it
currently is, because a frozen decision cannot track a living inventory.

## Acceptance suite

Specified in full by `SPEC-4`, and built by `MILE-101`. A validator is only as trustworthy as the
defects it has been shown to catch.

## Open questions

None. Every question this spec carried has been answered or routed:

| was asked | resolved by |
|---|---|
| Stable-ID encoding -- ULID vs UUIDv7 vs a prefix scheme | `ADR-21` -- ULID |
| Where merge-time display-number assignment runs | `MILE-89` |
| Whether one config expresses both corpora without an escape hatch | `MILE-51` -- run, verdict recorded |
| Whether "is this check wired to CI" belongs in `check` or elsewhere | `SPEC-15` -- `doctor` |
| Whether corpora can be anonymized without destroying their variance | `SPEC-2`, `RFC-19` |

## References

- ADR-1 (Rust), ADR-2 (record format), ADR-3 (identifiers)
- RFC-1 — core+profile schema, Embodiment, revision log
- SPEC-4 — the corpus acceptance suite that specifies the bug histories in full
- SPEC-2 (`check`), SPEC-3 (configuration), SPEC-4 (acceptance suite), SPEC-5 (`init`) — the children

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-07-29 | Initial spec. | **structural** |
> | 2026-07-29 | Layout changed from a root Cargo workspace to a polyglot layout with language directories at the root, per ADR-4. The original assumed Urzua was a Rust project; it is a product with a Rust component, and the integrations, dashboard, and infrastructure on the roadmap are not Rust-shaped. Crate names and responsibilities are unchanged. | **substantive** |
> | 2026-08-20 | Added `urzua init` to the command surface (SPEC-5). It was absent from the original surface entirely; the gap surfaced only when a bootstrap plan needed the command. Config moves to `.urzua/config.yaml`. | **substantive** |
> | 2026-08-20 | Split into a sequential set. `check` → SPEC-2, configuration → SPEC-3, acceptance suite → SPEC-4. This spec keeps its number and the cross-cutting rules that ~35 records and source files cite; the child specs restate nothing except where they narrow it. | **substantive** |
> | 2026-07-29 | Added a second set of five acceptance-test bug classes to §"Acceptance test: the three-corpus suite": enum completeness against corpus prose, check-exists-vs-check-wired, git-tracked discovery scoping, pre-retrofit reverse-reference scanning, and the permanent structural-vs-content-scope ceiling. Added a paired open question on `urzua doctor`. | **substantive** |
> | 2026-09-05 | Moved Embodiment computation out of `audit` and into `check` (as a rule) plus a new `urzua fix` command (ADR-18/19), since it turned out to be a per-record consistency check, not a cross-record reconciliation. `audit` narrows to supersession reciprocity and dangling references. | **substantive** |
> | 2026-09-05 | `migrate` split into `migrate ids` (implemented, ADR-3/21) and `migrate schema` (not yet implemented) — two different operations under one verb, not one command with mode flags. | **structural** |
> | 2026-09-06 | `migrate schema --report` implemented (ADR-22); waiver-assist and apply remain unimplemented, each blocked on a real design question named in that ADR. | **substantive** |
> | 2026-09-06 | Stdout is always the JSON report, unconditionally -- `--format` removed entirely (ADR-23, superseding ADR-7). Added `explain`/`graph` as read-only relationship queries (ADR-24). | **substantive** |
> | 2026-09-06 | `urzua new` implemented (ADR-27): fills a checked-in template or, absent one, synthesizes YAML frontmatter from `required_fields`; refuses rather than guessing a shape when neither applies. | **substantive** |
> | 2026-09-06 | `urzua audit` implemented (ADR-30): supersession reciprocity and dangling cross-references, reusing the same rule functions `check` calls rather than a second implementation. Read-only, as originally specified. | **substantive** |
> | 2026-09-07 | `check`'s `embodiment.consistency` rule now detects drift (RFC-5 tier 1, ADR-32): a `Realized-by` locator changed, per git history, since the `Realized-by` line was last touched. No schema change. CI's `rust` job checkout needs `fetch-depth: 0` for this to work at all -- a shallow checkout makes the rule silently find nothing. | **substantive** |
> | 2026-09-07 | Normalized the header to the single-line, bold-labelled blockquote style SPEC-2 through SPEC-6 already use (still `HeaderShape::Blockquote` per RFC-10 -- no field value or parsing behavior changed). **Why:** found live, reviewing SPEC-1 against the later specs -- MILE-75 tracks whether within-type sub-format drift like this deserves its own rule; this entry is the docs-only fix for this one instance while that's decided. | **structural** |
> | 2026-09-07 | Added `milestone` (ADR-34/SPEC-6) and `bug` (ADR-35) record types -- zero `urzua-core` changes, same footprint as `waiver`. Fixed two real defects found using them: `check`'s `paths` argument silently examined the whole corpus regardless of what was requested (BUG-1), and record identifiers required an exact 4-digit filename prefix, bounding every type at 9999 records, with matching now done by numeric value rather than exact string (BUG-2). | **substantive** |
> | 2026-09-07 | `urzua new` emits type-prefixed filenames (`ADR-36-slug.md`) going forward (ADR-36); legacy `NNNN-slug.md` filenames never get renamed and resolve identically forever. Caught and fixed a second, independent instance of BUG-2's defect class in `filename_title_consistency`'s own filename/H1 parsing. | **substantive** |
> | 2026-09-07 | Extended the child-spec table with SPEC-6, 8-15; shrank `new`/`fix`/`audit`/`explain`/`graph`/`migrate`'s inline `## Commands` prose down to one-line pointers, matching how `init`/`check` already point to SPEC-5/SPEC-2 instead of duplicating their design. **Why:** those commands got their own specs (MILE-77) and the inline prose had become a second, independently-drifting description of the same design -- no rule said which one won if they ever disagreed. `SPEC-3` entry corrected to no longer claim `doctor` (split out to SPEC-15). | **structural** |
> | 2026-09-09 | Added the new required `Subject` field (`MILE-91`): a one-line summary of what this spec covers, readable without opening `Purpose`. | **structural** |
> | 2026-09-11 | Added the `## Output contract` section (`ADR-46`, `BUG-19`): one shared `Report`/`Notice`/`emit()` contract every command implements, replacing five independently-hand-rolled JSON shapes. **Why:** `check`, `fix`, `new`/`explain`/`graph`/`doctor` each printed a different, incompatible shape, contradicting `ADR-7`'s own "every future command must emit this same shape" rule; a real duplicate-JSON-key bug was found and killed in an earlier draft of this design (a generic envelope composed in via `#[serde(flatten)]`) before it shipped. | **substantive** |
> | 2026-09-11 | Corrected this same section's opening sentence, which overclaimed "every command" when `urzua init`/`urzua migrate ids` are named exceptions two sentences later. **Why:** caught by review before merge -- the section contradicted itself within four lines. | **structural** |
> | 2026-09-11 | "Every command" is now literally true: `init`/`migrate ids` gained real `Report` types (BUG-20), so the exception carved out above is removed rather than left stale. `§urzua init` also corrected -- it claimed type selection and template creation, neither of which is built (SPEC-5 is still `Draft` for exactly that reason). | **substantive** |
> | 2026-09-19 | Narrowed to the CLI; `Version` `0.3` → `0.4`; revision log moved to the end of the document. **Why:** carried the repository layout (now `SPEC-21`), a duplicate of the acceptance suite it already said `SPEC-4` specifies in full, and five open questions every one of which had been answered or routed. The four exit criteria stay -- they are the standard, which is current truth -- and each now names the milestone reaching it, because a spec cannot report an unmet condition. The revision log had been sitting *inside* the Monorepo layout section, which is why removing that section destroyed it on the first attempt. | **substantive** |
> | 2026-09-19 | Retitled from *`urzua` v0 CLI* to *The `urzua` CLI*, and the file renamed to match. **Why:** the subject is the CLI, not one version of it. v0's exit bar is stated here because that is current truth about the standard, but the spec outlives it -- a spec whose number is permanent per subject (`ADR-14`) should not carry a version in its name. | **structural** |
> | 2026-11-02 | `urzua export --format json` implemented (`MILE-115`); `Version` `0.4` → `0.5`. **Why:** `export` declared only `agdr` and was unimplemented, so `scripts/generate-dashboard.py` grew a second parser of the corpus that could disagree with `check` (the published dashboard once showed 3 bugs against roughly 145 in the corpus). Added the command section and an "Export contract" naming every JSON field, including that the body is a single `raw_text` string because no type declares sections (`MILE-98`), and `ExportReport` in the report list. `--format agdr` and the no-flag default are unchanged (not implemented; `MILE-21`). | **substantive** |
> | 2026-11-02 | Export refuses a record symlinked outside the repository; `header_shape: none` records are `header_readable: true`. **Why:** review found `raw_text` could disclose an outside file, and headerless records were indistinguishable from malformed ones. | **substantive** |
> | 2026-11-04 | Exit bar restated: Phase 0 has a single exit (urzua governs its own repository in CI with zero standing warnings, and replaces one adopter's hand-written linter, which is then deleted); the second codebase, the full acceptance suite and the `new`-is-faster measurement move to the Phase 1 exit; `Version` `0.5` -> `0.6`. **Why:** Maintainer decision, 2026-11-04. | **substantive** |
> | 2026-11-04 | `Realized-by` locators pinned by content hash (`@sha256:`) after re-verifying each cited file against the Decision. **Why:** Re-verified against current code; maintainer decision 2026-11-04. | **substantive** |
> | 2026-11-04 | Exit bar restated again: Phase 0 is urzua reproducing, in its own repository and its own `.urzua/config.yaml`, the governance functionality a real adopter environment has, with zero standing warnings; replacing one adopter's hand-written linter (`MILE-102`) moves to the Phase 1 exit; `Version` `0.6` -> `0.7`. **Why:** Maintainer decision, 2026-11-04: Phase 0 is bootstrapping and parity on a solid codebase, and the adopter switchover follows it. | **substantive** |
> | 2026-11-04 | Bumped to `0.8`. Reworded the vacated-number sentence to say "spec number 7" in place of the retired record id, so `citation.resolution` no longer reads it as a dangling citation. The meaning is unchanged. **Why:** `MILE-156` -- the rule is now enabled in this repository. | **substantive** |
> | 2026-09-17 | Config moves from `.urzua/config.toml` to `.urzua/config.yaml` (`ADR-52`, shipped in the same change). The described mechanism changes, not just its rendering. | **substantive** |
> | 2026-09-18 | `Status: Draft` → `Accepted`, with `Embodiment`/`Realized-by` declared. **Why:** Every command this spec names ships: `new`, `check`, `explain`, `graph`, `audit`, `migrate`, `export` (with `--format`), `import`, `init`, `doctor`, `fix`. `main.rs` declares `//! Implements: SPEC-0001`. Its one outstanding promise -- *"which checks are errors vs. warnings"* as a v0 configuration surface -- was built by `MILE-80`. Verified against the binary before flipping rather than flipped in bulk -- `BUG-26` asked for exactly that, and it is why `SPEC-4` and `SPEC-5` are not flipped with these. | **substantive** |
> | 2026-11-04 | Moved two revision rows (2026-09-17, 2026-09-18) that sat above the revision log marker, outside its table, into the table. No wording changed. **Why:** the rows were orphaned from the log, so the revision-log table was not what `citation.path-exists` set aside. | **structural** |
> | 2026-11-04 | Bumped to `0.9`. Added `urzua refs refresh`, which rewrites the committed snapshot of issue and pull request numbers from the GitHub REST API (token from `GITHUB_TOKEN` or `GH_TOKEN`, `curl` transport, deterministic sorted output, exit `2` and no write on any failure); it is the only command that touches the network. **Why:** `MILE-143` -- the issue and pull request half of the cited-reference check needs a snapshot that `check` can read offline. | **substantive** |
> | 2026-11-04 | Bumped to `0.10`. A panic exits 2, the documented code for could not run, after printing its `not-run` result (Rust's default is 101); a closed stdout pipe ends the run without a panic. **Why:** `MILE-176` -- the hook's JSON contract and the process exit code disagreed, and `urzua check \| head -1` panicked. | **substantive** |
> | 2026-11-04 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-cli/src/main.rs` 1b6a076de8bd -> e085b319c363, `rust/crates/urzua-cli/tests/check_integration.rs` 288a08b371a8 -> b668d62f2f4a, `rust/crates/urzua-cli/tests/export_integration.rs` 510343733f3f -> e1ad4b495f5b. Reason: Re-verified: spec revision log is current through v0.10; main.rs and test changes add index, refs, fix flags, --fail-on and panic exit 2, all specified. **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-04 | Bumped to `0.11`. Added rows for `urzua rules` and `urzua index` to the child-spec table; both commands are specified in `SPEC-2` (the rule table, `index.freshness`) and `SPEC-3` (`indexes`). No behaviour changes. **Why:** drift review of 2026-11-04: the table named neither command, so a reader could not tell where they are specified. | **structural** |
> | 2026-11-04 | Bumped to `0.12`. The export contract gains `sections` and `preamble` (`MILE-115`). **Why:** the ADR, bug and milestone types now declare `sections`, so the condition the contract named for adding them holds. A type with no declaration gets an explicit `null`, not an absent key: absence reads as "not exported", while `null` states "no declaration" and `[]` states "declared, none present", so no consumer takes a silent default. Aliases resolve to the declared name as in `MILE-165`. | **substantive** |
> | 2026-11-05 | Bumped to `0.13`. Narrowed to the item the decision concerns; re-pin approved by the maintainer's 2026-11-04 drift decision (`ADR-74`, `MILE-185`): `main.rs` to `Command` (lines 89-237), `emit` (lines 39-56); `check_integration.rs` to `help_exits_0_with_plain_text_not_json` (lines 773-790), `a_bad_flag_emits_json_not_a_panic` (lines 792-808), `check_exits_0_on_a_clean_corpus` (lines 68-93), `check_exits_1_on_a_missing_required_field` (lines 95-117), `check_exits_2_when_no_config_exists` (lines 119-129). **Why:** an unrelated edit to a volatile file must not stale this pin again; the spans were chosen by the author of this change and not reviewed line by line by the maintainer. | **structural** |
> | 2026-11-05 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-cli/tests/export_integration.rs` e1ad4b495f5b -> ee81adceb0d7. Reason: Drift review of 2026-11-04, recommendation (a). The only change to export_integration.rs since the pin is one added fixture and test (`export_json_emits_declared_sections...`, MILE-115, 76 lines); no existing test changed, so the output-contract coverage this spec cites holds. **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-05 | Bumped to `0.14`; the existing `Realized-by` evidence is unchanged. **Why:** the maintainer approved moving this spec to `Shipped`, and a spec is a living document whose version moves with each such change. | **structural** |
> | 2026-11-05 | Bumped to `0.15`. Status changed from Accepted to Shipped. **Why:** Maintainer decision, 2026-11-05: its Realized-by evidence computes Verified and an independent review judged it sound. | **substantive** |
> | 2026-11-05 | Bumped to `0.16`. Re-baselined (BUG-50, attested by this PR's review): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs#check_exits_0_on_a_clean_corpus` 890414a9c2c9 -> 07cd765af78d. Reason: BUG-50 made a missing revision log a finding, so the clean-corpus fixture gained a revision log; the exit-0-on-a-clean-corpus behaviour this spec cites is unchanged **Why:** the pinned evidence changed and the PR review is the human re-verification that the claim still holds. | **structural** |
> | 2026-11-05 | Bumped to `0.17`. `check` gains `--stdin-path`, named under `urzua check` and specified in `SPEC-2`. **Why:** `MILE-191`, `ADR-78` item 2. | **substantive** |
> | 2026-11-05 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 89-243) 4ec5a0737546 -> 4d5cc9cf4b35. Reason: The Command enum span changed only to add check's --stdin-path flag, which this spec now names; the rest of the pinned surface is unchanged **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-05 | Bumped to `0.15`. `urzua audit` is a deprecated alias of `check`, and `check` takes `--rules`. **Why:** `MILE-190`, `ADR-79`. | **substantive** |
> | 2026-11-05 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 89-249) 4d5cc9cf4b35 -> 2e660f5d188b. Reason: The Command enum span changed to add check's --rules flag, which this spec now names; the rest of the pinned surface is unchanged **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-05 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 89-248) 4d5cc9cf4b35 -> 6329cd27ceb0. Reason: audit.rs now runs check's engine over the configured rules with a deprecation notice, and Command::Audit's help describes the deprecated alias (ADR-79 as amended, MILE-190); the supersession-reciprocity behaviour ADR-30 cites is unchanged, now reported through check, and the pinned test body changed only to match **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-05 | Bumped to `0.19`. Named `urzua migrate config` beside the other two `migrate` operations and added `schema_version_error` to the could-not-run contract. **Why:** `ADR-77` / `MILE-34`. | **substantive** |
> | 2026-11-05 | Bumped to `0.20`. Adds `urzua roadmap` to the command surface and `RoadmapReport` to the report list; the export contract gains an optional `roadmap` key, present only when `roadmap.pairs` is declared. **Why:** `MILE-182`, decided in `ADR-82`: the roadmap is part of `export --format json` only for a repository that opted in. | **substantive** |
> | 2026-11-05 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 89-256) 6329cd27ceb0 -> e253d0d7ef6f. Reason: The Command enum span (main.rs#Command) changed only by adding the Roadmap subcommand variant for 'urzua roadmap' (MILE-182, ADR-82), a doc comment and a unit variant; no existing variant or its attributes changed, so the command surface this spec cites is intact and the new subcommand is documented in SPEC-1 0.20 and SPEC-2. **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-05 | Bumped to `0.21`. Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs#help_exits_0_with_plain_text_not_json` (lines 884-899) 1e3eb7deafd1 -> b188b2cc7639, `rust/crates/urzua-cli/tests/check_integration.rs#a_bad_flag_emits_json_not_a_panic` (lines 901-915) 21de607499b2 -> eb8bfb4d7474, `rust/crates/urzua-cli/tests/check_integration.rs#check_exits_0_on_a_clean_corpus` (lines 67-90) 07cd765af78d -> 585cb12f3f55, `rust/crates/urzua-cli/tests/check_integration.rs#check_exits_1_on_a_missing_required_field` (lines 92-112) cca33395d984 -> 95b88e795e9a, `rust/crates/urzua-cli/tests/check_integration.rs#check_exits_2_when_no_config_exists` (lines 114-122) fffd3008d4cf -> ebf81ea1fb85, `rust/crates/urzua-cli/tests/export_integration.rs` ee81adceb0d7 -> ffeb24dfae4a. Reason: The cited tests only changed how their fixture directory is owned: each now holds a common::TempDir (or common::TempFile) guard that removes it on drop instead of calling remove_dir_all (BUG-193); the assertions and the command surface and export contract they pin are unchanged. **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-05 | Bumped to `0.22`. Corrects the two `#311` rows that re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (the row for lines 89-249, 4d5cc9cf4b35 -> 2e660f5d188b, and the row for lines 89-248, 4d5cc9cf4b35 -> 6329cd27ceb0; the second is the live pin). Accurate reason for both: `check` gained `--rules <ID,...>` and `Audit`'s doc comment now describes the deprecated alias; no other variant changed. The second row's reason was copied from `ADR-30`'s row and cited a test (the supersession-reciprocity test) that this spec does not pin. **Why:** an independent check of the re-pin reasons found the earlier row incomplete or inaccurate; corrected here without rewriting it. | **structural** |
> | 2026-11-06 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 92-273) e253d0d7ef6f -> d0015ed73762. Reason: The pinned Command enum in main.rs gained a Harness subcommand variant (urzua harness) with the HarnessTarget and HarnessRun enums defined beside it; the other variants, the pinned emit function and the pinned tests are unchanged. **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-06 | Bumped to `0.24`. Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 92-278) d0015ed73762 -> 6f77c3055678. Reason: The pinned Command enum span in main.rs, which already carries the Harness variant from the harness install change, gained only the optional --actor argument (agent or human) with its doc comment on the Fix variant (MILE-201, ADR-89); the ActorArg enum sits outside the pinned span. No existing variant or option changed, so the command surface this spec cites is intact. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-06 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 92-285) 6f77c3055678 -> 6be4a09f031d. Reason: The Command enum span changed only to add check's --actors FILE flag (the identities diff.decider-required reads), which SPEC-1 now names under urzua check; every other subcommand in the pinned span is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-06 | Bumped to `0.25`. Names `urzua check --base REF --actors FILE` under `urzua check`, the host identities `diff.decider-required` reads (`SPEC-2`). **Why:** `MILE-200`, `ADR-89` section 4. | **substantive** |
> | 2026-11-06 | Bumped to `0.26`. `urzua export` and `urzua import` require `--format`; the `agdr` default is gone, so a bare `urzua export` says a format is required instead of reporting an unimplemented one. `urzua fix --help` says what is implemented (tier 1 and `--rebaseline`). **Why:** the second-pass review (`cli.md` #11): the defaults named a format that is not implemented and the help text no longer matched `fix`. | **substantive** |
> | 2026-11-06 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: unspecified): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 92-288) 6be4a09f031d -> c61774c9d4cb, `rust/crates/urzua-cli/tests/export_integration.rs` ffeb24dfae4a -> 188eded0b56a. Reason: main.rs#Command: export and import now require --format (the agdr default is removed) and the fix help text names what fix does; no change to any other command, flag or output; export_integration.rs: the bare `export` case now asserts the `--format` required error instead of the not-implemented one, and the `agdr` case is kept **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-06 | Bumped to `0.27`. `urzua refs refresh` dates the snapshot with the current UTC date. **Why:** maintainer decision of 2026-11-05: every date comparison uses UTC; the date was the machine's local date. | **substantive** |
> | 2026-11-07 | Bumped to `0.28`. `urzua new` names the numbers it skipped, with the reason, in the report and not on stderr. **Why:** Maintainer decision, 2026-11-07, recorded as an amendment to `ADR-93`; the detail is in `SPEC-12`. | **substantive** |
> | 2026-11-07 | Bumped to `0.29`. `urzua fix` without `--apply`: `--ids` narrows the dry-run report and an `--ids` entry that matches nothing is a failure, as under `--apply`; `--force`, `--by` and `--actor` are usage errors (exit 2). **Why:** maintainer decision of 2026-11-07, from the CLI review: a typo'd `--ids` read as "nothing to do". | **substantive** |
> | 2026-11-07 | Bumped to `0.30`. One earlier revision-log row now writes the pipe inside its code span as `\|`, so the table reads the same under the escape-aware row parser; no behaviour of the CLI changes. **Why:** `MILE-213` -- a log's columns are read by header name, and an unescaped pipe in a cell widens the row. | **structural** |
> | 2026-11-07 | Bumped to `0.31`. `urzua explain` takes `--rule <rule-id>` in place of a path, to print one rule; the command's pointer to `SPEC-13` says so. **Why:** maintainer decision of 2026-11-07 (the `ADR-96` amendment of that date). | **substantive** |
> | 2026-11-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 94-302) c61774c9d4cb -> 166509473a45, `rust/crates/urzua-cli/tests/export_integration.rs` 188eded0b56a -> 05e83d290448. Reason: main.rs#Command: the Explain variant gained an optional --rule <RULE_ID> flag, its path argument became optional (required unless --rule is given) and its doc comment and usage line were extended; no other variant changed. export_integration.rs: its only change since the pin is the earlier one-line switch of run_urzua to common::urzua() (stubbed gh), unrelated to this PR; both cited behaviours (the Command surface, export) still hold. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 94-338) 166509473a45 -> a6f09ebb5aa7. Reason: Read the diff of the pinned main.rs Command enum: it gained a Reverify variant (the new urzua reverify subcommand with its --ids, --apply, --pin-only, --by, --actor, --force and --reason flags) and an arm in main's dispatch; every existing variant is unchanged, so the command surface SPEC-1 describes still holds with one added command. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Bumped to `0.32`. The CLI gains `urzua reverify` (`ADR-97`, `SPEC-8`), the attributed renewal of an expired claim; the pin on the `Command` enum is re-baselined above. No other command changes. **Why:** `MILE-129`, the build of `ADR-97`. | **substantive** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 94-338) a6f09ebb5aa7 -> 3476a956db42. Reason: Read the diff of each pinned file since the old pin and the claim still holds. main.rs#Command: only the doc comment on the Init variant changed, so its --help text now says --dry-run prints the config the real run would write instead of calling it byte-identical to the real run; no variant, flag or argument changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Bumped to `0.33`. The pins this spec's `Realized-by` holds on files changed in this change were re-baselined (the `Re-baselined` row above); no behaviour this spec describes changed. **Why:** a revision-log entry that adds a structural change needs a `Version` bump (`revision-log.version-bump-required`). | **structural** |
> | 2026-11-08 | Bumped to `0.34`. The CLI gains the global `--as-of YYYY-MM-DD` evaluation date and a top-level `as_of` on the reports of `check`, `audit`, `fix` and `reverify`, with its refusals; no pinned symbol of this spec changed. **Why:** maintainer decision of 2026-11-08 (the second `ADR-97` amendment of that date): a verdict must be reproducible and upcoming expiries previewable. | **substantive** |
> | 2026-11-09 | Bumped to `0.35`. Note on the log: The version numbers of earlier `Bumped to` rows are not strictly increasing, and history is not rewritten: the order of the rows is the order the changes landed, and the current `Version` header is authoritative. Rows affected: `0.15` appears twice (the `Accepted` to `Shipped` row and the later `urzua audit` row), and the `0.15` `audit` row comes after `0.17`. **Why:** a review found the out-of-order and repeated numbers and a reader could be misled about which row introduced which version. | **structural** |
> | 2026-11-09 | Bumped to `0.36`. Re-pin rows in this revision log were reworded to name who re-verified, matching the tool's wording since 2026-11-09; hashes, reasons and dates are unchanged. **Why:** Maintainer decision, 2026-11-09. | **structural** |
> | 2026-11-13 | Bumped to `0.37`. The CLI gains `urzua waive --from-report` (`ADR-91`, `SPEC-25`), previewing the pending waivers it would draft; the `Command` enum pin is re-baselined in the Re-baselined row. **Why:** `MILE-205`. | **substantive** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 114-378) 3476a956db42 -> 16e36c6e826f. Reason: Read the diff of each re-pinned file against main. the Command enum gained one Waive variant (urzua waive --from-report, with --rule, --path and --by); every existing variant is unchanged, so the command surface SPEC-1 describes still holds with one added command. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 114-381) 16e36c6e826f -> 5d496742ffbe. Reason: Re-pinned after PR4 of MILE-205 (urzua waive --apply), the stated delta being: main.rs: `waive` gains the `--apply` flag and a WaiveArgs struct, and `waive` joins the `--as-of` refusal match; no other command or output changed. The claim holds as the changed code does not alter what this record states. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 114-365) 5d496742ffbe -> fcb93f9409e5. Reason: Re-pinned after PR4 of MILE-205 (urzua waive --apply), the stated delta being: main.rs: `Command::Waive` now holds a clap WaiveArgs struct (defined in commands/waive.rs) that gains `--apply`, and `waive` joins the `--as-of` refusal match; the waive arm of main() shrinks to one line to stay under the SPEC-22 bound; no other command or output changed. The claim holds as the changed code does not alter what this record states. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Bumped to `0.39`. The CLI gains `urzua mcp` (`ADR-99`, `SPEC-26`), a read-only MCP server over stdio; the `Command` enum pin is re-baselined in the Re-baselined row. **Why:** `MILE-29`. | **substantive** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 114-377) fcb93f9409e5 -> 9abff7e3a62a. Reason: Read the diff of main.rs#Command against main. The Command enum gained one Mcp variant (urzua mcp --root); every existing variant is unchanged, so the command surface SPEC-1 describes still holds with one added command. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Bumped to `0.40`. `## Commands` describes `urzua init` as it now ships: adopt, and greenfield type selection with `--types`, `--dir`, built-in profiles and starter templates (`SPEC-5`, `MILE-114`), replacing the sentence that called them target design. **Why:** `MILE-114` built them. | **substantive** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 114-388) 9abff7e3a62a -> 01c366f162d3. Reason: Read the diff of main.rs (and the Command enum in SPEC-1's pin) against main: the Init command gained the --types and --dir options with their help text and reaches init::run through a new dispatch_init; the Mcp command main added is untouched. No other command or option changed. The claim each record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Bumped to `0.41`. `urzua mcp` serves all five tools (`SPEC-26`). **Why:** `MILE-29`. | **substantive** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#emit` (lines 44-69) 29d071bbb823 -> 660eb5588313. Reason: Read the diff of rust/crates/urzua-cli/src/main.rs against main. emit now serializes through a private WithNextAction wrapper that appends next_action and next_action_reason after the report's own keys, and falls back to a could-not-run JSON with exit 2 when a report cannot serialize as an object; report_value (used by urzua mcp) is added; the panic hook JSON gains both keys as null (MILE-72). emit still writes one JSON document and otherwise returns the report's exit code, so the claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Bumped to `0.42`. The `emit` pin was re-baselined for the `next_action` keys every command's JSON now carries (`SPEC-2` 0.160, `MILE-72`); this spec states no output key list, so nothing it says changes. **Why:** `MILE-72` -- the re-pin row above is structural and `revision-log.version-bump-required` asks for a bump. | **structural** |
> | 2026-11-14 | Bumped to `0.43`. `## Commands` describes `urzua waive --from-report` as it ships (it writes the drafts with `--apply`, and exits 1 on a partial failure) and lists `urzua migrate filenames` (`SPEC-14`); the `urzua new` help text no longer says the skipped numbers are named on stderr (the `Command` pin is re-baselined in the row below). **Why:** the docs-versus-binary review of 2026-11-14 found the `waive` paragraph saying `--apply` was the next change and the command list missing `migrate filenames`. | **substantive** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 153-427) 01c366f162d3 -> 9857ecf424a9. Reason: Read the diff of rust/crates/urzua-cli/src/main.rs against main: only help text changed. The doc comment of the New command now says the skipped numbers are in the JSON skipped field (stderr stays empty of them), and the --as-of help names waive among the commands that accept it. No command, flag, output key or behaviour changed, so each claim this record makes about main.rs (and SPEC-1's about the Command enum) still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 153-427) 9857ecf424a9 -> c06e873285d4. Reason: Read the diff of rust/crates/urzua-cli/src/main.rs against main: only help text changed. The doc comment of the New command now says the skipped numbers are in the JSON skipped field and not on stderr, and the --as-of help names waive among the commands that accept it. No command, flag, output key or behaviour changed, so each claim this record makes about main.rs (and SPEC-1's about the Command enum) still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Bumped to `0.44`. Success criterion 1 cites `MILE-99` for this repository's pre-push hook only and `MILE-100` for the second codebase's hook and CI. The criterion's wording is unchanged. **Why:** an external review (finding 9.4) found the citation implying `MILE-99` covers a hook in two codebases; it covers one. | **substantive** |
> | 2026-11-14 | Bumped to `0.45`. The Purpose and success criterion 1 now name the two codebases: this repository (Rust) and the adopter (a primary language other than Rust), each via pre-push hook and CI; they no longer say "two adopters" or "at least two" targets. **Why:** maintainer decision of 2026-11-14, asked whether Phase 1 needs two real adopters or this repository plus the adopter: "Own repo + adopter". This records the reading `MILE-100` took on 2026-11-13 as a decision. | **substantive** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/export_integration.rs` 05e83d290448 -> 58ac0e2a0da0. Reason: export_integration.rs: export_json_refuses_a_record_symlinked_outside_the_repository now asserts exit code 2 instead of not 0; unchanged behaviour **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Bumped to `0.46`. The test files this spec's evidence pins were hardened (exact exit codes, isolated git, visible root skips); the pins are re-baselined in the row above and the specified behaviour is unchanged. **Why:** the review's test findings; a re-baseline row is structural, so the version moves with it. | **structural** |
> | 2026-11-14 | Bumped to `0.47`. The export's refusal of a record symlinked outside the repository is the guard every corpus command now applies, and it also covers a link to a file outside the record type's directory. **Why:** `ADR-89` amendment of 2026-11-14. | **substantive** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/export_integration.rs` 58ac0e2a0da0 -> 2bb508f31a96. Reason: Pinned file(s) changed by the symlinked-record refusal: export_integration.rs: a revision row appended by an earlier re-pin in this change. The record's claim is unaffected by these changes. (Re-applied after the follow-up review and merging main.) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Bumped to `0.48`. `urzua refs refresh` requests the pages of a listing `issue_refs.workers` (default 4) at a time when the first answer names its last page, and follows the listing on serially if that last page still has a next. **Why:** the adopter switchover (item 10): 5,700 numbers took about 75 s paged serially. | **substantive** |
> | 2026-11-16 | Bumped to `0.49` for the re-pin of `main.rs#Command` above: `fix` gains `--conflicts` (`SPEC-8`). **Why:** the version moves with every structural row. | **structural** |
> | 2026-11-16 | Bumped to `0.50`. Added `urzua hooks` (`install`, `status`, `uninstall`, `run`) to the table of command specs, described in `SPEC-15`. **Why:** `MILE-220` adds the command that wires the git hooks `doctor` reports (`ADR-71` amendment of 2026-11-16). | **substantive** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 153-435) c06e873285d4 -> 2cb2ba5be872. Reason: main.rs Command gains the fix --conflicts flag with its help text; the other commands and flags are unchanged. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 153-439) c06e873285d4 -> 715b47e1e987. Reason: main.rs adds the `hooks` subcommand (install, status, uninstall, run) with its dispatch and command name; the existing commands, emit and the output contract are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-cli/src/main.rs#Command` 2cb2ba5be872 and 715b47e1e987 -> a026b8ea9482; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 155-461) a026b8ea9482 -> 73520dae877a. Reason: the Command enum gains the --pin, --replace and --remove flags of urzua fix; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 155-466) 73520dae877a -> 2f6358f2eb76. Reason: the Command enum gains the --base option on fix; the claim this record makes still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 155-481) 2f6358f2eb76 -> b159255bae85. Reason: main.rs: the explain command gains --types and --type <name>, dispatched to the new explain_types command; the path and --rule forms and every other command are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 155-485) b159255bae85 -> 6fd88eb379b6. Reason: main.rs: the explain command gains --types [--full] and --type <name>, dispatched to the explain_types command with a summary, full or one-type mode; the path and --rule forms and every other command are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 155-485) 6fd88eb379b6 -> 627348115797. Reason: main.rs: explain's --full is refused with --type (it already required --types); no other argument or command changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 155-485) 627348115797 -> 7b9bda2d7cfa. Reason: main.rs: explain accepts --full with --type only to refuse it with the command to run instead, and --full conflicts with a path or --rule; no other argument or command changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 155-485) 7b9bda2d7cfa -> 03ad5f3a47f4. Reason: main.rs: explain accepts --full alone only to refuse it with the command to run, and its --type dispatch is unchanged; no other argument or command changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 155-486) 03ad5f3a47f4 -> 25e879434670. Reason: main.rs: the --full help text names the rules set in the configuration and the path gates; no argument or behaviour changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 155-488) 25e879434670 -> 1e4a23278dfd. Reason: main.rs: the explain help gains one sentence on what --types does not say; no argument or behaviour changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#emit` (lines 45-52) 660eb5588313 -> f71754a09fce. Reason: main.rs#emit: emit's body moved into emit_as(report, inline_arrays) and emit calls emit_as(report, false), so every command still prints through the one function with unchanged output; emit_compact is added beside it for the explain --types summary. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-18 | Bumped to `0.51`. Added `urzua board` and `export --no-raw-text` to the command surface, and to the export contract the record keys `title`, `title_is_fallback`, `fields`, `status`, `state`, `state_decided_by`, `waiting_on`, `ready`, `gated_moves`, `parent`, `children`, `children_by_state`, `state_disagrees_with_children`, `refers_to`, `unresolved_refs`, `referred_by` and `link`, the section keys `ticked`, `unticked` and `items`, and the top-level `type_roles` and `read`; records are ordered by the number in their id within a type. **Why:** `MILE-330` and its amendment of 2026-11-18, and `MILE-344`: a view of the records should read what it needs from the export instead of recomputing it. Decided by the builder on 2026-11-18, pending maintainer review. | **substantive** |
> | 2026-11-18 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 155-511) 1e4a23278dfd -> e156c61f2247. Reason: main.rs: a Board command and export's --no-raw-text flag are added and dispatched; no existing command or flag changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-18 | Bumped to `0.52`. `state` gains `open`, for a record that is neither finished nor dropped in a type that declares no `statuses.progress`; `not-started` now needs a declared progress set the status is not in; `state_decided_by` and `children_by_state` follow; `type_roles` gains `progress_declared` and `waits_through`; a served board answers `GET /check` and does not run `check` for `GET /`. **Why:** a repository that declares no progress set had records at an in-progress status shown as "not started"; the rule that a state comes only from a declaration is right and the word was wrong. Decided by the builder on 2026-11-18, pending maintainer review. | **substantive** |
> | 2026-11-18 | Bumped to `0.53`. A served board answers `GET /stamp` and refreshes itself when the digest it returns changes; a Refresh button and the time of the last read are in its header. **Why:** the maintainer asked for the served board to update itself and show when it last did. Decided by the orchestrator on 2026-11-18 from the maintainer's words (the 15-second interval, the path, pausing while hidden), pending maintainer review. | **substantive** |
> | 2026-11-18 | Bumped to `0.54`. The export's `ready` means work someone can pick up (not under way, of a type that declares statuses, waiting on nothing) and its difference from `roadmap.ready` is stated; a record whose header cannot be read has state `none` (`header-unreadable`), is not ready and has no tree; a `part_of` field naming several records gives `parent: null` and `parent_ambiguous`; `children_by_state` counts the children listed; the keys' descriptions say the ids are the records' own; `urzua export` gains `--no-text` and `--no-checklist-items`; the served board handles each connection on its own thread up to a cap, caches its page and one `/check` run against the digest, and takes `--allowed-host`. **Why:** the review of the board's pull request: an unreadable record was exported as ready work, `ready` listed under-way records, and one slow client or one `urzua check` could stall the server. Decided by the builder on 2026-11-18, pending maintainer review. | **substantive** |
> | 2026-11-18 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 167-536) e156c61f2247 -> f08b2cd956eb. Reason: main.rs: export gains --no-text and --no-checklist-items, board gains --allowed-host, and their dispatch moves into dispatch_export and dispatch_board; no existing flag changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-18 | Bumped to `0.55`. `type_roles` gains `unplaced_statuses`, and `read` gains `uncommitted_config_changes`, beside `uncommitted_record_changes`, true while the configuration file has uncommitted changes and `null` when the file cannot be placed inside the repository or git cannot be asked; the meaning of `uncommitted_record_changes` is unchanged. **Why:** an adopting repository's first use of the board: a type with statuses between its start and its end and no `statuses.progress` shows those records as open, which the board and its JSON answer should say only for such a type, and a modified configuration changes what the board shows while the record-change flag stays false. Decided by the builder on 2026-11-18, pending maintainer review. | **substantive** |
> | 2026-11-18 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 167-541) f08b2cd956eb -> 57344b8c2562. Reason: main.rs#Command: the Board variant gained one boolean flag, --prompt (conflicts with --serve and --out, prints a JSON answer and writes no file); the spec defers the board's surface to docs/reference/board.md, which now documents it, and no other variant changed, so the command surface the spec states still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-18 | Bumped to `0.56`. The description of `state_disagrees_with_children` names the rule `status.children-agreement` (SPEC-2) that reports the same two cases and says a `dropped` record never disagrees; the key's meaning is unchanged. **Why:** an adopting repository ran a script over the export to fail on this key because `check` had no rule for it. Decided by the builder on 2026-11-18, pending maintainer review. | **substantive** |
> | 2026-11-19 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 167-551) 57344b8c2562 -> 564b30f48e0f. Reason: `board`'s `--port` and `--allowed-host` arguments gain `conflicts_with = "prompt"`; nothing else in `Command` changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Bumped to `0.57`. Adds `urzua describe` to the commands (`MILE-359`): what a caller needs to invoke urzua, generated from the argument definitions, in the published agent CLI contract's `describe` shape, at contract version `1.0` until `MILE-370`. **Why:** the published agent CLI contract's RFC-4, which the maintainer accepted ("I accept RFC, and yes allow option can be outside rule", the contract's RFC-4, revision row of 2026-11-24), makes `describe` the place an agent reads a command's inputs. | **substantive** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 167-569) 564b30f48e0f -> 9eda7e0bcd3d. Reason: Read the diff of main.rs: the Command enum gains a Describe variant with its doc comment, dispatch gains its arm (commands::describe::run with Cli::command()) and command_name its name; 21 existing arguments gain a one-line doc comment (help text, used as describe's means). No existing argument, default or dispatch path changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Bumped to `0.58`. `describe`'s top-level `args` is empty: `--config` and `--as-of` are declared on the commands that accept them, and relations refused in code are declared as `conflicts_with` and `requires`. **Why:** the published agent CLI contract's maintainers, answering review on pull request #647: top-level means every command accepts it, and describe states the interface, not how the parser is built. | **substantive** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 167-570) 9eda7e0bcd3d -> 5b3a6c876fa4. Reason: Read the diff of main.rs: one doc comment on explain's path argument gains a sentence saying it is required unless --rule, --types, --type or --full is given (describe's means); no argument, default or dispatch path changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Bumped to `0.59`. A `not-run` report gains `error_kinds`, an array holding the one kind of its cause (`usage`, `config`, `environment` or `internal`); a refusal states its kind where it is made, since `Failure` has no conversion from a bare message, so an argument error noticed deep in a command (an unknown rule id, a record type that does not exist, a reason that is too short, a batch over `max_batch`) is `usage` and no emitter supplies a default; `waive --apply`'s `not-run` report and the `harness` and `hooks` reports that print `not-run` carry it too; a usage error's `error` names its argument in one sentence without the parser's `Usage:` block; the panic report prints its text on one line under `error`, not `panic`, with `error_kinds` `["internal"]`. The `panic` key is replaced, as `MILE-365` says; no other key is renamed or removed. **Why:** `MILE-365`, one piece of conforming to the published agent CLI contract 1.1, whose RFC-4 the maintainer accepted ("I accept RFC, and yes allow option can be outside rule", the contract's RFC-4, revision row of 2026-11-24); the contract's `v1.1.0-rc.4` replaced `error_kind` with the array `error_kinds`, an amendment its maintainer chose as "A list of kinds" (the same record, revision row of 2026-11-24). | **substantive** |
> | 2026-11-29 | Bumped to `0.60`. Each `records` entry of the export contract gains `evidenced_by`: the record's `Realized-by` locators at a declared tier and the `Verifies:` comments that name it, each with path, line, tier and source. **Why:** `MILE-378` -- nothing answered which tests cite a record. | **substantive** |
> | 2026-12-02 | Bumped to `0.61`. `check --stdin-path` gains `--at <rev>`, named under `urzua check` and specified in `SPEC-2`. **Why:** `MILE-399` -- a caller judging a pull request needs each commit's answer, not the work tree's. | **substantive** |
> | 2026-12-02 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 172-582) 5b3a6c876fa4 -> 0660cbb9e155. Reason: main.rs#Command: check gains the --at <REV> argument with its help text (MILE-399); no other command or flag changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 173-588) 0660cbb9e155 -> ddf97a9e42ba. Reason: Read the diff of each pinned file. main.rs#Command: the New variant gains the `--in <FOLDER>` argument; no other variant changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Bumped to `0.62`. `init` without `--types` in a repository with no records refuses and suggests it; it no longer asks on a terminal. **Why:** `MILE-366` item 1 removes the menu (#745); a review of #745 found this sentence still described it. | **substantive** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 180-595) ddf97a9e42ba -> 4c8166dfb75e. Reason: main.rs: the Init command's doc comment (its --help text) says init without --types refuses and suggests it instead of asking on a terminal; no code changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 180-596) 4c8166dfb75e -> b007f9049841. Reason: main.rs: only the doc comment (help text) of fix --pin changed, saying it also gives a first pin to a locator of a category embodiment.tiers declares (MILE-405); no flag, command or output changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Bumped to `0.63`. `urzua roadmap --format html` writes the roadmap as one page (`--out`) or serves it (`--serve`, `--port`, `--allowed-host`), marking a record past its declared target with the test `schedule.past-target` applies; JSON stays the default. **Why:** `MILE-410`'s Done-means item for the HTML page and `--serve`, in this pull request. | **substantive** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 180-627) b007f9049841 -> db9486d6fc83. Reason: main.rs: the Roadmap command gains the --format, --out, --serve, --port and --allowed-host arguments and a RoadmapFormat enum, and its dispatch passes them on; no other command, emit or exit path changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Bumped to `0.64`. `urzua roadmap --repo <path>` (repeatable) merges each repository's roadmap, read under its own configuration, with ids qualified `<name>:<id>`; a dependency written `<name>:<id>` resolves to a record in a repository that is read and orders work across them, and `repositories` reports the records examined per repository. **Why:** `MILE-410`'s last Done-means item and `RFC-50`'s qualified reference, in this pull request. | **substantive** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 180-632) db9486d6fc83 -> 76a966907c3d. Reason: Read the diff of each pinned file after merging main. main.rs: the new subcommand gains --name and passes it to new::run; report.rs: adds Examined.name_ids, ExplainReport.record_id, NewReport.name and display_number as Option, NewName and NameSource; the Command enum gains the name argument; no other command or output path changed (ADR-112, MILE-380) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 180-639) 76a966907c3d -> 641fb217109c. Reason: main.rs: the Roadmap command gains a repeatable --repo argument and dispatch_roadmap passes it to roadmap::run; no other command, argument, emit path or exit path changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 180-648) 641fb217109c -> 52ce68c52ff8. Reason: main.rs Command (hand-merged): main's roadmap gains --repo (MILE-410, #787) and this branch's fix gains --from-commit (MILE-413); both arguments are kept, and nothing else in the Command enum changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 180-658) 52ce68c52ff8 -> 3a8567df0a7d. Reason: MILE-415 added an optional --ref argument to the board and roadmap commands in main.rs, an optional read_at field on RoadmapReport in report.rs, and ref-aware session opening in roadmap.rs; every pinned behaviour is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 180-655) 52ce68c52ff8 -> 5f28fb6026bd. Reason: Read the diffs. main.rs: check, explain, fix, reverify and waive declare their argument conflicts and requirements to clap (conflicts_with, requires) and the explain --full refusals are gone; fix_evaluation_date keeps its --as-of with --apply refusal. fix.rs and reverify.rs: the code checks for those pairs are removed, the other usage checks are unchanged. check.rs: the --stdin-path with PATHS, --base or --actors check is removed, the --at checks stay. describe.rs: CODE_RULES is deleted, the requires-any and required-unless tables stay. explain_types.rs: refuse_full_with_type and refuse_full_alone are removed. waive.rs: --apply conflicts with --as-of. The tests assert the parser's cannot-be-used-with wording and a null next_action for explain --full. Each cited behavior is otherwise unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 180-665) 3a8567df0a7d -> 3cc9be5d7cbe. Reason: main.rs Command (auto-merged): main's --ref argument on board and roadmap (MILE-415) and this branch's clap conflicts_with and requires declarations both sit in the Command enum; no other argument or behaviour changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 180-648) 52ce68c52ff8 -> 08035402df65. Reason: main.rs changed only in the doc comments of the init subcommand and its --types argument, which now name the milestone profile; the pinned behaviour is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 180-658) 3a8567df0a7d -> 1cde4f197675. Reason: main.rs#Command: after merging main the symbol differs from main's pinned text only in the init subcommand's doc comments (the --types profile list now names milestone, skill and command); the roadmap and board --ref arguments from main are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 180-665) 1cde4f197675 -> dd224f3ffa97. Reason: main.rs#Command: after merging main, the symbol differs from main's pin only by this branch's clap conflicts_with, conflicts_with_all and requires declarations and the explain --full refusal removal; main's --ref argument and init doc comments are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 180-663) 3a8567df0a7d -> 4742d1cb309e. Reason: MILE-375 only, main.rs differs from main's pinned copy in one way: the check subcommand (Command::Check) gains a boolean --actors-expected argument, passed through dispatch into CheckArgs. MILE-415's board and roadmap --ref arguments are already on main and accounted for by its own re-pin row; every pinned behaviour is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 200-690) dd224f3ffa97 -> f077d504fff1. Reason: main.rs#Command: the check subcommand gains a --actors-expected flag; main's clap relation declarations and --ref argument are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Bumped to `0.65`. `state` gains `paused`, for a record whose status its type lists in `statuses.paused`; `children_by_state` gains a `paused` count; a paused record is not `ready`, a paused parent is never `state_disagrees_with_children`, and a paused child under a finished parent counts as open. `urzua roadmap` leaves a paused record off `ready` and keeps it in its wave, and a record that depends on it still waits. `urzua board` lists a paused record under its own Paused label and count, outside Ready. **Why:** `MILE-360`: a repository that parks work with a status no role names had that work exported `not-started` and `ready`, and a paused parent with a finished child reported as disagreeing with it. | **substantive** |
> | 2026-12-10 | Bumped to `0.66`. `children_by_state.paused` is present, including as 0, only when some record type declares `statuses.paused`; a configuration that declares none exports `children_by_state` byte-identically to before `0.65`. **Why:** `MILE-360`'s review: the always-present `paused: 0` changed the export of every configuration that opts into nothing. | **substantive** |
> | 2026-12-10 | Bumped to `0.67`. `urzua audit` is removed: the command section and the child-spec row say so, and the commands that take `--as-of` no longer list it. **Why:** `MILE-227`; `ADR-79` decided the removal the release after the deprecation. | **substantive** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 180-650) 3a8567df0a7d -> c186fe25ce15. Reason: Read the diff of each re-pinned file against main since the old pin (MILE-227, `urzua audit` removed), and the claim each record makes about it still holds. main.rs: the Audit variant, its dispatch arms and its help text are removed, `audit` is dropped from the --as-of command list, and an unknown `audit` subcommand now says it was removed and names `urzua check`; every other command's parsing and output unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 180-650) 1cde4f197675 -> d8ef7f59db3b. Reason: Merged origin/main into this branch: main.rs#Command carries both main's changes (init --types milestone profile, doc comments) and this branch's removal of the Audit variant, dispatch and help (MILE-227); read the merged symbol and the claims SPEC-1 makes about it (every command's flags, no audit command) still hold (pin recomputed from main's side) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 180-650) c186fe25ce15 -> d8ef7f59db3b. Reason: Merged origin/main into this branch: main.rs#Command carries both main's changes (init --types milestone profile, doc comments) and this branch's removal of the Audit variant, dispatch and help (MILE-227); read the merged symbol and the claims SPEC-1 makes about it (every command's flags, no audit command) still hold (pin recomputed from this branch's side) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 200-677) dd224f3ffa97 -> 5f771dabce61. Reason: Merged origin/main (MILE-227, urzua audit removed). main.rs#Command differs from the last pin by main's changes and by the removed Audit variant and its doc comment; the commands and flags SPEC-1 states are otherwise unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs#Command` (lines 200-682) f077d504fff1 -> 72dd7e686340. Reason: Merged origin/main (MILE-227, urzua audit removed). main.rs#Command differs from origin/main only by the removed Audit variant and its doc comment; the commands and flags SPEC-1 states are otherwise unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.67 by this merge, the next number above the higher side's 0.66, because `version_bump` requires a new version for the rows this merge combines. Rows added on the branches state versions 0.65 and 0.66, which were true there and are superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
