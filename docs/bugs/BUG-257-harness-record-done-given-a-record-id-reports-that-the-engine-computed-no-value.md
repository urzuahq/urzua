---
Stable-Id: 01M98CX8BNYVZQCYM8AGGXV9ZE
Status: Fixed
Found-in: 'closing MILE-381 with urzua 0.4.19 (2026-12-07)'
Realized-by: test:rust/crates/urzua-cli/tests/harness_hardening_integration.rs#record_done_given_a_record_id_says_it_matched_no_record@sha256:9d16060e7823371aa2860adc3625a3a95f3fdb3143a32263e123f880eb683378, test:rust/crates/urzua-cli/tests/acceptance/corpora/corpus-v/expectations/harness-record-done-given-an-id-says-it-matched-no-record.yaml@sha256:f4ef65af3c77e0a50fe21dc93341be9af7aa78b3267f637ba3acaf7a96eca0a5
---
# 257 — harness record done given a record id reports that the engine computed no value

## What was wrong

`urzua harness record done MILE-381`, with every Done-means item of `MILE-381` evidenced and pinned, printed "the engine computed no value for MILE-381 from its evidence, so nothing was set (add the evidence first ...)". The same command given the record's repo-relative path set `Status: Done`. The step takes a path; given an id it matched no record and reported the miss as missing evidence, which sends the caller to add evidence that is already there. `urzua fix --rebaseline --apply --ids MILE-113` states the same miss plainly ("matched no record"), so the two commands disagree on how an unmatched record is reported.

## Why nothing caught it

No test runs `harness record done` with an argument that names no record path, so a run on nothing reads as a run that computed nothing, the silent no-op class `SPEC-1` names.

## References

- `MILE-381`, whose closing surfaced it.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-07 | Initial record, `Status: Open`. **Why:** observed while closing `MILE-381`; filed, not fixed in that pull request. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-cli/tests/harness_hardening_integration.rs#record_done_given_a_record_id_says_it_matched_no_record@sha256:9d16060e7823 Reason: the test runs harness record done with a record id and asserts the report says it matched no record, not that evidence is missing **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by computes to Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
> | 2026-12-28 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 1 file-level, 0 scoped. Evidence: test:rust/crates/urzua-cli/tests/acceptance/corpora/corpus-v/expectations/harness-record-done-given-an-id-says-it-matched-no-record.yaml@sha256:f4ef65af3c77 Reason: the acceptance case gives harness record done the id MILE-2 and expects exit 2 and the words matched no record, which is the reported scenario; it passes and is unchanged since it was filed **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
