---
Stable-Id: 01M36MCH8GCXW17X4JCZ3X4C4K
Status: Fixed
Found-in: "A /code-review v0.3.0...main pass, round 22"
Realized-by: test:rust/crates/urzua-core/src/rules/embodiment.rs#a_comma_inside_a_locator_path_is_part_of_the_path_observed_failing@sha256:1cfff64ae09c86c8f2f051b4df93e93728608c049f6f0e404dd40d12aa1b5f39, test:rust/crates/urzua-core/src/rules/embodiment.rs#a_comma_followed_by_a_category_prefix_separates_entries@sha256:46445d2683577618be7663125e5460c7d0204565d8939d016639fd720d4980fd, test:rust/crates/urzua-core/src/rules/embodiment.rs#a_comma_followed_by_an_unknown_prefix_starts_its_own_entry@sha256:5f3fd25b49a7f339814414577a0246fdc9a472c713496793c3b3e5ca18c79d9a
---
# 129 — parse_realized_by truncates a locator path at a literal comma before checking for the category delimiter

## What was wrong

`parse_realized_by` (`rules.rs`) splits a `Realized-by` field's value on `,` first, then splits each
resulting segment on `:` to find its category (`spec`/`code`/`test`) and locator path:

```rust
for segment in value.split(',') {
    let segment = segment.trim();
    let Some((prefix, locator)) = segment.split_once(':') else {
        continue;
    };
    ...
}
```

A locator path containing a literal comma is silently truncated. For
`Realized-by: code:src/weird,name.rs`, `split(',')` yields `["code:src/weird", "name.rs"]`. The first
segment parses to category `code`, locator `src/weird` (missing `,name.rs`). The second segment,
`"name.rs"`, has no `:`, so it hits the `continue` and is silently dropped -- no error, no finding,
just a truncated path that either fails a "not in the working tree" check for the wrong reason, or
happens to exist and gets validated as the wrong file with no sign that truncation occurred.

## Why nothing caught it

`ADR-18`/`ADR-32` deliberately kept the `Realized-by` format "flat and simple" -- a comma-separated
list of `category:path` pairs -- but neither decision addresses what happens when a locator path
itself contains the list's own delimiter. Every real `Realized-by` value in this repository's own
corpus uses paths without commas, so the ambiguity has never been exercised here, and no test used a
comma-bearing path.

## Decision (2026-11-05)

The maintainer decided the policy on 2026-11-05: a comma separates entries only when it is followed by a
category prefix (`spec:`, `code:`, `test:`, the declared evidence categories). Any other comma is part of
the path. No escaping or quoting is added and the format stays flat. The options the record weighed:

- Reject a locator path containing a comma at parse time (simplest, but silently narrows what a
  locator can name -- a comma is a legal filename character on most filesystems, however rare in
  practice).
- Add an escaping or quoting convention (matches free-form CSV-like formats, but complicates the
  "flat and simple" format `ADR-18` explicitly chose, and needs its own decision on syntax).
- Change the field's delimiter entirely (a breaking format change, the same class of decision
  `ADR-54` already made once for this file format's schema version).

Fixed in `locator.rs`: one splitter, `realized_by_entries`, now serves `parse_realized_by` and
`realized_by_locators`, the two readers of the field. One shape stays ambiguous by construction: a path that itself contains
`,<category>:` (for example `src/a,test:b.rs`) reads as two entries. A comma followed by text that is not a
category prefix now stays in the path, so a mistyped category (`code:a.rs, docs:b.md`) yields a locator
naming nothing, which `embodiment.locator-exists` reports instead of the entry vanishing.

## References

- `ADR-18` -- the decision that kept `Realized-by`'s format "flat and simple," which this bug's
  ambiguity is a gap in, not a violation of.
- `ADR-32` -- reaffirms the same flat format for drift detection.
- `BUG-85` -- the prior "an edge case in this exact field's parsing was never exercised" shape, for
  symlink handling in `claim_paths` rather than `parse_realized_by`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-23 | Filed. **Why:** found by a full-release code review; verified by tracing the exact split logic against the failure scenario. Left `Status: Open` -- the fix needs a delimiter/escaping decision this record deliberately doesn't make on its own. | **substantive** |
> | 2026-11-04 | Triage: still reproduces on main; `Status` stays `Open`. `parse_realized_by` (`rules/embodiment.rs`) still splits on `,` before `:`, so `Realized-by: code:src/weird,name.rs` yields the locator `src/weird` and silently drops `name.rs`. **Why:** the escaping or rejection policy is the open decision the record names. | **substantive** |
> | 2026-11-05 | Fixed. **Why:** maintainer decision 2026-11-05: a comma separates `Realized-by` entries only when a category prefix follows it; otherwise it is part of the path. `SPEC-2` states the rule. | **substantive** |
> | 2026-11-05 | `Regression-test` moved into `Realized-by` as 3 `test:` locators and the field retired (ADR-84). **Why:** ADR-84 makes `Realized-by` the one evidence field for every record type, so `status.delivery-agreement` can hold this record's `Status` to it. | **structural** |
> | 2026-12-09 | Pin moved to another locator (attested by beauwilliams, identity: gh-verified, actor: agent): `rust/crates/urzua-core/src/rules/embodiment.rs#a_comma_followed_by_an_unknown_prefix_stays_in_the_path`@sha256:06258ff68ac235daebde360d91ec758ad316593d4a99486913f304d76fdaeade -> `rust/crates/urzua-core/src/rules/embodiment.rs#a_comma_followed_by_an_unknown_prefix_starts_its_own_entry`@sha256:5f3fd25b49a7f339814414577a0246fdc9a472c713496793c3b3e5ca18c79d9a. Reason: MILE-405 (ADR-111 item 3) makes any lowercase name followed by ':' start a Realized-by entry, so the old test's assertion (an unknown prefix stays in the previous path) is replaced by one asserting it starts its own entry that embodiment.locator-exists reports; a comma followed by anything else still belongs to the path, which the renamed test also asserts **Why:** the evidence a claim rests on changed and a person or agent attested why, to be confirmed by a reviewer in the PR. | **evidence** |
