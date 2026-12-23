---
Stable-Id: 01MAHWKD306P45M8YPA99ENA2M
Status: Done
Phase: '1'
Track: schema-governance
Priority: P2
Implements: ADR-117
Blocked-on:
---
# 440 — A type declares its superseded status and check holds it to the supersession links

## What

The checking half of `ADR-117`: a record type names the status that means replaced (`statuses.superseded`),
`urzua check` reports a record whose status and supersession links disagree, a proposal's one-sided link stops
being an error, and `urzua doctor` suggests the key. The `urzua supersede` command (`ADR-117` part 2, `MILE-43`)
and what `urzua init` writes (part 5, `MILE-333`) are not in it.

## Why

The maintainer's decision 4618 (2026-12-22): "Yes, we should add superseded. It absolutely needs to be in there.
We need to be able to supersede decisions. I approve that. I ask for it." Before this, a replaced decision that
still read `Accepted`, and one that read `Superseded` and named no replacement, both passed `check`, and a proposal
that named what it would replace was an error. `MILE-332` found the first case from an adopter's report and proposed
an option on `pointer.target-status`; `ADR-117` answers it with this rule instead.

## Done means

- `statuses.superseded` loads per type, and is refused at load, naming the key, when the status is not in `values` or the type declares no supersession link field. — evidence: test:rust/crates/urzua-core/src/status_model.rs#a_superseded_status_is_declared_and_its_type_has_a_link_field@sha256:fca960fa92d9ac73b798edfe8836bd152a3f68ffdb478d9d12979bb0e82b245b
- `relation.supersession-status` reports an accepted record whose replacement is accepted or itself superseded, on the old side with two link fields, and once with both repairs with one two-way field; it does not report one whose replacement is a proposal, rejected or retired. — evidence: code:rust/crates/urzua-core/src/rules/supersession_status.rs#supersession_status@sha256:a6917358e9b22fdd627cc26074ab99d138f8a732878a9d8f10d1cfe861472045, test:rust/crates/urzua-core/src/rules/supersession_status.rs#an_accepted_record_with_an_accepted_replacement_is_reported_on_the_old_side@sha256:d98f1cb562ad1dfc409bf7f22abac6e9686c1f2a64096dfe48e515a8a39223c1, test:rust/crates/urzua-core/src/rules/supersession_status.rs#a_superseded_replacement_still_replaced_the_accepted_record@sha256:a7552a655a08fd8fb9fea76e408db55e88f313feb679a70df3c0690b1124d897, test:rust/crates/urzua-core/src/rules/supersession_status.rs#a_two_way_field_reports_both_accepted_once_with_both_repairs@sha256:6d07d1452ae5ec0243f177cff2479493895a120c5bad59446cab56b981c31203, test:rust/crates/urzua-core/src/rules/supersession_status.rs#a_replacement_that_is_no_longer_or_not_yet_accepted_leaves_the_old_record_standing@sha256:12279888d2c7d62b63a9bfe2f9928ee38c3f34cbcf5ede655dec413277551ad9
- The same rule reports a superseded record whose links lead to no replacement, follows a chain to its end, ends on a cycle, and links records of different types only where the configuration allows it. — evidence: test:rust/crates/urzua-core/src/rules/supersession_status.rs#a_superseded_record_needs_a_replacement_that_was_accepted@sha256:67b08235092cc1a1cc276707f3f73b54dd377eb2608d6979f351530c784f2d2a, test:rust/crates/urzua-core/src/rules/supersession_status.rs#a_chain_is_followed_to_its_end@sha256:9999598440d6ca11e3eec400a4366808db5bd545730c34ffbd1bb8c264b16aed, test:rust/crates/urzua-core/src/rules/supersession_status.rs#a_cycle_ends_and_has_no_replacement@sha256:27094f8e12577cda8b01d6073bf1fe30d844546029ae6458aed276ce8afed802, test:rust/crates/urzua-core/src/rules/supersession_status.rs#a_link_crosses_types_only_where_the_pair_allows_it@sha256:5d5441fd0897406752edeae03f208eb09cf106c185c52935c7bba7e31d70dd7e
- On a type that declares the key, the one-sided link of a record that was never accepted is `info` and `urzua fix` writes the other side only once the record is accepted. — evidence: test:rust/crates/urzua-cli/tests/supersession_status_integration.rs#a_proposals_link_is_information_and_fix_writes_the_other_side_once_it_is_accepted@sha256:f9d6dcf45c7d4656105d88747da1c4cf66cc4a8c6d3639feb3b792e6944152d8
- A configuration without the key reports as before, and the rule is `not-enabled` in it. — evidence: test:rust/crates/urzua-cli/tests/supersession_status_integration.rs#without_the_key_a_proposals_link_is_still_an_error_and_the_status_is_not_judged@sha256:e7008d3afbadfdc11fdbcf4411924ad61ec2932731dbebd977ef69706466f31d, test:rust/crates/urzua-core/src/rules/supersession_status.rs#a_type_without_the_key_is_not_judged_and_runs_no_rule@sha256:b68b360011dca77523e241c6a9354bfff7720f1d79507af339faf6ed767ca64a
- `urzua doctor` suggests the key, as `info`, to a type that has a link field and no key. — evidence: test:rust/crates/urzua-cli/tests/supersession_status_integration.rs#doctor_suggests_the_key_only_to_a_type_with_a_link_field_and_no_key@sha256:e4e78236a5b91ced658354b4e7be1a9fa19332cd1a6b9024c209d3e21ca1cf2a
- Who was accepted, which side is old, the chain and the incomplete states are computed in one core module, `supersession.rs`, that a command can read. — evidence: code:rust/crates/urzua-core/src/supersession.rs#Supersessions@sha256:c61324062ce59387b2c79e11c562c17f33641fecce5ea9c6d583ac0934a62c82
- With one two-way field the editor hook lets a replacement be accepted while the old record still reads as accepted, whichever has the lower number, `check` reports the two until the old one moves, and every other edit that leaves the pair disagreeing is still refused. — evidence: test:rust/crates/urzua-cli/tests/supersession_status_integration.rs#the_hook_lets_a_replacement_be_accepted_and_then_the_old_record_move@sha256:1bf3fc1663bd69dc39f4b6c045fed5c73f10cdf186803d5e3fb049936a3483bf, test:rust/crates/urzua-cli/tests/supersession_status_integration.rs#the_hook_still_refuses_the_pair_when_the_edit_does_not_accept_the_record@sha256:afcae048e45e8f87ea3cb5a4be3823120c146b8c0c07bd881393fbb1cc52ea98
- No direction is written or suggested that no field states, a pair only one of two types opted into is read by direction, and a move the `transitions` forbid is not suggested. — evidence: test:rust/crates/urzua-cli/tests/supersession_status_integration.rs#a_two_way_claim_on_a_type_with_two_fields_gets_no_guessed_direction@sha256:eb1cae0ea155d137f465625276d07d69b865e644e19b11066a5e16263ca92b98, test:rust/crates/urzua-cli/tests/supersession_status_integration.rs#a_pair_only_the_old_type_opted_into_is_read_by_direction_from_both_sides@sha256:374bec0ac3b799d0b7b95c0ed67a420ca5bf7ff1f7e0372c3eb447b137498406, test:rust/crates/urzua-cli/tests/supersession_status_integration.rs#a_move_the_transitions_do_not_allow_is_said_and_not_suggested@sha256:e93497d028d41c6c13fd22f58e3c17ce137959a05eaaa0e8a7f018bde3589d76

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-23 | Initial milestone record, filed `Done` in the pull request that delivers it. This repository's own `.urzua/config.yaml` does not declare the key yet: that file is a protected path, and the change is the maintainer's to apply. **Why:** the maintainer's decision 4618, quoted above, and `ADR-117`, accepted 2026-12-23. | **structural** |
> | 2026-12-23 | Two Done means items added, each with its evidence: the editor hook and a two-way link, and no guessed direction or forbidden move. **Why:** the review of pull request 923. | **structural** |
> | 2026-12-23 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 5 locators pinned, 0 file-level, 5 scoped. Evidence: test:rust/crates/urzua-cli/tests/supersession_status_integration.rs#the_hook_lets_a_replacement_be_accepted_and_then_the_old_record_move@sha256:1bf3fc1663bd, test:rust/crates/urzua-cli/tests/supersession_status_integration.rs#the_hook_still_refuses_the_pair_when_the_edit_does_not_accept_the_record@sha256:afcae048e45e, test:rust/crates/urzua-cli/tests/supersession_status_integration.rs#a_two_way_claim_on_a_type_with_two_fields_gets_no_guessed_direction@sha256:eb1cae0ea155, test:rust/crates/urzua-cli/tests/supersession_status_integration.rs#a_pair_only_the_old_type_opted_into_is_read_by_direction_from_both_sides@sha256:374bec0ac3b7, test:rust/crates/urzua-cli/tests/supersession_status_integration.rs#a_move_the_transitions_do_not_allow_is_said_and_not_suggested@sha256:e93497d028d4 Reason: first pins of the five tests the review's two new items cite, read as they pass in this change (MILE-440, review of pull request 923) **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
