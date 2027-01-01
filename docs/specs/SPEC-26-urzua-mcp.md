---
Stable-Id: 01M7A8QGWXMR8WYFDC36XW8XEF
Status: Shipped
Embodiment: Verified
Date: 2026-11-13
Version: '0.11'
Author: beauwilliams
Subject: '`urzua mcp` -- a read-only MCP server over stdio that serves the reports urzua already builds.'
Implements: ADR-99
Parent: SPEC-1
Realized-by: code:rust/crates/urzua-mcp/src/lib.rs@sha256:baa08ff5de273544a2450d6d95e6bf68ca51ecff1f5815a6af5bbee9623a5b5f, code:rust/crates/urzua-cli/src/commands/mcp.rs@sha256:49366a1a71185610892ff8f2b3d351508b24b1ac5acafcc11abd79f8d58dc8f4, test:rust/crates/urzua-cli/tests/mcp_integration.rs@sha256:88c68a685194d995a8f3b8573131b0ffc8ed3b35b783d81b9631aefa9c280335
---
# SPEC-26 — urzua mcp

## Purpose

`urzua mcp` runs a Model Context Protocol server on stdin and stdout so an agent can read the corpus's records, findings,
governing records and relations without a shell. It is a transport, not a capability: each tool returns a report the CLI already
builds, serialized unchanged (`ADR-99`, `ADR-46`). It has no tool that writes. This spec is the reference for the command and its
tool contract; `MILE-29` built it.

## Command

```
urzua mcp [--root DIR] [--config FILE]
```

- The process serves until stdin closes, then exits `0`. It exits `2` when it could not start (no configuration, an unreadable
  configuration, a usage error such as an unknown flag or `--as-of`); the failure is one JSON notice on stderr and
  nothing is written to stdout.
- The root is `--root` when given, else the repository holding the directory the server was started in, found as every
  command finds it. The engine reads no agent-vendor environment variable; a client that starts servers from another
  directory passes `--root`.
- The configuration is read for every call, so an edit to a record or to `.urzua/config.yaml` is seen by the next call.
- No other flag is accepted. In particular there is no flag that enables a write, a format or a listener.

## Transport

stdio only. A frame is one JSON-RPC 2.0 message on one line, terminated by a newline, with no embedded newline. Stdout carries
frames and nothing else; every line a client reads from it parses as a JSON-RPC message. A request line is read up to 1 MiB
(1,048,576 bytes, newline excluded; `harness.limits.mcp_line_bytes`, `SPEC-3`, a floor configuration may raise, to at most 64 MiB, but never lower); a longer one is answered with `-32600` and skipped to its newline without being held in
memory, and a line that is not UTF-8 is answered with `-32700`. The next line is served in both cases. Notices go to stderr as JSON, one per
line. The pinned protocol revision is `2025-06-18`. The server answers `initialize` with that revision whatever the client
offered; a client that cannot speak it ends the session. Streamable HTTP is not built.

Methods served: `initialize`, `notifications/initialized`, `ping`, `tools/list` and `tools/call`. An unknown method is the JSON-RPC
"method not found" error (`-32601`); malformed JSON is `-32700`; a request that is not a valid message is `-32600`; invalid
parameters are `-32602`. A message without an `id` is a notification: it is never answered and never runs a tool, `tools/call` included. `id` is a string or a
number; `null` or any other type is `-32600` (the MCP rule, stricter than JSON-RPC). A `notifications/*` method sent with an `id`
is `-32600`. Capabilities advertised: `tools` only.

## Tools

Every tool is advertised with `readOnlyHint: true` and an input schema that sets `additionalProperties: false`. An argument the
schema does not name is `-32602`, never ignored. Names carry a read word and no word the harness reads as a write (`write`,
`create`, `set`, `update`, `move`, `delete`, `apply`, `fix`), so the harness leaves a call to them alone (`SPEC-19`).

| Tool | Input | Result |
|---|---|---|
| `urzua_check` | `{paths?: [string], base?: string, rules?: [string]}` | `CheckReport` |
| `urzua_list_records` | `{type?: string, status?: [string]}` | `ExportReport` with each record's `raw_text`, `sections` and `preamble` left out: `types`, `record_count` and `records[]` (id, type, path, header fields). `types[].records` and `record_count` count the records listed, not the corpus. Each record carries the keys `export` derives (`SPEC-1`: `title`, `fields`, `state`, `waiting_on`, `ready`, `parent`, `children`, `refers_to`, `referred_by` and the rest), computed over the whole corpus before the filter. The `roadmap` block `export` carries is left out: it spans the whole corpus whatever the filter, so a two-record listing would carry the whole roadmap. A roadmap tool stays unbuilt (below); `urzua roadmap` is the command. |
| `urzua_show_record` | `{id: string}` | one `ExportedRecord` (header, `sections`, `raw_text`) and the `GraphEdge`s that touch it, supersession included |
| `urzua_get_findings_for_path` | `{path: string}` | `ExplainReport` |
| `urzua_get_graph` | `{}` | `GraphReport` |

`urzua_check` runs `check` in process over the corpus. It has no equivalent of `--stdin-path`, `--actors`, `fix` or any
`--apply`. `urzua_list_records` filters by the record type when `type` is given and by the header's status value when `status`
is given; the status names are compared as declared, and the server knows no status literal (`ADR-61`). A `type` or a `status`
that matches nothing is a notice in the result (`list-records.type`, `list-records.status`), never silently ignored. Rejected and superseded decisions are
`{type: "adr", status: ["Rejected", "Superseded"]}` in a corpus that declares those statuses. `urzua_show_record` returns the
record's sections as written; the reasons for a decision are the prose of its sections and are not parsed (`ADR-64`).

All five tools are built, and `tools/list` lists exactly them. Each name carries a read word and no write word, because the editor
hook leaves an MCP call alone only by its name (`SPEC-19`): `urzua_findings_for_path` and `urzua_graph` were named without one and
were judged as edits when given a gated path, so they are `urzua_get_findings_for_path` and `urzua_get_graph`.
`urzua_show_record` returns `{status, record, edges, notices}`: the `ExportedRecord` and the `GraphEdge`s whose `from` or `to` is
the id (`ADR-46` has no report for this, so it is those two existing types in one object); an id no record carries is a
could-not-run result. `urzua_get_findings_for_path` refuses a `path` that is absolute or contains `..`, as `urzua_check` refuses a `paths` entry that is absolute or
contains `..` (`-32602`): the tools read the repository, not the disk around it.

## Results and errors

A successful `tools/call` result carries the report as `structuredContent` and the same JSON, serialized once, as the single text
block in `content`. `isError` is `false`. A report that says the repository has findings is still a success: whether the
repository is clean is the report's answer, as for the CLI.

A failure the command line reports as a could-not-run (an unreadable corpus, an unknown id, an unknown rule) is a result with
`isError: true`, the `CouldNotRun` shape of `ADR-46` as `structuredContent` and as the text block. A report whose `status` is `not-run` is an error result too, whatever built it (a `urzua_check` whose `paths` name no record, as the command exits 2): `isError` is `true` exactly when `status` is `not-run`. A report with findings is `isError: false`; its `blocking` is true exactly when the command line would exit 1, `fail_on` included, because a client has no exit code to read. An unknown tool name is the
JSON-RPC error `-32602` and is never forwarded. A result that examined no records says so in the report's `population` or
`files_examined` (and `examined.files`, which equals it); a tool never returns an empty report for a corpus it could not read.

## Read-only guarantee

The server has no code that writes. It builds each report through the function the matching command uses, takes no write handle,
runs no shell and never calls `urzua` as a child. It does start `git`, through the engine's one git runner in `urzua-io`, and only
with verbs that read the repository (listing files, comparing against a base, blame, log): that is how `check` reads the corpus.
The mutating commands (`new`, `fix --apply`, `index --apply`, `migrate`,
`reverify`, `init`, `waive --apply`, `harness install` and `harness update`) have no tool. The tests that prove it:

- a call to an unknown or mutating name (`urzua_write_record`, `urzua_fix_apply`) is refused and the tree is unchanged;
- the working tree and `.git`, every file and every directory (an empty one included), hash the same before and after every tool, in a
  table of every tool;
- a scan of the production code of the `urzua-mcp` crate, the `mcp` command and the `urzua-cli` files its tools run through
  (`commands/check.rs`, `commands/export.rs`, `commands/explain.rs`, `commands/graph.rs`, `session.rs`, `discovery.rs`, `file_texts.rs`, `diff_scope.rs`) finds no write API
  (`fs::write`, `rename`, `remove_*`, `create_dir*`, `File::create`, every `OpenOptions` spelling including `File::options()` and its
  `write`, `append`, `create`, `create_new` and `truncate` switches, `write_atomic`, process spawning). A `#[cfg(test)]` item hides
  only itself, and planted sources show the scan can fail (`ADR-55`). The scan does not cover `urzua-io` or `urzua-core`: `urzua-io`
  also holds the writers other commands use, so what the tools reach there is covered by the next item, not by the scan;
- every stdout line is a JSON-RPC frame;
- every tool name the real server advertises carries a read word and no write word, the harness leaves each
  `mcp__urzua__<tool>` alone when given a gated path, and judges a planted `mcp__urzua__urzua_write_record` as a write.

The editor hook is advisory for agents (`SPEC-19`); the guarantee is the absence of write code, and the tests above are what keep it.
One thing outside the server's code can change `.git`, and the guarantee is worded to allow it: `urzua_check` with `base` runs `git diff`, and git refreshes its own index
whenever a tracked file's stat data no longer matches the index (a touched file, a checkout that changed an mtime, a file written in the same
instant as the index: "racily clean"), which rewrites `.git/index` and takes `.git/index.lock` for the moment. That is git refreshing its cache, never a
record or a working file; a client that holds `index.lock` itself sees the call wait or fail; the tree-hash test starts from a settled index so it does not depend on timing. The guarantee is that
the server writes no record, no working file and no git object or ref; it does not promise that git leaves its own index alone.

## Registration

The server is registered by a person in a user-owned file, with the snippet documented in `docs/reference/mcp.md`, the README and `AGENTS.md`:

```json
{ "mcpServers": { "urzua": { "command": "urzua", "args": ["mcp"] } } }
```

`urzua harness install` and `urzua harness update` write no MCP configuration, so the protected `.claude` surface is not touched.

## What's deliberately not built

- Streamable HTTP, a listener and authentication: a hosted-service shape `RFC-27` rules out (`ADR-99`).
- Resources, prompts, sampling, logging and list-changed notifications; only tools are advertised.
- Any tool that writes, including one that applies a fix, creates a record or installs the harness.
- A dedicated rejected-decisions tool: that is a query of `urzua_list_records`.
- A status or roadmap tool (`urzua_status`): it would duplicate `doctor` and `roadmap`; added only on a recorded need.
- A second output shape, a text-only mode or a format option (`ADR-23`, `ADR-26`).
- An SDK dependency; adopting one needs an ADR amending `ADR-1` (`ADR-99`).

## References

- `ADR-99` (this server's shape, Accepted), `ADR-46` (the report contract), `ADR-61` (declared status names), `ADR-64`, `ADR-89` (the
  harness and root resolution), `ADR-55`, `RFC-27`, `SPEC-13` (`explain` and `graph`), `SPEC-19`, `SPEC-24`, `MILE-29`, `MILE-47`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-13 | Initial spec; nothing built yet. **Why:** `ADR-99` decides the read-only MCP server and requires its tool contract to be specified before the code. | **structural** |
> | 2026-11-13 | Bumped to `0.2`. `urzua mcp` is built with `urzua_check` and `urzua_list_records` (`rust/crates/urzua-mcp`, `commands/mcp.rs`); the other three tools, the harness interaction tests and the registration docs follow. A listing leaves out `sections` and `preamble` as well as `raw_text`; `paths` may not leave the repository. **Why:** the server core of `MILE-29`. | **substantive** |
> | 2026-11-13 | Bumped to `0.3`. A request line is capped at 1 MiB and a non-UTF-8 line is answered, both without ending the session; `id` null is refused and a message without an `id` never runs a tool; the read-only guarantee no longer says the server spawns no process (it runs read-only `git`, which may refresh its own index) and states what the source scan covers. **Why:** the review of the server core. | **substantive** |
> | 2026-11-13 | Bumped to `0.4`. `urzua_show_record`, `urzua_get_findings_for_path` and `urzua_get_graph` are built; the last two are renamed from `urzua_findings_for_path` and `urzua_graph` so each name carries a read word the editor hook recognises; the harness interaction tests and the registration documentation exist. **Why:** the second change of `MILE-29`; the hook test showed the first names were judged as edits. | **substantive** |
> | 2026-11-14 | Bumped to `0.5`. A `not-run` report is an error result (`isError: true`); `urzua_list_records` leaves out the whole-corpus `roadmap` block; the `.git/index` note says git refreshes the index for any stat-dirty tracked file and may hold `index.lock`, not only for a racily clean one. **Why:** the external review's findings 4.3, 4.4 and 4.5; `ADR-46` says a result that established nothing is not a success. | **substantive** |
> | 2026-11-15 | Bumped to `0.6`. The 1 MiB request-line cap is `harness.limits.mcp_line_bytes` (`SPEC-3`): the default, and a floor configuration may raise, to at most 64 MiB because a line up to the cap is held in memory, but never lower. **Why:** `ADR-101` amendment of 2026-11-15 (configuration owns behaviour), accepted by the maintainer; tracked by `MILE-232`. | **substantive** |
> | 2026-11-14 | Bumped to `0.7`. A usage error of `urzua mcp` (an unknown flag or argument, `--as-of`) is one JSON object on stderr and nothing on stdout, as the command section already said. **Why:** an external review found the refusal printed on stdout, where a client expects frames only. | **substantive** |
> | 2026-11-18 | Bumped to `0.8`. The record tools return the keys `export` now derives, through the same code. **Why:** `MILE-330`, whose last item is that the server's record tools return the same additions as the export. Decided by the builder on 2026-11-18, pending maintainer review. | **substantive** |
> | 2026-11-21 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: rust/crates/urzua-mcp/src/lib.rs@sha256:baa08ff5de27, rust/crates/urzua-cli/src/commands/mcp.rs@sha256:b33cd6408522, rust/crates/urzua-cli/tests/mcp_integration.rs@sha256:f13f98c92a50 Reason: Pinned each file as it is now after reading it against the spec: waive.rs and core waive.rs implement the drafting, skip reasons, numbering and report in SPEC-25, with the from-report, apply and variant integration tests behind them; urzua-mcp lib.rs and commands/mcp.rs implement the stdio transport, five read-only tools and results in SPEC-26, with mcp_integration.rs proving the read-only guarantee. **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-11-21 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Embodiment` from `Realized-by: code:rust/crates/urzua-mcp/src/lib.rs@sha256:baa08ff5de273544a2450d6d95e6bf68ca51ecff1f5815a6af5bbee9623a5b5f, code:rust/crates/urzua-cli/src/commands/mcp.rs@sha256:b33cd6408522cf5d9338b8ddd15c514687d04364e02babb15b3398f4311fc2b7, test:rust/crates/urzua-cli/tests/mcp_integration.rs@sha256:f13f98c92a50774ca435d123716086e37b47694dd814737ae4d9ff819c8b9c52` -- stated `Not started` disagreed with the computed value `Verified`. | **structural** |
> | 2026-11-21 | Bumped to `0.9`. Status changed from Draft to Accepted, with `Realized-by` pinning the server, the `mcp` command and the integration tests and `Embodiment` computed from it. References no longer say `ADR-99` awaits acceptance (it is Accepted) or that `MILE-29` tracks what is built (it is Done); the design is unchanged. Maintainer decision, 2026-11-21: asked "How should the enabling PR clear it?" and answered "Accept and ship both" ("Accepted, then Shipped with pinned Realized-by evidence and Embodiment from urzua fix --apply"); the move to Shipped is a later change, because `status.transition-allowed` judges against the merge base and refuses Draft to Shipped in one pull request. **Why:** the parent `SPEC-1` is Shipped while `SPEC-26` was Draft, which `status.children-agreement` reports. | **substantive** |
> | 2026-11-23 | Bumped to `0.10`. Status changed from Accepted to Shipped; `Realized-by` and `Embodiment: Verified` are unchanged from `#627`, and the text is unchanged. **Why:** Maintainer decision, 2026-11-21: asked "How should the enabling PR clear it?" and answered "Accept and ship both" ("Accepted, then Shipped with pinned Realized-by evidence and Embodiment from urzua fix --apply"); #627 made the Accepted move and left Shipped to a later change, because `status.transition-allowed` refuses Draft to Shipped in one pull request. | **substantive** |
> | 2026-11-23 | Bumped to `0.11`. The `urzua_check` report a tool returns carries `examined` beside `files_examined`, as `SPEC-2` now describes; the tool contract is unchanged. **Why:** `MILE-358` and `ADR-106`. | **substantive** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/mcp.rs` b33cd6408522 -> af9bebd8a4ee. Reason: Read the diff of each file against origin/main: mcp.rs literal not-run reports carry next_action_argv null. The cited behavior is unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/mcp.rs` b33cd6408522 -> 7403d62380fc. Reason: Read the diff of rust/crates/urzua-cli/src/commands/mcp.rs against main. rust/crates/urzua-cli/src/commands/mcp.rs: could_not_start takes a FailureKind, a missing record id is a usage failure, and the tool-error fallback report carries error_kind internal; nothing else changed. The claims each record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/mcp.rs` 7403d62380fc -> 4f85297de7ed. Reason: Read the diff of rust/crates/urzua-cli/src/commands/mcp.rs against main. rust/crates/urzua-cli/src/commands/mcp.rs: the could-not-run emitter builds from the Failure so it keeps its kind. The claims each record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-cli/src/commands/mcp.rs` (Realized-by) 4f85297de7ed and af9bebd8a4ee -> 4de09cef9c13; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-11-25 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/mcp.rs` 4de09cef9c13 -> c2c24573d346. Reason: Read the diff of each pinned file against its pin. mcp.rs: a report that is not a JSON object becomes a not-run carrying error_kinds ["internal"] where it carried error_kind internal; the MCP tools and their answers are unchanged. The claims the record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-25 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/mcp.rs` c2c24573d346 -> 6db00016fd86, `rust/crates/urzua-cli/tests/mcp_integration.rs` f13f98c92a50 -> 789dd6024130. Reason: mcp.rs: start returns a Failure, so a configuration Workspace::open cannot load is reported with its own kind (config) instead of environment; a bad --config path or --root stays environment; the tools and their answers are unchanged. mcp_integration.rs: adds a_server_whose_configuration_is_invalid_reports_the_config_kind_observed_failing, which asserts the server's error_kinds equal check's [config] for an unparseable config; no existing test changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/mcp.rs` 6db00016fd86 -> 49366a1a7118, `rust/crates/urzua-cli/tests/mcp_integration.rs` 789dd6024130 -> 15d5c7b853bf. Reason: mcp.rs: the two reports urzua mcp builds by hand (urzua_show_record's answer and the could-not-serialise not-run) gain schema_version from REPORT_SCHEMA_VERSION; mcp_integration.rs: the tool-call table of the_working_tree_and_git_hash_the_same_after_every_tool moves into every_tool_call(), unchanged, shared with the new every_tool_report_carries_the_schema_version test (MILE-359) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/mcp_integration.rs` 15d5c7b853bf -> a7dd760e9115. Reason: mcp_integration.rs: the fixture repository turns off git auto-maintenance (maintenance.auto=false, gc.auto=0), a git_config helper is added, and a_write_attempt_is_refused_and_the_tree_is_unchanged asserts both settings; the tree comparison is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/mcp_integration.rs` a7dd760e9115 -> 88c68a685194. Reason: mcp_integration.rs: the function that leaves test code out of a source scan moved to the shared test module; what the tests assert is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
