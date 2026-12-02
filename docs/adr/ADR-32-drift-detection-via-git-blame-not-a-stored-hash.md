---
Stable-Id: 01M6R3NK4KNXJHPTEFNZJ14T9X
Status: Accepted
Embodiment: Verified
Realized-by: code:rust/crates/urzua-io/src/lib.rs@sha256:9d68ccef79174aeb8074031c6b7a6a08d2e934d4114d5f6ef0d7db4c7fb3fcd4, code:rust/crates/urzua-core/src/rules/embodiment.rs#compute_embodiment@sha256:23967db93e0d1e097eeb29a772375f746305dd507ec0f600d118577ca1d20108, code:rust/crates/urzua-cli/src/discovery.rs#judge_record@sha256:0efc98bb169e59cb0ea3f871558ddad28ab3178e11c629610ce742f9511dcc7c, test:rust/crates/urzua-io/src/lib.rs@sha256:9d68ccef79174aeb8074031c6b7a6a08d2e934d4114d5f6ef0d7db4c7fb3fcd4, test:rust/crates/urzua-core/src/rules/embodiment.rs#a_drifted_record_computes_to_drift_detected_regardless_of_tier@sha256:382ca34e713c29eba50cacb1ed4a29cbdecff3658b5dfc542fdc325f5b42f515
Date: 2026-09-07
Accepted-on: 2026-09-07
Author: beauwilliams
Deciders: beauwilliams
Supersedes / Superseded-by: —
Derives-from: RFC-5
---
# 32 — Drift detection via git history on the `Realized-by` line, not a stored hash

## Context

RFC-5 §2 named tier 1 of its confidence ladder — "pointer only, unchanged since last
verification (via git history on the locator)" — as a real, cheap signal, and ADR-18 explicitly
excluded "per-locator staleness verification against git history" from the Embodiment MVP. The
`Embodiment::DriftDetected` variant has existed in the schema since the start ("alarm state,
reachable from any other state") and has never been computed by anything.

Two real design questions had to be settled before writing any code, not discovered after:

1. **What anchors "last verification"?** A stored hash or commit SHA on the record would be a
   schema change to `Realized-by` — the exact format ADR-18 deliberately kept flat and simple.
   The alternative, staying schema-free: compare the `Realized-by` *line*'s own last-touched commit
   (via `git blame` on that specific line, not the whole file — a record edited for something
   unrelated, e.g. fixing an `Author` typo, must not silently reset the staleness clock) against
   each locator's last commit, via `git merge-base --is-ancestor`. No new field, no stored value.
2. **Where does the git-history computation live?** `embodiment_consistency` is a pure
   `urzua-core` function (no I/O, mechanically enforced by `purity.rs`); git history is I/O by
   definition. The computation has to happen in `urzua-io`/`urzua-cli`, producing a plain
   `HashSet<PathBuf>` of "records with at least one drifted locator" that gets *passed into* the
   pure rule — the same shape already used for `full_text` in `filename_title_consistency`.

A third thing surfaced only by checking the actual CI config, not assumed: `.github/workflows/ci.yml`'s
`rust` job checkout has no `fetch-depth` set, which defaults to a depth-1 shallow clone. In a
depth-1 checkout, `git log`/`git blame` can only ever see the single tip commit — every path would
resolve to the same "last commit," making drift detection silently useless in CI specifically,
while working fine on a real developer clone. This would have been a defect discovered only after
shipping, not before, had the checkout config not been checked directly.

## Decision

In the context of RFC-5 tier 1's staleness signal and ADR-18's schema-simplicity constraint, we
decided: **drift detection compares git history, stores nothing new, and lives in the impure layer.**

- `urzua_io::commit_for_line(repo_root, path, line)` — the commit that last touched a specific
  1-indexed line, via `git blame -L <line>,<line> --porcelain`.
- `urzua_io::last_commit_for_path(repo_root, path)` — the commit that last touched a whole file,
  via `git log -1 --format=%H`. Used for locator paths, which aren't single lines.
- `urzua_io::commit_strictly_before(repo_root, ancestor, descendant)` — `git merge-base
  --is-ancestor`, wrapped to return `false` (never an error) when history can't establish an
  order — an ambiguous or missing history reads as "no drift," never a false positive.
- `run_check` (CLI) computes, per record, whether any `Realized-by` locator's last commit comes
  strictly after the `Realized-by` *line's* last commit, producing a `HashSet<PathBuf>` of drifted
  record paths.
- `rules::compute_embodiment` gains a `drifted: bool` parameter: if true, the computed value is
  unconditionally `Drift detected`, regardless of what tier the categorized locators would
  otherwise compute — matching the schema's own description of `DriftDetected` as an alarm state
  reachable from any other state. `embodiment_consistency` takes the drifted set and reports
  disagreement the same way it already reports tier disagreement.
- **`ci.yml`'s `rust` job checkout gets `fetch-depth: 0`** — the same fix already applied to the
  `changeset` job, for the same underlying reason (git history has to actually be there to read).

**Scoped out of this decision, named rather than silently dropped:** `fix --apply` writing
`Embodiment: Drift detected` automatically. `fix::detect_repairs` has the same purity constraint as
`embodiment_consistency` and would need the same drifted-set plumbing; wiring it in is real,
separate follow-up work, not implied by this ADR. `check` reports drift; only a human (or a future,
separately-decided `fix` extension) acts on it.

## Reversibility

Additive: new `urzua-io` functions, a new parameter on an existing pure function (an internal
signature change, not a public CLI contract change), and a CI checkout depth change. Nothing
existing is removed or reshaped. `fetch-depth: 0` costs a slightly slower checkout in CI in
exchange for correct history — cheap at this repo's size, revisit only if that changes.

## Consequences

- A record whose `Realized-by` line hasn't been touched since a cited locator changed now surfaces
  a `Drift detected` disagreement from `check`, using nothing but git history already present.
- The staleness clock is scoped to the `Realized-by` line specifically, not the whole file — an
  unrelated edit elsewhere in the record (fixing a typo, updating `Deciders`) does not silently
  mask real drift.
- CI now needs full git history to run `check` correctly; a future contributor adding a job that
  runs `check` must remember this, same as `changeset`'s job already does — worth checking if this
  pattern needs its own rule later (a job running `check` with a shallow checkout produces a
  passing-but-meaningless drift result, never an outright error) rather than repeating the
  discovery cost per job.
- `fix`-writability of `Drift detected` remains a real, named gap.

## Amendment (2026-11-04): missing history is an error, `fix` writes the drift, and pins refine it

*Status of this amendment: accepted 2026-11-04 by the maintainer (drafted 2026-11-04 from the drift review the maintainer approved). The Decision text above is unchanged.*

Three statements in the Decision no longer match the code. Detection by `git blame` on the
`Realized-by` line, nothing stored on the record and the computation living in the impure layer all
stand, and that blame comparison remains the path for an unpinned locator (`urzua-cli/src/discovery.rs`).

- **Missing history is an error, not "no drift".** The Decision says `commit_strictly_before` is
  "wrapped to return `false` (never an error)" so that "an ambiguous or missing history reads as 'no
  drift'". `#214` reversed this on purpose: it returns a `Result`, and a git failure (a commit the
  repository does not have, as in a shallow clone) is an `Err` that the check reports, "never a quiet
  no drift" (`MILE-159`, `#229`). `is_shallow_repository` and `commit_for_line_in` were added with it.
  The Consequences line that a shallow checkout "produces a passing-but-meaningless drift result,
  never an outright error" is likewise no longer true.
- **`fix` writes `Drift detected`.** The Decision scopes out `fix --apply` writing `Embodiment: Drift
  detected`. `urzua fix` now writes it, as the revision rows of `ADR-45` show, and the Consequences
  line "`fix`-writability of `Drift detected` remains a real, named gap" is closed.
- **Drift is no longer unconditional.** `ADR-67` refines it: a pinned locator compares a content hash
  and does not consult git history, `drift_grace_days` holds back a recent change, and a stated
  `Drift detected` is accepted inside that window (`#182`).

## References

- RFC-5 §2, tier 1 — the staleness signal this ADR implements.
- ADR-18 — the Embodiment MVP this extends without changing its schema.
- `rust/crates/urzua-core/src/rules.rs` — `compute_embodiment`, `embodiment_consistency`.
- `rust/crates/urzua-io/src/lib.rs` — `commit_for_line`, `last_commit_for_path`,
  `commit_strictly_before`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-04 | `Realized-by` re-pointed at where the evidence now lives, each locator checked against the code it names. **Why:** the locators named files that have since been split or reorganised (`rules.rs` into `rules/<family>.rs`, `main.rs` into `commands/<command>.rs`), so the recorded `Embodiment` could no longer be re-verified; the Decision is unchanged. | **substantive** |
> | 2026-11-04 | `Realized-by` locators pinned by content hash (`@sha256:`) after re-verifying each cited file against the Decision. **Why:** Re-verified against current code; maintainer decision 2026-11-04. | **substantive** |
> | 2026-11-04 | Backfilled `Accepted-on` from git history, commit bf8a93c5a. | **structural** |
> | 2026-11-04 | Amendment added: a git failure is now an error and not "no drift" (`#214`, `#229`), `fix` now writes `Drift detected`, and `ADR-67` made drift conditional on pins and the grace window. **Why:** drift review of 2026-11-04, approved by beauwilliams; proposed, pending maintainer acceptance. The Decision is unchanged. | **substantive** |
> | 2026-11-04 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-io/src/lib.rs` d738b6b7c5c7 -> 671f9e9b0ff5, `rust/crates/urzua-core/src/rules/embodiment.rs` a49eedaabcd0 -> 6b61cdfe6465, `rust/crates/urzua-cli/src/discovery.rs` 4cb230d9ff43 -> 0f25fa8cbe3e. Reason: Re-pinned with the amendment above: git-blame drift detection still holds for unpinned locators; the error handling, fix write and pin refinement are recorded. **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-04 | Amendment of 2026-11-04 accepted. **Why:** Maintainer decision, 2026-11-04; the Decision text is unchanged. | **substantive** |
> | 2026-11-04 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-cli/src/discovery.rs` 0f25fa8cbe3e -> 61d7951e332f. Reason: Re-verified: the only change to the pinned file is an Implements: ADR-67 comment; behaviour is unchanged. **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-05 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-io/src/lib.rs` 671f9e9b0ff5 -> 06c483542fda. Reason: Re-verified against the Decision and its accepted amendment of 2026-11-04. The remaining file-level pin, urzua-io/src/lib.rs, only gained an added set on GitChanges and sha256_hex_of_str since the pin; commit_for_line_in, last_commit_for_path and commit_strictly_before (the git-history helpers the decision names) are unchanged. The volatile embodiment.rs and discovery.rs evidence is narrowed to compute_embodiment and compute_drifted_records_at: drift still overrides every tier and unpinned locators are still judged by blame on the Realized-by line. **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-05 | Narrowed the evidence pins on volatile files to scoped pins (`ADR-74`, `MILE-185`): `rules/embodiment.rs` to `compute_embodiment` (code) and `a_drifted_record_computes_to_drift_detected_regardless_of_tier` (test), `cli/discovery.rs` to `compute_drifted_records_at`. Reason: drift review of 2026-11-04. Both items still do what the Decision and its accepted amendment say: `compute_embodiment` returns the declared drift state ahead of every tier, and `compute_drifted_records_at` still compares the blame of the `Realized-by` line with the last commit of each unpinned locator, now also judging pinned and scoped locators by hash, honouring the grace window and reporting git failures. Unrelated edits to those two files no longer make this record stale. **Why:** the pins were set on whole files that change for reasons unrelated to this decision. | **structural** |
> | 2026-11-05 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-io/src/lib.rs` 06c483542fda -> 788d6af3b718. Reason: BUG-176 added a `last_commit_for_paths` helper to urzua-io (the newest commit among several files, used for a directory or glob locator); the git-history helpers the decision names are unchanged. **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-05 | Re-baselined (attested by beauwilliams): re-pinned `rust/crates/urzua-cli/src/discovery.rs#compute_drifted_records_at` (lines 398-653) c577cb92c744 -> 68d5fe682901. Reason: BUG-176 let a directory or glob locator drift on the newest commit among its files and added a files-pin branch to compute_drifted_records_at; a file locator is still judged exactly as before, from the git history of the Realized-by line against the cited file, so the decision this record cites is unchanged. **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 788d6af3b718 -> b9721a5e6b28, `rust/crates/urzua-cli/src/discovery.rs#compute_drifted_records_at` (lines 631-894) 68d5fe682901 -> e42eff3e8a44. Reason: rust/crates/urzua-io/src/lib.rs gained UntrackedInclusion, untracked_governed_files and GitChanges::add_untracked, and discover_tracked_files takes an optional inclusion that lists untracked record files (MILE-206, ADR-92). commit_for_line_in, last_commit_for_path and commit_strictly_before, the git-history helpers this decision names, are unchanged. compute_drifted_records_at in rust/crates/urzua-cli/src/discovery.rs now also collects the records whose Realized-by line has no history (a blame answer of none) into a set the report counts, where it used to skip them silently; it still skips them for drift. So drift is still computed from the Realized-by line's blame against each cited file's last commit and the decision this record cites still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` b9721a5e6b28 -> 3f710f83b2ab, `rust/crates/urzua-cli/src/discovery.rs#compute_drifted_records_at` (lines 658-944) e42eff3e8a44 -> 10f3bac07ae8. Reason: compute_drifted_records_at now blames each claim line, the Realized-by line and each Done-means item evidence clause (ADR-96, MILE-214), and judges that claim's locators against the commit that last touched the claim's own line; a record whose type declares no statuses.delivery.items has one claim, its Realized-by line, and is judged exactly as before from the git history of that line against the cited file, so the decision this record cites is unchanged. rust/crates/urzua-io/src/lib.rs is also re-pinned though this change does not touch it: its delta since the pin comes from earlier merged changes, not from this one: MILE-206 untracked-record discovery, files_in_dirs_at_commits and list_trees (a listing of the files under a directory at given commits, added with urzua new's number reservation), confine_to_root and write_atomic_in path confinement, and --literal-pathspecs on last_commit_for_path. The recorded hash b9721a5e6b28 was also taken before the squash of the change that added UntrackedInclusion, so it matched no committed version of the file; commit_for_line_in, last_commit_for_path and commit_strictly_before, the git-history helpers this decision names, still read history the same way, with last_commit_for_path now taking its path literally. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 3f710f83b2ab -> 671703be6a33. Reason: Read the diff of the pinned file: urzua-io lib.rs only gained the new commits_touching_since git-log helper beside commit_for_line, and no blame-based function changed, so drift is still read from git history and not a stored hash. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 671703be6a33 -> d6cb76ca3011. Reason: Read the diff of each re-pinned file. urzua-io lib.rs: today() and now_unix() now read one evaluation clock (set by --as-of, else the system clock read once) instead of calling Utc::now each; added AsOfSource, as_of_source, set_as_of and parse_as_of, and a unit test for strict date parsing; nothing else in the file changed. Nothing this record relies on changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` d6cb76ca3011 -> af982e92b370, `rust/crates/urzua-cli/src/discovery.rs#judge_record` (lines 772-825) 10f3bac07ae8 -> 1e8b54aedea7. Reason: urzua-io lib.rs gained BlameCache (one git blame per file with a -L range per wanted line, memoized commit times; a panicked blame thread falls back to commit_for_line_in per line), run_blame and a shared cat_file_batch helper; existing functions refactored onto run_blame / cat_file_batch, behaviour unchanged: commit_for_line_in runs through run_blame, files_in_dirs_at_commits and list_trees through cat_file_batch; compute_drifted_records_at no longer holds the drift judgement after the split; the locator now names DriftJudge::judge_record, which does (blame reference commit, judge each locator); behaviour unchanged, outputs byte-identical **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` af982e92b370 -> b8272fd05cc6. Reason: Read the diff of each pinned file since the old pin and the claim still holds. urzua-io lib.rs: every git spawn (cat_file_batch, git_config_name, the blame, log, merge-base, rev-parse and show helpers, run_git) goes through the new urzua_io::git::GitRun runner; same arguments, working directory and error wording; the git_*/blame logic is otherwise untouched; behaviour unchanged, outputs byte-identical. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/discovery.rs#judge_record` (lines 786-838) 1e8b54aedea7 -> a26673d2eb69. Reason: Read the diff of each pinned file or span since the old pin against what this record evidences. rust/crates/urzua-cli/src/discovery.rs#judge_record: the only change in the pinned span is that the loop over a record's locators no longer returns at the first drifted one: it judges every locator and records each verdict with its category through the new `note` helper; which records are drifted or fresh is unchanged. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` b8272fd05cc6 -> 1249d3354085. Reason: Read the diff of each pinned file against main. urzua-io lib.rs only adds a date_of_unix helper that formats a Unix time as a UTC date; so the claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/discovery.rs#judge_record` (lines 901-955) a26673d2eb69 -> 3fbc7eeef62d. Reason: Read the diff of each pinned file since the old pin and the claim still holds. judge_record: one added line sets the record's acknowledged-through day before its locators are judged; the span's other lines are unchanged apart from the judge_locator call now passing the category. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 1249d3354085 -> e5625851f84e. Reason: Read the diff of each pinned file against main. rust/crates/urzua-io/src/lib.rs: adds commit_for_line_at_rev, the blame of one line of a file as a given revision held it (the merge base's copy of a record); every existing function is unchanged. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` e5625851f84e -> 24fc70f5c371. Reason: Read the diff of each pinned file since the previous pin. rust/crates/urzua-io/src/lib.rs: adds commit_author_unix_time and BlameCache::commit_author_unix_time (the commit author time, for the day a row was added); nothing else changed. The claim this record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 24fc70f5c371 -> b625d4fb0be8. Reason: urzua-io/src/lib.rs: added branch_first_author_unix_time (earliest author time of the commits past the merge base), existing functions unchanged; the claim holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` b625d4fb0be8 -> a2a2c9cd48a5, `rust/crates/urzua-cli/src/discovery.rs#judge_record` (lines 974-1039) 3fbc7eeef62d -> a4a3eee2f663. Reason: discovery.rs gained `apply_drift_baseline`, which reuses `compute_base_drift` to hold out drift last changed at or before the baseline ref; a run with no baseline takes the existing path unchanged. urzua-io gained `resolve_commit` (git rev-parse --verify of a ref to a commit); no existing function changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` a2a2c9cd48a5 -> 2ae8ac7886f1. Reason: Read the diff of each pinned file against main and the claim still holds. urzua-io lib.rs: resolve_baseline_commit and two small helpers were added to refuse a branch or HEAD as a drift baseline; resolve_commit and everything else are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/discovery.rs#judge_record` (lines 1023-1088) a4a3eee2f663 -> 0efc98bb169e. Reason: Read the diff of each re-pinned file against main: discovery.rs: judge_record ignores a future last-audit date (one line). The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 2ae8ac7886f1 -> 4bfa003229d6. Reason: io lib.rs resolves the --base ref first and reports which ref names no commit instead of a raw git merge-base error; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 2ae8ac7886f1 -> be96d508a43b. Reason: io lib.rs adds sha256_hex_of_bytes and sha256_hex_of_str now calls it with the same output; nothing else changed. The record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-io/src/lib.rs` 4bfa003229d6 and be96d508a43b -> 94980392d34e; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 94980392d34e -> 8001669b3386. Reason: io lib.rs resolves the --base ref first and reports which ref names no commit instead of a raw git merge-base error, and adds git_remotes to list the configured remotes; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 8001669b3386 -> 7d29eb5bd1b4. Reason: urzua-io lib.rs adds renamed_paths_since, git's rename detection between the merge base and the working tree; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 7d29eb5bd1b4 -> 1d8aa0c99344. Reason: urzua-io lib.rs adds commits_changing_text, a git log -S lookup used only to find a committed copy of a record that had a revision log; the claim this record makes still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 1d8aa0c99344 -> dd2429c5e9ff. Reason: urzua-io lib.rs makes commits_changing_text follow renames and return each commit path, and adds merge_base_with_head and markdown_files_containing_at; the claim this record makes still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` dd2429c5e9ff -> 1fb59e2c3d3a. Reason: urzua-io lib.rs adds symbolic_full_name, used to tell a remote-tracking base ref from a local one; the claim this record makes still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/rules/embodiment.rs#compute_embodiment` (lines 81-106) 337ee455b133 -> 23967db93e0d. Reason: rust/crates/urzua-core/src/rules/embodiment.rs: the record category is parsed into its own list and computes the tier a configuration declares for it; spec, code and test are computed as before **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 1fb59e2c3d3a -> edc9d94cd4dc. Reason: rust/crates/urzua-io/src/lib.rs: system_clock, parse_as_of, set_as_of and date_of_unix read and format dates through the private date module in place of an external date crate, and the tests gain two recorded tables for parse_as_of and date_of_unix; commit_for_line, last_commit_for_path and the rest of the file are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` edc9d94cd4dc -> 8468c598351f. Reason: urzua-io/src/lib.rs: adds real_elapsed_since, which reads real time through the one wall-clock reader for a file's age between processes; system_clock and the evaluation date are unchanged, so the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` edc9d94cd4dc -> ec0dc8d7d230. Reason: in rust/crates/urzua-io/src/lib.rs only a doc comment on a date test changed; no code changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `rust/crates/urzua-io/src/lib.rs` (Realized-by) 8468c598351f and ec0dc8d7d230 -> 0397b84e8bd9, `rust/crates/urzua-io/src/lib.rs` (Realized-by, occurrence 2) 8468c598351f and ec0dc8d7d230 -> 0397b84e8bd9; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-11-18 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 0397b84e8bd9 -> 7e45d49e7727. Reason: urzua-io lib.rs: read_instant is added, a fresh UTC instant; nothing existing changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-25 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` 7e45d49e7727 -> b0b481db70cc. Reason: Read the diff of rust/crates/urzua-io/src/lib.rs: changed_paths_since and merge_base_with_head now take the merge base through run_merge_base, which adds every line of MERGE_HEAD to git merge-base while a merge is pending; with no merge in progress the arguments are unchanged, so the claim about the file still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-02 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-io/src/lib.rs` b0b481db70cc -> 9d68ccef7917. Reason: urzua-io/src/lib.rs declares the commit_checkout module and re-exports CommitCheckout, the detached checkout check --at reads (MILE-399); no existing function changed. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
