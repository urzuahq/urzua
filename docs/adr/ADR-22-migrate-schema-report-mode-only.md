---
Stable-Id: 01M6R3NK4BH2MNF8X30WYHNAYR
Status: Accepted
Embodiment: Verified
Realized-by: code:rust/crates/urzua-core/src/migrate.rs@sha256:93df8804f65415575f3c528d1230979ca7908519a2af1f8ae592e9c62ab7f35a, code:rust/crates/urzua-cli/src/commands/migrate.rs@sha256:7c3ec1b36d69a01ca50dc094552f6e12761247fb37410ad9a46e97da7e944acc, test:rust/crates/urzua-core/src/migrate.rs@sha256:93df8804f65415575f3c528d1230979ca7908519a2af1f8ae592e9c62ab7f35a
Date: 2026-09-06
Accepted-on: 2026-09-06
Author: beauwilliams
Deciders: beauwilliams
Supersedes / Superseded-by: —
Derives-from: RFC-8, ADR-11
---
# 22 — `urzua migrate schema`: report mode only

## Context

SPEC-1 names `migrate schema` as a field-rollout assistant with three tiers: report (what would
newly fail), waiver-assist (generate draft waivers a human still writes the `Reason` for), and apply
(delegate to `urzua fix` for whichever fields happen to be tool-writable). Only report has a real,
useful shape without new infrastructure: it reuses the same blank/placeholder/pending/present
classification `field.quality` already applies to declared required fields, against a field that
isn't declared yet.

## Decision

In the context of the three designed tiers, facing waiver-assist needing a real waiver-authoring flow
and apply needing `urzua fix` to know a field is tool-writable (true for almost none of them — most
newly-required fields, like `Reviewers`, need a human), we decided to ship **report only**:
`urzua migrate schema --report --field <Name>` lists every record lacking a real value for `Name`,
without touching config or any record. Read-only, same as `check`.

## Reversibility

Additive: a new pure function (`schema_report`) and a read-only CLI path. Waiver-assist and apply
remain named, not silently dropped — `MigrateTarget::Schema` already carries the shape for them, the
implementation doesn't exist yet.

## Consequences

- `urzua migrate schema` without `--report --field <Name>` errors with exactly what's missing,
  rather than doing nothing silently.
- Waiver-assist is still blocked on deciding whether a generated draft waiver (placeholder `Reason`,
  human edits before commit) is acceptable, or whether only a plain report (human writes the whole
  waiver) preserves the review property RFC-11's waiver model depends on.
- Apply is blocked on the same eligibility question ADR-19/20 already answered for `urzua fix`
  Tier 1: this tier only ever applies to the rare newly-required field that's also mechanically
  derivable, which `Reviewers`-style fields structurally never are.

## References

- SPEC-1 — the three-tier design this ADR ships one slice of.
- ADR-11 — the waiver-as-record precedent waiver-assist would need to respect.
- ADR-19/20 — the eligibility question apply mode would delegate to.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-04 | `Realized-by` re-pointed at where the evidence now lives, each locator checked against the code it names. **Why:** the locators named files that have since been split or reorganised (`rules.rs` into `rules/<family>.rs`, `main.rs` into `commands/<command>.rs`), so the recorded `Embodiment` could no longer be re-verified; the Decision is unchanged. | **substantive** |
> | 2026-11-04 | `Realized-by` locators pinned by content hash (`@sha256:`) after re-verifying each cited file against the Decision. **Why:** Re-verified against current code; maintainer decision 2026-11-04. | **substantive** |
> | 2026-11-04 | Backfilled `Accepted-on` from git history, commit 99ef892a2. | **structural** |
> | 2026-11-04 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-core/src/migrate.rs` 1702fc44b4ce -> e39131bfea8d, `rust/crates/urzua-cli/src/commands/migrate.rs` 7442ba6c06b2 -> 0d031cec3105. Reason: Re-verified: migrate schema --report stays read-only with no apply path; core/cli changes are struct defaults, fixtures and header-error wording. **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-05 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-core/src/migrate.rs` e39131bfea8d -> 139dcdb8b1bb. Reason: Drift review of 2026-11-04, recommendation (a). The only change to migrate.rs since the pin is four lines in test fixtures that build Config and RecordTypeConfig and gained the new fields embodiment, locator_resolvers, extra_dirs and companion_fields; the report-mode migrate schema logic this decision describes is unchanged. **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-05 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-core/src/migrate.rs` 139dcdb8b1bb -> f827b2b83653. Reason: BUG-74 renamed Waiver to Suppression (and load_waivers to load_suppressions) in this file's internals; the behaviour this record cites is unchanged **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` f827b2b83653 -> 58ae3634352f, `rust/crates/urzua-cli/src/commands/migrate.rs` 0d031cec3105 -> 772ecad047bc. Reason: Read the diff of each pinned span since the old pin and the claim still holds. urzua-core/src/migrate.rs: schema_report takes the template values and classifies a field with classify_quality_field (the declared placeholder vocabulary) in place of classify, and it still only reports; commands/migrate.rs: gained `migrate config`, a partial-failure status for migrate ids, the fix lock and a re-read before each write, and Failure error values, while migrate schema --report still only reports. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` 772ecad047bc -> f3fe484ef1e8. Reason: split run_ids_inner, moving per-record work into backfill_stable_id (migrate.rs); behaviour unchanged, outputs byte-identical **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 58ae3634352f -> a8b30583f965. Reason: Read the diff of each re-pinned file against main. core/migrate.rs: the Notice literal gains detail: None; no behaviour change. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` f3fe484ef1e8 -> 64623ff25255. Reason: Read the diff of each pinned file against main and the claim still holds. migrate.rs: migrate config strips a leading BOM before parsing the config text; nothing else changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` 64623ff25255 -> 8edaa0310f6a. Reason: migrate.rs only fills the new next field of a schema-version Failure, with no behaviour change; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` a8b30583f965 -> 05e59940a866. Reason: migrate.rs only gains rejected_values and waiver_fields in its RecordTypeConfig literal, both None. The claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/migrate.rs` 05e59940a866 and 4a017334e7d3 -> 5ba4b84d657f; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` 8edaa0310f6a -> 5e8564d2ae6e. Reason: migrate.rs: migrate ids reports written, skips a header_shape none record with a reason and notice, and reports not-run exit 2 when it could write none **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` a8b30583f965 -> 4a017334e7d3. Reason: migrate.rs: the only change is one added `hooks: Default::default()` field in a Config struct literal, needed by the new optional hooks key; behaviour is unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` 5e8564d2ae6e -> ba221738b8cb. Reason: migrate.rs refuses to back-fill a Stable-Id into a record a path gate covers; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 5ba4b84d657f -> 80d0f7238edb. Reason: Adds declared target types for reference fields (MILE-259). config.rs: a pointer_fields entry may be {name, targets} (the typed parse keeps only names), Config gains a skipped pointer_targets map, RelationPair gains optional target_types, a new load error InvalidPointerTargets; every other key unchanged. rules: new rule pointer.target-type (catalog.rs, pointer.rs, table.rs, default-on at error, not-enabled when nothing is declared); relation.rs cross-type-disallowed defers to it for a claim outside target_types. graph.rs lists relation-pair edges. fix.rs, migrate.rs, property.rs, type_scope.rs, sequence.rs: test fixtures add the new fields only. check_integration.rs: the header-none fixture declares a target list so the new rule is exercised. SPEC-3 documents the keys. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 5ba4b84d657f -> e0ecddda96f3. Reason: migrate.rs: a test fixture's RecordTypeConfig literal gains field_values: None; no behaviour changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-core/src/migrate.rs` (Realized-by) 80d0f7238edb and e0ecddda96f3 -> 1d9d923e344e, `rust/crates/urzua-core/src/migrate.rs` (Realized-by, occurrence 2) 80d0f7238edb and e0ecddda96f3 -> 1d9d923e344e; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 1d9d923e344e -> 663199b0ceb7. Reason: rust/crates/urzua-core/src/migrate.rs: a test fixture that builds a Config gains the new declared_status_entries field; no production code changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-18 | Re-baselined (attested by beauwilliams, identity: asserted, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 663199b0ceb7 -> b3cbd4574033. Reason: migrate.rs: test and fixture Config literals gain the part_of and export fields; no production behavior changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` ba221738b8cb -> 6dce9b7d5094. Reason: Read the diff of rust/crates/urzua-cli/src/commands/migrate.rs against main. rust/crates/urzua-cli/src/commands/migrate.rs: the schema-version Failure literal gains kind config; nothing else changed. The claims each record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/migrate.rs` 6dce9b7d5094 -> 7c3ec1b36d69. Reason: Read the diff of rust/crates/urzua-cli/src/commands/migrate.rs against main. rust/crates/urzua-cli/src/commands/migrate.rs: Failure now carries a non-optional kind and has no conversion from a bare message, so a refusal states its kind where it is made; its argument-free steps are tagged environment, its configuration reads config. The claims each record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` b3cbd4574033 -> 0d37aed1e49b. Reason: Read the diff of each pinned file. migrate.rs: a test fixture's RecordTypeConfig literal sets the new `recursive` field to false; no code or assertion changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 0d37aed1e49b -> 10f9c7304d40. Reason: migrate.rs: one RecordTypeConfig literal gains `field_formats: None` (MILE-381); no migrate behavior changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/migrate.rs` 10f9c7304d40 -> 93df8804f654. Reason: migrate.rs: its RecordTypeConfig struct literal gains `schedule: None` for the new per-type key; no behavior changed (MILE-410) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
