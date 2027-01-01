---
Stable-Id: 01MAM6FKMZDNX0CV9X0JPPFQXD
Status: Done
Phase: '1'
Track: discoverability
Priority: P2
Target: 2027-01-08
Implements:
Blocked-on: null
---
# 442 — A newcomer's first waiver, first gate and first pull request work

## What

The steps a newcomer takes right after `urzua init` work, or say what to do next: draft a waiver for what cannot be
fixed today, gate who may accept a record, and merge the pull request that brings urzua in.

## Why

A setup run on urzua 0.5.1 stopped at each; all three were reproduced on 2026-12-24.

| Step | What happens | Judged |
|---|---|---|
| `urzua waive --from-report`, as `docs/reference/adopt.md` advises | "unrecognized record type 'waiver'", no next step. `init` writes no waiver type, and `init --types` has no built-in one | a gap: the guide sends the reader to a refusal |
| A gate on accepting an existing record | refused at load: "the type 'adr' declares no statuses, so `to` can name none". `init` does not infer statuses from the records | the refusal is right, since the gate would hold nothing; what is missing is the statuses, which `init` has just read |
| The pull request that adds the configuration, opened by someone outside its decider group | `diff.decider-required` fails: the base has no table, so the pull request's own is used (`ADR-89`), and the new configuration is a gated path | by design: who may decide is being set, and a decider has to agree. The guide does not say so, nor that an approval counts only when `authority.evidence` lists `pr-approver` |

A second run, on a real GitHub repository, went further and found two ways a broken record still gets in:

| Step | What happens | Judged |
|---|---|---|
| `urzua init --types` in a repository with no records, then the guide's "errors block" | almost every rule is written as `warn`, so a broken record passes until each rule is raised by hand | a gap: `warn` spares an adopter's old records, and here there are none |
| The gate fails on a pull request | it can be merged anyway, because the check is not required in the host's settings, and nothing says so | a gap: `doctor` makes no network call and cannot read that setting, but it can say that it matters and how to look |

## Done means

- `urzua init --types` has a built-in `waiver` profile with its template, and a repository that adds it drafts, fills in and applies a waiver that `check` honours; shown by a test. — evidence: test:rust/crates/urzua-cli/tests/first_waiver_integration.rs@sha256:a9914873e8c8db36a4bfc08ed0c7f6f3326fdda59169df2f395e1d7da57e027b
- `urzua waive --from-report` in a repository with no waiver type names the command that adds one as `next_action`, and `urzua init` says in a notice that it wrote none; shown by a test for each. — evidence: test:rust/crates/urzua-cli/tests/first_waiver_integration.rs@sha256:a9914873e8c8db36a4bfc08ed0c7f6f3326fdda59169df2f395e1d7da57e027b
- `urzua init` on existing records proposes `statuses.values` from the statuses it read, says which records have none, and leaves which of them mean accepted to the person; shown by a test, with one over records whose statuses disagree in spelling. — evidence: test:rust/crates/urzua-cli/tests/init_statuses_integration.rs@sha256:20acfaea34f825b34a5378b07fccffa523716f60dced7272b24295d66820e419
- The refusal of a gate on a type with no statuses names the key to add and the values the records use; shown by a test. — evidence: test:rust/crates/urzua-cli/tests/gate_without_statuses_integration.rs@sha256:94c8da09a2957344ced003beafacc88e808f498b34be8bc0d0d0222a0e81f990
- `docs/reference/adopt.md` says how the pull request that adopts urzua passes: a decider opens it, or approves it with `pr-approver` in `authority.evidence`, or the gates come in a second pull request. — evidence: code:docs/reference/adopt.md@sha256:8fd106d76a5584158e4c1ee1ca144a15d0ba71b927d45d8ee79063cc302d2c49
- `urzua init --types` in a repository with no records writes the rules that find a broken record as `error`, and leaves at `warn` those that only advise; adopting existing records still proposes `warn`. Shown by a test that takes a fresh repository, breaks a record in each way those rules cover, and sees `check` exit 1. — evidence: test:rust/crates/urzua-cli/tests/init_rule_levels_integration.rs@sha256:a72330d0b187875918a9dc76db3d725c472d706775db02a2890db1c3a7fb3089
- `urzua doctor`, where the configuration has a rule that can fail the run, says in a notice that a failing gate stops a merge only when the host requires that check, and that urzua cannot see the setting; `docs/reference/ci.md` gives the command that reads it on GitHub. Shown by a test for the notice. — evidence: test:rust/crates/urzua-cli/tests/doctor_required_check_integration.rs@sha256:86c583a4e5e207268476112635c50be96bee98863eb640d9db8a62e8099c8d6c, code:docs/reference/ci.md@sha256:4562f7ec47d12dab23b6a3a6851eb9650c816e5603cf6f029413f5aca217c59e

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-24 | Initial record, `Status: Planned`, with release R3's target. **Why:** a setup run on 0.5.1 stopped at each of the three steps. Its fourth finding is `BUG-316`, and records with no header are `MILE-441`. Priority and target are the filing agent's, for the maintainer to change. | **structural** |
> | 2026-12-24 | Added two items to **Done means** and their findings to **Why**: rule levels in a repository with no records, and a gate whose check the host does not require. **Why:** the first setup run on a real GitHub repository let a broken record through both ways. | **substantive** |
> | 2027-01-01 | `Status: Done`, with the evidence of each item. **Why:** the pull request that carries this row delivers all seven; the items' text is unchanged. | **structural** |
> | 2027-01-01 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 7 locators pinned, 7 file-level, 0 scoped. Evidence: test:rust/crates/urzua-cli/tests/first_waiver_integration.rs@sha256:f6ce7d918514, test:rust/crates/urzua-cli/tests/init_statuses_integration.rs@sha256:afd958c25771, test:rust/crates/urzua-cli/tests/gate_without_statuses_integration.rs@sha256:9b2afa52c9b4, code:docs/reference/adopt.md@sha256:ad2d81fe5cb4, test:rust/crates/urzua-cli/tests/init_rule_levels_integration.rs@sha256:a72330d0b187, test:rust/crates/urzua-cli/tests/doctor_required_check_integration.rs@sha256:86c583a4e5e2, code:docs/reference/ci.md@sha256:430451b20c11 Reason: each test failed on the build before this change and passes on it; the two pages were read against the output of the commands they describe **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/init_statuses_integration.rs` afd958c25771 -> 20acfaea34f8, `rust/crates/urzua-cli/tests/gate_without_statuses_integration.rs` 9b2afa52c9b4 -> 94c8da09a295, `docs/reference/adopt.md` ad2d81fe5cb4 -> ae2f05a40834. Reason: each of the two test files gains a test, seen failing first, that a record which could not be read is not counted as stating no status; adopt.md names those records. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/first_waiver_integration.rs` f6ce7d918514 -> 6d98eb44090b, `docs/reference/adopt.md` ae2f05a40834 -> 8fd106d76a55. Reason: first_waiver_integration.rs: tests added for what init refuses, for checking every file before writing one, and for the notice when nothing blocks, none removed; adopt.md: says why the first waive run after adopting drafts nothing. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `docs/reference/ci.md` 430451b20c11 -> 4562f7ec47d1. Reason: ci.md: main describes the hook's compact report; the required-check section is unchanged. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/first_waiver_integration.rs` 6d98eb44090b -> 6c93700d793f. Reason: first_waiver_integration.rs: two tests added, for the gates of both configurations when a type is added under --config and for a dry run over a gated configuration, none removed. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2027-01-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/first_waiver_integration.rs` 6c93700d793f -> a9914873e8c8. Reason: first_waiver_integration.rs: three tests added, for a dry run refused where the real run is in every mode, for the missing files named, and for an adopting dry run that gives the refusal, none removed. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
