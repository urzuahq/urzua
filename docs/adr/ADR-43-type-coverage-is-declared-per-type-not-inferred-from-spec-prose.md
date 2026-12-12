---
Status: Accepted
Stable-Id: 01M1ZHBEPZ8S9XNM9WYRCA0JP3
Embodiment: Verified
Realized-by: code:rust/crates/urzua-core/src/config.rs#RecordTypeConfig::spec@sha256:a71c8c3e50dd94f101ff345f73a43ca1269413348749fd09660ac1c9cc6af5b6, code:rust/crates/urzua-core/src/rules/type_scope.rs@sha256:e319f863c56e2310b8904911ddf1448cf461a6b3f1182c0e2c7a6e49d85ba378, test:rust/crates/urzua-core/src/rules/type_scope.rs@sha256:e319f863c56e2310b8904911ddf1448cf461a6b3f1182c0e2c7a6e49d85ba378
Date: 2026-09-08
Accepted-on: 2026-09-08
Author: beauwilliams
Deciders: beauwilliams
Supersedes / Superseded-by: —
Derives-from: ADR-41
---
# 43 — Type coverage is declared per type not inferred from spec prose

## Context

Reviewing the spec set against the ADR set (MILE-77/ADR-41) found `adr`, `rfc`, and `spec`-the-type
had no schema spec at all, discovered by manual review — the same class of gap ADR-41 itself named
for `bug`/`waiver` before SPEC-9/SPEC-10 were written. Nothing makes "which configured record types
currently have no governing spec" visible without a human re-reading the whole spec set by eye each
time, the exact failure mode this project's own tooling otherwise exists to eliminate.

ADR-41 already settled that "does this type need a spec" is an editorial judgment, not a mechanical
formula — a proposed alternative (infer coverage from a spec's title or prose mentioning the type by
name) was considered and rejected here for the same reason majority-vote inference was rejected for
`header_layout` (ADR-38) and `known_fields` (ADR-39): a spec's title matching a type name by
substring is exactly the kind of fragile, un-declared signal this project's rules consistently avoid
building on.

## Options considered

| Option | Pros | Cons |
|---|---|---|
| No mechanism; rely on manual review to notice a type has no spec | No new code | Already produced the exact gap this ADR responds to |
| Infer coverage from a spec's title/prose mentioning the type name | No new config | Fragile substring matching — rejected for the same reason inference was rejected elsewhere in this schema |
| Declare a `spec` pointer per type in `.urzua/config.toml`, flag types with none declared | Explicit, diffable, matches `header_layout`/`known_fields`'s existing precedent exactly | One more optional config key |

## Decision

In the context of a real, undetected gap (three founding types with no spec) found only by manual
review, facing a choice between inferring coverage and declaring it, we decided: **`RecordTypeConfig`
gains an optional `spec: Option<String>` field**, and a new rule, `type.no-declared-spec`, emits a
`Warning` for every configured record type with no `spec` declared. This is an inventory signal, not
a mandate — ADR-41's editorial judgment stays the only thing that decides whether a type actually
needs one; a type can permanently have `spec` undeclared if that's the right call. The rule examines
`Config` directly, not `&[Record]` — the first rule in this codebase to do so, since this is a
question about the schema itself, not about any individual record.

Verified against the real, live gap before writing any of the three missing specs: the rule was
confirmed to fire for all six configured types (including `milestone`/`bug`/`waiver`, which already
had `SPEC-6`/`SPEC-9`/`SPEC-10` — the pointer itself had simply never been wired into config, the
same class of miss as MILE-59's waiver-type registration gap) before any `spec` pointer was declared,
and confirmed silent afterward.

## Reversibility

Fully additive: one optional config field, one rule examining config rather than records. Removing
either leaves every other rule and the existing schema untouched.

## Consequences

- A new rule, `type.no-declared-spec`, joins `check`'s rule set at `Warning` severity.
- `RecordTypeConfig` gains `spec: Option<String>`.
- This repo's own config now declares `spec` for all six types: `milestone -> SPEC-6`,
  `bug -> SPEC-9`, `waiver -> SPEC-10`, `adr -> SPEC-16`, `rfc -> SPEC-17`, `spec -> SPEC-18`.
- The declared `spec` pointer is not itself resolved/verified against the real spec set by this ADR
  — a real, named follow-up gap: a typo'd or dangling `spec` value would currently go undetected the
  same way a `Blocked-on` reference did before ADR-40/42 extended `pointer.resolution`. Worth
  revisiting once a real case demands it, the same staging discipline used throughout this schema.

## References

- ADR-41 — the "coherent feature area, decided editorially" principle this rule makes visible
  without ever attempting to automate.
- ADR-38/ADR-39 — the "declared, not voted/inferred" precedent this rule follows exactly, applied to
  a new axis (spec coverage) rather than layout or field set.
- ADR-40/ADR-42 — the `pointer.resolution` extensions this ADR's own named follow-up gap would
  eventually parallel, if `spec` pointers are ever worth resolving mechanically.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-04 | `Realized-by` re-pointed at where the evidence now lives, each locator checked against the code it names. **Why:** the locators named files that have since been split or reorganised (`rules.rs` into `rules/<family>.rs`, `main.rs` into `commands/<command>.rs`), so the recorded `Embodiment` could no longer be re-verified; the Decision is unchanged. | **substantive** |
> | 2026-11-04 | `Realized-by` locators pinned by content hash (`@sha256:`) after re-verifying each cited file against the Decision. **Why:** Re-verified against current code; maintainer decision 2026-11-04. | **substantive** |
> | 2026-11-04 | Backfilled `Accepted-on` from git history, commit 27929a050. | **structural** |
> | 2026-11-04 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-core/src/config.rs` f8fe5e070ddb -> 251b70ec14f1, `rust/crates/urzua-core/src/rules/type_scope.rs` e2c01a1981cd -> 8dddf55562e6. Reason: Re-verified: type.no-declared-spec is unchanged; the added exclude_files warning is a sibling rule in the same file. **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-05 | Narrowed to the item the decision concerns; re-pin approved by the maintainer's 2026-11-04 drift decision (`ADR-74`, `MILE-185`): `config.rs` to `RecordTypeConfig` (lines 424-556). **Why:** an unrelated edit to a volatile file must not stale this pin again; the spans were chosen by the author of this change and not reviewed line by line by the maintainer. | **structural** |
> | 2026-11-05 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs` 8dddf55562e6 -> dbdcaf431cd2. Reason: Drift review of 2026-11-04, recommendation (a). Since the pin, type_scope.rs gained `extra_dirs` handling (MILE-130: a type's directories are `all_dirs()`, `exclude_files` matches across them, and a missing `extra_dirs` entry is a warning) and every finding carries `suggested_action` and `action_source` (ADR-73). The `type.no-declared-spec` condition is unchanged (a warning for each configured type with no `spec`), which is what this decision is about. **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-05 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-core/src/config.rs#RecordTypeConfig` (lines 432-566) ff7dbbe0876e -> f5e9550b598f. Reason: RecordTypeConfig changed only in a doc comment (the MILE-118 dated note on the adopter premise); no field or behaviour changed, so the decision still holds **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-05 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-core/src/config.rs#RecordTypeConfig` (lines 443-583) f5e9550b598f -> cf828abc3ffa. Reason: BUG-74 renamed Waiver to Suppression (and load_waivers to load_suppressions) in this file's internals; the behaviour this record cites is unchanged **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-05 | Re-baselined (BUG-177, attested by this PR's review): re-pinned `rust/crates/urzua-core/src/config.rs#RecordTypeConfig` (lines 443-592) cf828abc3ffa -> 1e191cf68941. Reason: BUG-177 added the optional `effective_requires` field to `RecordTypeConfig`; the behaviour this record cites is unchanged **Why:** the pinned evidence changed and the PR review is the human re-verification that the claim still holds. | **structural** |
> | 2026-11-05 | Narrowed again, to the fields this decision is about (re-pinned by beauwilliams; the maintainer confirmed the narrowing on 2026-11-05): `config.rs#RecordTypeConfig` (lines 443-592, 1e191cf68941) is replaced by `config.rs#RecordTypeConfig::spec`, each a struct field addressed by the rust resolver's `struct` container and `indent` field member (`ADR-74`, `MILE-185`): `spec` (lines 545-555, a71c8c3e50dd). Reason: the `spec` declaration and its doc comment (omission is surfaced by `type.no-declared-spec`, never an opt-out) are unchanged since the whole-struct pin. **Why:** a pin on the whole struct went stale on every new per-type option (`BUG-177` was the latest) although the claim here concerns only `spec`; each span was read against the declaration it names. | **structural** |
> | 2026-11-05 | Cited the `ADR-74` amendment of 2026-11-05 (accepted) as the recorded decision for the resolver grammar the field pins above use: a list-valued `member` and a container that matches a struct, addressing a field by the `indent` end kind. No pin changed. **Why:** the review of #319 asked for the grammar extension to be a recorded decision; the narrowing itself was confirmed by the maintainer on 2026-11-05. | **structural** |
> | 2026-11-05 | Corrects the row of 2026-11-05 that narrowed the `config.rs#RecordTypeConfig` pin to `spec` (`#319`). The line numbers that row quotes (`spec` 545-555) are those of `config.rs` at `#295`; at the merge commit of `#319` the spans are `spec` 706-716. The narrowing was pure: the text of the field is byte-identical since `#295` (the content hashes quoted by that row are unchanged), so no pin was stale and none is changed here. **Why:** an independent check of the re-pin reasons found the earlier row incomplete or inaccurate; corrected here without rewriting it. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs` dbdcaf431cd2 -> 7f98f5799993. Reason: Read the diff of each pinned span since the old pin and the claim still holds. rules/type_scope.rs: only test fixture Config literals gained the new default fields, no rule code changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Corrects the 2026-11-05 row that re-pinned `rust/crates/urzua-core/src/config.rs#RecordTypeConfig` f5e9550b598f -> cf828abc3ffa. The reason it gave, that `BUG-74` renamed Waiver to Suppression in this file's internals, does not describe this span. The actual change is one added field, `role: Option<TypeRole>` with its doc comment, on `RecordTypeConfig` (BUG-74 lets a record type declare `role: suppression` instead of being named `waiver`); no field was renamed or removed and no existing field changed. Per-type coverage declarations, the subject of this record, are untouched, so the decision still holds. **Why:** an independent check of the re-pin reasons found this one inaccurate, the same copy-paste as the ADR-57 row corrected on 2026-11-07; corrected here without rewriting the earlier row. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: unspecified): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs` 7f98f5799993 -> 9caca84c62ef. Reason: Re-pinned after checking the delta in each pinned file against what this record evidences: type_scope.rs: split type_dir_matches_nothing into the TypeDirCheck methods exclusions_matching_nothing, missing_extra_dirs and missing_dir. Behaviour unchanged, outputs byte-identical (check, check --base and fix --rebaseline JSON compared before and after). **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs` 9caca84c62ef -> b0e6b6f6465e. Reason: Re-pinned after checking the delta in each pinned file against what this record evidences: type_scope.rs: Finding/RuleExecution literals replaced by report.rs constructors; field values unchanged. Behaviour unchanged, outputs byte-identical (check, check --base, audit, fix --rebaseline, reverify, rules and explain --rule JSON compared before and after on this repo and five acceptance corpora, with and without --as-of). **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs` b0e6b6f6465e -> 82f0ff0efe18. Reason: Read the diff of each pinned file against main and the claim still holds. type_scope.rs: the type.no-declared-spec message says spec: SPEC-N, and config_scope_matches_nothing_in adds a finding for a section rule enabled with no declaring type; the existing logic is unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs` 82f0ff0efe18 -> 1f4997975072. Reason: Read the diff of each re-pinned file against main. type_scope.rs: a non-serialized `unread_markers` list on RuleExecution and its empty initialiser in this literal; nothing else changed. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs` 1f4997975072 -> 8230f0d863c2. Reason: type_scope.rs: the only change is one added `hooks: Default::default()` field in a Config struct literal, needed by the new optional hooks key; behaviour is unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs` 1f4997975072 -> e1e3397773bc. Reason: type_scope.rs: config.scope-matches-nothing no longer counts headerless-type records, nor identity-less files while filename.identity-pattern runs **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/rules/type_scope.rs` 8230f0d863c2 and e1e3397773bc -> db5619bf2f0f; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs` db5619bf2f0f -> 25d7dd0ebfd7. Reason: Adds declared target types for reference fields (MILE-259). config.rs: a pointer_fields entry may be {name, targets} (the typed parse keeps only names), Config gains a skipped pointer_targets map, RelationPair gains optional target_types, a new load error InvalidPointerTargets; every other key unchanged. rules: new rule pointer.target-type (catalog.rs, pointer.rs, table.rs, default-on at error, not-enabled when nothing is declared); relation.rs cross-type-disallowed defers to it for a claim outside target_types. graph.rs lists relation-pair edges. fix.rs, migrate.rs, property.rs, type_scope.rs, sequence.rs: test fixtures add the new fields only. check_integration.rs: the header-none fixture declares a target list so the new rule is exercised. SPEC-3 documents the keys. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs` 25d7dd0ebfd7 -> 86469cff02ef. Reason: rust/crates/urzua-core/src/rules/type_scope.rs: test fixtures that build a Config gain the new declared_status_entries field; no production code changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-18 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs` 86469cff02ef -> e6acb5b8a122. Reason: type_scope.rs: test and fixture Config literals gain the part_of and export fields; no production behavior changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs` e6acb5b8a122 -> 808301061982. Reason: Read the diff of each pinned file. type_scope.rs: type.record-outside-declared-dir decides ownership with RecordTypeConfig::owns_dir, so a recursive type's nested record is owned; identical to the old exact-parent check for a non-recursive type. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs` 808301061982 -> 8db5b8d79901. Reason: Read the diff of each pinned file. type_scope.rs: the exclude-files-matches-nothing message says 'in or beneath' for a recursive type instead of 'directly in'; its doc comment says 'a file the type owns'. No other change. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs` 8db5b8d79901 -> dcee57cf8035. Reason: type_scope.rs: record-outside-declared-dir asks the type whether it holds the path, so a folder record's entry file is inside its dir **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs` dcee57cf8035 -> 06dc982429ae. Reason: type_scope.rs, gate.rs, waiver.rs, rules.rs: each RuleExecution literal gains info_notes: Vec::new(); nothing else changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs` 06dc982429ae -> e319f863c56e. Reason: Read the diff of each re-pinned file: RuleExecution gains a serde-skipped examined_paths field (set to empty in every struct literal in rules.rs, runner.rs, type_scope.rs, waiver.rs and gate.rs) and report.rs adds census_paths and with_examined_paths and rewords the Examined, records_read_by_any_rule and records_read_by_any_rule_within doc comments; decider.rs and diff_gate.rs's two changed-path rules call census_paths and record the paths they judged, with the same populations and findings; check.rs counts files_examined as the union of in-scope records and those judged paths and words the empty-diff notice by it. The claim each record makes about the file still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs` dcee57cf8035 -> 6e44a3b90d1e. Reason: MILE-234 read the diff of each pinned file: type_scope.rs: only its test Config literals gained waive and migrate defaults. The pinned claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/rules/type_scope.rs` (Realized-by) 06dc982429ae and 6e44a3b90d1e -> bad3394fb3b7, `rust/crates/urzua-core/src/rules/type_scope.rs` (Realized-by, occurrence 2) 06dc982429ae and 6e44a3b90d1e -> bad3394fb3b7; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
