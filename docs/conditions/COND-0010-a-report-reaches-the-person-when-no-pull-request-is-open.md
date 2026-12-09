---
Stable-Id: 01M9E291BF52Y8TKS5W416BB56
Status: Open
---
# COND-0010 — a report reaches the person when no pull request is open

## Signal

Met when a real case is recorded where the harness's after-command report about an agent's change
reached only the agent's session, because no pull request was open (a local-only branch), and the
person learned of the change too late to undo it cheaply. Whoever finds the case records it in a
`bug` or a milestone and names that record in `Met-by`. Until such a case exists, `RFC-56` treats
the session report as enough.

The maintainer chose to track this as a condition and decide when it happens: decision 2130 (org
status page, 2026-12-09): "c: open it as a condition and decide when it happens".

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Filed `Open`. **Why:** decision 2130 (org status page, 2026-12-09), the maintainer's answer to `RFC-56`'s open question: "c: open it as a condition and decide when it happens". | **structural** |
