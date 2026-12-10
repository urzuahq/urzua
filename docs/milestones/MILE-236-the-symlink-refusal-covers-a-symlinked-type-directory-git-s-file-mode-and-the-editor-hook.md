---
Stable-Id: 01M7FVX30GN6VD7AT5B2XRJAK7
Status: Done
Phase: '1'
Track: accountability-identity
Blocked-on: null
---
# 236 — The symlink refusal covers a symlinked type directory, git's file mode and the editor hook

## What

Close the four gaps the review of the symlink refusal found: a type directory that is itself a symlink, a checkout where git records a symlink but the file system has a plain file, the editor-hook path, and the documentation of how the refusal depends on the configuration file being gated.

## Why

The independent review of `identity.record-symlink-escapes` on 2026-11-15 passed it and reproduced four cases it misses. None bypasses the gate, but `ADR-89` and `SPEC-2` claim coverage the code does not have.

## Done means

- A declared type directory, or a parent of it, that is a symlink is a blocking finding, shown by a test. — evidence: test:rust/crates/urzua-cli/tests/record_symlink_escape_integration.rs#a_symlinked_type_directory_is_a_blocking_finding_naming_it@sha256:a4d736c2a03315eaaf7c8d0debd11131a559e489602356c806ed5eabe89933ba, test:rust/crates/urzua-cli/tests/record_symlink_escape_integration.rs#a_symlinked_parent_of_a_type_directory_is_a_blocking_finding_naming_it@sha256:803c583fee6eb8193e01b6e71d74d494007bf9e4269eb2b29e5933ac2d258126
- A tracked entry with git mode 120000 is refused when `core.symlinks` is false, shown by a test. — evidence: test:rust/crates/urzua-cli/tests/record_symlink_escape_integration.rs#a_tracked_symlink_checked_out_as_a_plain_file_is_refused@sha256:c4a291b97103e6c981b2ca156638f6bcae26f1dee9f6377ced4f394938264b13
- `check --stdin-path` on a symlinked record path runs the rule and reports the finding. — evidence: test:rust/crates/urzua-cli/tests/record_symlink_escape_integration.rs#check_stdin_path_on_a_symlinked_record_runs_the_rule_and_reports_it@sha256:58587fba5862c62d8ccc5c5580a87b6d1d998341ec66f883c8b4e0992b292fc0, test:rust/crates/urzua-cli/tests/record_symlink_escape_integration.rs#check_stdin_path_under_a_symlinked_type_directory_reports_it@sha256:bae92c271d43d78999eda01fbddfa3523297642e17addcef3d49b36fb48a628e, test:rust/crates/urzua-cli/tests/record_edit_hook_integration.rs#an_edit_through_a_symlinked_record_is_judged_at_the_link_and_reports_it@sha256:9b1322d68360e4701a54bde1a9929615e711033f7f86e165febd6b1585ccef7e
- `ADR-89` states that the default-on refusal is only as strong as the gate on the configuration file, and `urzua doctor` warns when the rule is lowered while that file is ungated. — evidence: code:docs/adr/ADR-89-urzua-ships-an-installable-agent-harness-bundle.md#L1196-L1215@sha256:c74fe6b69ef72a5dc90c65c5bdcb8e84c21211f1d866aa28f497559db0cc1459, test:rust/crates/urzua-cli/tests/doctor_symlink_refusal_gate_integration.rs#a_lowered_refusal_in_an_ungated_configuration_is_a_warning_naming_both@sha256:45df19ed5448e15cf0d81501b0e650af6ef7d6040d9bc00cd04778ba41fc2e50, test:rust/crates/urzua-cli/tests/doctor_symlink_refusal_gate_integration.rs#a_lowered_refusal_in_a_gated_configuration_is_not_a_warning@sha256:c0b577704683386e64e509fd1a660105ed377e4fc8b8d4c5e39ba6d68639ac7a
- A test asserts that a waiver does not suppress the finding. — evidence: test:rust/crates/urzua-cli/tests/record_symlink_escape_integration.rs#a_waiver_does_not_suppress_the_finding@sha256:55a6be6809fb362cb2b20bcdf66c0531c7ca8f8631bcd0f2ed67da97548b5747

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-15 | Initial record, `Status: Planned`. **Why:** Filed from the audits of 2026-11-15; the maintainer committed to the work in conversation that day. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 8 locators pinned, 0 file-level, 8 scoped. Evidence: test:rust/crates/urzua-cli/tests/record_symlink_escape_integration.rs#a_symlinked_type_directory_is_a_blocking_finding_naming_it@sha256:efe423760cd0, test:rust/crates/urzua-cli/tests/record_symlink_escape_integration.rs#a_symlinked_parent_of_a_type_directory_is_a_blocking_finding_naming_it@sha256:803c583fee6e, test:rust/crates/urzua-cli/tests/record_symlink_escape_integration.rs#a_tracked_symlink_checked_out_as_a_plain_file_is_refused@sha256:c4a291b97103, test:rust/crates/urzua-cli/tests/record_symlink_escape_integration.rs#check_stdin_path_on_a_symlinked_record_runs_the_rule_and_reports_it@sha256:58587fba5862, test:rust/crates/urzua-cli/tests/record_symlink_escape_integration.rs#check_stdin_path_under_a_symlinked_type_directory_reports_it@sha256:bae92c271d43, test:rust/crates/urzua-cli/tests/record_edit_hook_integration.rs#an_edit_through_a_symlinked_record_is_judged_at_the_link_and_reports_it@sha256:9b1322d68360, code:docs/adr/ADR-89-urzua-ships-an-installable-agent-harness-bundle.md#L1196-L1215@sha256:c74fe6b69ef7, test:rust/crates/urzua-cli/tests/record_symlink_escape_integration.rs#a_waiver_does_not_suppress_the_finding@sha256:55a6be6809fb Reason: MILE-236 delivered: the evidence for each Done-means item, pinned at the head of its pull request **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: test:rust/crates/urzua-cli/tests/doctor_symlink_refusal_gate_integration.rs#a_lowered_refusal_in_an_ungated_configuration_is_a_warning_naming_both@sha256:45df19ed5448, test:rust/crates/urzua-cli/tests/doctor_symlink_refusal_gate_integration.rs#a_lowered_refusal_in_a_gated_configuration_is_not_a_warning@sha256:c0b577704683 Reason: the doctor test file is tracked now; pins its two tests for the fourth Done-means item **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (5 of 5 items resolved) computes to Verified` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/record_symlink_escape_integration.rs#a_symlinked_type_directory_is_a_blocking_finding_naming_it` (lines 359-376) efe423760cd0 -> a4d736c2a033. Reason: record_symlink_escape_integration.rs: cargo fmt rewrapped one assertion in this test (line wrapping only). The claim holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
