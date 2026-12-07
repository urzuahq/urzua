---
Stable-Id: 01M98E1YBDX6FN77Q949226JF3
Status: Accepted
Date: 2026-12-07
Accepted-on: 2026-12-07
Author: beauwilliams
Deciders: beauwilliams
Embodiment:
Supersedes / Superseded-by:
Derives-from: RFC-12
---
# 110 — The decision-before-implementation gate refuses the merge, not the edit

## Context

`RFC-12` proposes a gate: code carrying a back-pointer to a record that is not yet at an accepted
status cannot merge. It refuses the merge, never the edit, because writing an implementation while
the decision is pending is how a wrong decision is found. The RFC is still `Draft`, and `MILE-14`
asks for an ADR that decides it and names the CI step that enforces it.

The gate is already built and running in this repository, without a decision record for the
proposal it came from:

- **The rule.** `embodiment.back-pointer-decision-accepted` (`MILE-133`,
  `rust/crates/urzua-core/src/rules/back_pointer.rs`, `embodiment_back_pointer_decision_accepted`)
  reports a source comment `Implements: <id>` in a file under `back_pointer_paths` whose cited
  record's `Status` is not in that type's declared `statuses.implementable`, falling back to the
  rule's `accepted_statuses`, and reports the status as unjudgeable when neither is declared
  (`ADR-68`). The message names the missing act: "the decision must be accepted before the code
  that implements it lands". On a `--base` run only files the diff changed are judged. It is in
  `SPEC-2`'s generated rule table.
- **Its level and scope here.** `.urzua/config.yaml` enables it at `level: error` over
  `back_pointer_paths: ["rust", "scripts", "ts", "platform"]`, with `fail_on: warning`. The
  implementable statuses are declared per type: adr `Accepted`, rfc `Accepted`, spec `Accepted` or
  `Shipped`, milestone `Planned`, `InProgress` or `Done`, bug `Open`.
- **The CI step.** `.github/workflows/checks.yml`, job `build`, step `urzua gate` runs
  `.github/actions/urzua-gate` with the binary just built: `urzua check` on the whole tree and, on a
  pull request or in the merge queue, `urzua check --base origin/<base>`. A blocking finding fails
  the step, and `ci.yml` and `publish-release.yml` both call `checks.yml`.
- **No edit is refused.** The editor hook runs `urzua check --stdin-path`, which judges governed
  records only: on a source file it returns `not-run` ("no record type governs ..."), so writing
  `Implements: RFC-12` into a source file is never stopped at write time. Checked on 2026-12-07.
- **A companion gate.** `diff.source-requires-record` (`MILE-133`, `MILE-124`), at `error`, holds a
  change under `rust/crates` (excluding `rust/crates/*/tests`) unless the same diff changes an adr or
  spec at a decided status, a record whose `Implements` names one, or a bug. It covers a change that
  carries no back-pointer at all.

Planted on 2026-12-07 with the 0.4.19 binary: `// Implements: RFC-12` in
`rust/crates/urzua-core/src/` is reported ("cites RFC-12, whose Status is 'Draft' ..."). `// Verifies:
RFC-12` in `rust/crates/urzua-cli/tests/` is not: the rule scans only the `Implements:` marker
(`scan_marker_excusing` with `vocab.implements`). `RFC-12`'s open questions left open whether test
back-pointers are gated; the maintainer's answer (Decision history) is that they are, so that part
is decided here and not yet built.

## Options considered

| Option | Pros | Cons |
|---|---|---|
| A: accept `RFC-12` as built: refuse the merge, gate test back-pointers, escape through a waiver or `ignore_marker`, defer cross-repo | Records what already runs; the escape is reviewed and logged rather than a new override; no new mechanism | `Verifies:` gating is unbuilt; cross-repo back-pointers stay unjudged |
| B: also refuse the edit (a write-time hook on the rule) | Catches the ordering earlier | Fires during the very work that produces the decision, which is how a check gets disabled (`RFC-12` section 2) |
| C: reject `RFC-12` and turn the rule off | No gate to maintain | Decide-then-build rests on memory again; `MILE-133`'s delivered gate is removed |

## Decision

*In the context of a repository whose code cites the records it implements, facing implementation
that can land ahead of the decision it implements, we decided to accept `RFC-12` as built: the gate
refuses the merge, not the edit; it judges test back-pointers (`Verifies:`) as well as `Implements:`;
its escape hatch is a waiver or the rule's `ignore_marker`, not a new override; and a back-pointer to
a record in another repository is deferred, to keep decide-then-build mechanical without blocking the
work that produces a decision, accepting that an urgent fix needs a reviewed waiver and that
cross-repo citations stay unjudged.*

1. **The merge, not the edit.** The rule runs in `check`, which CI's `urzua gate` step runs on the
   whole tree and on the pull request's diff. The editor hook judges records only and never refuses
   an edit to a source file for this rule. `RFC-7`'s harness may surface the pending status at write
   time; it may not refuse the write.
2. **Test back-pointers are gated.** A `Verifies: <id>` comment in a file under the test class
   (`embodiment.back-pointer-resolution`'s `test_paths`) is judged exactly as an `Implements:` one.
   Today the rule reads `Implements:` only; extending it to `Verifies:` is the work this item needs.
3. **The escape hatch.** A finding is waived by a waiver record (`SPEC-10`) with `Rule:
   embodiment.back-pointer-decision-accepted`, `Scope` the source file, a `Reason` and an `Expires`.
   This repository's `permanent:` list names no entry for this rule, so such a waiver must expire
   (`ADR-86`). A waived finding is still reported and excluded only from the exit code. A line that
   is a record-shaped literal rather than a claim (a fixture) is excused by the rule's `ignore_marker`
   (`ADR-80`), which this repository does not declare for this rule today; excused lines are counted
   in the population's `excused_lines` and an `info` notice. No `URZUA_HOOK_OVERRIDE`-style override
   is added.
4. **Cross-repo is deferred.** A back-pointer citing a record that does not resolve locally is
   `embodiment.back-pointer-resolution`'s finding, not this rule's (`decision_findings` skips an id
   the index does not hold). Judging another repository's record status waits for the cross-repo
   graph `RFC-12` names.

## Reversibility

Easy. The rule is opt-in and declared in `.urzua/config.yaml`; lowering its level or removing it
turns the gate off with no record or code migration. Item 2 widens what is judged: once built, a
test citing a not-yet-accepted record fails CI where it passes today, and reverting that is one
configuration or code change.

## Consequences

- Code citing a decision cannot merge until that decision reaches an implementable status, and the
  failure names the missing human act rather than a code defect.
- An agent or author can still write the implementation first; the hold applies at the pull
  request, so the decision can be revised by what the implementation found.
- Item 2 is unbuilt: `embodiment.back-pointer-decision-accepted` must read `Verifies:` in the test
  class, with a planted-violation test. Until then, a test may cite a `Draft` or `Proposed` record
  and merge. A test change under `rust/crates/*/tests` is also outside `diff.source-requires-record`.
- An urgent fix ahead of its decision costs one waiver record, reviewed in the pull request, which
  stops waiving once its `Expires` passes, so the finding blocks again (`SPEC-10`).
- The rule stays on `rust/crates/urzua-cli/tests/acceptance/coverage-allowlist.yaml`: the acceptance
  suite has no failing case for it; the integration test
  `a_back_pointer_to_a_proposed_decision_is_reported_and_an_accepted_one_is_not` covers it.
- `RFC-12` section 5 (Embodiment excluded from auto-repair) and the pending-supersession question
  are not decided here.

## References

- `RFC-12` — the proposal this accepts as built.
- `MILE-14` — the milestone that asks for this ADR.
- `MILE-133` — the gate's delivery: `embodiment.back-pointer-decision-accepted` and the decision
  extension of `diff.source-requires-record`.
- `ADR-68` — implementable statuses are declared per type.
- `ADR-80` — `ignore_marker`; `ADR-86` — permanent waivers need a declared category.
- `SPEC-2` (rule table), `SPEC-3` (`statuses.implementable`), `SPEC-10` (waivers).

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Filed `Proposed`. **Why:** decision 1176 on the org status page, answered by the maintainer on 2026-12-07: "A: an ADR accepting RFC-12 as built (refuse merge not edit; tests gated; waiver escape; cross-repo deferred)". Acceptance is the maintainer's, through that page. | **substantive** |
