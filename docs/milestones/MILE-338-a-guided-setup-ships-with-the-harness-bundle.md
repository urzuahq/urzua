---
Stable-Id: 01M7KSH0YBASNSJPQGWPJW2RCN
Status: Planned
Phase: '2'
Track: integrations
Blocked-on: "MILE-395, MILE-337, held: refile in agent-harness-kit and drop here"
Depends-on: MILE-395
Priority: P3
---
# 338 — A guided setup ships with the harness bundle

## What

Ship, from the harness bundle, a setup skill kept in one adapter-neutral source and rendered into each installed adapter's own skill or command format. It interviews the person adopting urzua and writes the configuration from tested blocks, so no agent writes keys from guesses.

## Why

`urzua init` proposes a configuration from what a repository already has; it does not ask what the person wants. The questions that turned out to matter in one adopting repository were never asked: which record types exist and how they nest; who may accept a decision; whether agents work in the repository and which guardrails to install; whether a finished record must cite evidence per check, and where evidence that cannot be committed goes; which fields have fixed values; what CI should block. Each answer maps to a block of configuration that exists and is tested. The generated drafting commands show the bundle can already carry agent-facing instructions per repository, and `MILE-280` plans to ship the harness as an agent plugin; the maintainer proposed, on 2026-11-17, that the tool supply skills that guide setup.

## Done means

- The harness bundle carries a setup skill that asks the person the questions above one at a time, in plain words with a recommendation, and writes only configuration blocks that a test in this repository loads and exercises, shown by a test that the skill source lists each question with a recommendation line and that every block it can write is such a block.
- The skill source names no agent product; each adapter's rendering is checked in CI against the source (`MILE-280`).
- The skill reads `urzua doctor`'s list of undeclared capabilities as its agenda and finishes by running `doctor` and `check`, so the skill and the tool cannot disagree about what is left.
- The skill is installable by one command whose download is verified by checksum or attestation the way the binary's is, and through `MILE-280`'s plugin once it exists; the command is documented in the adoption guide.
- A decision the person declines is written down as declined with their reason, not left unset.
- The skill holds no record type, status or field name of its own beyond the starter profiles `urzua init` already offers.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-17 | Initial record, `Status: Planned`. **Why:** Proposed on 2026-11-17 by the maintainer, relayed by an agent in an adopting repository: "I feel like we've missed a bunch of things during setup that we probably should have turned on. Is this a documentation issue?", with the proposal that the tool supply skills that "tell the agent all the things that you're missing ... like a guided setup with the user". | **structural** |
> | 2026-12-15 | `Blocked-on` set to hold this on `MILE-395`; `Status` unchanged. **Why:** the harness is moving to agent-harness-kit and new harness features in urzua are frozen except fixes (decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."); this item is refiled in the kit once it exists, then dropped here. | **structural** |
> | 2026-12-15 | `Blocked-on` rewritten to lead with `MILE-395`; `Status` unchanged. **Why:** the previous wording put prose before the ID, so the tool parsed no edge and the hold was invisible to `urzua graph` and `urzua roadmap` (filed as `BUG-290`). | **structural** |
> | 2026-12-15 | `Depends-on: MILE-395` added, `Blocked-on` explanation kept; `Status` unchanged. **Why:** this item only waits for the kit (refile there, or moot once the kit installs its own files), and `SPEC-6` puts a wait in `Depends-on`, so it leaves the ready set under the freeze on new harness features in urzua (decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."). | **structural** |
