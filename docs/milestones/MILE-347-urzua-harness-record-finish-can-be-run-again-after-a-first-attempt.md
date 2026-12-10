---
Stable-Id: 01M7QDN89ZR460DVWDJHDMAQ73
Status: Done
Phase: '1'
Track: write-path
Blocked-on:
---
# 347 — urzua harness record finish can be run again after a first attempt

## What

`urzua harness record finish <record>` can be run again on a record whose earlier finish reached `check` in the same working tree, so that a record corrected after `check` reported findings goes through the same refusal, staging, index and check steps as the first time.

## Why

The drafting commands tell the agent to fix the record and run the finish step again when `check` reports findings. A second run does not do that. On 2026-11-18, `urzua harness record finish` on a freshly scaffolded milestone succeeded, and the same command run again on the same file answered `was not scaffolded by 'urzua harness record new'` and stopped. The cause is in `rust/crates/urzua-cli/src/harness/record.rs`: the finish step deletes its snapshot of the scaffold once `check` has run, whether or not `check` reported findings, and a missing snapshot is what the refusal reports. A finish refused before `check` keeps the snapshot and can already be run again. After a first attempt the agent therefore has to stage the record, regenerate the indexes and run `check` by hand, without the step that refuses a changed scaffold value, which is the protection the command exists for.

## Done means

- Running `urzua harness record finish` twice on the same scaffolded record succeeds both times when nothing the scaffold decided was changed; shown by a test in `drafting_commands_integration`. — evidence: test:rust/crates/urzua-cli/tests/drafting_commands_integration.rs#finishing_twice_with_nothing_changed_succeeds_both_times@sha256:fdd8c1baa7d89eaa16763dcfdf64b15a7af53f79c6a9e8af8821075e6503e7de, code:rust/crates/urzua-cli/src/harness/record.rs#finish@sha256:0b668e82bf000e0aeeac1b0223236fa03dd147cdb49e56539034b20ae543b373
- A second run after an edit that changes a scaffold-decided value (state, date, id) between the runs is refused with the same message as on a first run, which means what the scaffold decided is still known after `check` has run; shown by a test. — evidence: test:rust/crates/urzua-cli/tests/drafting_commands_integration.rs#a_scaffolded_value_changed_between_two_finishes_is_refused_like_the_first_time@sha256:78598d37019040ce5b9cea0bc13fb4cef54a6d2b85ae9c2ae1981f60f67bc89a, code:rust/crates/urzua-cli/src/harness/record.rs#finish@sha256:0b668e82bf000e0aeeac1b0223236fa03dd147cdb49e56539034b20ae543b373
- A second run after the first reported `check` findings and the record was corrected regenerates and stages the indexes and reports the examined count; shown by a test. — evidence: test:rust/crates/urzua-cli/tests/drafting_commands_integration.rs#a_finish_run_again_after_findings_and_a_correction_stages_and_reports_the_count@sha256:c5e9bc1100e2a7a9e014c5d6be7c21b463c3b807079246e01f2973181d9585a4, test:rust/crates/urzua-cli/tests/drafting_commands_integration.rs#an_adr_finish_run_again_after_findings_regenerates_and_stages_the_index@sha256:b490cc8d5932750658f48ed8aca26777e7e8755c9107808b32a635466ec99a0f, code:rust/crates/urzua-cli/src/harness/record.rs#finish@sha256:0b668e82bf000e0aeeac1b0223236fa03dd147cdb49e56539034b20ae543b373
- A file that `urzua harness record new` never scaffolded is still refused, and the message says so; shown by a test. — evidence: test:rust/crates/urzua-cli/tests/drafting_commands_integration.rs#a_file_urzua_never_scaffolded_is_refused_as_not_scaffolded@sha256:0bb26357200a32156ead0700159974b365bc2f62b181f74ae2a96b41eba0fa56
- The generated drafting commands' step that says to run the finish step again is true as written, shown by a test in `drafting_commands_integration` that follows the steps of a generated command (for example `.claude/commands/milestone.md`) through a first finish with findings, a correction and a second finish. — evidence: test:rust/crates/urzua-cli/tests/drafting_commands_integration.rs#a_finish_run_again_after_findings_and_a_correction_stages_and_reports_the_count@sha256:c5e9bc1100e2a7a9e014c5d6be7c21b463c3b807079246e01f2973181d9585a4

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-18 | Initial record, `Status: Planned`. **Why:** a second `urzua harness record finish` on the same record was refused as not scaffolded on 2026-11-18, though the drafting commands say to run it again. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 5 locators pinned, 0 file-level, 5 scoped. Evidence: rust/crates/urzua-cli/tests/drafting_commands_integration.rs#finishing_twice_with_nothing_changed_succeeds_both_times@sha256:fdd8c1baa7d8, rust/crates/urzua-cli/src/harness/record.rs#finish@sha256:0b668e82bf00, rust/crates/urzua-cli/tests/drafting_commands_integration.rs#a_scaffolded_value_changed_between_two_finishes_is_refused_like_the_first_time@sha256:78598d370190, rust/crates/urzua-cli/tests/drafting_commands_integration.rs#a_finish_run_again_after_findings_and_a_correction_stages_and_reports_the_count@sha256:c5e9bc1100e2, rust/crates/urzua-cli/tests/drafting_commands_integration.rs#a_file_urzua_never_scaffolded_is_refused_as_not_scaffolded@sha256:0bb26357200a Reason: finish keeps the scaffold snapshot, so a second run is judged like the first; tests run it twice, after a changed state, after findings and on an unscaffolded file **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (5 of 5 items resolved) computes to Verified` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: rust/crates/urzua-cli/tests/drafting_commands_integration.rs#a_finish_run_again_after_findings_and_a_correction_stages_and_reports_the_count@sha256:c5e9bc1100e2, rust/crates/urzua-cli/tests/drafting_commands_integration.rs#an_adr_finish_run_again_after_findings_regenerates_and_stages_the_index@sha256:b490cc8d5932 Reason: the adr rerun test runs finish again after a finding and corrects it, and finds the index regenerated and staged **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
