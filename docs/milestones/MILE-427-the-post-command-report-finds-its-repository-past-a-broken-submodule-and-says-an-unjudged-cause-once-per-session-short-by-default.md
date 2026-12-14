---
Stable-Id: 01M9V408EHW1EMX7HNZ2ZY83N2
Status: Done
Phase: '1'
Track: discoverability
Implements: ADR-78
Blocked-on:
Realized-by: code:rust/crates/urzua-core/src/harness.rs@sha256:d8f3e860205c43749bd0a2f644b002ed35f6fcdf39e1e9923d2e8ca9252437f4, code:rust/crates/urzua-cli/src/harness/post_command.rs@sha256:be810723084452d479c10a63393780d604b226261b13bb7cb002dd2b02a8c198, code:rust/crates/urzua-cli/src/harness/hook/claude_code.rs@sha256:300ebc84ad17774de414a05faae22ea9352a68059f5bd0758dcb03504323a066, test:rust/crates/urzua-cli/tests/post_command_output_integration.rs@sha256:b9be60ee2a59d79f3bc27847f594ecd1679ba0ea5f143ea38c91d7f6b29a7bb1
---
# 427 — The post-command report finds its repository past a broken submodule and says an unjudged cause once per session, short by default

## What

The post-command hook judges a command run from inside a submodule git cannot open, and says what it could
not judge once per session per cause, in one line. `git status` skips submodules, so a broken submodule
gitfile no longer fails the whole check. A cause already told this session (the same reason a command could
not be judged, or the protected-path scan's file cap) is silent on later commands. A new
`harness.guardrails.post-command.output` mapping sets a level (`silent`, `short`, `verbose`; `short` by
default) and the parts `findings`, `detail` and `repeat`.

## Why

An adopter's agent received, after every Bash command, "the command's effect on records was NOT judged (git
status failed, so this is not a working tree git knows: fatal: gitfile does not point to a valid repository:
<submodule>/.git)": the shell sat in a submodule whose gitfile pointed at a modules directory a git worktree
never initialised. Walking up to the governed repository is not enough, because `git status` in the
superproject fails on the same submodule. This repository's own sessions see the file-cap note after nearly
every command. The maintainer's direction, relayed by the central session on 2026-12-14: hook output "must be
FULLY configurable and SHORT by default", and (ref 3712) "configurable, but correct by default": with no
configuration the reported case judges normally and prints no NOT-judged line, and only a command that
genuinely cannot be judged says so, once per session per cause, in one short line.

## Done means

- A shell inside a submodule whose gitfile points at a missing modules directory is judged through the governed repository: a record changed in the superproject is checked and its finding reported. — evidence: test:rust/crates/urzua-cli/tests/post_command_output_integration.rs#a_shell_inside_a_broken_submodule_is_judged_through_the_governed_repository@sha256:b010bbbacbe2b6598ce838363ca2f7651c421fddfcec5fc6b32e8d8413a5e722
- With no output setting, the Claude Code hook prints nothing for a clean tree from that submodule, with or without `CLAUDE_PROJECT_DIR`. — evidence: test:rust/crates/urzua-cli/tests/post_command_output_integration.rs#a_broken_submodule_shell_with_no_output_setting_prints_nothing_for_a_clean_tree@sha256:05e37d74e30215fb20f45bd873c34fe93534f37efc79302c862ee35e553fbad5
- A command that genuinely cannot be judged is one short line to the person at the default level, said once, silent on the next command with the same cause, and said again in a new session (session-start, or a new host session id). The verdict stays `allow-unjudged` in the JSON. — evidence: test:rust/crates/urzua-cli/tests/post_command_output_integration.rs#an_unjudged_cause_is_one_short_line_once_per_session_then_silent@sha256:ad5b3db1532464c49874752f935e2aa07e3064029587d7a15fc5218240c4e7d5, test:rust/crates/urzua-cli/tests/post_command_output_integration.rs#a_new_host_session_id_is_told_again@sha256:d713f1a474429ed483ca05d7b7b3278c86e3b133d8b9e345b1b6551bdf587d7e
- The protected-path scan's file-cap note is said once per session. — evidence: test:rust/crates/urzua-cli/tests/post_command_output_integration.rs#the_file_cap_note_is_said_once_per_session@sha256:9e1afd1e1ade525035f718db59333574568f22f6e041a4c4ba4bd68cd527d316
- A gated status move is reported to the agent and the person at the `silent` level, and the gated paths an unjudged command changed are named on every command. — evidence: test:rust/crates/urzua-cli/tests/post_command_output_integration.rs#a_gated_move_is_reported_at_the_silent_level@sha256:232c123df953541722e7b3d7e56b1964985890ecc5790b0af597d2119e5d73ee, test:rust/crates/urzua-cli/tests/post_command_output_integration.rs#an_unjudged_command_still_names_its_gated_paths_every_time@sha256:f92bc1829c2a5187f862ca4c376aec635bff5ae1727864a398caf4e8956f076e
- `post-command.output` takes `level` and the parts `findings`, `detail` and `repeat`; `level: verbose` with `repeat: true` gives back the full report on every command. It is documented in `SPEC-3`, `SPEC-24` and `docs/reference/agent-harness.md`. — evidence: test:rust/crates/urzua-cli/tests/post_command_output_integration.rs#the_verbose_level_and_repeat_setting_restore_the_full_repeated_report@sha256:6945e7a03898c12a09a6ab8660ea22f1bb5c1efb8a34d2acbc6d94b5bf742262, spec:docs/specs/SPEC-3-configuration.md

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-14 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 10 locators pinned, 4 file-level, 6 scoped. Evidence: code:rust/crates/urzua-core/src/harness.rs@sha256:d8f3e860205c, code:rust/crates/urzua-cli/src/harness/post_command.rs@sha256:383d44037149, code:rust/crates/urzua-cli/src/harness/hook/claude_code.rs@sha256:300ebc84ad17, test:rust/crates/urzua-cli/tests/post_command_output_integration.rs@sha256:db4c57fb6f17, test:rust/crates/urzua-cli/tests/post_command_output_integration.rs#a_shell_inside_a_broken_submodule_is_judged_through_the_governed_repository@sha256:b010bbbacbe2, test:rust/crates/urzua-cli/tests/post_command_output_integration.rs#a_broken_submodule_shell_with_no_output_setting_prints_nothing_for_a_clean_tree@sha256:05e37d74e302, test:rust/crates/urzua-cli/tests/post_command_output_integration.rs#an_unjudged_cause_is_one_short_line_once_per_session_then_silent@sha256:ad5b3db15324, test:rust/crates/urzua-cli/tests/post_command_output_integration.rs#a_new_host_session_id_is_told_again@sha256:d713f1a47442, test:rust/crates/urzua-cli/tests/post_command_output_integration.rs#a_gated_move_is_reported_at_the_silent_level@sha256:232c123df953, test:rust/crates/urzua-cli/tests/post_command_output_integration.rs#the_verbose_level_and_repeat_setting_restore_the_full_repeated_report@sha256:6945e7a03898 Reason: post_command.rs (git status skips submodules; once-per-session memory of unjudged reasons and the file-cap note; post-command.output shaping), urzua-core harness.rs (the post-command.output mapping) and hook/claude_code.rs (passes session_id) deliver it; each Done means item cites the post_command_output_integration.rs test that proves it, each observed failing on the code before the change or with the code broken **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-14 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (4 of 6 items resolved), lowest evidence tier Verified` -- stated `Planned` disagreed with the computed value `InProgress`. | **structural** |
> | 2026-12-14 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: test:rust/crates/urzua-cli/tests/post_command_output_integration.rs#the_file_cap_note_is_said_once_per_session@sha256:9e1afd1e1ade, test:rust/crates/urzua-cli/tests/post_command_output_integration.rs#an_unjudged_command_still_names_its_gated_paths_every_time@sha256:f92bc1829c2a Reason: post_command_output_integration.rs: the file-cap and unjudged-gated tests' gate entry is written without an unclosed brace in a string, so their scoped locators resolve; each test was observed failing on the code before the change or with the code broken **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-14 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (6 of 6 items resolved), lowest evidence tier Verified` -- stated `InProgress` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/post_command_output_integration.rs` db4c57fb6f17 -> b9be60ee2a59. Reason: post_command_output_integration.rs: two tests write the ops gate entry without an unclosed brace in a string literal so their scoped locators resolve; assertions unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-14 | Filed and delivered in pull request #854: `git status` skips submodules, an unjudged reason and the file-cap note are said once per session, `harness.guardrails.post-command.output` with the `short` default, its tests and the `SPEC-3`, `SPEC-24`, `ADR-78` and agent-harness text; `Status` set to `Done` by `urzua fix --apply` from the six pinned items. **Why:** the maintainer's direction, relayed by the central session on 2026-12-14: hook output "must be FULLY configurable and SHORT by default", and (ref 3712) "configurable, but correct by default". | **structural** |
> | 2026-12-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/harness/post_command.rs` 383d44037149 -> be8107230844. Reason: post_command.rs: judge_changes is split under the SPEC-22 100-line bound; the file-cap dedupe moves into drop_told_note (which also reads the output parts) and the adopted list and findings-off agent line into finished; behaviour unchanged, the post-command test targets pass **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
