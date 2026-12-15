---
Stable-Id: 01M9X7E18W7541HM3RWS9H2VGK
Status: Planned
Phase: '1'
Track: harness
Blocked-on: —
Implements: ADR-109, SPEC-24
Priority: P1
Target: 2026-12-17
---
# 431 — urzua judge: one read-only command returns the verdict on a proposed edit

## What

`urzua judge` reads one JSON judge query on stdin (`schema`, `query: "judge"`, `base`, `person`, `paths[{path, content}]`, plus `SPEC-24`'s request fields as urzua's own keys) and prints a judge report: `status`, `blocking`, `findings`, `examined` and a `verdict` of `kind` allow, ask or refuse with `bound`, `base`, `person`, `whom`, `why` and `reasons`, with `SPEC-24`'s verdict nested as `harness_verdict`. It is read-only and ships in 0.4.28.

## Why

The harness already runs `urzua harness run` as a separate process, so the process boundary exists; what is missing is a stable, discoverable command the kit and garita can call instead of the harness subcommands. `MILE-392` makes the harness reach urzua only as a process and cannot start until this command exists. garita's judge query already shipped in garita 0.4.0 and calls `urzua check --stdin-path` today; it still needs this command to get the verdict and `MILE-391`'s needs-finding.

The maintainer, decision 3885: "Yes, I'm okay with that ... Let's pull the harness kit out. Let's do it. I authorize that. All right, everything sounds good. I'm good with these things."

## Done means

- `urzua judge` with a valid judge query on stdin prints a report carrying `status`, `blocking`, `findings`, `examined` and a `verdict` with `kind`, `bound`, `base`, `person`, `whom`, `why` and `reasons`, with `SPEC-24`'s verdict under `harness_verdict`; a schema test pins the shape.
- `base: null` judges the working tree; a full sha judges against that commit as `check --stdin-path --at` does (`MILE-399`); a binary test covers each.
- The exit code is 0 for allow, 1 for ask or refuse and 2 for not-run, each shown by a binary test.
- `urzua describe` lists `judge` with `profile: gate`, `safe` and `stdin: json`, shown by a test of the `describe` output.
- A request that asks for an override is refused and writes nothing, so the command stays read-only; a test plants one and asserts the refusal and an unchanged work tree.
- Run over this repository's own corpus, `urzua judge` and `urzua harness run edit` return the same verdict for the captured edit payloads in the harness tests.
- The report's `findings` include `MILE-391`'s `status.decider-group-needed` for a gated move, shown by a test that judges one.
- The `0.4.28` changeset names the command.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-15 | Initial record, `Status: Planned`. **Why:** filed from the harness extraction plan of 2026-12-15 (phase 0b), approved in decision 3885 (quoted above); `MILE-392` and `MILE-395` wait on it; planned work, not built. | **structural** |
