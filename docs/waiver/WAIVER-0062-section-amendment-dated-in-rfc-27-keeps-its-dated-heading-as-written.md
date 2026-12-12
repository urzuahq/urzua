---
Stable-Id: 01M9HB1PKWJM7Q6NTH8R8RWR3D
Rule: section.amendment-dated
Scope: docs/rfc/RFC-27-urzua-s-position-in-agentic-change-management-one-engine-one-philosophy.md
Reason: 'RFC-27''s amendment heading, `## Amendment, 2026-11-08: ...`, is dated; only its punctuation (a comma after `Amendment`, not parentheses) differs from the declared form, and the rule exists to catch undated amendments. RFC-27 is Accepted, so the heading is left as written: renaming it is refused by `section.decided-body-changed`. The maintainer decided on 2026-12-10 (relayed by the central session, verified in its thread): "Yes to all recommendations", the recommendation being "(a), a permanent waiver. RFC-27''s amendment is dated; only its punctuation differs, and the rule exists to catch undated amendments."'
Category: decided-heading-punctuation
---
# WAIVER-0062 — section.amendment-dated in RFC-27 keeps its dated heading as written

## What this covers

`section.amendment-dated` reports the `## Amendment, 2026-11-08: ...` heading of `RFC-27` because it does not match the declared dated form `^Amendment \(\d{4}-\d{2}-\d{2}[,)]`. The heading carries its date. It is permanent because `RFC-27` is Accepted and its decided sections cannot be renamed (`section.decided-body-changed`), so the cause does not change. It covers this one file only; an undated amendment in any other record is still reported.

## References

- `MILE-88`: the milestone that adds `section.amendment-dated`.
- `ADR-86`: permanent waivers and the `permanent` category vocabulary.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-11 | Drafted with `urzua new waiver` for the one `section.amendment-dated` finding on `RFC-27` line 163. **Why:** the rule is new in `MILE-88`, and the finding is blocking until it is waived. | **structural** |
> | 2026-12-11 | Reason and `Category` filled; no `Expires`. **Why:** the maintainer's decision of 2026-12-10, relayed by the central session and verified in its thread: "Yes to all recommendations", the recommendation being "(a), a permanent waiver. RFC-27's amendment is dated; only its punctuation differs, and the rule exists to catch undated amendments." | **substantive** |

## Findings

```text
docs/rfc/RFC-27-urzua-s-position-in-agentic-change-management-one-engine-one-philosophy.md:163 the amendment section `## Amendment, 2026-11-08: where `urzua roadmap` sits, and the one-line description` does not match a declared dated form (^Amendment \(\d{4}-\d{2}-\d{2}[,)])
```
