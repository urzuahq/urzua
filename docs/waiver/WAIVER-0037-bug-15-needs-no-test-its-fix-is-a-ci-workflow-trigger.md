---
Stable-Id: 01M6NKGQJ3GRS662PB7WP33300
Rule: status.delivery-agreement
Scope: docs/bugs/BUG-15-ci-yml-s-changeset-gate-evaluates-a-stale-pre-label-event-payload-since-labeled-isn-t-a-trigger-type.md
Reason: "Fixed in `.github/workflows/ci.yml`: the `changeset required` job reads the label live from the pull request (`BUG-34`) instead of from the event payload, and a re-run or the next push picks up a label applied after a run started. The behaviour depends on GitHub's event payloads and API in a running workflow, which no test in this repository can produce, so there is nothing to exercise."
Category: docs-or-workflow-only
---
# WAIVER-0037 — BUG-15 needs no test: its fix is a CI workflow trigger

## What this covers

`status.delivery-agreement` reports `BUG-15`: its `Status` is `Fixed`, but no `Realized-by` evidence computes to a delivered tier. Fixed in `.github/workflows/ci.yml`: the `changeset required` job reads the label live from the pull request (`BUG-34`) instead of from the event payload, and a re-run or the next push picks up a label applied after a run started. The behaviour depends on GitHub's event payloads and API in a running workflow, which no test in this repository can produce, so there is nothing to exercise.

The waiver has no `Expires`: the cause is a permanent fact about the record, and the `permanent` declaration in `.urzua/config.yaml` allows it under `docs-or-workflow-only`. It is reported by `waiver.matches-nothing` if the record gains evidence and the finding stops.

## References

- `docs/bugs/BUG-15-ci-yml-s-changeset-gate-evaluates-a-stale-pre-label-event-payload-since-labeled-isn-t-a-trigger-type.md` — the record whose status this waives.
- `ADR-84` — the rule; `ADR-86` — permanent waivers under a declared category; `MILE-193`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-05 | Filed with the `ADR-84` build (`status.delivery-agreement` on bugs). **Why:** the record is `Fixed` with a reason no test can cover, stated in `Reason`. | **substantive** |
> | 2026-12-10 | `Reason` and the text under What this covers name the live label read instead of the `labeled`/`unlabeled` trigger types, which `ci.yml` no longer declares (RFC-1 R2). **Why:** PR #800; the waived finding and its cause are unchanged, only how the fix is realized. | **substantive** |
