---
Stable-Id: 01M86B17HAP1JCCTJMCPQ97K33
Status: Done
Phase: '1'
Track: integrations
Blocked-on: —
---
# 372 — `urzua harness run` prints no `next_action` or `next_action_reason`

## What

`urzua harness run` prints its verdict with no `next_action`, `next_action_argv`, `next_action_reason` or `next_action_inputs` keys, as `urzua harness hook` and `urzua harness record` already print none of their own.

## Why

The maintainer decided this on 2026-11-24, in the agent session that built the pull request that added `urzua describe` (#647); the decision is not recorded in the repository or the pull request, so it cannot be checked there. The agent asked: "#647 is green and reviewed. Its last open point: `urzua harness run` prints its verdict as a report, so under your rule ("next_action applies to commands that print a report") it keeps `next_action`, always null. My earlier question had wrongly said it prints no report. OK to keep it that way and merge #647?" The options were "Yes, merge" (keep the keys) and "No" (remove the keys from `harness run`; change SPEC-2's wording and file a follow-up before merging). The maintainer answered: "No".

Until this ships, the verdict still prints the keys, always `null`. A search of the plugin (`plugins/`), `.claude/`, `.git-hooks/`, `.github/` and the reference docs found nothing that reads `next_action` from `harness run` output; `docs/reference/commands.md` says every report carries the keys, which this changes for the verdict.

## Done means

- The run verdict no longer goes through the key-adding path: `harness/run.rs` (`run_edit`, `run_session_start`, and the verdict emitters near them) and `run/question.rs` (its `emit` calls) print the verdict without it. — evidence: code:rust/crates/urzua-cli/src/harness/run.rs@sha256:b1c00213726384ddc077c28f22beab2d5cf00236bda9ce6f585c6b99abf977cb, code:rust/crates/urzua-cli/src/harness/run/question.rs@sha256:72f88b08834a4c39c65aa0ebe7c0f302ceda14b7c95505dd67183d83a305bfb3, code:rust/crates/urzua-cli/src/main.rs@sha256:edca33e6bc0f3fc0b8018a67267cdae14c79d68f1d21bb38377d274386fa4f61
- A test asserts the four `next_action` keys are absent on each `urzua harness run` event. — evidence: test:rust/crates/urzua-cli/tests/harness_run_no_next_action_integration.rs#every_harness_run_event_prints_its_verdict_without_next_action_keys@sha256:89ea603906d8299c8ff8a035097fbac531e7b05184e2608b4346f9acb7af6a14, test:rust/crates/urzua-cli/tests/harness_run_no_next_action_integration.rs#session_start_for_an_ungoverned_project_dir_prints_no_next_action_keys@sha256:85257834c5c26bb7baff7eb16affa415581edde2d14fa5fa2818af8ead689e31, test:rust/crates/urzua-cli/tests/harness_ask_question_integration.rs#run_question_and_answer_verdicts_for_an_issued_challenge_carry_no_next_action_keys@sha256:8896bb59673361b0ff2311deac9b1c391ccb57b357a203ce5e68b405ee7af721
- `SPEC-2` section Next action lists `urzua harness run` among the commands without the keys, and `docs/reference/commands.md` says so. — evidence: spec:docs/specs/SPEC-2-urzua-check.md, spec:docs/reference/commands.md

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: rust/crates/urzua-cli/src/harness/run.rs@sha256:b1c002137263, rust/crates/urzua-cli/src/harness/run/question.rs@sha256:72f88b08834a, rust/crates/urzua-cli/src/main.rs@sha256:380681529dc6 Reason: run.rs, question.rs and main.rs print the harness run verdict through emit_verdict with schema_version and no next_action keys; the new test asserts the four keys are absent on edit, session-start, post-command, question and answer **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (2 of 3 items resolved) computes to Specified` -- stated `Planned` disagreed with the computed value `InProgress`. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-cli/tests/harness_run_no_next_action_integration.rs#every_harness_run_event_prints_its_verdict_without_next_action_keys@sha256:a005d46ab10b Reason: run.rs, question.rs and main.rs print the harness run verdict through emit_verdict with schema_version and no next_action keys; the new test asserts the four keys are absent on edit, session-start, post-command, question and answer **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (3 of 3 items resolved) computes to Specified` -- stated `InProgress` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/harness_run_no_next_action_integration.rs#every_harness_run_event_prints_its_verdict_without_next_action_keys` (lines 29-54) a005d46ab10b -> 89ea603906d8. Reason: rustfmt reflowed the new test's lines; its assertions are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: rust/crates/urzua-cli/tests/harness_run_no_next_action_integration.rs#session_start_for_an_ungoverned_project_dir_prints_no_next_action_keys@sha256:85257834c5c2, rust/crates/urzua-cli/tests/harness_ask_question_integration.rs#run_question_and_answer_verdicts_for_an_issued_challenge_carry_no_next_action_keys@sha256:8896bb596733 Reason: the new cases drive a real issued question and answer, and a session-start for an ungoverned project_dir, asserting no next_action key; each went red when its call reverted to emit **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs` 380681529dc6 -> a57c1b62db7d. Reason: main.rs gained main's roadmap/board --ref argument (MILE-415) through the merge; the harness run next-action code this record pins is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/main.rs` a57c1b62db7d -> edca33e6bc0f. Reason: main.rs: adds emit_verdict and the WithSchemaVersion wrapper so the harness run verdict prints schema_version and no next_action keys; emit and the rest of the file are unchanged by this branch, main's clap relation declarations are kept **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
