---
Stable-Id: 01MAWKR00FWR0S7FN986K2XCE4
Status: Fixed
Found-in: "the ci run of pull request 939 on 2026-12-27: all four acceptance shards and gate (pinned release) failed"
Realized-by: test:rust/crates/urzua-cli/tests/check_rules_selection_integration.rs#the_own_corpus_date_is_the_day_of_the_newest_renewal@sha256:8c3077ef755ff76511ba75d7979487529e9a8facbc26858e7ff8643bc0b5d67a, test:rust/crates/urzua-cli/tests/check_rules_selection_integration.rs#every_own_corpus_acceptance_case_pins_the_evaluation_date@sha256:9ec81a0a65ca256cebf87473d579014f43a16fda097e4340c90b62ff90b1624c, test:.github/actions/urzua-gate/test.sh@sha256:f5af91596a809d0d7b6b8d1ac8d779f7dbf3daa2e15468ac52da5712d4f599f1
Implements:
---
# 326 — Checks of records at a date that does not match them: a frozen date refuses a renewal, and today's date expires a frozen corpus

## What was wrong

Two of this repository's CI checks promised a clean run at a date that does not match the records they judge.

- The acceptance cases and tests over this repository's own records ran at the fixed date 2026-11-09. A comment said
  nothing reads a record dated after it as an error. `embodiment.claim-expired` does: a `Last-audited` after the date
  it judges by is a claim extended by hand. The first two renewals, of `MILE-114` and `MILE-121` on 2026-12-27, failed
  all twenty cases, and none of them named the reason.
- The job `gate (pinned release)` checks the records as they were at `v0.4.7`, with that release, by today's date. Those
  records cannot be renewed. The claim of `MILE-121` in them expired on 2026-12-27, so the job could never pass again.

**The fix.** The date for this repository's own records is read from them: the newest `Last-audited`, never before
2026-11-09 and never after today. The tests take it from one function and the cases name it `@own-corpus-date`. They run
`embodiment.claim-expired` at `info`, so a claim that lapses is the records gate's finding and not theirs. The gate
action takes an `as-of` date, and the pinned job passes 2026-11-20, a day its records check clean on.

## Why nothing caught it

No claim had been renewed before, and none had expired. Both checks were written before either could happen, and neither
was run with a later clock.

## References

- The tests named in `Realized-by`, and the acceptance case `own-docs-check-has-no-errors`.
- `SPEC-4`, "Cases over this repository's own corpus pin the evaluation date"; `SPEC-20`, `gate-released`; `ADR-97`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-27 | Filed with its fix. **Why:** both failures blocked every pull request that renews a claim, and release 0.5.3. | structural |
> | 2026-12-27 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 1 file-level, 2 scoped. Evidence: test:rust/crates/urzua-cli/tests/check_rules_selection_integration.rs#the_own_corpus_date_is_the_day_of_the_newest_renewal@sha256:8c3077ef755f, test:rust/crates/urzua-cli/tests/check_rules_selection_integration.rs#every_own_corpus_acceptance_case_pins_the_evaluation_date@sha256:9ec81a0a65ca, test:.github/actions/urzua-gate/test.sh@sha256:f5af91596a80 Reason: the date function and the as-of input these tests judge did not exist before this change: the as-of cases of test.sh failed on the action before it and pass on it **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
