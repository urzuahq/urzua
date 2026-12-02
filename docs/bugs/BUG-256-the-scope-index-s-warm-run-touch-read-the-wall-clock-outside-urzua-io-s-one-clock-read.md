---
Stable-Id: 01M8W38DM06Q7D87EDPZGQMKWP
Status: Fixed
Found-in: "CI on pull request 712 (MILE-398) at c082f722, 2026-12-02: as_of_integration the_wall_clock_is_read_in_one_place"
Realized-by: test:rust/crates/urzua-cli/tests/as_of_integration.rs#the_wall_clock_is_read_in_one_place@sha256:5ddaa96f8b905559765bd8f5211190680916b8b3a7ad4260b63c2f65a406c46e
---
# 256 — The scope index's warm-run touch read the wall clock outside urzua-io's one clock read

## What was wrong

`scope_cache.rs` marks a warm scope index as recently used by setting its modified time when a
run adds no entry (MILE-398, so `prune` keeps the most recently used builds). It took that time
from `std::time::SystemTime::now()` in `urzua-cli`, a second production read of the wall clock.
Every clock read is meant to go through `urzua-io` (`Date::wall_now`), so `--as-of` and the
evaluation clock stay the only sources of time. The defect never reached `main`: CI on #712 at
`c082f722` failed `the_wall_clock_is_read_in_one_place`, and the touch now takes its time from
`urzua_io::real_elapsed_since(UNIX_EPOCH)`, the read urzua-io already exports for file ages.

## Why nothing caught it

The narrow test run before that commit covered the scope cache, the stdin checks and the harness,
not `as_of_integration`, which scans every crate's source for clock reads. The test did its job
in CI; the gap was the local run's choice of tests.

## References

- `rust/crates/urzua-cli/tests/as_of_integration.rs#the_wall_clock_is_read_in_one_place`: red on
  `c082f722` (two clock reads, `scope_cache.rs:89` and urzua-io's), green after the fix.
- `rust/crates/urzua-cli/src/scope_cache.rs` (`ScopeCache::close`); `MILE-398`; pull request 712.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-02 | Initial record, `Status: Fixed`. **Why:** found by CI on pull request 712 before it merged and fixed in the same pull request; `Realized-by` names the test that went red on it. | **structural** |
> | 2026-12-02 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-cli/tests/as_of_integration.rs#the_wall_clock_is_read_in_one_place@sha256:5ddaa96f8b90 Reason: first pin: the test that went red on c082f722's second wall-clock read **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
