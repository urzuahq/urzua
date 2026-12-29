---
Stable-Id: 01M6R3NK4K2QQFBGS4V1FDFGWW
Status: Accepted
Embodiment: Verified
Realized-by: code:rust/crates/urzua-io/src/lib.rs@sha256:19b5e1f38224947287e56fc8e306769fe2b5820190123803f4bce20a013fe71a, test:rust/crates/urzua-io/src/lib.rs@sha256:19b5e1f38224947287e56fc8e306769fe2b5820190123803f4bce20a013fe71a
Date: 2026-09-06
Accepted-on: 2026-09-06
Author: beauwilliams
Deciders: beauwilliams
Supersedes / Superseded-by: —
Derives-from: RFC-2
---
# 31 — Accept RFC-2: `urzua fix` already is the detect/apply split; fix identity-resolution priority

## Context

RFC-2 was written against a data model that never shipped — per-claim hash IDs
(`adr-0069/realized_by/0`), a `refresh` command, content-hash drift detection. What actually shipped
(ADR-18's categorized-locator Embodiment MVP, ADR-19/20's `urzua fix`, RFC-8's
re-verify-before-write) satisfies most of RFC-2's *structural* proposal already, under different
names, decided independently rather than by revisiting this RFC:

- **Proposal §1 (detect/apply as separate operations)** — this is exactly `urzua fix` (read-only) vs.
  `fix --apply --ids <list>` (scoped) vs. `fix --apply --force` (bypass), decided in ADR-19/20
  before this RFC was ever revisited.
- **Open question "does apply need to re-verify at write time"** — resolved by RFC-8 §4, already
  implemented: `run_fix` re-reads each file from disk immediately before writing and refuses if the
  value it expected to replace has already changed.
- **Proposal §3 (no interactive confirm-prompt)** — `fix` was never built with one; the JSON-report
  and `--ids` design was chosen the same way for the same reason, independently.

One real discrepancy surfaced comparing the RFC against the actual code: RFC-2 §2 specifies
identity resolving from a **verified source first**, with free-text `--by` only as a last resort —
"raising the cost of an accidental or careless rubber-stamp." `urzua_io::resolve_identity` shipped
with the opposite order: explicit `--by` checked first, `gh api user` and `git config user.name` only
as fallbacks. That inverts the accountability property the RFC exists to establish — a caller can
always type any name and skip the verified-source check entirely, which is exactly the "indistinguishable
from a truthful attestation" failure the RFC's motivating scenario describes.

One real gap remains unaddressed by anything shipped: RFC-2's original motivating scenario was
**content changed since last verified**, detected by re-hashing a locator and diffing against a
recorded value. Nothing computes or stores that hash today — `embodiment.consistency` checks whether
a locator exists (and whether it's a `test:`-category locator), never whether its content drifted
since the record was marked `Verified`. This is a materially different, still-open mechanism.

## Decision

In the context of a Draft RFC whose structural proposal mostly already shipped under other decisions,
facing one real discrepancy and one real gap, we decided:

1. **Accept RFC-2.** Its detect/apply/force-bypass model is satisfied by `urzua fix`; its
   re-verify-at-apply-time question is satisfied by RFC-8 §4. No new command or flag needed.
2. **Fix `resolve_identity`'s priority order** to match the RFC's actual intent: `gh api user` first,
   then `git config user.name`, then explicit `--by` only when neither verified source is available.
   An explicit `--by` can no longer silently override a verified login.
3. **Add a timeout to the `gh api user` subprocess call.** `Command::output()` blocks indefinitely if
   `gh` hangs (an unauthenticated interactive prompt, a stalled network call) — the exact "gh api user
   requires a network call... what's the right timeout/failure behavior when it hangs" the RFC left
   undesigned. Decided: a bounded wait, falling through to `git config user.name` on timeout rather
   than hanging `fix --apply` indefinitely.
4. **Content-hash drift detection is explicitly not built here** — it is a real, distinct future `fix`
   tier (already named in the backlog as Tier 2/3), not something this ADR retrofits onto the
   existing Tier 1 Embodiment check. RFC-2 stays the record of what that mechanism looks like when
   it's built.
5. **The remaining two RFC-2 open questions are resolved as: no.** `detect`'s output is not written
   to a stable file path — `fix`'s architecture makes re-running it as cheap as reading a cached file
   would be, so a persisted artifact adds a staleness risk (a stale `drift.json` someone trusts instead
   of re-running) without a real benefit over just re-running `fix`.

## Reversibility

The identity-resolution reorder is a behavior change for anyone relying on `--by` silently winning
over a `gh`-authenticated session — narrow, and arguably a bug fix rather than a breaking change,
since the original intent (per RFC-2, written before `resolve_identity` was implemented) was
always verified-first. The timeout is additive robustness, no behavior change on the success path.

## Consequences

- `fix --apply` in an environment with an authenticated `gh` session now always attributes to that
  login, even if `--by` is also passed — matching RFC-8/ADR-20's original accountability intent
  more precisely than the shipped code did.
- An operator who wants to attribute a fix to someone other than their own `gh` login (e.g. applying
  on someone else's behalf with their explicit sign-off) can no longer do so via `--by` in an
  authenticated session — a real, deliberate restriction, not an oversight.
- Content-hash drift detection remains a named gap: `check`/`fix` can tell you a locator exists, not
  that it still says what it said when the record was last marked `Verified`.

## Amendment (2026-09-10): split the two ambient tiers; `--by` now outranks `git config`

BUG-16 established that none of `resolve_identity`'s three tiers is a real attestation — `gh api
user` is the only one requiring a possessed, live credential; `git config user.name` and `--by` are
equally unsigned, equally spoofable local input. Treating `git config` as uniformly senior to `--by`
(this ADR's original decision) followed from that flattened "ambient beats explicit" framing, not
from any actual difference in trust between the two. It also had a practical cost: `git config
user.name` is near-universal on any machine that can commit at all, which made `--by` effectively
unreachable in the overwhelming majority of real invocations — a deliberately typed `--by` was
silently discarded with no warning, for no security benefit over respecting it.

This ADR's own Decision item 2 stated the order as `gh api user` → `git config user.name` →
explicit `--by`. That order is superseded by what follows.

Decided: split the two ambient tiers instead of one uniform order.

- `gh api user` still wins even over an explicit `--by` — it's the one tier a live credential
  actually backs. Divergence is surfaced as a `notices` entry in the caller's JSON output instead of
  silently discarding `--by`.
- Explicit `--by` now wins over `git config user.name` — no security property is protected by
  overriding deliberate input with an equally-weak ambient default, and this makes `--by` reachable
  for real use again.

New order: `gh api user` → explicit `--by` → `git config user.name` → error. `urzua new` also gains
a `--by` flag it previously lacked entirely, so both callers of `resolve_identity` expose the same
surface.

## References

- RFC-2 — accepted by this ADR.
- ADR-18/19/20 — the decisions that already satisfied most of RFC-2's proposal.
- RFC-8 §4 — the re-verify-before-write decision that satisfied RFC-2's second open question.
- BUG-16 — neither ambient tier is a real attestation; the finding behind the amendment above.
- RFC-25 — the "attribution, not attestation" wording correction; explicitly leaves tier order alone,
  pointing back here as the right vehicle for an order change.
- `rust/crates/urzua-io/src/lib.rs` — `resolve_identity`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-04 | `Embodiment` recomputed by `urzua fix`: `Drift detected`. **Why:** every file named in `Realized-by` has changed since this line was last verified, and this pass did not re-verify it, so the record states the drift instead of a stale `Verified`; the Decision is unchanged. | **substantive** |
> | 2026-11-04 | Tool-authored (by beauwilliams): recomputed `Embodiment` from `Realized-by: code:rust/crates/urzua-io/src/lib.rs, test:rust/crates/urzua-io/src/lib.rs` -- stated `Verified` disagreed with the computed value. | **structural** |
> | 2026-11-04 | Backfilled `Accepted-on` from git history, commit 2c15422da. | **structural** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: rust/crates/urzua-io/src/lib.rs@sha256:671703be6a33, rust/crates/urzua-io/src/lib.rs@sha256:671703be6a33 Reason: Pinned the files as they are now after checking each against the record it evidences: header.rs still parses the declared YAML frontmatter shape (ADR-17), fix.rs still has detect_repairs (ADR-19), urzua-id still builds ULID stable ids (ADR-21), main.rs still prints JSON with no --format flag on check (ADR-23), urzua-io still resolves the attesting identity in the ADR-31 order, scripts/generate-dashboard.py still generates the static dashboard (ADR-37), report.rs still defines Report and Notice and main.rs still emits them (ADR-46), publish-release.yml still verifies the tree it ships through checks.yml (ADR-47), knope.toml still releases from changesets (ADR-48), and ci.yml still gates changesets on .github/release-paths (ADR-49). **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-08 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Embodiment` from `Realized-by: code:rust/crates/urzua-io/src/lib.rs@sha256:671703be6a33da351e9fdd00ba96fc2053582caf2f568a22d252f62f9beea20e, test:rust/crates/urzua-io/src/lib.rs@sha256:671703be6a33da351e9fdd00ba96fc2053582caf2f568a22d252f62f9beea20e` -- stated `Drift detected` disagreed with the computed value `Verified`. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 671703be6a33 -> d6cb76ca3011. Reason: Read the diff of each re-pinned file. urzua-io lib.rs: today() and now_unix() now read one evaluation clock (set by --as-of, else the system clock read once) instead of calling Utc::now each; added AsOfSource, as_of_source, set_as_of and parse_as_of, and a unit test for strict date parsing; nothing else in the file changed. Nothing this record relies on changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` d6cb76ca3011 -> af982e92b370. Reason: urzua-io lib.rs gained BlameCache (one git blame per file with a -L range per wanted line, memoized commit times; a panicked blame thread falls back to commit_for_line_in per line), run_blame and a shared cat_file_batch helper; existing functions refactored onto run_blame / cat_file_batch, behaviour unchanged: commit_for_line_in runs through run_blame, files_in_dirs_at_commits and list_trees through cat_file_batch; behaviour unchanged, outputs byte-identical **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` af982e92b370 -> b8272fd05cc6. Reason: Read the diff of each pinned file since the old pin and the claim still holds. urzua-io lib.rs: every git spawn (cat_file_batch, git_config_name, the blame, log, merge-base, rev-parse and show helpers, run_git) goes through the new urzua_io::git::GitRun runner; same arguments, working directory and error wording; the git_*/blame logic is otherwise untouched; behaviour unchanged, outputs byte-identical. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` b8272fd05cc6 -> 1249d3354085. Reason: Read the diff of each pinned file against main. urzua-io/src/lib.rs gained one function, date_of_unix (the UTC YYYY-MM-DD date of a Unix time), used to print the date a grace-window drift is first reported; no existing function changed; so the claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 1249d3354085 -> e5625851f84e. Reason: Read the diff of each pinned file against main. rust/crates/urzua-io/src/lib.rs: adds commit_for_line_at_rev, the blame of one line of a file as a given revision held it (the merge base's copy of a record); every existing function is unchanged. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` e5625851f84e -> 24fc70f5c371. Reason: Read the diff of each pinned file since the previous pin. rust/crates/urzua-io/src/lib.rs: adds commit_author_unix_time and BlameCache::commit_author_unix_time (the commit author time, for the day a row was added); nothing else changed. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 24fc70f5c371 -> b625d4fb0be8. Reason: urzua-io/src/lib.rs: added branch_first_author_unix_time (earliest author time of the commits past the merge base), existing functions unchanged; the claim holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` b625d4fb0be8 -> a2a2c9cd48a5. Reason: urzua-io gained `resolve_commit` (git rev-parse --verify of a ref to a commit); no existing function changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` a2a2c9cd48a5 -> 2ae8ac7886f1. Reason: Read the diff of each pinned file against main and the claim still holds. urzua-io lib.rs: resolve_baseline_commit and two small helpers were added to refuse a branch or HEAD as a drift baseline; resolve_commit and everything else are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 2ae8ac7886f1 -> 4bfa003229d6. Reason: io lib.rs resolves the --base ref first and reports which ref names no commit instead of a raw git merge-base error; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 2ae8ac7886f1 -> be96d508a43b. Reason: io lib.rs adds sha256_hex_of_bytes and sha256_hex_of_str now calls it with the same output; nothing else changed. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-io/src/lib.rs` 4bfa003229d6 and be96d508a43b -> 94980392d34e; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 94980392d34e -> 8001669b3386. Reason: io lib.rs resolves the --base ref first and reports which ref names no commit instead of a raw git merge-base error, and adds git_remotes to list the configured remotes; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 8001669b3386 -> 7d29eb5bd1b4. Reason: urzua-io lib.rs adds renamed_paths_since, git's rename detection between the merge base and the working tree; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 7d29eb5bd1b4 -> 1d8aa0c99344. Reason: urzua-io lib.rs adds commits_changing_text, a git log -S lookup used only to find a committed copy of a record that had a revision log; the claim this record makes still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 1d8aa0c99344 -> dd2429c5e9ff. Reason: urzua-io lib.rs makes commits_changing_text follow renames and return each commit path, and adds merge_base_with_head and markdown_files_containing_at; the claim this record makes still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` dd2429c5e9ff -> 1fb59e2c3d3a. Reason: urzua-io lib.rs adds symbolic_full_name, used to tell a remote-tracking base ref from a local one; the claim this record makes still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 1fb59e2c3d3a -> edc9d94cd4dc. Reason: rust/crates/urzua-io/src/lib.rs: system_clock, parse_as_of, set_as_of and date_of_unix read and format dates through the private date module in place of an external date crate, and the tests gain two recorded tables for parse_as_of and date_of_unix; resolve_identity and the rest of the file are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` edc9d94cd4dc -> 8468c598351f. Reason: urzua-io/src/lib.rs: adds real_elapsed_since, which reads real time through the one wall-clock reader for a file's age between processes; system_clock and the evaluation date are unchanged, so the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` edc9d94cd4dc -> ec0dc8d7d230. Reason: in rust/crates/urzua-io/src/lib.rs only a doc comment on a date test changed; no code changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-io/src/lib.rs` (Realized-by) 8468c598351f and ec0dc8d7d230 -> 0397b84e8bd9, `rust/crates/urzua-io/src/lib.rs` (Realized-by, occurrence 2) 8468c598351f and ec0dc8d7d230 -> 0397b84e8bd9; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-11-18 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 0397b84e8bd9 -> 7e45d49e7727. Reason: urzua-io lib.rs: read_instant is added, a fresh UTC instant; nothing existing changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-25 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 7e45d49e7727 -> b0b481db70cc. Reason: Read the diff of rust/crates/urzua-io/src/lib.rs: changed_paths_since and merge_base_with_head now take the merge base through run_merge_base, which adds every line of MERGE_HEAD to git merge-base while a merge is pending; with no merge in progress the arguments are unchanged, so the claim about the file still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-02 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` b0b481db70cc -> 9d68ccef7917. Reason: urzua-io/src/lib.rs declares the commit_checkout module and re-exports CommitCheckout, the detached checkout check --at reads (MILE-399); no existing function changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 9d68ccef7917 -> e8abd4da493d. Reason: Read the diff of each pinned file. urzua-io lib.rs: files_in_dirs_at_commits takes (dir, recursive) pairs and lists a recursive directory's whole tree with `ls-tree -r` (blobs only); untracked_governed_files leaves whether a nested file counts to the caller's governs rule, which for a non-recursive type still requires the file directly in its directory; its test covers both rules. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` e8abd4da493d -> 4049a96d47e6. Reason: rust/crates/urzua-io/src/lib.rs: changed_paths_since narrows its changed set during a pending merge judged against a merge head (pending_merge_parents, paths_differing_from, BUG-263); nothing this record's claim relies on changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 4049a96d47e6 -> 7059a005b506. Reason: rust/crates/urzua-io/src/lib.rs: GitChanges gains unnarrowed, the whole change a pending merge narrowed (kept by changed_paths_since and add_untracked, read through unnarrowed()), and pending_merge_parents compares merge heads as commits (^{commit}) so a merged annotated tag still matches (BUG-263 review); nothing this record's claim relies on changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 7059a005b506 -> 46efae0e5b5e. Reason: urzua-io lib.rs: adds evaluation_unix_at_call (the --as-of time when given, else the wall clock at each call) for a long-lived server, with two unit tests; the run's evaluation clock and every existing function are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 46efae0e5b5e -> 6b0c33b4586c. Reason: lib.rs: adds commit_trailers_since, which reads the trailers of the commits on a merge-base range through git log; no existing function changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 6b0c33b4586c -> e44b783ac116. Reason: check.rs: the trailers notice reports how many commits it read since the merge base as well as the trailer claims found; urzua-io lib.rs: commit_trailers_since lists a commit with no trailers with an empty list instead of dropping it. No other function in either file changed, so what these records cite still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` e44b783ac116 -> 817cc18a70d1. Reason: io lib.rs splits commit_trailers_since's parsing into a shared helper and adds commit_trailers_of and commit_changed_files for fix --from-commit; the git-blame drift code the record cites is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 817cc18a70d1 -> 1ce134b067e4. Reason: urzua-io lib.rs: commit_changed_files reads a merge commit against its first parent only (--diff-merges=first-parent; -m --first-parent listed every parent's diff); fix_from_commit.rs: plan resolves the rev before checking for declared trailers, so a rev that resolves to nothing is refused either way. No other function changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 1ce134b067e4 -> 64993e0f7ddd. Reason: urzua-io lib.rs: discover_tracked_files reads `git ls-files -s` and DiscoveredFiles gains index_symlinks (the paths git records as symlinks); the tracked set it returns is unchanged. The claim holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 64993e0f7ddd -> 10f753829bd5. Reason: urzua-io lib.rs: gains index_link_text, which reads a symlink's text from git's index (git cat-file blob :0:path); discovery, the tracked set and every other function are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 10f753829bd5 -> e2594e08d3f5. Reason: cargo fmt rewrapped index_link_text in urzua-io lib.rs and the type-directory test's argument list; no behavior or assertion changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` e2594e08d3f5 -> b7e81a105464. Reason: lib.rs gains read_at_commit_through_links and its test; no existing function changed (BUG-312). What this record claims of it still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` b7e81a105464 -> 09a3c16e0fcc. Reason: lib.rs: read_at_commit_through_links takes a path with `..`; no other function changed (BUG-312). What this record claims of it still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 09a3c16e0fcc -> 915ef10a6e0c. Reason: lib.rs gains directory_at_commit; no existing function changed (BUG-312). What this record claims of it still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 915ef10a6e0c -> 05f1c34b2b60. Reason: lib.rs lists what is committed by comparing the two trees and pins the git options a repository's settings could change; what each function returns under git's defaults is unchanged, compared over 400 commits of this repository and 1500 random trees (BUG-315). What this record claims of it still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 05f1c34b2b60 -> 4da97db8aeb5. Reason: urzua-io/src/lib.rs: one function turns a revision into a commit and refuses a name that means two things, the git options that pin what is judged moved into one helper that every read uses, and reads of files are noted so a base run can compare them with the commit; what this record claims of the file is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 4da97db8aeb5 -> 894181a1b024. Reason: urzua-io/src/lib.rs: only the name of one exported type changed, for the comparison of a base run's reads with the commit; what this record claims of the file is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 894181a1b024 -> 98fe2f8a2b6e. Reason: urzua-io/src/lib.rs: one reader added, for files that decide a gate or a waiver, and each reader says what it reads for; what this record claims of the file is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 98fe2f8a2b6e -> 4809764e4e09. Reason: lib.rs: discovery also lists the paths the index records as a submodule pointer; what is discovered and every git read are unchanged. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-25 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 4809764e4e09 -> 6b3a259edaee. Reason: lib.rs: git's answer about a path is read as an object only where it begins with a whole object id, so a directory whose name repeats part of an answer is found; every other lookup is unchanged. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 6b3a259edaee -> aced45e293ea. Reason: urzua-io/src/lib.rs: write_atomic notes the folder it renamed the file in so that the command syncs it before its report (BUG-328), and a folders module is declared; how a file is written and every other function are unchanged. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` aced45e293ea -> 19b5e1f38224. Reason: urzua-io/src/lib.rs: the lock moved into its own module, where it records its holder and its refusal explains it, and write_atomic takes its temporary file's name from there; the lock is still taken with create_new, refused while present and removed by no other command, and every other function is unchanged (BUG-329). What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
