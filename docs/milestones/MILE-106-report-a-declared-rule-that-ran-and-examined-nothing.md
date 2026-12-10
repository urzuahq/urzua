---
Stable-Id: 01M2YMFN53X5QB064ZV60ZSQJT
Status: Done
Phase: '0'
Track: schema-governance
Realized-by: test:rust/crates/urzua-core/src/rules/type_scope.rs#a_scope_reaching_nothing_is_reported_observed_failing@sha256:6aa76d4b05ffe2115bf2fbd6081fba0061b319485748e8b945a2932bc43fec77, code:rust/crates/urzua-core/src/rules/type_scope.rs#config_scope_matches_nothing@sha256:8f4dc7647b8e88f9540f07456fb6099046a47d6fa17f9db8cc08db18fe8e674e, test:rust/crates/urzua-cli/tests/check_integration.rs#a_config_level_finding_names_a_repository_relative_config_path_observed_failing@sha256:c99cb628975b7ba8dffc0118b9eea84b33feae5372ce8480f6e68ab27f4681d2, test:rust/crates/urzua-core/src/rules/type_scope.rs#a_rule_with_nothing_written_yet_is_not_reported@sha256:9f41325bad3978ef05716e507d35f03755a352167e33ad526299ea77857d2770, code:.urzua/config.yaml#rules::config.scope-matches-nothing@sha256:817980f2b3c2c63ee6d27473f17e5d2acaf3d51c91bca505ee356eb810832fd2, code:.github/workflows/checks.yml@sha256:cbff6b3f0854a2ca4b0c6d334eb9d4d8106a00e8487de611de9f822dcda59c3d
---
# 106 — Report a declared rule that ran and examined nothing

## What

An opt-in rule that reports a **declared** rule which ran and examined nothing, so the engine detects
in itself the defect class `ADR-55` names: a check that reports success without looking.

The input is already there. `check`'s report carries a `RuleExecution` per rule with
`records_examined` and `status`, and the rule reads that table rather than the corpus.

The discriminator is the work. `records_examined: 0` is legitimate when a corpus holds nothing the
rule addresses -- a declared type not yet used, a scope matching nothing -- and reporting those would
make the rule noise, which is the same as not having it. `type.dir-matches-nothing` already draws the
equivalent line, treating an absent directory as a misdeclaration and an empty one as a type not yet
used, and is the shape to follow: report when the corpus contained something the rule should have
examined and it examined none of it.

## Why, restated: this is the feedback loop that makes the configuration usable

The original framing below argues from `ADR-55` -- the engine should detect in itself the defect class
it exists to catch. True, and it undersells the milestone.

`ADR-53` decided that *"a repository's governance lives in its configuration and the engine ships only
general-purpose primitives"*, motivated by a foreign corpus receiving nine errors it never asked for.
The `README` puts it as *"a record engine, not a record format: you declare what a record type looks
like, and Urzua validates against that declaration."*

An engine you configure must tell you when your configuration is wrong. When a declared rule produces
nothing there are three causes and three **opposite** responses:

| state | what is true | what the adopter does |
|---|---|---|
| the corpus has none of this yet | legitimate, and common on a fresh adoption | nothing |
| the records are there and unreadable | the corpus is malformed | fix the records |
| the declared scope matches nothing | **the configuration is wrong** | fix the config |

Today all three arrive as one number pair and the adopter cannot tell which applies.

The third row is `BUG-61`: `init` wrote a `prefix` that matched nothing, five rules examined zero
records, and nothing said so. **That failure mode is unique to being configurable** -- a linter with
compiled-in rules cannot have it -- which makes it the most important diagnostic this engine has and
the one it currently lacks.

Read this way, the family is not eight lint bugs. It is the engine having no vocabulary for the
outcomes of its own configuration, surfacing eight times and from both directions: `BUG-84` and
`BUG-99` are a correct config reported as failure, `BUG-61` and `BUG-88` a wrong config reported as
success.

## What the design already specified, and the implementation dropped

The `0.4.0` population work was planned with **four** candidate states:

> `Examined` (verdict reached) · `Absent` (the declared slot or section is not there) · `Unreadable`
> (present, header did not parse) · `OutOfPopulation` (never a candidate, counted nowhere).
> `eligible` counts the first three; `examined` the first. **Keep all four internally so the collapse
> happens once, at serialization.**

What shipped is `Outcome::Examined | NotExamined`, and its doc comment carries the conflation openly:
*"the declared slot is absent, **or** the header it needed did not parse."*

So the field this milestone needs in order to discriminate was specified and then collapsed in the
code rather than at the wire. This is `BUG-40` one level down -- that bug was one number holding three
denominators, fixed by attaching the unit; this is one `NotExamined` holding several causes, and it
needs the reason attached. Every guard attempted so far has been a heuristic reconstructing
information the design said to keep.

**So the first work here is restoring the four states**, not choosing a fifth predicate.

*(Shipped differently, and the difference matters. Restoring the four states surfaced a fifth the plan
did not have -- `OutOfScope`, for a record the configuration cannot reach -- and it is the state this
milestone actually needed. It is carried on the wire as a third `population` field, `out_of_scope`, so
the report contract does move after all. The predicate is `out_of_scope > 0`, not the
`eligible > 0 && examined == 0` proposed below: that form fires on a corpus that has simply not
written a revision log yet, which is legitimate and which no configuration change fixes. The design
below is kept as filed, and is historical from here down.)*

It shares a root cause with `RFC-39` one layer up: a type that cannot express a distinction forces
every consumer to guess it.

**The concrete shape is a second number.** A rule reports what it examined; it cannot say what it was
*eligible* to examine. With both, the signal is `eligible > 0 && examined == 0` rather than
`examined == 0`:

| rule | eligible population | zero examined means |
|---|---|---|
| `relation.supersession-reciprocity` | records carrying a supersession field | the corpus has none -- clean |
| `filename.title-consistency` | records whose filename yields an identifier | the corpus has records and none yield one -- `BUG-61` |

So each rule declares its population predicate, not only its count. `RuleExecution` already carries
`records_examined` and `scope` (`BUG-81`, `BUG-83`); `records_eligible` is the missing third.

*(Historical. `records_examined` and `scope` were deleted by `BUG-40`'s fix, and the shipped shape is
`population` with `eligible`, `examined` and `out_of_scope` in a named unit.)*

`BUG-84` is the evidence for doing it here rather than approximating it elsewhere. Guarding on
`examined > 0` alone made `audit` unsatisfiable on exactly the configuration `init` generates, while
guarding on "a record-scoped rule ran" -- the form shipped -- accepts a rule that could not address
anything. Both are proxies for this distinction, and each is wrong in one direction.

## Why

Roughly twenty instances of this defect were found across seven review rounds of the 0.4.0 diff, and
**every one was visible in the tool's own output when it shipped**. `records_examined` was introduced
precisely to distinguish a rule that ran over nothing from one that ran cleanly, and nothing has ever
read it.

Rounds 2, 4, 6 and 7 each found a defect introduced by the previous round's fix. Review catches this
class, but only after shipping and at the cost of a full adversarial pass each time. A rule that
reads the table turns that into a check the tool runs on itself -- which is Phase 0's thesis, the
engine bootstrapped with the engine, applied to the engine's own blind spot.

Filed now rather than later because the rate is not falling: round 7 found three instances in code
round 6 wrote to fix two others.

## Done means

- The opt-in rule `config.scope-matches-nothing` reports a declared rule whose configuration cannot reach its candidates (the `out_of_scope` state); a fixture covers it. — evidence: test:rust/crates/urzua-core/src/rules/type_scope.rs#a_scope_reaching_nothing_is_reported_observed_failing@sha256:6aa76d4b05ffe2115bf2fbd6081fba0061b319485748e8b945a2932bc43fec77, code:rust/crates/urzua-core/src/rules/type_scope.rs#config_scope_matches_nothing@sha256:8f4dc7647b8e88f9540f07456fb6099046a47d6fa17f9db8cc08db18fe8e674e, test:rust/crates/urzua-cli/tests/check_integration.rs#a_config_level_finding_names_a_repository_relative_config_path_observed_failing@sha256:c99cb628975b7ba8dffc0118b9eea84b33feae5372ce8480f6e68ab27f4681d2
- `config.scope-matches-nothing` stays silent when the corpus simply holds nothing the rule addresses (a declared type not yet used); a fixture covers it. — evidence: test:rust/crates/urzua-core/src/rules/type_scope.rs#a_rule_with_nothing_written_yet_is_not_reported@sha256:9f41325bad3978ef05716e507d35f03755a352167e33ad526299ea77857d2770
- The rule is declared at `warn` in urzua's own `.urzua/config.yaml` and reports nothing on this repository. — evidence: code:.urzua/config.yaml#rules::config.scope-matches-nothing@sha256:817980f2b3c2c63ee6d27473f17e5d2acaf3d51c91bca505ee356eb810832fd2, code:.github/workflows/checks.yml@sha256:cbff6b3f0854a2ca4b0c6d334eb9d4d8106a00e8487de611de9f822dcda59c3d

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-21 | Marked the pre-implementation design historical where it contradicts what shipped. **Why:** the section said nothing in the report contract moves and named `records_eligible` as the missing field; the release carries a third serialized field, `out_of_scope`, and fires on that rather than on `eligible > 0 && examined == 0`. A milestone whose own body describes a design the code does not have is the drift `AGENTS.md` requires grepping for. | **substantive** |
> | 2026-09-21 | `Status: Planned` -> `Done`. Shipped as `config.scope-matches-nothing`, declared `warn` on this repository. **Why:** the discriminator this milestone asked for is `out_of_scope`, the candidate state restored alongside it -- a rule fires when the configuration cannot reach its candidates, and stays silent when the corpus simply has not written them. On a prefixless corpus `identity.collision` and `revision-log.change-class-required` both report `2/0`; only the first is reported, which is the distinction the milestone existed to draw. Silent on `Unreadable`, because `header.required-fields` already reports the parse error per record. | **substantive** |
> | 2026-09-21 | Restated the Why as configuration feedback, and recorded that the discriminator was specified and dropped. **Why:** designing the rule stalled because every candidate predicate felt arbitrary, and the reason is that `Outcome` collapsed the plan's four states into two, so the milestone was trying to answer with two states a question the design said needed four. Reframing also corrects the scope: this is not only `ADR-55` self-detection, it is the diagnostic an engine owes an adopter who can misconfigure it -- the failure mode `BUG-61` found and the one a compiled-in linter cannot have. | **substantive** |
> | 2026-11-04 | `Realized-by` added; `Status` stays Done. **Why:** `status.delivery-agreement` (`MILE-183`) asks a `Done` milestone for delivery evidence; the locators name the code, tests or decision record that deliver it, taken from the changes that built it. | **structural** |
> | 2026-11-04 | Done means added. **Why:** maintainer decision of 2026-11-04: every milestone, open or closed, states its Done means, and `section.required` enforces it. The criteria are those the delivered work met, checked against `Realized-by` and the code; `Status` stays Done. | **structural** |
> | 2026-11-07 | Done means rewritten into ADR-96 items with per-item evidence (MILE-215). | **structural** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: .urzua/config.yaml@sha256:151830e5926d, .github/workflows/checks.yml@sha256:4afa5fe0db59 Reason: Pinned the files as they are now after checking each against the record it evidences: claim.rs and claim_field.rs still read a changeset's declared closes field as a claim (BUG-66), release-invariants.test.sh still plants a release-prep version bump and an unmatched level and asserts the guards fail, and checks.yml now runs it on the unattended path (BUG-92, BUG-93, BUG-96), new.rs and new_record.rs still take the configured header shape over a template (MILE-1), filename.rs still compares the filename's type prefix and padded number with the H1 (MILE-10), config.yaml still declares config.scope-matches-nothing and checks.yml runs the gate (MILE-106, MILE-110), and header.rs, narrative.rs, pointer.rs, field.rs, fix.rs, the Makefile and checks.yml still read the declared relation field names with relation_field_literals.rs failing on a restated literal (MILE-107, MILE-109). **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.urzua/config.yaml` 151830e5926d -> 0b59c6dfc8b9, `.github/workflows/checks.yml` 4afa5fe0db59 -> 3bd0a6795184. Reason: Read the diff of each pinned file since the pin taken earlier in this branch (the changes main landed in ADR-98's sharded CI and the milestone Kind amendment) and the claim still holds. config.yaml: config.yaml gained Kind among the milestone type's known fields and a kind declaration (build and decision) under statuses.delivery.items (ADR-96 amendment of 2026-11-07), and every other declaration the record relies on is unchanged; checks.yml: the single rust job became parallel lint, build, three nextest test shards, four acceptance shards, an acceptance-gate and a result job (ADR-98), and every step the record relies on (fmt, clippy, deny, the records gate, the release guards, the rule table check, the gate action tests and harness status) is still run. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.urzua/config.yaml` 0b59c6dfc8b9 -> 0a00038a6388. Reason: Read the diff of each pinned file since the old pin and the claim still holds. config.yaml: this change declares status.done-items-shape (error), status.waived-item-stale (warn) and embodiment.claim-renewal-unattested (warn) and declares relation.cross-type-disallowed, section.shape and diff.source-and-records-mixed as off; every other declaration is unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.urzua/config.yaml` 0a00038a6388 -> 3d51c2fac8b7. Reason: Read the diff of each pinned file since the old pin and the claim still holds. config.yaml: only the comment above the three rules declared off changed, to say they report `not-enabled` exactly as an undeclared rule does; no declaration changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 3bd0a6795184 -> a201f4e57f5f. Reason: checks.yml: the only change since the pinned version is the four tool-download curl lines (cargo-deny, cargo-machete), which gained --retry 5 --retry-all-errors --retry-delay 5 and changed -sSLfo to -sSLf with a separate -o (#441); no step, job or check changed, so the evidence still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.urzua/config.yaml` 3d51c2fac8b7 -> 653bb0f54ca6. Reason: Read the diff of each pinned file since the old pin and the claim still holds. config.yaml: the only change is a new optional pending list (two placeholder patterns) under record_types::milestone statuses.delivery.items; nothing else in the file changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs#config_scope_matches_nothing` (lines 261-318) 25f8c409bcd7 -> efe532e75848. Reason: Re-pinned after checking the delta in each pinned file against what this record evidences: type_scope.rs: Finding/RuleExecution literals replaced by report.rs constructors; field values unchanged. Behaviour unchanged, outputs byte-identical (check, check --base, audit, fix --rebaseline, reverify, rules and explain --rule JSON compared before and after on this repo and five acceptance corpora, with and without --as-of). **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.urzua/config.yaml` 653bb0f54ca6 -> 594d115541e3. Reason: config.yaml: read the diff since the previous pin; the only change is one added line, outside_writes: shared, under the harness key (this repository declares the new harness.outside_writes option, ADR-89 amendment of 2026-11-09). No record type, rule, status, relation or other declaration this record relies on changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.urzua/config.yaml` 594d115541e3 -> 2f0e023ed5a5. Reason: Read the diff of each pinned file or span since the old pin against what this record evidences. .urzua/config.yaml: embodiment.claim-expired gains `drift: {code: block, test: block, spec: acknowledge}` and its explanatory comment; nothing else in the file changed. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.urzua/config.yaml` 2f0e023ed5a5 -> cbb1c67c40a0. Reason: Read the diff of each pinned file since the old pin and the claim still holds. config.yaml: read the diff since the old pin; the only change is the added key authority.decider_table: base with its two-line comment (this repository declares the new decider_table option, ADR-89 amendment of 2026-11-09). No record type, rule, status, relation or other declaration this record relies on changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.urzua/config.yaml` cbb1c67c40a0 -> 21e9ab57a37a. Reason: Read the diff of .urzua/config.yaml: the authority section gains `waivable: never` and a two-line comment; no other key changed. The pinned evidence still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` a201f4e57f5f -> ad6ab57882df. Reason: checks.yml gained one additive, report-only step in the build job (no stale evidence pins: runs fix --rebaseline without --apply and fails unless the report status is ok); no existing step changed, so the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.urzua/config.yaml` 21e9ab57a37a -> dd656d471f38. Reason: Read the diff of each pinned file since the previous pin. config.yaml gained section.duplicate, section.level-skipped and section.order at error under rules, and unique_headings, no_skipped_levels and order (from: template) under each type's sections, with depth: 2 added where a type had none; the change is additive; the claim holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.urzua/config.yaml` dd656d471f38 -> 08ab457062ac. Reason: Read the diff of each re-pinned file against main and the claim still holds. config.yaml: the rules table gains one entry, code.dangling-bug-reference (level error, back_pointer_paths rust and scripts, extensions rs sh py, external_ids RFC-822 and RFC-4122, ignore_marker citation-fixture) with its comment; no other declaration changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.urzua/config.yaml` 08ab457062ac -> ddff3b920ab0. Reason: Read the diff of each pinned file since the previous pin. .urzua/config.yaml: one line is added to the milestone type's waiver_categories, declaring the scope-changed-by-decision category (no cite, no expiry); no other key changed, so the record_types::milestone section differs only by that entry. AGENTS.md: one paragraph is added under 'A record's Status: who sets it' about quoting maintainer decisions and waiving a changed Done-when item; no other line changed. The claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` ad6ab57882df -> 0a3547c3f12a. Reason: Read the diff of checks.yml since the pin: the only change is one env entry on the test job, URZUA_BUG_LISTS_MAY_GROW, set from the bug-lists-grow pull request label for acceptance_bug_gate.rs; no step, job, trigger or ordering changed, so the claim about the workflow still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.urzua/config.yaml` ddff3b920ab0 -> 6ed60a01c6e8. Reason: Read the diff of each re-pinned file against main and the claim still holds. .urzua/config.yaml: one rule declared, header.scaffold-mismatch: info, under a five-line comment; no other entry changed. rust/crates/urzua-cli/tests/acceptance.rs and the claim-rule case: empty_population_ok_without gains an optional except_containing so a fragment with closes: [] does not count; entries without it behave as before. The remaining pinned files (rules.rs, catalog.rs, runner.rs, table.rs, check.rs, init.rs, suggested_action_integration.rs, SPEC-12) changed as stated in the earlier re-pin rows of this change. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.urzua/config.yaml` 6ed60a01c6e8 -> e544107a6abb. Reason: Read the diff of each pinned file against main and the claim still holds. config.yaml: only the waiver type gained two known_fields, Variant and Key-path, with a comment; no other key changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 0a3547c3f12a -> e166badec9b1. Reason: checks.yml: the stale-pin step's suggested re-pin command now includes --actor (agent or human), required under a gh-verified identity; the rest of the workflow this record cites is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-15 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.urzua/config.yaml` e544107a6abb -> 1690790d0bdc. Reason: config.yaml: adds harness.limits with hook_timeout_seconds: 120, the built-in value, under harness; no other key changed. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.urzua/config.yaml` 1690790d0bdc -> b3876c284bd2. Reason: Read the diff of each re-pinned file against main: config.yaml declares embodiment.pin-stale: warn with a two-line comment; no other key changed. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.urzua/config.yaml` b3876c284bd2 -> 169fd6057139. Reason: Read the diff of each re-pinned file against main. .urzua/config.yaml: `unread_markers: report` on embodiment.back-pointer-resolution; no other key changed. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: .urzua/config.yaml#rules::config.scope-matches-nothing@sha256:817980f2b3c2 Reason: Narrowed to rules::config.scope-matches-nothing: the claim is that this rule is declared at warn, which is that one entry. **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/type_scope.rs#config_scope_matches_nothing` (lines 261-325) efe532e75848 -> 8f4dc7647b8e. Reason: type_scope.rs: config.scope-matches-nothing no longer counts headerless-type records, nor identity-less files while filename.identity-pattern runs **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` e166badec9b1 -> de9860167c3a. Reason: Read the diff of each pinned workflow; no step's behaviour changes. checks.yml: the test and acceptance steps pass matrix.shard to ci-tests.sh through env SHARD instead of an inline expression. ci.yml: the changeset job passes the base ref, pull request number and repository through env instead of inline expressions, and the release-invariants checkout sets persist-credentials: false. publish-release.yml: matrix.target reaches the install, build and package steps through env TARGET, and the build and upload jobs gain timeout-minutes 20 and 5. All for platform workflow-lint R4. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` de9860167c3a -> d4fcd668bc26. Reason: Read the diff of each pinned file; adopting the org's shared CI units (platform v0.6.0, 21886db0) changes no gate's verdict. ci.yml: the changeset job runs the platform changeset unit (same release-paths, fragment and live-label rule), a workflow-lint job is added and the ci aggregate needs it, and the aggregate runs the platform ci-gate unit with the same allow-skipped changeset off pull requests. checks.yml: lint installs cargo-deny 0.19.4 and cargo-machete 0.9.1 through install-cargo-tools and knope through install-knope, and drops the knope-pin, nextest-pin and ci-gate planted-violation steps, which run in platform's CI; test installs nextest 0.9.151 through install-nextest; result runs the ci-gate unit. prepare-release.yml and publish-release.yml: knope 0.23.0 through the platform install-knope unit. Makefile: drops the ci-gate-test, knope-pin and nextest-pin targets from make ci. Same tool versions throughout. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` d4fcd668bc26 -> e39e4ba33053. Reason: Read the diff of each pinned file: checks.yml's test job caches and installs everystate 0.4.5 (cargo install --locked, actions/cache v6.1.0 pinned by sha) after the nextest install, for MILE-382's lifecycle model tests; no existing step, gate or tool version changes. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` e39e4ba33053 -> 661d3e662868. Reason: checks.yml gains one step, the informational check --stdin-path benchmark (MILE-398, decision 1060, continue-on-error); no existing step changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 661d3e662868 -> 409e401e9501. Reason: checks.yml (#750, the maintainer's Apply): the lint and test jobs are replaced by a rust job calling platform's reusable rust.yml at v0.9.0 (206fff26), which runs the same cargo fmt --check, clippy -D warnings, machete and deny, and the same three nextest shards (every target but acceptance) plus doctests under its leak guard with prefix urzua-, with fetch-depth 0, everystate 0.4.5 and the bug-lists-grow env as inputs; the knope, release-guard, release-invariants and leak-guard planted-violation steps move to a scripts job; the build, records gate, acceptance, acceptance-gate and result jobs are unchanged except that result needs rust and scripts. Every gate the record cites still runs on the pull request **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 409e401e9501 -> 5346fe7fe610. Reason: checks.yml (platform v0.11.0, 736dd7eb): rust.yml, install-knope and ci-gate move from v0.9.0/v0.6.0 to v0.11.0; the workflow takes mode, packages and os inputs passed to rust.yml (fast runs the touched packages' tests on ubuntu as one shard, full is the default and unchanged); the scripts, build, acceptance and acceptance-coverage jobs gain a per-job concurrency group cancelled only by a new pull-request commit; every step, the records gate, the acceptance shards and the result aggregate are otherwise unchanged and run in both lanes. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 5346fe7fe610 -> cbff6b3f0854. Reason: checks.yml: each job-level concurrency group names its job literally (checks-scripts, checks-build, checks-acceptance, checks-acceptance-gate) instead of github.job, which is empty in a job-level group and put every job of a run in one group so they cancelled each other; no step, input or gate changed. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
