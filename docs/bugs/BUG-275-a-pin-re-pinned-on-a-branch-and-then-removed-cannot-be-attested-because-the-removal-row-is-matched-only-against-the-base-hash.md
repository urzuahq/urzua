---
Stable-Id: 01M9HG00NKNFD1C0QYX575X7EZ
Status: Fixed
Found-in: "PR #840, waiving two MILE-200 items after the maintainer removed the adr and rfc type gates (2026-12-11)"
Realized-by: 'test:rust/crates/urzua-cli/tests/pin_rows_integration.rs#a_pin_re_pinned_on_the_branch_can_be_removed_or_moved@sha256:3a19141d00e6c4f50b0660ba20fa9efb536fb9d566213550eb157f09f46ea161'
Implements:
---
# 275 — A pin re-pinned on a branch and then removed cannot be attested, because the removal row is matched only against the base hash

## What was wrong

`diff.pin-changed-unattested` accepts a removed pin only when a "Pinned locator removed" row names
the hash the merge base held (`removed_ok` in `rust/crates/urzua-core/src/rules/pin_attestation.rs`
compares the row's hash with the base pin and nothing else). `urzua fix --pin --remove` writes the
hash the record holds now. When the same branch has already re-pinned that locator with an attested
`Re-baselined` row, the two never match: the removal is reported "removed with no row" however it is
attested, and no command writes a row the rule accepts. Observed on PR #840: MILE-200's
`code:.urzua/config.yaml#authority` was re-pinned `20482ebe80c5 -> bd91771bd420` on the branch, and
removing it with `urzua fix --pin --apply --remove '.urzua/config.yaml#authority'` still left the
finding. A changed pin follows the chain of rows (`moved`); a removed one does not.

## Why nothing caught it

The unit tests for removal (`added_moved_and_removed_pins_need_their_rows`,
`a_row_names_one_tier_so_the_other_tiers_copy_needs_its_own_observed_failing`) remove a pin the base
held unchanged; none re-pins it first in the same change.

## References

PR #840 kept the locator in MILE-200's `Realized-by` instead of removing it. MILE-200's item "This
repository declares `authority` for `adr` and `rfc` ..." is unmet since PR #840 removed those type
gates and waits on this fix: waiving it drops the item's pinned `code:.urzua/config.yaml#authority`
occurrence, which the base held at `20482ebe80c5` and the branch had re-pinned, so the removal cannot
be attested either.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-11 | Filed. **Why:** found on PR #840: a re-pinned locator could not be removed with an attested row, so MILE-200 kept it. | **substantive** |
> | 2027-01-02 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 1 locators pinned, 0 file-level, 1 scoped. Evidence: test:rust/crates/urzua-cli/tests/pin_rows_integration.rs#a_pin_re_pinned_on_the_branch_can_be_removed_or_moved@sha256:3a19141d00e6 Reason: this test re-pins and then removes or moves a pin on one branch **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2027-01-02 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by, evidence tier Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
