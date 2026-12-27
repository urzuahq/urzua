---
Stable-Id: 01M378CTK581CR9DG5WXFT3N6R
Status: Done
Phase: '1'
Track: write-path
Implements: RFC-1
---
# 114 — build init's greenfield mode, type-selection flags, and built-in profiles

## What

`urzua init` today has exactly one mode: adopt an existing corpus (`--dry-run`/`--config` are its
only flags). This milestone is the other mode `SPEC-5` has always described but never built --
a repository with no records yet, choosing which types to govern from a menu instead of having them
inferred from disk:

```
urzua init                          # interactive: pick types
urzua init --types adr,rfc,spec     # non-interactive
urzua init --types adr --dir docs   # layout root
```

Concretely: built-in profiles for `adr`/`rfc`/`spec`/`prd` (each supplying a directory, a template,
a status enum, required fields, and role requirements -- RFC-1's per-type half of core+profile, with
one fixed core); `--types`/`--dir` flags; and, since adopt's own gap is the same shape, reporting a
record-shaped file adopt could not classify by path rather than silently excluding it.

A profile is a **starting point that is written out, not a hidden default** -- `init` materializes a
profile's rules into `config.yaml` rather than referencing a built-in by name, so a user who disagrees
with a required field edits a visible line instead of overriding a rule nobody can see. Non-interactive
must be first-class from the start: `init` runs in CI, in containers, and under agents, and an
interactive-only setup path is unusable by exactly the callers this product is for.

Also folds in the two `SPEC-5` success criteria that depend on this milestone (a `urzua init --types
adr,rfc,spec` run producing a checkable config with unclassified files reported rather than errored)
and its still-open questions: whether `init` should wire CI/hooks (leaning opt-in, `--with-ci`),
where the display-number scheme gets chosen (blocked on `ADR-3`), whether adopt should infer rules or
only structure, and whether one `.urzua/` per repo holds for a monorepo with independent corpora
(`RFC-11 §6` may already answer this).

## Why

`BUG-26` found `SPEC-5` documenting this design as if built -- `urzua init --types adr,rfc,spec`
returns `error: unexpected argument '--types' found`. Closing that bug meant deciding where unbuilt
design lives once a spec is corrected to describe only what ships: a milestone, not left inline in a
spec that has to stay a complete, replayable specification of its actual current subject at every
revision (`ADR-14`). This is that relocation, not new scope -- every sentence here was already argued
in `SPEC-5` before this milestone existed.

## Done means

- `urzua init --types adr,rfc,spec [--dir docs]` runs non-interactively on a repository with no records. — evidence: test:rust/crates/urzua-cli/tests/init_greenfield_integration.rs#types_writes_a_config_and_templates_for_each_selected_profile@sha256:ed489550207d3c3714546944126650802ad0c443fb19c92af26543eccdc453df, test:rust/crates/urzua-cli/tests/init_greenfield_integration.rs#dir_sets_the_layout_root@sha256:fe74ff16c0b162486ba5b484af9a299e5df2b1302c33ed17d5c00de632aca89c
- An interactive `urzua init` run picks types from a menu. — waived: not-applicable -- `MILE-366` removed the menu: no command reads a terminal or changes its output by whether a stream is one, a requirement of the published agent CLI contract 1.1, whose RFC-4 the maintainer accepted ("I accept RFC, and yes allow option can be outside rule", `MILE-366` revision row of 2026-11-24); `init --types` is the only way to choose types
- Built-in profiles for `adr`, `rfc`, `spec` and `prd` are materialized as visible rules in the written `config.yaml`, never referenced by name. — evidence: test:rust/crates/urzua-cli/tests/init_greenfield_integration.rs#the_profiles_are_materialized_as_visible_rules_in_the_config@sha256:04d01a1649dd4e9b2cfb3f050baf07b858f17451c26895735f1f3a22b8c3e147, code:rust/crates/urzua-cli/src/commands/init_greenfield.rs@sha256:597d1536a50a3e12675896d8d44243831a05cb88cbff7bcb9bb8497e863acf37
- The `config.yaml` that greenfield `init` writes passes `check`: on an empty repository `init`, `doctor` and `check` each exit 0 and `check` reports no finding, and over a record `new` scaffolds for each profile `check` exits 0. — evidence: test:rust/crates/urzua-cli/tests/init_greenfield_integration.rs#on_an_empty_repository_init_doctor_and_check_all_pass_with_zero_findings@sha256:1206824f36499d12d3818462d5dc489ac7ac0dcd1c78a0317699d9005b5314c7, test:rust/crates/urzua-cli/tests/init_greenfield_integration.rs#the_written_config_passes_check_and_new_writes_a_stable_id_for_every_type@sha256:64c3cc1fa9908089d0f87282aa22b422e15e73c4f533746accfcec8c956d2add
- Adopt reports a record-shaped file it could not classify by path instead of excluding it silently. — evidence: test:rust/crates/urzua-cli/tests/init_greenfield_integration.rs#adopt_reports_a_root_level_record_it_could_not_classify@sha256:26650cd82a71054e44a96f88d2781f4a22d4c26864f86bf53451095b65ae047f, test:rust/crates/urzua-cli/tests/init_greenfield_integration.rs#record_shaped_files_outside_the_selected_types_are_reported_not_errored@sha256:c2a9685601c3475b3bcc663e66fe30be3750aa55b888351a517f2599078af0c3
- The open questions listed in the What (CI and hook wiring, the display-number scheme, rule inference, one `.urzua/` per monorepo) are each decided or recorded. — evidence: spec:docs/specs/SPEC-5-urzua-init.md
- `SPEC-5` describes exactly what ships. — evidence: spec:docs/specs/SPEC-5-urzua-init.md

## References

- `SPEC-5` -- `urzua init`, now `Accepted` for the adopt path this milestone's own scope excludes.
- `RFC-1` -- core+profile, which type selection instantiates.
- `BUG-26` -- found this content documented as shipped; this milestone is where it moved.
- `ADR-3` -- the unsettled identifier-encoding question behind the display-number open question.
- `RFC-11 §6` -- scope, the likely answer to the multi-corpus-per-repo open question.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-23 | Filed, relocating `SPEC-5`'s aspirational sections (greenfield mode, `--types`/`--dir`, built-in profiles, unclassified-file reporting) and its two unresolved success criteria and four open questions, so `SPEC-5` can be corrected to describe only what ships (`BUG-26`). | **substantive** |
> | 2026-11-04 | Done means added. **Why:** maintainer decision of 2026-11-04: every milestone, open or closed, states its Done means, and `section.required` enforces it. Derived from this record's What and Why; `Status` unchanged. | **structural** |
> | 2026-11-07 | Done means rewritten into ADR-96 items with per-item evidence (MILE-215). | **structural** |
> | 2026-11-13 | Built: greenfield `init` with `--types`/`--dir`, the `adr`, `rfc`, `spec` and `prd` profiles written out into the config, starter templates, the interactive menu, and adopt's notice for a root-level record; the four open questions are decided or recorded in `SPEC-5`. Evidence added to each Done item. **Why:** Maintainer decision, 2026-11-13: the profile contents, `Stable-Id` required in every profile, `prd` provisional, templates written by default, and a file `init` cannot classify is a notice with no exit-code change. | **substantive** |
> | 2026-11-13 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (7 of 7 items resolved) computes to Specified` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/init_greenfield_integration.rs#the_profiles_are_materialized_as_visible_rules_in_the_config` (lines 69-113) 8b1422bc66a9 -> 04d01a1649dd, `rust/crates/urzua-cli/src/commands/init_greenfield.rs` bbf43c454ad0 -> c82169d04f38. Reason: init_greenfield.rs is a new file against main: it holds the built-in adr, rfc, spec and prd profiles, their materialization into the config, the starter templates and the terminal menu (prompt_selection), which the Done items evidence; the greenfield integration tests pass. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/init_greenfield_integration.rs#on_a_terminal_init_asks_which_types_to_govern` (lines 313-372) 5c9dc9fe74ce -> dc846744eda3. Reason: init_greenfield_integration.rs is a new file against main; the terminal-menu test now redirects the binary's stdout to a file inside the pseudo-terminal and asserts the menu is on the terminal only and stdout is the JSON report alone. The claim each record evidences still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Item 4 restated and re-evidenced. It said the config greenfield `init` writes passes `check`, but on an empty repository `check` was `not-run` (exit 2) and `doctor` an error, and the cited test created a record of each type first and asserted only the exit code. `init` now creates the declared directories, `check` over no record yet is `ok` with an `empty-corpus` notice, and `on_an_empty_repository_init_doctor_and_check_all_pass_with_zero_findings` asserts exit 0 and zero findings on an empty repository. Status unchanged. **Why:** the first-run review, findings 6.1 and 9.5. | **substantive** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init_greenfield.rs` c82169d04f38 -> 5ef5edc7661c, `rust/crates/urzua-cli/tests/init_greenfield_integration.rs#the_written_config_passes_check_and_new_writes_a_stable_id_for_every_type` (lines 115-151) c955fee77594 -> 64c3cc1fa990. Reason: Read the diff of each pinned file against main and the claim still holds. init_greenfield.rs: greenfield creates each type's directory with a .gitkeep (write_directories, DirectoryOutcome), computes the declared set from the selected profiles (declared) so spec proposes the version-bump rule, and withholds type.no-declared-spec; profiles, templates and the menu are unchanged; the test now reads only .md files in each type's directory (a .gitkeep sits there) and asserts the check exits 0 and does not block; it still scaffolds every type and checks the Stable-Id. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init_greenfield.rs` 5ef5edc7661c -> 3094082e80b8. Reason: init_greenfield.rs ships a revision log with a dated first row in every built-in template; the record's claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init_greenfield.rs` 3094082e80b8 -> b6fdfdbb3652. Reason: init_greenfield.rs: the greenfield proposal initializer gains empty required_sections and notes fields; greenfield output unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init_greenfield.rs` b6fdfdbb3652 -> 00e039e2bbc9. Reason: Read the diff of rust/crates/urzua-cli/src/commands/init_greenfield.rs against main. rust/crates/urzua-cli/src/commands/init_greenfield.rs: its CouldNotRun::from(..) calls name a kind (usage for the selection, profiles and layout root, internal for a generated config that does not load, environment otherwise); nothing else changed. The claims each record cites are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | The Done means item on the interactive menu is waived `not-applicable`, its text kept: `MILE-366` removed the menu and the code and test that evidenced it (`prompt_selection`, `on_a_terminal_init_asks_which_types_to_govern`), whose pins are removed by the rows below. Every other item and its evidence is unchanged. **Why:** the published agent CLI contract 1.1, whose RFC-4 the maintainer accepted ("I accept RFC, and yes allow option can be outside rule", cited in `MILE-366`), and `MILE-366` item 1, which requires `can_prompt` and `prompt_selection` to no longer exist. | **structural** |
> | 2026-12-08 | Pinned locator removed (attested by beauwilliams, identity: gh-verified, actor: agent): `rust/crates/urzua-cli/tests/init_greenfield_integration.rs#on_a_terminal_init_asks_which_types_to_govern`@sha256:dc846744eda315b6f7f2c4cad265ce86f493695ebc0949026271337ae5eb1709. Reason: MILE-366 removed the interactive menu this locator evidenced; the item it backed is waived not-applicable citing MILE-366, so no claim rests on it **Why:** the evidence a claim rests on changed and a person or agent attested why, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Pinned locator removed (attested by beauwilliams, identity: gh-verified, actor: agent): `rust/crates/urzua-cli/src/commands/init_greenfield.rs#prompt_selection`@sha256:bd39286a93f9bb46349a30b70b8eba1a8616d43d1acb6bdaad7fb301b3e89f2a. Reason: MILE-366 removed the interactive menu this locator evidenced; the item it backed is waived not-applicable citing MILE-366, so no claim rests on it **Why:** the evidence a claim rests on changed and a person or agent attested why, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init_greenfield.rs` 00e039e2bbc9 -> 3edcf41766b7. Reason: init_greenfield.rs: can_prompt, prompt_selection, run_interactive, their unit tests and the profiles' menu-only summary field are removed (MILE-366); the profiles, templates and the --types path are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init_greenfield.rs` 3edcf41766b7 -> 28b45a516107. Reason: init_greenfield.rs: the profile table gains skill and command, written out as a folder type and a file type with name ids and field formats; a profile with no status values writes no statuses block, no Date or Author relation and no status declarations; adr, rfc, spec and prd are written exactly as before **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init_greenfield.rs` 28b45a516107 -> 336a3d5d15f5. Reason: init_greenfield.rs gained a milestone profile and a Structure of optional declarations (relation fields, required sections, an unversioned revision log) plus an id_prefix; the greenfield behaviour the record cites is unchanged for the other profiles **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init_greenfield.rs` 336a3d5d15f5 -> a4476f68fb6e. Reason: init_greenfield.rs: the milestone profile now also declares progress and initial (Planned, Done) as SPEC-6 sets them and writes the sequencing pair under relation_pairs and roadmap with the three sequence rules; other profiles are written exactly as before; also init_greenfield_integration.rs: tests added for the sequence rules, the lifecycle and the revision log, none removed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-23 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init_greenfield.rs` a4476f68fb6e -> 42a2b22530e2. Reason: init_greenfield.rs: the adr, rfc and prd profiles declare Supersedes and Superseded-by, the supersession pair, statuses.superseded and the rules that hold them, in config and template; the milestone, spec, skill and command profiles are written as before **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-27 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/src/commands/init_greenfield.rs` 42a2b22530e2 -> 597d1536a50a. Reason: init_greenfield.rs: a profile whose template carries no revision log (skill and command) is written with revision_log: {required: false}; the other five profiles are written as before (BUG-325) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
