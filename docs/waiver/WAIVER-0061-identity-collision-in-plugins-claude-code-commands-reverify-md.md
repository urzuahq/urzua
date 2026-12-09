---
Stable-Id: 01M9E251GV44S35QEFSD7D4MFR
Rule: identity.collision
Scope: plugins/claude-code/commands/reverify.md
Reason: 'The command is kept in both `.claude/commands/` (what this repository''s own sessions load) and `plugins/claude-code/commands/` (the published plugin), so its name id is claimed twice. The maintainer chose to keep both copies and waive the duplicate (decision 2162, org status page, 2026-12-09: "b: keep both; waive the 4 duplicates with that reason").'
Expires: 2027-06-09
Variant: identifier-collision
---
# WAIVER-0061 — identity.collision in plugins/claude-code/commands/reverify.md

## What this covers

`identity.collision` reports `COMMAND-reverify` in `plugins/claude-code/commands/reverify.md`: the same command file is in both command directories. Both copies are kept on purpose (decision 2162), as `SPEC-27` describes. The waiver expires on 2027-06-09, when the pair is looked at again; `waiver.matches-nothing` reports it sooner if one copy is removed.

## References

- `SPEC-27`: the command record type and why the two directories exist.
- `MILE-402`: declaring this repository's commands as records.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Drafted by `urzua waive --from-report` (run by beauwilliams) from 1 finding(s) of `identity.collision` in `plugins/claude-code/commands/reverify.md`; the Reason is pending. **Why:** an unwaived finding at the time of drafting; a person writes the Reason and the date. | **structural** |
> | 2026-12-09 | Reason and `Expires` filled. **Why:** decision 2162 (org status page, 2026-12-09), the maintainer's answer: "b: keep both; waive the 4 duplicates with that reason". | **substantive** |

## Findings

```text
plugins/claude-code/commands/reverify.md identifier COMMAND-reverify is claimed by 2 records (.claude/commands/reverify.md, plugins/claude-code/commands/reverify.md) -- a reference to it resolves to only one of them
```
