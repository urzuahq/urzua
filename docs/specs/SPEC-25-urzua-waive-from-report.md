---
Stable-Id: 01M7A3B7TD1N87WAEFWDMB5CTJ
Status: Shipped
Embodiment: Verified
Date: 2026-11-13
Version: '0.13'
Author: beauwilliams
Subject: '`urzua waive --from-report` -- drafting one waiver per rule and file from the current findings.'
Implements: ADR-91
Parent: SPEC-1
Realized-by: code:rust/crates/urzua-cli/src/commands/waive.rs@sha256:d8227cbc26a6e5aad98ad6b93f3c144f0e37a236c7d7c165538ecd0c22b10cf9, code:rust/crates/urzua-core/src/waive.rs@sha256:6a5c382b4969c02640d631cbdcba8ad0ebedda25f8e41c8ba1d42a7c3af6b0b8, test:rust/crates/urzua-cli/tests/waive_from_report_integration.rs@sha256:d2262944bb7716dc560f46eda29b3b948b2663bf34eeb6919cfd8c3c6101ae3a, test:rust/crates/urzua-cli/tests/waive_apply_integration.rs@sha256:301fb192a5f818f60695fbd26f519111f2d67115679bdb31b8c43d994909fd42, test:rust/crates/urzua-cli/tests/waiver_variant_integration.rs@sha256:6f1becbd6da40fb6e4b1512e9425c86eb30695f17defa6e28ada4ec494bcb79e
---
# SPEC-25 — urzua waive --from-report

## Purpose

`urzua waive --from-report` removes the transcription from adopting urzua on a corpus that already has
findings: it drafts one waiver per rule and file (and per finding variant and key path, below) for the current
unwaived findings, in the repository's own waiver format, with a pending `Reason` and no `Expires`, `Category` or `Justified-by` key. A draft
suppresses nothing until a person writes the reason and the date, so the command adds no baseline
file and hides no finding (`ADR-91`, `ADR-11`, `ADR-86`). This spec is the reference for the command as
built (`MILE-205`).

## Command

```
urzua waive --from-report [--apply] [--rule ID[,ID]]... [--path PATH]... [--by NAME] [--config FILE]
```

- `--from-report` is required. It selects the source, the report of a `check` run in process over the
  whole corpus; no saved report is read, so a draft is never built from a stale one. A saved-report
  input is not offered (maintainer decision of 2026-11-13).
- Without `--apply` the command previews: it writes nothing and its `mode` is `dry-run`. With it the
  `mode` is `apply` and each draft is written as `urzua new` writes a record (see "Apply").
- `--rule` narrows to the named rules; an id this build does not ship is a could-not-run (exit 2), as for
  `check --rules`. `--path` is a plain path, a file or a directory prefix compared by whole path
  component, never a glob, relative to the repository root and repeatable.
- `--by` names who ran it, as for `new`; it is recorded in each draft's revision-log row. A draft also
  carries an `Owner` header, set to that name, only when the waiver template lists `Owner` and the
  type declares it.

Exit `0` whenever the command ran, with or without drafts; `2` when it could not run, or an `--apply` failed before writing any draft; `1` when an `--apply` failed after writing some (`partial-failure`, as for `fix`, `index`, `reverify` and `migrate`). Whether the repository is clean is still `check`'s answer. Stdout is one JSON document. The notices of the run (the identity used in place of `--by`, what numbering reported) are the report's `notices`, and nothing is written to stderr (`MILE-366`).

## Which findings are drafted

A finding is a candidate when it is not waived and is at or above the effective `fail_on`. Findings
below it, including every `info` finding, are neither drafted nor listed. A run that drafts nothing while the
filters select warnings below it says so in a `waive.below-fail-on` info notice: how many, by rule, that they do
not block, and that the rule at `error` or `fail_on: warning` would make them candidates. Candidates are grouped by
rule, file, variant and key path: one draft per group, `Scope` the finding's path exactly as a waiver compares it, never
`*`. A draft carries the `Variant` of the findings it covers, and the `Key-path` when they are at a configuration key, so it excuses those findings and not every finding of the rule in the file (`SPEC-10`, "Narrowing to one finding"; maintainer decision, 2026-11-14). Findings of one rule in one file that differ in variant or key path are therefore separate drafts. Each field is written only where the waiver type lists it in `known_fields` (or declares no closed set): a type with a closed field set that lists neither drafts as before, one per rule and file, and the command says so in a `waive.narrowing` warning notice, because a draft for the configuration file cannot then satisfy the rule that asks a configuration-scoped waiver to narrow. A candidate that is not drafted is listed in `skipped` with a `reason`:

| `reason` | The finding |
|---|---|
| `matches-nothing` | is of `waiver.matches-nothing`: a waiver for a waiver would hide the report that says a waiver does nothing |
| `no-file` | is tied to no file, so no scope names it |
| `already-waived` | has a waiver record that names it (the same `Rule` and `Scope`, and the same `Variant` and `Key-path` when the waiver names them) that is not expired (it takes effect, or is still ineffective); `waiver` names it |
| `expired` | has such a waiver whose `Expires` has passed or is not a date; `waiver` names it, and it is renewed, not drafted again |
| `unwaivable` | is of a variant its rule declares unwaivable, which no waiver can cover |
| `resolved-by-drafts` | disappears when the drafts exist, judged on the tree with the drafts held in memory and judged again on the drafts that remain, so a finding resolved only by a draft that is itself dropped is drafted after all (`ADR-91`, amendment of 2026-11-08) |
| `resolved-by-own-draft` | would disappear only because its own draft exists while nothing else is drafted: no draft is written, the finding persists, and it is not reported as resolved. A waiver directory that matches nothing, with no other finding, is the case |
| `waiver-record` | is inside a waiver record, such as a draft's own pending `Reason`: drafting waivers for waivers would never end |

A second `--apply` therefore writes nothing: the findings a draft names are `already-waived`, and the
drafts' own findings are `waiver-record`. A `--rule` or `--path`
that matches no candidate is listed in `unmatched_filters`, never silently ignored.

## The draft

The record is produced by the scaffold `urzua new` uses (`SPEC-12`, `scaffold_record`): the next
number past every directory the type declares, fitted to its declared identity, a minted `Stable-Id`,
the type's template body and a first revision-log row. On top of it the command supplies `Rule`, `Scope`
and `Reason` (the type's first whole-value `statuses.pending` entry, else `Pending`) and appends a
`## Findings` section (the heading is configurable as `waive.findings_heading`, see `SPEC-3`) listing the finding messages verbatim, with no cap, one per line in a fenced `text` block (a fence longer than any backtick run in the messages). A fenced block is not read as prose, so a message that names a dangling id, a missing path or a dead issue is quoted without making the drafted waiver a finding of `citation.resolution` or its siblings itself. The title is `<rule> in <file>`, cut to `waive.title_max_chars` characters (default 100; configurable, see `SPEC-3`).
A dry run shows the number each draft would take now, numbered consecutively in file then rule order.
`Expires` is omitted from the header altogether, not written as `null`, and so is every other key the
template lists that the type does not require and the draft does not fill (`Category`, `Justified-by`): a
`null` there would stand for a value nobody gave, and a `null` pointer value fails
`header.pointer-field-clean`. The person who makes the waiver permanent adds the keys they need.

## Apply

`--apply` takes the numbering lock `new` takes (and, with `new.check_open_prs`, scans open pull
requests), numbers the drafts once, so a numbering notice prints once, and writes each draft confined to
the repository and never over an existing file. A number another file took since numbering is taken
again and the remaining drafts renumbered, up to `waive.retakes` times (default 5; configurable, see `SPEC-3`, where 0 takes no number again). A write error stops the run with an `error`: `status` `partial-failure` and exit `1` when some drafts were written,
`not-run` and exit `2` when none was; `drafts[].written` says which were written. After a run `check` reports
each original finding again beside `waiver-ineffective` on its draft, and exits 1 under `fail_on: warning`,
until a person writes a real `Reason` and an `Expires` (or, where the type declares `permanent`, a listed
rule and category).

Without `new.check_open_prs` the numbering sees only this clone, so two concurrent runs, or a run beside a
`urzua new` in another clone, can take the same number, as `new` can; the lock serialises runs in one
repository only. With it, numbers held by open pull requests are skipped.

## Refusals (exit 2, nothing written)

Before `check` runs the command proves a draft would suppress nothing, and refuses when:

- `Reason` is not in the suppression type's `effective_requires`, since a pending `Reason` would then
  suppress its finding;
- the chosen value reads as a real `Reason` (a present value) for the type;
- the type's `statuses.pending` holds only patterns, so there is no whole value to write;
- the type neither declares `permanent` nor lists `Expires` in `effective_requires`: a draft given
  only a `Reason` would be a permanent waiver by accident. The message names both fixes.
- the type declares a closed field set that omits `Rule`, `Scope` or `Reason`.

It also refuses when the configuration declares no suppression type, since there is nowhere to draft to; its
`next_action` is then the command that adds the built-in one, `urzua init --types waiver` (`SPEC-5`), with the
run's `--config` when it had one.

## Output

```json
{"status":"ok|partial-failure|not-run","mode":"dry-run|apply","pending_value":"Pending","pending_source":"declared|default",
 "drafts":[{"path":"docs/waiver/WAIVER-0053-index-freshness-in-docs-specs-readme-md.md","stable_id":null,"rule":"x.y","scope":"docs/a.md",
            "variant":"stale-entry","key_path":["record_types","adr","dir"],
            "findings":{"count":2,"lines":["docs/a.md:12 message"]},"written":false}],
 "skipped":[{"rule":"..","file":"..","reason":"already-waived","waiver":"docs/waiver/WAIVER-0007-..md"}],
 "unmatched_filters":[{"kind":"rule|path","value":".."}]}
```

`variant` and `key_path` (path segments) are present on a draft that names them and absent otherwise. A title that two drafts of one rule and file would share names the variant and key. An `error` string is added when an `--apply` stopped. `stable_id` is `null` in a dry run and for a draft not written: the id is minted when the record is written. `file` of a skipped
entry is `null` for `no-file`; `waiver` is present only for `already-waived` and `expired`.

## What's deliberately not built

- **A prefilled `Expires`**, a `--expires` flag or a default expiry in configuration: a dated draft with
  a real `Reason` becomes effective, and the date is the human's choice (`ADR-86`).
- **A saved-report input** (a file or stdin): a saved report can be stale.
- **A `--min-severity` flag**, a non-zero exit when drafts exist, and a `--dry-run` alias: `check` owns the
  gate, and preview is the default as for `index` and `fix`.
- **A cap on the findings listed in a draft's body.**

## References

- `ADR-91` -- the decision; `ADR-11`, `ADR-86`, `ADR-64`, `ADR-70`.
- `SPEC-10` (the waiver record type), `SPEC-12` (the shared scaffold), `SPEC-3` (`statuses.pending`,
  `effective_requires`, `permanent`), `SPEC-1`.
- `MILE-205` -- built this.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-13 | Initial spec: the preview of `urzua waive --from-report` as built (eligibility, grouping, the pending value, refusals, the JSON report); `--apply` is not built. **Why:** `MILE-205`, plan PR3, maintainer decisions of 2026-11-13. | **structural** |
> | 2026-11-13 | `--apply` documented: the numbering lock, one numbering, retaken numbers, write errors (exit 2, `error`), idempotence, check-after-apply; `Expires` omitted from drafts; skip reasons `resolved-by-own-draft` and `waiver-record`, and `resolved-by-drafts` judged again on the kept set. **Why:** `MILE-205`, plan PR4. | **substantive** |
> | 2026-11-13 | An `--apply` that fails after writing some drafts reports `partial-failure` with exit 1, and `not-run` with exit 2 only when none was written; the numbering limit without `new.check_open_prs` is stated. Version `0.2` -> `0.3`. **Why:** review of the `--apply` change: the same outcome is `partial-failure` in `fix`, `index`, `reverify` and `migrate`. | **substantive** |
> | 2026-11-14 | `WaiveReport` gains `notices` (present when non-empty): the identity substitution and numbering's notices, which were on stderr only. Version `0.3` -> `0.4`. **Why:** the external review's finding 5.4; `ADR-46` item 8 puts anything that can be structured in the JSON. | **substantive** |
> | 2026-11-14 | Bumped to `0.5`. Drafts are grouped by finding variant and key path as well as rule and file, carry `Variant` and `Key-path` where the waiver type lists them, and a waiver that names a variant or key path skips only the finding it names; the report's drafts gain `variant` and `key_path`. A type that lists neither field drafts as before and says so in a `waive.narrowing` notice. Maintainer decision, 2026-11-14. **Why:** the first-run review (finding 1.6): a draft that matched on rule and file alone, scoped to the configuration, would hide every later finding of the rule there. | **substantive** |
> | 2026-11-14 | Bumped to `0.6`. Drafts omit the optional `Category` and `Justified-by` keys (and any other unrequired template key they do not fill) instead of writing `null`. **Why:** an external review found a drafted waiver failing `header.pointer-field-clean` on its own `Justified-by: null`. | **substantive** |
> | 2026-11-14 | Bumped to `0.7`. A draft's `## Findings` section is one fenced `text` block, not a bullet list, so applying drafts adds no citation finding of its own. **Why:** the adopter switchover: a drafted waiver quoting `ADR-99, which resolves to no record` itself tripped `citation.resolution`. | **substantive** |
> | 2026-11-21 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 5 locators pinned, 5 file-level, 0 scoped. Evidence: rust/crates/urzua-cli/src/commands/waive.rs@sha256:47dcb080622d, rust/crates/urzua-core/src/waive.rs@sha256:945bb2b7fd4e, rust/crates/urzua-cli/tests/waive_from_report_integration.rs@sha256:7c09a8869383, rust/crates/urzua-cli/tests/waive_apply_integration.rs@sha256:bacc1ebb9157, rust/crates/urzua-cli/tests/waiver_variant_integration.rs@sha256:b542cf0ea8b4 Reason: Pinned each file as it is now after reading it against the spec: waive.rs and core waive.rs implement the drafting, skip reasons, numbering and report in SPEC-25, with the from-report, apply and variant integration tests behind them; urzua-mcp lib.rs and commands/mcp.rs implement the stdio transport, five read-only tools and results in SPEC-26, with mcp_integration.rs proving the read-only guarantee. **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-11-21 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Embodiment` from `Realized-by: code:rust/crates/urzua-cli/src/commands/waive.rs@sha256:47dcb080622dbfe78e8ce10303c5f88493d6f02156cfa255c18771d3ecf10ee2, code:rust/crates/urzua-core/src/waive.rs@sha256:945bb2b7fd4e77e35eb83c62ade939162e5e4b0284635a23709ac42a0e2b71ce, test:rust/crates/urzua-cli/tests/waive_from_report_integration.rs@sha256:7c09a8869383bb775b0824fbcfe95f937f38785893481f0758ad0a3cef078ad5, test:rust/crates/urzua-cli/tests/waive_apply_integration.rs@sha256:bacc1ebb91579b0a26c03d420bd8af266e9ea44d58d66415d1a9025a3d757d29, test:rust/crates/urzua-cli/tests/waiver_variant_integration.rs@sha256:b542cf0ea8b4b2781ca4a4a0bd02840ab3977df8f7754737449e62b4a822e79d` -- stated `Not started` disagreed with the computed value `Verified`. | **structural** |
> | 2026-11-21 | Bumped to `0.8`. Status changed from Draft to Accepted, with `Realized-by` pinning the code and tests that build the command and `Embodiment` computed from it. The text is unchanged: it was read against `waive.rs`, the core `waive.rs` and the from-report, apply and variant tests and matches them. Maintainer decision, 2026-11-21: asked "How should the enabling PR clear it?" and answered "Accept and ship both" ("Accepted, then Shipped with pinned Realized-by evidence and Embodiment from urzua fix --apply"); the move to Shipped is a later change, because `status.transition-allowed` judges against the merge base and refuses Draft to Shipped in one pull request. **Why:** the parent `SPEC-1` is Shipped while `SPEC-25` was Draft, which `status.children-agreement` reports. | **substantive** |
> | 2026-11-23 | Bumped to `0.9`. Status changed from Accepted to Shipped; `Realized-by` and `Embodiment: Verified` are unchanged from `#627`, and the text is unchanged. **Why:** Maintainer decision, 2026-11-21: asked "How should the enabling PR clear it?" and answered "Accept and ship both" ("Accepted, then Shipped with pinned Realized-by evidence and Embodiment from urzua fix --apply"); #627 made the Accepted move and left Shipped to a later change, because `status.transition-allowed` refuses Draft to Shipped in one pull request. | **substantive** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/waive.rs` 47dcb080622d -> 35e3bd8f4f0a. Reason: Read the diff of rust/crates/urzua-cli/src/commands/waive.rs against main. rust/crates/urzua-cli/src/commands/waive.rs: its CouldNotRun::from(..) call names FailureKind::Environment; nothing else changed. The claims each record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/waive.rs` 35e3bd8f4f0a -> 465b124b2f4b. Reason: Read the diff of rust/crates/urzua-cli/src/commands/waive.rs against main. rust/crates/urzua-cli/src/commands/waive.rs: Failure now carries a non-optional kind and has no conversion from a bare message, so a refusal states its kind where it is made; a bad --rule or --path filter and an unresolvable identity are usage, a record type the configuration does not declare properly is config; the report gains error_kind when it is not-run. The claims each record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Bumped to `0.10`. The run's notices are in the report only: the copies printed on stderr are removed. **Why:** `MILE-366`, the published agent CLI contract 1.1 (RFC-4 section 2): a command printing a report writes nothing on stderr. | **substantive** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/waive.rs` 465b124b2f4b -> d505715df8f7. Reason: waive.rs: the three eprintln! copies of notices (numbering, identity substitution, waive.narrowing) are removed; each is still in the report's notices (MILE-366); drafting is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/waive.rs` d505715df8f7 -> d989e3458352. Reason: Read the diffs. main.rs: check, explain, fix, reverify and waive declare their argument conflicts and requirements to clap (conflicts_with, requires) and the explain --full refusals are gone; fix_evaluation_date keeps its --as-of with --apply refusal. fix.rs and reverify.rs: the code checks for those pairs are removed, the other usage checks are unchanged. check.rs: the --stdin-path with PATHS, --base or --actors check is removed, the --at checks stay. describe.rs: CODE_RULES is deleted, the requires-any and required-unless tables stay. explain_types.rs: refuse_full_with_type and refuse_full_alone are removed. waive.rs: --apply conflicts with --as-of. The tests assert the parser's cannot-be-used-with wording and a null next_action for explain --full. Each cited behavior is otherwise unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/waive_apply_integration.rs` bacc1ebb9157 -> 49d1923cec3d. Reason: waive_apply_integration.rs: the write-error test makes the waiver directory read-only instead of a symlink out of the repository (now refused when the repository opens, MILE-236), and a new test asserts that refusal with nothing written through the link; the other tests are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/waive.rs` d505715df8f7 -> be9ffd67004e, `rust/crates/urzua-cli/tests/waive_apply_integration.rs` bacc1ebb9157 -> 342849675186. Reason: MILE-234 read the diff of each pinned file: waive.rs: the title cut, retake count and findings heading are read from config with the old values as defaults; waive_apply_integration.rs: gained three tests for the waive keys. The pinned claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Bumped to `0.11`. The heading over the findings, the cut of a draft's title and the number of times a lost numbering race is retaken are no longer fixed: they are read from `waive.findings_heading`, `waive.title_max_chars` and `waive.retakes`, each defaulting to the value stated here before. **Why:** `MILE-234`; `SPEC-3` states the keys and their load errors. | **substantive** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/waive.rs` be9ffd67004e -> b1b493c47bc3, `rust/crates/urzua-cli/tests/waive_apply_integration.rs` 342849675186 -> 4c246930ff63. Reason: MILE-234 read the diff of each pinned file: waive.rs reads waive.retakes, waive.title_max_chars and waive.findings_heading from config and its file write is passed in so a unit test can fail it; waive_apply_integration.rs gained tests of the waive keys and a refusal of a title cut above 200 **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/waive.rs` b1b493c47bc3 -> 9c6c170f423c. Reason: cargo fmt reformatted waive.rs after the previous pin; no behaviour change **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-cli/src/commands/waive.rs` (Realized-by) 9c6c170f423c and d989e3458352 -> 82db1dd97d58; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/waive.rs` d989e3458352 -> 82db1dd97d58, `rust/crates/urzua-cli/tests/waive_apply_integration.rs` 49d1923cec3d -> 301fb192a5f8. Reason: Read each pinned file's diff against origin/main: the merged files are main's current content plus MILE-234's own change only (config.rs waive/migrate/new authoring keys, waive.rs, migrate_filenames.rs, new_refs.rs and their tests, and SPEC-3, SPEC-12, SPEC-25 prose); main's changes in the same files were merged unchanged and the claims still hold **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-23 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/waive.rs` 82db1dd97d58 -> f720cc57b0d5. Reason: waive.rs refuses a --by that is a printed placeholder; drafting is unchanged (BUG-307, BUG-308, BUG-309) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/waive.rs` 82db1dd97d58 -> d6ddbc4d7331, `rust/crates/urzua-cli/tests/waive_from_report_integration.rs` 7c09a8869383 -> d2262944bb77. Reason: waive.rs: an absolute --path may go through a symlinked parent; the filter test gains a case for --path through a symlinked parent; its other assertions are unchanged (BUG-312). What this record claims of them still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-cli/src/commands/waive.rs` (Realized-by) d6ddbc4d7331 and f720cc57b0d5 -> 7976d5c53828; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-27 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/waiver_variant_integration.rs` b542cf0ea8b4 -> 6f1becbd6da4. Reason: waiver_variant_integration.rs: the test over this repository's configuration runs at the day of the newest renewal instead of at 2026-11-09; its assertions are unchanged (BUG-326). What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/waive.rs` 7976d5c53828 -> 63be77bdc698. Reason: commands/waive.rs: the draft's folder is taken from its path; what a draft holds and where it goes is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Bumped to `0.12`. With no suppression type declared the refusal names the command that adds one as its `next_action`. **Why:** `MILE-442`: the adoption guide sent a newcomer to this command, and it refused with no next step. | **substantive** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/waive.rs` 7976d5c53828 -> ab87d90e7ffd. Reason: waive.rs: with no waiver type declared the refusal names the command that adds one; drafting is unchanged. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/waive.rs` ab87d90e7ffd -> fdb3da865d37. Reason: waive.rs: open_ctx has its own doc comment back; no code changed. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Bumped to `0.13`. A run that drafts nothing because the findings are below `fail_on` says so in a `waive.below-fail-on` notice. **Why:** `MILE-442`, the review of pull request 967: adopting writes every rule as `warn`, so a newcomer's first run drafted nothing and gave no reason. | **substantive** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/waive.rs` fdb3da865d37 -> 2b02c7d39dcd, `rust/crates/urzua-core/src/waive.rs` 945bb2b7fd4e -> 6a5c382b4969. Reason: waive.rs (command and core): a run that drafts nothing because the findings are warnings below fail_on says so in a notice; which findings are drafted is unchanged. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-cli/src/commands/waive.rs` (Realized-by) 2b02c7d39dcd and 63be77bdc698 -> d8227cbc26a6; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
