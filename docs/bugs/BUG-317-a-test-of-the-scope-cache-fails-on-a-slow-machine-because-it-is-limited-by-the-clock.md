---
Stable-Id: 01MAM6FJ3DEQH50KS9ZBQQPVET
Status: Fixed
Found-in: 'two pushes on 2026-12-24 whose pre-push tests failed on a loaded machine and on a small one'
Realized-by: test:rust/crates/urzua-cli/src/scope_cache.rs#a_reader_racing_writers_only_ever_sees_a_whole_index@sha256:cbd8895b22764fb448e97d01a2d3a6a25e2fb451dd17cfb26a5374170d024424
Implements:
---
# 317 — A test of the scope cache fails on a slow machine because it is limited by the clock

## What was wrong

`a_reader_racing_writers_only_ever_sees_a_whole_index` gave its writers 60 seconds and failed when 200 reads of a large
index took longer. On a loaded or a small machine they do, so the test failed with nothing wrong and stopped two
pushes. The code it tests was not at fault.

## Why nothing caught it

CI's machines are fast enough. The first failure's name was lost, so it was blamed on load in general.

## The fix

The writers run until the reads are done, with no limit by the clock. Each read is compared with the texts the
writers write instead of being parsed, which asks more and takes under a second where it took nearly two minutes.

## References

- `MILE-398`: the scope cache.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-24 | Filed `Fixed`, citing the test itself. **Why:** it failed twice in one day on machines with other work. | **structural** |
> | 2026-12-24 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/src/scope_cache.rs#a_reader_racing_writers_only_ever_sees_a_whole_index@sha256:cbd8895b2276 Reason: the fix and its test, read and run on this branch **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
