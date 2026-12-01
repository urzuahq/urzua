---
Stable-Id: 01M8RCPEAQZN728BGHKCV8NHEF
Status: Planned
Phase: '1'
Track: release-process
Blocked-on: —
Depends-on: MILE-369
---
# 386 — CI runs on the org's shared CI units, pinned to one platform release

## What

This repository's CI uses the org's shared CI units, pinned to one release of the public platform repository, in place of its own copies of each piece. The pieces are the aggregate gate, the changeset gate, workflow lint, the tool installs, and the agent CLI contract's conformance job. It arrives in three changes to protected paths, each made by the maintainer.

## Why

The aggregate gate, the tool-pin checks and the install actions each existed here as a local copy that had to be kept in step by hand. `SPEC-20` 0.28 documents the shared units. The adoption was asked for by the maintainer on 2026-11-28 as three patches, relayed through the org orchestrator, and until this record nothing in the repository tracked it as one piece of work.

## Done means

- Workflow lint runs on every pull request and the workflows pass it — #676.
- The aggregate `ci` check, the changeset gate and the knope, nextest, cargo-deny and cargo-machete installs run the shared units at one pinned release, and the local copies and their pin tests are deleted — #680.
- The contract's conformance job runs the shared runner against the built binary as part of the required gate (`MILE-369`).
- `SPEC-20` names each shared unit and the pinned release, with a revision row per change.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Planned`. **Why:** the maintainer asked on 2026-12-01, relayed through the org orchestrator, for every piece of work given to this repository to be written down as a record; this one had none. | **structural** |
