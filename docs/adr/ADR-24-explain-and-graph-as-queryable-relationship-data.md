---
Stable-Id: 01M6R3NK4DZVCS8MKRDA7V53NZ
Status: Accepted
Embodiment: Verified
Realized-by: code:rust/crates/urzua-core/src/graph.rs@sha256:c950cb3add43fd918039433c90b10764914c3724658e2dcad3eec08e8fb578a4, code:rust/crates/urzua-cli/src/commands/explain.rs@sha256:9f38edecec10c8ec26ce9ef11622357b5f2f5987af29c6af8b5b3377770f38b8, code:rust/crates/urzua-cli/src/commands/graph.rs@sha256:23320e0f0346cec76142453f0f085dacd5a2df4440a587fa829a3c1f81ddd2e5, test:rust/crates/urzua-core/src/graph.rs@sha256:c950cb3add43fd918039433c90b10764914c3724658e2dcad3eec08e8fb578a4
Date: 2026-09-06
Accepted-on: 2026-09-06
Author: beauwilliams
Deciders: beauwilliams
Supersedes / Superseded-by: —
Derives-from: RFC-1, ADR-18
---
# 24 — `urzua explain` and `urzua graph`: the relationship graph as queryable data

## Context

Two named, unimplemented gaps: no command answers "which decisions govern this file", and no command exposes the
relationship graph (`Implements`/`Derives-from`/`Supersedes`) as queryable data — a reader has to
run `check` and eyeball warnings to reconstruct it. Both are answerable entirely from data every
existing rule already parses; neither needs a new schema field.

## Decision

In the context of a fully agent-driven tool, facing two real, valuable read paths with no command
surface, we decided on two new commands, both stdout-JSON-always (ADR-23):

**`urzua explain <path>`** — every record whose `Realized-by` names `path` as evidence, with which
category (`spec`/`code`/`test`) matched. Answers "which decisions govern this file" from the same
categorized-locator data ADR-18's Embodiment MVP already introduced — no new field.

**`urzua graph`** — every `Implements`/`Derives-from`/`Supersedes`/`Superseded-by` edge across the
whole corpus, each tagged `dangling: bool` (the same condition `pointer.resolution` and
`relation.supersession-reciprocity` already compute, exposed as an edge property instead of
requiring a separate `check` run to notice).

Both are read-only, reuse `record_id`/`extract_references`/`parse_realized_by` rather than
reimplementing reference-parsing a third time, and require no config change or new record field.

## Amendment (2026-11-17): `graph` also lists relation-pair edges

*Status of this amendment: decided by the builder on 2026-11-17, pending maintainer review. The Decision text above is unchanged.*

The Decision names `graph`'s edges as the `Implements`/`Derives-from`/`Supersedes`/`Superseded-by`
fields. Since `ADR-44` those came from each type's declared `pointer_fields` and `narrative_fields`,
and since `MILE-259` `graph` also lists the forward and inverse fields of every declared
`relation_pairs` entry a record's type carries, tagged `pointer`. Read the Decision's edge list as
these declared fields; `SPEC-13` states the current edge set.

## Reversibility

Fully additive: two new commands over existing data. Neither changes what `check`/`fix` compute or
how any existing field is parsed.

## Consequences

- `explain` only ever matches an exact locator string against `Realized-by` — no glob, no directory
  prefix, no fuzzy match. A corpus citing a file by a different relative path than the one queried
  finds nothing; broadening this is real follow-up work, not attempted here.
- `graph` has no filtering (`--type`, `--format dot`) yet — it dumps every edge. Scoping it down is
  additive later work.
- `explain`'s coverage is only as complete as `Realized-by` adoption — a record that governs a file
  but has never had a `Realized-by` field added is invisible to it, same limitation
  `embodiment.consistency` already has.

## References

- ADR-18 — the categorized-locator model `explain` reads.
- `rust/crates/urzua-core/src/rules.rs` — `record_id`, `extract_references`, reused rather than
  reimplemented.
- ADR-23 — the stdout-JSON-always contract both commands follow.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-04 | `Realized-by` re-pointed at where the evidence now lives, each locator checked against the code it names. **Why:** the locators named files that have since been split or reorganised (`rules.rs` into `rules/<family>.rs`, `main.rs` into `commands/<command>.rs`), so the recorded `Embodiment` could no longer be re-verified; the Decision is unchanged. | **substantive** |
> | 2026-11-04 | `Realized-by` locators pinned by content hash (`@sha256:`) after re-verifying each cited file against the Decision. **Why:** Re-verified against current code; maintainer decision 2026-11-04. | **substantive** |
> | 2026-11-04 | Backfilled `Accepted-on` from git history, commit 46535c832. | **structural** |
> | 2026-11-04 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-core/src/graph.rs` 1638485fe98c -> 33b1c278a9ff, `rust/crates/urzua-cli/src/commands/explain.rs` b08e0b32fa62 -> 42e8ee239a73, `rust/crates/urzua-cli/src/commands/graph.rs` 86de33bf27bc -> 41be294e4e7c. Reason: MILE-173 moved the shared root, config, discovery and record-load preamble of explain and graph into session.rs; their output and exit codes are unchanged, pinned by could_not_run_integration.rs **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-05 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-core/src/graph.rs` 33b1c278a9ff -> 4ac57e6f2018, `rust/crates/urzua-cli/src/commands/explain.rs` 42e8ee239a73 -> b8bc8e59f926. Reason: Drift review of 2026-11-04, recommendation (a). explain still answers which records name a path as evidence, by exact path and with the matching category, and graph still emits the same edges. Since the pin, explain gained path#scope (ADR-74): graph.rs reads Realized-by through the shared locator parser, which parse_realized_by itself now wraps, and not through parse_realized_by directly, so this decision's wording 'reuse parse_realized_by' is met in substance only; governing records also carry an optional scope. explain.rs resolves a scope and prints its span and pin. Graph edge building is untouched. **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-05 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-core/src/graph.rs` 4ac57e6f2018 -> c54bd8275562. Reason: BUG-74 renamed Waiver to Suppression (and load_waivers to load_suppressions) in this file's internals; the behaviour this record cites is unchanged **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/graph.rs` c54bd8275562 -> 7d43a868a856, `rust/crates/urzua-cli/src/commands/explain.rs` b8bc8e59f926 -> 9cdffc6765ee, `rust/crates/urzua-cli/src/commands/graph.rs` 41be294e4e7c -> 379b00875a63. Reason: Read the diff of each pinned span since the old pin and the claim still holds. urzua-core/src/graph.rs: added read_population (the population block and a notice naming records whose header cannot be read) and explain now reads evidence through evidence_text so Done-means clauses count, the relationship edges are unchanged; commands/explain.rs: added the `explain --rule <id>` mode that prints one rule from the rule table, explain of a path is unchanged; commands/graph.rs: now reports the read population and a notice for unreadable records and its errors are Failure values, the edges are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/explain.rs` 9cdffc6765ee -> 15d3bc36d944. Reason: explain.rs now errors (not-run, exit 2) on a path or glob that matches no tracked file and is cited by no record; explain's behaviour changed only for that case (an unmatched, uncited path or glob); the existing query behaviour this record relies on is not touched by the diff **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/graph.rs` 7d43a868a856 -> 03f7eed2679c, `rust/crates/urzua-cli/src/commands/explain.rs` 15d3bc36d944 -> 58f30c13d91f. Reason: Read the diff of each re-pinned file against main. cli/src/commands/explain.rs: Notice struct literals gained detail: None; no behaviour change; core/src/graph.rs: Notice struct literals gained detail: None; no behaviour change. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Removed an appeal to research a reader cannot open; the argument now rests on the two gaps the Context names; the Decision is unchanged. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/explain.rs` 58f30c13d91f -> b9d38e5af3c0, `rust/crates/urzua-cli/src/commands/graph.rs` 379b00875a63 -> 1f510a65fa59. Reason: Read the diff of explain.rs and graph.rs against main. Each run_inner became a pub(crate) build() that returns the report, and run() prints it with the same emit(); the report, its fields and the output are unchanged, and the MCP server calls build(), so the claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/explain.rs` b9d38e5af3c0 -> 418e543d4466. Reason: Pinned file(s) changed by the symlinked-record refusal: explain.rs: `explain --rule` reports the default level of a rule that is on by default and undeclared. The record's claim is unaffected by these changes. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/explain.rs` 418e543d4466 -> a199dc863fdb. Reason: explain.rs makes a mistyped --rule id name urzua explain --rule <nearest> as its next action; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/graph.rs` 03f7eed2679c -> 509c4a10a5da. Reason: graph.rs only gains rejected_values and waiver_fields in a test fixture's RecordTypeConfig literal. The claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/graph.rs` 03f7eed2679c -> a3630fa0b4ec. Reason: graph.rs: the only change is one added `hooks: Default::default()` field in a Config struct literal, needed by the new optional hooks key; behaviour is unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/graph.rs` 509c4a10a5da and a3630fa0b4ec -> 02ace1051d4b; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/graph.rs` 02ace1051d4b -> 9b36fa2ee136. Reason: Adds declared target types for reference fields (MILE-259). config.rs: a pointer_fields entry may be {name, targets} (the typed parse keeps only names), Config gains a skipped pointer_targets map, RelationPair gains optional target_types, a new load error InvalidPointerTargets; every other key unchanged. rules: new rule pointer.target-type (catalog.rs, pointer.rs, table.rs, default-on at error, not-enabled when nothing is declared); relation.rs cross-type-disallowed defers to it for a claim outside target_types. graph.rs lists relation-pair edges. fix.rs, migrate.rs, property.rs, type_scope.rs, sequence.rs: test fixtures add the new fields only. check_integration.rs: the header-none fixture declares a target list so the new rule is exercised. SPEC-3 documents the keys. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Amendment added: `graph` also lists relation-pair edges. **Why:** `MILE-259` added relation-pair edges to `graph`, which the Decision's edge list does not name; decided by the builder on 2026-11-17, pending maintainer review. | **structural** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/graph.rs` 02ace1051d4b -> 46d69af1dd1c, `rust/crates/urzua-cli/src/commands/explain.rs` a199dc863fdb -> d87eefb9ff72. Reason: explain.rs: explain --rule reports the rule's effective level, which equals the old reading for every rule but a default-on rule whose default depends on the configuration; graph.rs: a test fixture's RecordTypeConfig literal gains field_values: None; no behaviour changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/graph.rs` (Realized-by) 46d69af1dd1c and 9b36fa2ee136 -> 16a38ffef9e7, `rust/crates/urzua-core/src/graph.rs` (Realized-by, occurrence 2) 46d69af1dd1c and 9b36fa2ee136 -> 16a38ffef9e7; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/graph.rs` 16a38ffef9e7 -> 36dba22b9492. Reason: rust/crates/urzua-core/src/graph.rs: test fixtures that build a Config gain the new declared_status_entries field; no production code changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-18 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/graph.rs` 36dba22b9492 -> c950cb3add43, `rust/crates/urzua-cli/src/commands/graph.rs` 1f510a65fa59 -> 23320e0f0346. Reason: core graph.rs: test and fixture Config literals gain the part_of and export fields; no production behavior changed; commands/graph.rs: the edge computation moves into edges_of, shared with export; the graph report is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-19 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/explain.rs` d87eefb9ff72 -> b1e7860f65e2. Reason: explain.rs adds the declared types list to explain --rule's output, omitted when unset **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-22 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/explain.rs` b1e7860f65e2 -> 722b89bf4452. Reason: explain.rs: the scope-resolver match arm reads Scope::Symbol as a struct variant ({ .. }) now that a symbol scope carries an optional member kind; what explain prints and how it resolves are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/explain.rs` 722b89bf4452 -> 322e8391088c. Reason: Read the diff of each file against origin/main: explain.rs passes the near-miss rule remedy as words instead of a pre-quoted command. The cited behavior is unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/explain.rs` 722b89bf4452 -> e4615ab46a7b. Reason: Read the diff of rust/crates/urzua-cli/src/commands/explain.rs against main. rust/crates/urzua-cli/src/commands/explain.rs: Failure now carries a non-optional kind and has no conversion from a bare message, so a refusal states its kind where it is made; an unknown rule id, a path that is not in the repository and a malformed locator are tagged usage. The claims each record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-cli/src/commands/explain.rs` (Realized-by) 322e8391088c and e4615ab46a7b -> ac9f3c2ecd56; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/explain.rs` ac9f3c2ecd56 -> 9f38edecec10. Reason: Read the diff of each pinned file; MILE-378 adds evidenced_by and the evidence.accepted-uncited rule, and no existing behaviour changes. rules.rs: declares the evidence module and the rule id constant. rules/table.rs: one RuleDef entry for the rule (options statuses, tiers; population record). rules/catalog.rs: the rule id in the catalog list. rules/back_pointer.rs: the evidence collector also records each Verifies: citation's file and line in a new test_citations map; the existing code and test sets are unchanged. config.rs: the statuses and tiers rule options and their option-table entries. report.rs: an optional evidenced_by on the explain report and an evidenced_by list on each exported record. commands/explain.rs: a record id resolves to its record's path (a path that exists wins) and a record path gains evidenced_by. commands/export.rs: each exported record carries evidenced_by, with a notice if the Verifies: comments cannot be read. commands/check.rs: the back-pointer sources are read when this rule is the only one selected. tests/check_integration.rs: the every-rule fixture declares tiers for the new rule. SPEC-3: a new section documents the rule's options. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
