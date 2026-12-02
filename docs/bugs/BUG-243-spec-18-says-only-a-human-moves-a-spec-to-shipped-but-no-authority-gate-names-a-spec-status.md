---
Stable-Id: 01M8RBA9T3150DH8RD3R0C8CBV
Status: Fixed
Found-in: "Writing the MILE-382 record-lifecycle model: the agent gate modelled from ADR-89 and the real gate in rust/crates/urzua-cli/src/harness/gate.rs both let an agent move a spec from Accepted to Shipped, which SPEC-18's Status row says only a human does"
Realized-by:
---
# 243 — SPEC-18 says only a human moves a spec to Shipped, but no authority gate names a spec status

## What was wrong

`SPEC-18`'s `Status` row says "Only a human moves a spec to `Shipped`." Nothing enforces it.
`.urzua/config.yaml`'s `authority.gates` name statuses of the `adr` and `rfc` types only, as the
`ADR-89` amendment of 2026-11-06 lists them, so the agent gate in
`rust/crates/urzua-cli/src/harness/gate.rs` lets an agent's edit move a spec from `Accepted` to
`Shipped`, and `diff.decider-required` reports nothing for it in CI. The spec text and the
configuration disagree about who may make this move.

## Why nothing caught it

The sentence is prose with no mechanism behind it, and no check compares a type spec's statements
about who may move a record with the `authority` table. The `MILE-382` lifecycle model writes its
agent gate from `ADR-89`, which agrees with the configuration, so the model does not report it
either; it surfaced while reading `SPEC-18` to write the model's transition check.

Fixing it is a decision for the maintainer: add a gate on the `spec` type's `Shipped` status (a
change to `.urzua/config.yaml`, a protected path), or reword `SPEC-18` to match the configuration.

## Fix

`SPEC-18` `0.33` rewords the `Status` row: a spec reaches `Shipped` on its delivery evidence, with no
decider gate, as the `authority` table declares. No test applies to a prose correction; `WAIVER-0053`
records that under `docs-or-workflow-only`.

## References

- `SPEC-18`, the `Status` row.
- `ADR-89`, section 4 and its amendment of 2026-11-06 (which statuses this repository gates).
- `MILE-382`, the record-lifecycle model, which surfaced it.
- `WAIVER-0053`, why `Fixed` carries no `Realized-by` evidence.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Open`. **Why:** found while writing the `MILE-382` record-lifecycle model; the fix needs a maintainer decision between a `spec` gate and a `SPEC-18` rewording. | **structural** |
> | 2026-12-01 | `Status` set to `Fixed`: `SPEC-18` `0.33` rewords the `Status` row to match the configuration; `WAIVER-0053` covers the missing test evidence. **Why:** decision 636, answered "a: reword SPEC-18" by beauwilliams@github on 2026-12-01 (via: page): `Shipped` is a delivery fact with no decider gate. | **substantive** |
