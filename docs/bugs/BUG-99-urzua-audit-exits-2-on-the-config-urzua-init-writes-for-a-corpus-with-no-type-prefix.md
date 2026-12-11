---
Stable-Id: 01M30VE5PPB5TVTF85WW5BRH8H
Status: Fixed
Found-in: "Reviewing what the 0.4.0 population work did and did not fix; reproduced against a scratch repository built to the prefixless shape"
Realized-by: test:rust/crates/urzua-cli/tests/check_integration.rs#init_does_not_warn_about_an_undeclared_rule_set_and_check_runs_what_the_config_declares@sha256:f72c09152325bba22aad8d9fa7a1c2cbb635fd19477c9cb1ca0ab04c352b5cdc, test:rust/crates/urzua-cli/tests/audit_removed_integration.rs#audit_is_an_unknown_command_that_names_check@sha256:98f1c710f9142ef34cd20fb59030902135d56b49705be658f0bb86b7f8dad044
---
# 99 — urzua audit exits 2 on the config urzua init writes for a corpus with no type prefix

## What was wrong

On a corpus whose filenames carry no type prefix (`0001-alpha.md`, the shape `ADR-36` declined for
new records and every pre-adoption corpus may already use), the adopter's first two documented
commands are `urzua init` and `urzua audit`. The second exits 2 on the config the first just wrote.

Reproduced on a two-record scratch repository:

```text
$ urzua init      # writes .urzua/config.yaml, 18 rules
$ urzua audit
{
  "status": "not-run",
  "files_examined": 2,
  "records_read_by_any_rule": 0,
  "rules_executed": [
    { "rule": "pointer.resolution",                "status": "not-enabled" },
    { "rule": "relation.supersession-reciprocity", "status": "not-enabled" }
  ]
}
exit 2                       # `urzua check` on the same corpus exits 0
```

Exit 2 is `SPEC-1`'s "could not run" -- the same code a missing or unparseable config produces. The
adopter is told their setup is broken when nothing about it is.

## Why nothing caught it

**Every individual decision in the chain is correct**, which is why eleven review rounds passed over
it.

`init` omits five rules through `identity_dependent` (`init.rs:192`) because a corpus with no prefix
gives them no identity to read -- they would load, report `ran`, and examine nothing. Declining to
propose a rule that cannot fire is `BUG-61`'s fix and is right.

`audit` runs exactly two rules, `pointer.resolution` and `relation.supersession-reciprocity`. **Both
are in that list.** So on this corpus `audit` has no declared rule at all.

The gate then reports `not-run`, which is also right: no rule ran, and `BUG-77` established that a run
in which nothing ran has established nothing.

The defect is in the seam between the three. `audit` is the only command whose entire rule set -- two
rules -- can be legitimately declined in full, and nothing checks that composition. `check` has
eighteen rules and cannot reach this state, so every fixture exercising the gate exercised `check`.

The 0.4.0 verdict/disclosure split does not fix it either: the rules are `not-enabled` rather than
having run over an empty population, so `any_rule_looked` is false before and after.

## The cause is not the edge case

This was first written up as an empty-rule-set edge case, with three candidate patches: warn from
`init`, teach `audit` to tell "nothing declared for me" from "could not run", or broaden what `audit`
runs. All three patch a symptom.

The cause is that `audit` owns a rule set at all. It runs two rule functions `check` already runs,
over the same corpus, producing the same report shape and exit codes -- a read-only subset of another
command. `ADR-53` then made rules a declared, opt-in policy, at which point a hardcoded subset inside
the tool overrides the adopter's declaration. `BUG-42` is that contradiction surfacing once already;
`gated()` fixed the severity half and left the selection half.

`BUG-42`, `BUG-84` and this bug are three instances of the one root. `RFC-38` proposes retiring the
command rather than patching it a third time, at which point this closes without a separate fix.

If `RFC-38` is rejected, warning from `init` is the cheapest patch, and teaching `audit` to tell
"nothing declared for me" from "could not run" reopens `BUG-77` for one command, which would need
arguing rather than assuming.

## References

Fixed in `audit` and `check` (`ADR-79`, `MILE-190`): `audit` owns no rule set. It is an alias of `check` over the rules the configuration declares, so it cannot exit 2 on a configuration `check` accepts, and the regression test runs it on the config `init` writes for a prefixless corpus and shows its report equal to `check`'s. `init`'s `rule-applicability` notice about `audit`'s rule set is removed, since there is none. `SPEC-1`, `SPEC-2` and `SPEC-11` are updated.

- `BUG-61`, whose fix introduced `identity_dependent`.
- `BUG-70`, why the check is every-type rather than any-type.
- `BUG-77`, why a run with no rule reports `not-run`.
- `BUG-84`, the same collision reached from the other direction -- a guard that made `audit`
  unsatisfiable on `init`'s own config.
- `ADR-33`, `ADR-53`, `SPEC-11`.
- `MILE-51`, the adoption work whose corpus shape this is.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-04 | `Blocked-on: RFC-38` removed. **Why:** `RFC-38` is accepted, so nothing blocks the root fix; what remains is building it. | **substantive** |
> | 2026-11-04 | The root fix is now `RFC-38`'s implementation: `audit` becomes a `check` preset whose read-only rule set comes from config. `Status` is unchanged. **Why:** Maintainer decision, 2026-11-04. | **substantive** |
> | 2026-09-22 | Mitigated, not closed: `init` now emits a `rule-applicability` notice when its proposed config leaves `audit`'s entire rule set undeclared, so the adopter learns this before running `audit` rather than from its exit code. **Why:** the user asked to fix this before release; this record's own diagnosis says the root cause is `audit` owning a rule set at all (`RFC-38`), which stays undecided, so `Status` stays `Open` and `Blocked-on: RFC-38` stays -- this is exactly the "warning from `init` is the cheapest patch" option the previous entry already named, applied now rather than left for `RFC-38`'s resolution. `audit`'s own exit-code behavior is deliberately unchanged (`BUG-77`'s regression test still passes, and a new test asserts it stays that way alongside the new notice). | **substantive** |
> | 2026-09-23 | The exact reproduction above no longer reproduces, as an incidental side effect of an unrelated fix: `audit` (found by a separate code review to be silently using a lossy record index and never running `identity.collision`, unlike `check`) now also runs `identity.collision`, which -- unlike `pointer.resolution`/`relation.supersession-reciprocity` -- needs no declared prefix to judge a corpus meaningfully. On this bug's own scratch repro, `audit` now reports `status: ok`, exit 0, instead of `not-run`, exit 2. **`Status` stays `Open`**: this closes the specific reproduction, not the root cause -- `audit` still hardcodes which rules it runs rather than reading the adopter's own declaration, and a future rule addition to `audit` could reopen the same shape for a corpus with neither identity-dependent nor identity-independent rules declared. `RFC-38` remains the real fix. | **substantive** |
> | 2026-09-21 | Re-diagnosed and `Blocked-on: RFC-38` declared. **Why:** filed as an empty-rule-set edge case with three candidate patches. Examining why `audit` has a rule set at all showed the edge case is a symptom of a read-only subset command that outlived `ADR-53`, and that `BUG-42` and `BUG-84` share that root. A bug record that misdiagnoses its own cause is the artifact this project keeps finding in review; corrected before it shipped rather than after. | **substantive** |
> | 2026-09-21 | Filed, with a reproduction. **Why:** named during the 0.4.0 population planning as a live `BUG-84` variant "under investigation, to be filed separately" and then not filed, so it existed only in a plan document no rule reads. Reproduced before filing rather than carried forward on the original assertion. | **substantive** |
> | 2026-11-04 | Triage: reproduction closed, root cause still open; `Status` stays `Open`. On main, `urzua init` on a prefixless two-record corpus followed by `urzua audit` reports `findings-present`, exit 0, with `pointer.resolution` and `relation.supersession-reciprocity` `not-enabled` (`audit` runs `identity.collision` too, per the 2026-09-23 row). `audit` still owns a hardcoded rule set (`urzua --help` lists it as its own command), so `RFC-38`'s implementation, which folds it into `check`, is not built. **Why:** the record stays open until `audit` is a preset of `check`. | **substantive** |
> | 2026-11-05 | Fixed in #311 and closed. `audit` runs `check`'s engine over the configured rules with no rule set of its own (`ADR-79`), and the regression test shows it matching `check` on the config `init` writes for a prefixless corpus. **Why:** `ADR-79` (amended while Proposed): the alias closes the bug when it ships, not at removal. | **substantive** |
> | 2026-11-05 | `Regression-test` moved into `Realized-by` as 2 `test:` locators and the field retired (ADR-84). **Why:** ADR-84 makes `Realized-by` the one evidence field for every record type, so `status.delivery-agreement` can hold this record's `Status` to it. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/audit_fold_integration.rs#audit_on_the_config_init_writes_for_a_prefixless_corpus_matches_check` (lines 242-276) def396dd82be -> 35da1961a801. Reason: Read the diff of each pinned span since the old pin and the claim still holds. audit_fold_integration.rs#audit_on_the_config_init_writes_for_a_prefixless_corpus_matches_check: the test now runs init through the common::urzua() helper (stubbed gh) in place of Command::new(env!(CARGO_BIN_EXE_urzua)), same assertions. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-12-10 | `Realized-by` drops the deleted `audit_fold_integration.rs` locator and adds `audit_removed_integration.rs#audit_is_an_unknown_command_that_names_check`; `check_integration.rs#init_does_not_warn_about_audit_and_audit_runs_what_the_config_declares` stays and now runs `check` over the config `init` writes. **Why:** MILE-227 removes `urzua audit`; the regression the deleted test showed is held by `check`, which accepts that config. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/audit_removed_integration.rs#audit_is_an_unknown_command_that_names_check@sha256:98f1c710f914 Reason: Pinned the replacement evidence after reading each file: audit_removed_integration.rs (new; asserts audit is an unknown command that names check, a hook running audit is refused, describe and help list no audit); check_rules_selection_integration.rs (the check --rules and own-corpus tests of the deleted audit_fold_integration.rs with the audit assertions dropped, bodies otherwise unchanged); the renamed corpus-b case check-reports-one-sided-supersession.yaml (same corpus, invocation is check). **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/check_integration.rs#init_does_not_warn_about_audit_and_audit_runs_what_the_config_declares` (lines 1900-1939) 448bc69b976d -> 05dc2ae1145e. Reason: Read the diff of each re-pinned file against main since the old pin (MILE-227, `urzua audit` removed), and the claim each record makes about it still holds. check_integration.rs: the tests that ran `audit` now run `check` over the same fixtures with the same assertions (the audit-equals-check comparison and the `audit --help` test are dropped; test names, fixtures and the claims they pin unchanged). **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Pinned locator removed (attested by beauwilliams, identity: gh-verified, actor: agent): `test:rust/crates/urzua-cli/tests/audit_fold_integration.rs#audit_on_the_config_init_writes_for_a_prefixless_corpus_matches_check`@sha256:35da1961a8016dd9d92e1c87d3430e00f6c8fe907a7873819960b653d787ee39. Reason: Removed the pinned locator because MILE-227 removes `urzua audit`: the file or test it names is deleted or renamed, and its claim is carried by `check` (replacement evidence is pinned in this record or the item is waived under ADR-96 as superseded-by-decision (ADR-79) on the maintainer decision of 2026-12-10). **Why:** the evidence a claim rests on changed and a person or agent attested why, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Pin moved to another locator (attested by beauwilliams, identity: gh-verified, actor: agent): `test:rust/crates/urzua-cli/tests/check_integration.rs#init_does_not_warn_about_audit_and_audit_runs_what_the_config_declares`@sha256:448bc69b976d535ba17d1aa7a4b30cd70c45a3a172bbbc2acdb422f7014873fd -> `test:rust/crates/urzua-cli/tests/check_integration.rs#init_does_not_warn_about_an_undeclared_rule_set_and_check_runs_what_the_config_declares`@sha256:f72c09152325bba22aad8d9fa7a1c2cbb635fd19477c9cb1ca0ab04c352b5cdc. Reason: test renamed in the MILE-227 review fixes; only the function name, the fixture directory name and two local variables (audit_out, audit_stdout -> check_out, check_stdout) changed, no assertion changed **Why:** the evidence a claim rests on changed and a person or agent attested why, to be confirmed by a reviewer in the PR. | **evidence** |
