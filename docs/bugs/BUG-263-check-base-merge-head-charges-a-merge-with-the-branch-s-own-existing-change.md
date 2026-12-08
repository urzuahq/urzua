---
Stable-Id: 01M9AX5N4F593MJXPNH22XF7VR
Status: Fixed
Found-in: an agent committing a merge of origin/main into a pull-request branch whose earlier commits changed `.claude/commands/*`, `.github/workflows/checks.yml` and `.urzua/config.yaml`, which the pre-commit hook's `check --base MERGE_HEAD` blocked with 17 `diff.decider-required` errors
Realized-by: test:rust/crates/urzua-cli/tests/authority_integration.rs#a_merge_is_not_charged_with_the_branchs_own_protected_path_change@sha256:e36e3630ddf0784bd51d0723a951007853e3208c9499063c954382a2355975f1, test:rust/crates/urzua-cli/tests/authority_integration.rs#a_protected_path_the_merge_itself_changes_is_still_judged@sha256:139ea44735f5cd6ade892c8e50a4276b8b40e39682e9d4c9eedcecc02c9bbbb5, test:rust/crates/urzua-cli/tests/fix_conflicts_integration.rs#a_merge_is_not_charged_with_the_re_pins_main_brought_in@sha256:df039da2fd20d4661d6e16be3445f91f957f54f94a293ba01ca58ef695061578, test:rust/crates/urzua-cli/tests/fix_conflicts_integration.rs#a_resolved_pin_conflict_is_judged_against_merge_head@sha256:ea4421030037e9a4d35bb2a6e66fd603f78c37a214650de7ba5398f1f75b3386, code:rust/crates/urzua-io/src/lib.rs#pending_merge_parents@sha256:eed9f16a6a09295765120f1e381c9309db169acfe0c4185f530f821aa0f631f8
Implements:
---
# 263 — check --base MERGE_HEAD charges a merge with the branch's own existing change

## What was wrong

During a pending merge, `urzua check --base MERGE_HEAD` (what this repository's pre-commit hook runs, `BUG-235`) diffed the working tree against `MERGE_HEAD`, the branch merged in. Everything the branch itself had changed since the fork therefore read as a change the merge commit made. Merging origin/main into a pull-request branch whose earlier commits changed protected paths (`.claude/commands/*`, `.github/workflows/checks.yml`, `.urzua/config.yaml`) failed `diff.decider-required` with 17 errors for an agent committing the merge, though the merge changed none of those paths: they were the branch's own, already judged in its pull request. An agent could never commit a merge of main into such a branch.

## Why nothing caught it

`BUG-235`'s test compared the pending merge with the committed merge judged against main, which is the pull request's whole diff, so charging the branch's own change was what the test asserted. No test merged into a branch that had changed a protected path, and none asked what a merge commit, as opposed to its pull request, should be charged with.

## References

`changed_paths_since` in `rust/crates/urzua-io/src/lib.rs` now narrows the changed set when a merge is pending and `--base` resolves to one of its merge heads (`pending_merge_parents`): only a path whose content differs from every parent of the pending merge commit, `HEAD` and each merge head, is charged, so the conflict resolutions and whatever the merge itself adds. A path equal to `HEAD` is the branch's own change and one equal to a merge head came in with it; neither is charged, so `BUG-235`'s incoming change stays uncharged. Every other `--base` is unchanged. `a_merge_is_not_charged_with_the_branchs_own_protected_path_change` and `a_protected_path_the_merge_itself_changes_is_still_judged` were observed failing on the old code (the branch's `.claude/settings.json` was reported); `a_merge_is_not_charged_with_the_re_pins_main_brought_in` and `a_resolved_pin_conflict_is_judged_against_merge_head` guard the `BUG-235` half and the judging of a resolution `urzua fix --conflicts` recomputed, and pass on both. `SPEC-2` states the rule.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 5 locators pinned, 0 file-level, 5 scoped. Evidence: rust/crates/urzua-cli/tests/authority_integration.rs#a_merge_is_not_charged_with_the_branchs_own_protected_path_change@sha256:e36e3630ddf0, rust/crates/urzua-cli/tests/authority_integration.rs#a_protected_path_the_merge_itself_changes_is_still_judged@sha256:139ea44735f5, rust/crates/urzua-cli/tests/fix_conflicts_integration.rs#a_merge_is_not_charged_with_the_re_pins_main_brought_in@sha256:df039da2fd20, rust/crates/urzua-cli/tests/fix_conflicts_integration.rs#a_resolved_pin_conflict_is_judged_against_merge_head@sha256:ea4421030037, rust/crates/urzua-io/src/lib.rs#pending_merge_parents@sha256:eed9f16a6a09 Reason: Pins the narrowing of the changed set during a pending merge (pending_merge_parents) and the four tests that judge a merge's own change, a branch's protected path, main's incoming re-pins and a recomputed pin conflict. **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
