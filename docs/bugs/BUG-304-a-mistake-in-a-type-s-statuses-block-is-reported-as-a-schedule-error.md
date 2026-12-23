---
Stable-Id: 01MAHRZ8H75S7FAXBY0MQQA4WG
Status: Fixed
Found-in: 'running urzua 0.5.0 on a configuration that uses a `statuses` key added after it'
Realized-by: code:rust/crates/urzua-core/src/config.rs#parse_with_document_models@sha256:841eab10d9e281e6f001f0a561e89eade16bfd96ac93ee0104901184c0c79fc7, test:rust/crates/urzua-cli/tests/schedule_priority_integration.rs#an_unreadable_statuses_block_is_named_not_the_schedule_that_reads_it@sha256:ec24e31cbab0eaa52a55e8e4f710728ad0df89b6cb4ce43f0369916a5ccc07a2
Implements:
---
# 304 — A mistake in a type's statuses block is reported as a schedule error

## What was wrong

When a type's `statuses` block did not parse and the type declared `schedule.require_priority`, `urzua check`
and `urzua doctor` refused the configuration with: "record type 'milestone' declares an invalid `schedule`:
`require_priority` lists 'Planned', which is not in the type's `statuses.values`". The value was there. The
real mistake, an unknown key or a mistyped value under `statuses`, was never named.

An older urzua reading a configuration that uses a newer `statuses` key says the same, so the reader looks for
a mistake in a correct `schedule` and not for a newer release.

`config.rs` checked every type's `schedule` before its `statuses`. The schedule check reads the parsed
statuses, and a block that does not parse gives it none, so every listed status looked undeclared.

## Why nothing caught it

The tests of each block break that block alone, in a configuration where the other is valid or absent.

## The fix

`statuses` is checked first, so its own error is the one reported.

## References

- `rust/crates/urzua-core/src/config.rs`: the order of the two checks.
- `rust/crates/urzua-core/src/schedule.rs`, `validate_priority_rules`: the check that reads the statuses.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-23 | Filed `Fixed`, with its test in `Realized-by`. **Why:** found when urzua 0.5.0 read this repository's configuration with a `statuses` key newer than that release. | **structural** |
> | 2026-12-23 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: code:rust/crates/urzua-core/src/config.rs#parse_with_document_models@sha256:841eab10d9e2 Reason: parse_with_document_models checks statuses before schedule; the test fails on the previous order **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
