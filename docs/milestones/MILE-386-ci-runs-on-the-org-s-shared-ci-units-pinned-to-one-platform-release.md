---
Stable-Id: 01M8RCPEAQZN728BGHKCV8NHEF
Status: Planned
Phase: '1'
Track: release-process
Blocked-on: —
Depends-on: MILE-369
Priority: P3
---
# 386 — CI runs on the org's shared CI units, pinned to one platform release

## What

This repository's CI uses the org's shared CI units, pinned to one release of the public platform repository, in place of its own copies of each piece. The pieces are the aggregate gate, the changeset gate, workflow lint and the tool installs, with the agent CLI contract's conformance job (`MILE-369`) as the third change. It arrives in three changes to protected paths, each merged by the maintainer.

## Why

The aggregate gate, the tool-pin checks and the install actions each existed here as a local copy that had to be kept in step by hand. `SPEC-20` 0.28 documents the shared units. The adoption was asked for by the maintainer on 2026-11-28 as three patches, relayed through the org orchestrator, and until this record nothing in the repository tracked it as one piece of work.

## Done means

- The workflows pass the org's workflow lint (#676), and a `workflow-lint` job runs it on every pull request under the `ci` aggregate (#680).
- The aggregate `ci` check, the changeset gate and the knope, nextest, cargo-deny and cargo-machete installs run the shared units at one pinned release, and the local copies and their pin tests are deleted — #680.
- The contract's conformance runner runs against the built binary as part of the required gate, as `MILE-369` states.
- `SPEC-20` names each shared unit and the pinned release, with a revision row per change.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer asked on 2026-12-01, relayed through the org orchestrator, for every piece of work given to this repository to be written down as a record; this one had none. | **structural** |
> | 2026-12-01 | The sources in the maintainer's own words. The adoption: status page decision 135, "Should urzua adopt platform's shared CI?", answered "yes, after the current queue" by beauwilliams@github on 2026-11-28T23:42Z (via: page). The record itself: the maintainer, relayed verbatim by the org orchestrator on 2026-12-01 from a voice transcript: "So all the work that I've given to you, we should be writing milestone tickets, right? And so those should be going into each repo where it's got it right." | **structural** |
