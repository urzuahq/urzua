---
Stable-Id: 01M7KRB3T0BTMHFDCDQXWQJN5A
Status: InProgress
Phase: '1'
Track: discoverability
Blocked-on: null
Priority: P2
---
# 333 — An initialised type declares the fields its statuses imply

## What

Make the profiles `urzua init --types` writes consistent with themselves: a profile whose statuses include a replaced state declares the field that names the replaced record, as a reference to its own type, and every profile declares both reference lists.

## Why

On release 0.4.7 `urzua init --types adr,...` wrote a type whose statuses include a replaced state, with no field to name the record replaced and `known_fields: []`. The first replacement added that field to a record and failed `header.field-set-consistency`. Declaring it as a reference then produced `config.pointer-declaration-missing`, which asks for the companion list as well: a second round trip for one field. The messages were clear; the profile simply did not declare what its own statuses need.

## Done means

- Each profile that declares a replaced state declares the field naming the replaced record and the field naming the replacement, as references to the same type, declared as a relation pair that must be echoed, shown by a test that a first replacement in a freshly initialised repository checks clean. — evidence: test:rust/crates/urzua-cli/tests/init_greenfield_integration.rs#a_profile_that_can_be_superseded_declares_its_links_and_its_status@sha256:9dcb496f4baf62a051514de37216e7dc4fe70b3238d230ebc5d3ae2f31281a0c, test:rust/crates/urzua-cli/tests/init_greenfield_integration.rs#a_decision_is_superseded_end_to_end_in_a_fresh_repository@sha256:f341194a2cf2f016b2dfbe0fb62834368553ea742fb1d750b0790f1e6cd41584
- Each profile declares both reference lists, so adding a reference field produces no companion-declaration finding, shown by a test.
- A load-time notice names a type that declares a relation pair whose fields the type does not list among its known fields or references, for a hand-written configuration with the same gap.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-17 | Initial record, `Status: Planned`. **Why:** Reported on 2026-11-17 by an agent in an adopting repository on release 0.4.7, after it superseded one decision record with another, relayed at the maintainer's request. | **structural** |
> | 2026-12-23 | The first item is delivered, with `ADR-117` part 5: the `adr`, `rfc` and `prd` profiles declare both link fields, the pair and the status that means replaced, in the configuration and the template. The other two items are not touched, so `Status` is `InProgress`. **Why:** `ADR-117`: "`MILE-333`'s missing link fields in `urzua init` come with it, and its other items stay". | **structural** |
> | 2026-12-23 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 0 file-level, 2 scoped. Evidence: test:rust/crates/urzua-cli/tests/init_greenfield_integration.rs#a_profile_that_can_be_superseded_declares_its_links_and_its_status@sha256:9dcb496f4baf, test:rust/crates/urzua-cli/tests/init_greenfield_integration.rs#a_decision_is_superseded_end_to_end_in_a_fresh_repository@sha256:f341194a2cf2 Reason: First pins on the two init tests that show the link fields are declared and a first replacement checks clean **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
