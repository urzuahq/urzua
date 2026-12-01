---
Stable-Id: 01M8SVHQF4J3SCCXMER4W07THJ
Status: Planned
Phase: '1'
Track: integrations
Blocked-on: —
---
# 399 — urzua check --stdin-path judges a proposed edit against a given commit, with no work-tree discovery

## What

`urzua check --stdin-path` takes a commit to judge against: the config, the `authority` table, the record's previous version and every linked record are read from that commit, not discovered from the work tree, and decider logins come from that commit.

## Why

garita's reply to urzua's RFC-13 answers: "garita calls urzua once at the merge base and once at the tip, so `--stdin-path` needs a way to read its config, the authority table, the previous version and linked records at a given commit, with no work-tree discovery (RFC-13 open question a). Logins come from the commit it's run at." This replaces the committed-`HEAD` wording in MILE-391.

## Done means

- A test judges the same proposed content against two commits whose config and authority tables differ, and the two reports differ exactly as those commits do, with a dirty work tree that would give a third answer.
- The report's `scope` names the commit it judged against.
- Without the new option, `--stdin-path` behaves as it does today, shown by the existing stdin tests passing unchanged.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** garita's reply to urzua's answers on garita RFC-13, 2026-12-01, asked for this; filed as planned work, not built. | **structural** |
