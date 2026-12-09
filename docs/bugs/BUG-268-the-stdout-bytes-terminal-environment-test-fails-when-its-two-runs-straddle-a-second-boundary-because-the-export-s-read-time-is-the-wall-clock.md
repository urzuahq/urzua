---
Stable-Id: 01M9CH485BNVNT5XHFACYG18VZ
Status: Fixed
Found-in: the CI run of pull request 764 on 2026-12-09, job "rust / test (ubuntu-latest, 2/3)", failing argv `["export", "--format", "json", "--no-text", "--no-checklist-items"]`
Realized-by: test:rust/crates/urzua-cli/tests/agent_cli_contract_integration.rs#stdout_is_the_same_bytes_with_and_without_a_terminal_like_environment@sha256:c53be4f151451ac9f43373a34a80facac674230b9c26143b9a86d0cfaae52466
Implements:
---
# 268 — The stdout-bytes terminal-environment test fails when its two runs straddle a second boundary because the export's read.time is the wall clock

## What was wrong

`stdout_is_the_same_bytes_with_and_without_a_terminal_like_environment` (`MILE-366`) runs each safe
command twice, once with a terminal-like environment and once without, and compares the stdout bytes.
`urzua export` writes `read.time` from the wall clock (`urzua_io::read_instant`), so when the two runs
straddle a second boundary the bytes differ and the test fails with no terminal-dependent output at
all. Observed in the CI run of pull request 764 on 2026-12-09. Reproduced locally: 8 runs of
`urzua export --format json --no-text --no-checklist-items` gave 4 distinct outputs differing only in
`"time"`; with a one-second sleep between the test's two runs it failed every time.

## Why nothing caught it

The comparison treated every byte of stdout as terminal-dependent, and `read.time` is not an input the
test controls. The two runs are spawned back to back, so most runs land in the same second and pass;
the failure shows only when a second boundary falls between them.

## References

The fix neutralises the exported `read.time` in the test, leaving the export's output contract and
every other byte of the comparison as they were. `golden_output_integration.rs` does the same for its
golden files.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-09 | Initial record, `Status: Open`. **Why:** found in pull request 764's CI and reproduced locally. | **structural** |
> | 2026-12-09 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: rust/crates/urzua-cli/tests/agent_cli_contract_integration.rs#stdout_is_the_same_bytes_with_and_without_a_terminal_like_environment@sha256:c53be4f15145 Reason: pin the test that now compares the two runs with the export's read.time neutralised **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-09 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by computes to Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
