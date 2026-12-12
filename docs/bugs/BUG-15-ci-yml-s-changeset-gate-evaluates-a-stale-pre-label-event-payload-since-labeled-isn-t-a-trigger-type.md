---
Stable-Id: 01M265K0MXRD14NFK6WWXHJNTZ
Status: Fixed
Found-in: 'hit manually at least three times this session (PRs #21, #23, and the knope-opened #24) before being understood as a general defect rather than a one-off flake: applying `no-changeset` to an already-open PR left the `changeset required` check reporting `fail`, requiring an unrelated empty commit each time to force a fresh evaluation'
---
# 15 — ci.yml's changeset gate evaluates a stale pre-label event payload since labeled isn't a trigger type

## What was wrong

The `changeset` job's own condition is `!contains(github.event.pull_request.labels.*.name,
'no-changeset')` — correct in principle, but `ci.yml`'s `pull_request:` trigger declared no explicit
`types:`, which GitHub defaults to `[opened, synchronize, reopened]`. Applying the `no-changeset`
label to an already-open PR fires a real `labeled` webhook event, but since `ci.yml` never listens
for it, no new workflow run happens — the job's most recent run keeps reporting against whatever
label state existed at the PR's `opened` (or last `synchronize`) event, which is never the label
state a human (or a script) applies moments later. The check shows `fail` even though the actual,
current PR state has the opt-out label applied correctly.

## Why nothing caught it

The `no-changeset` label's own intended use (per `ADR-29`) is to apply it *when opening* a
fragment-less PR, not after — so the common case never exercises the gap. It surfaced repeatedly
this session specifically because every fragment-less PR filed was labeled as an afterthought,
post-creation, rather than in the same action that opened it (`gh pr create` doesn't take a label in
one step the way this session used it, and `ADR-45`'s own automated `CreatePullRequest` step has no
`labels` field at all — labeling is necessarily a separate, later step for both the manual and
automated case). Each time, it was worked around with an unrelated empty commit rather than
recognized as one general defect in `ci.yml`'s own trigger declaration until it hit the fully
automated `prepare-release` flow, where there was no human in the loop to notice and paper over it
with a manual nudge.

## References

- `.github/workflows/ci.yml` -- the `pull_request:` trigger declared
  `types: [opened, synchronize, reopened, labeled, unlabeled]` from 2026-09-10 to 2026-12-10; it is
  now `[opened, synchronize, reopened]` (RFC-1 R2), and the `changeset` job reads the label live
  (`BUG-34`), so a re-run of the job sees a label applied after the run started.
- ADR-29 -- the `no-changeset` label's own decision record.
- PRs #21, #23, #24 -- each hit this and required a manual empty-commit workaround before the root
  cause was understood.

## Regression test

no automated test -- GitHub Actions trigger-type behavior isn't something this repo's own test suite can exercise; verified by hand that `pull_request:` with no `types:` defaults to `[opened, synchronize, reopened]` (GitHub's own documented default), which does not include `labeled`/`unlabeled`

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-10 | Found (after recurring silently across three separate PRs this session) and fixed same-day. `ci.yml`'s `pull_request:` trigger now explicitly lists `labeled`/`unlabeled` alongside the previously-implicit default three types, so a label change alone re-evaluates the gate without needing an unrelated commit. `Status: Fixed`. | **substantive** |
> | 2026-11-05 | `Regression-test` retired (ADR-84); it named no test, so `Realized-by` is unchanged and the original text is kept under Regression test. **Why:** ADR-84 makes `Realized-by` the one evidence field for every record type, so `status.delivery-agreement` can hold this record's `Status` to it. | **structural** |
> | 2026-12-10 | `ci.yml` drops `labeled`/`unlabeled` from its `pull_request` types: platform `v0.11.0`'s workflow lint (RFC-1 R2) requires exactly `opened`, `reopened`, `synchronize`. The stale payload this record found cannot recur, because the `changeset` job reads the label live (`BUG-34`), but a label applied after a run started no longer starts a run by itself: a re-run of `changeset required` or the next push picks it up. `Status` stays `Fixed`. **Why:** PR #800 moves CI to the org's merge-queue model, whose lint refuses label triggers. | **substantive** |
