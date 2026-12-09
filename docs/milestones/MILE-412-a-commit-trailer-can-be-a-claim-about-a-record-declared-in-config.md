---
Stable-Id: 01M9E2T61JF6CM3SFESAHW7S55
Status: Planned
Phase: '1'
Track: status
Implements: —
Blocked-on: —
---
# 412 — a commit trailer can be a claim about a record, declared in config

## What

A repository can declare commit trailers (such as `Closes: MILE-N` and `Implements: MILE-N`) as a claim source for `claim.status-agreement`, beside the changeset `closes:` field it reads today. The trailer names and the verbs they claim are configuration; the engine names none, and a repository that declares no trailer behaves as before.

## Why

The maintainer asked why milestone statuses go stale when the engine is configured, relayed by central on 2026-12-09: "They shouldn't be allowed to go stale. That's what the record engine configuration is for." `status.delivery-agreement` reads only written evidence, so work that lands without anyone writing the evidence leaves the record behind: the missing piece is a claim source, not configuration. This is one of three opt-in features (`MILE-412` a claim source, `MILE-413` evidence from a commit, `MILE-414` a scheduled report); each repository turns them on in its own `.urzua/config.yaml`.

## Done means

- A configuration declaring a trailer key as a claim source makes `urzua check --base <ref>` report a commit on the range whose trailer names a record that the change does not move to a closing status, and a fixture repository with one such commit shows the finding.
- A configuration that declares no trailer source reads no commit messages, shown by the existing `claim.status-agreement` tests passing unchanged.
- The rule's level is configurable (`off`, `info`, `warn`, `error`) like any other rule, and `docs/reference/config.md` documents the declaration.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Filed `Planned`. **Why:** decision 2023 (org status page, 2026-12-09), the maintainer's answer: "a: file R1, R2, R3 as MILEs and build them; repos turn them on in config". | **structural** |
