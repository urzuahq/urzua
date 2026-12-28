---
Stable-Id: 01MAWCNBECGV8RWP1D55J0BQB0
Status: Done
Phase: '1'
Track: code-health
Priority: P2
Implements: ADR-109
Blocked-on: —
---
# 445 — urzua judge runs the check once for one record edit, and an edit's checks share one loaded corpus

## What

`urzua judge` runs the check of a proposed record once, and gives both the verdict and the findings from it. The
checks that one edit needs, of the record as proposed and as it is now, share one loaded corpus, in `urzua judge` and
in the editor hook.

## Why

`urzua judge` ran the same check twice: once inside the editor hook's verdict and once more, as `check --stdin-path`,
for the findings. A refused edit cost a third, because the hook also checks the record as it is now to see what the
edit introduced. The agent harness kit calls `urzua judge` on every edit (`ADR-109`), so it took about twice as long as
urzua's own hook. Each check also loaded every record again, and the note on the parent record's state loaded them
once more.

Medians of 15 runs each on this repository's own records at e2b8d5db, before and after in alternation on one 24-core
machine that was also doing other work (load average 11.4 at the start, 7.7 at the end). The kit is release 0.1 with
each build of urzua first on `PATH`.

| Edit | Command | Before | After |
|---|---|---|---|
| allowed | `urzua judge` | 2.63 s | 1.28 s |
| allowed | the kit's hook | 2.55 s | 1.37 s |
| allowed | urzua's hook | 1.39 s | 1.31 s |
| refused | `urzua judge` | 3.81 s | 2.46 s |
| refused | the kit's hook | 3.85 s | 2.59 s |
| refused | urzua's hook | 2.68 s | 2.56 s |
| no record | `urzua judge` | 0.21 s | 0.14 s |
| no record | the kit's hook | 0.22 s | 0.15 s |
| no record | urzua's hook | 0.14 s | 0.14 s |

A profile of one check, 1.33 s in all, says why the shared corpus gives less than the single run: loading the records
is 0.16 s, reading what the rules are handed 0.36 s and the rules 0.79 s.

## Done means

- `urzua judge` on one plain record edit with a null `base` runs the check once and loads the corpus once, counted and not timed. — evidence: test:rust/crates/urzua-cli/tests/judge_integration.rs#one_plain_record_edit_is_checked_once@sha256:9749abf9a1eed9d757aeb091a96fe3d2803760d6aaa26930b283d6d963d8d758
- A refused edit runs two checks, of the record as proposed and as it is now, over one loaded corpus, and a path no record type governs loads the corpus once. — evidence: test:rust/crates/urzua-cli/tests/judge_integration.rs#a_refused_edit_is_checked_twice_over_one_loaded_corpus@sha256:2dabfdb4f6ea3a869da3efb40e0658f7b3727fadce84ac2d4b2cb66a125c3020
- Where the findings are asked something else than the verdict, as under a commit `base` or through a link the verdict follows, the second check still runs. — evidence: test:rust/crates/urzua-cli/tests/judge_integration.rs#a_check_asked_something_else_is_a_run_of_its_own@sha256:f7031ba334fa458f1cc0f2948ddac487824d197951091e7b697a107bb53b85ed
- The verdict of `urzua judge` is still the one `urzua harness run edit` gives on this repository. — evidence: test:rust/crates/urzua-cli/tests/judge_integration.rs#judge_and_harness_run_edit_agree_on_this_repository@sha256:e20ba901dc4f72c4b5e75236026e5c16eec6638bd49b2ea6c23d8673f4762d1a

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-27 | Initial record. Filed with the change that delivers it; no earlier record covered the speed of `urzua judge` (`MILE-398` and `MILE-407` are about one `check --stdin-path`). The two counting tests fail on the code before it: a plain edit gave 2 checks and 2 loads where 1 and 1 are asked, a refused one 3 and 3 where 2 and 1 are asked. The build before and the build after gave the same exit code and the same output, byte for byte but for random names, on 1382 runs made from the 384 captured payloads of the agent harness kit (urzua's hook, the kit's hook and `urzua judge` with a null and a commit `base`) and on 715 runs over this repository's own records. **Why:** the kit takes over from urzua's own hook, and an edit should not take longer for it. | **structural** |
> | 2026-12-27 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 4 locators pinned, 0 file-level, 4 scoped. Evidence: test:rust/crates/urzua-cli/tests/judge_integration.rs#one_plain_record_edit_is_checked_once@sha256:9749abf9a1ee, test:rust/crates/urzua-cli/tests/judge_integration.rs#a_refused_edit_is_checked_twice_over_one_loaded_corpus@sha256:2dabfdb4f6ea, test:rust/crates/urzua-cli/tests/judge_integration.rs#a_check_asked_something_else_is_a_run_of_its_own@sha256:f7031ba334fa, test:rust/crates/urzua-cli/tests/judge_integration.rs#judge_and_harness_run_edit_agree_on_this_repository@sha256:e20ba901dc4f Reason: the counting tests this change adds, seen failing on the code before it, and the parity test on this repository **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-27 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (4 of 4 items resolved), lowest evidence tier Verified` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
