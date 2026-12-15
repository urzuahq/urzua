---
Stable-Id: 01M7FVTJ4BVJY5D0AEX22774F7
Status: Done
Realized-by: code:scripts/generate-rule-table.py@sha256:8d870a60c25953acf1cb2f01f9ad06e0c8a6883de5ab3c2cc5c71c1e53f0a0ec, code:Makefile@sha256:7b3ad660ab0c84d5eb603cd3f79845f97dda573b8cce8511f329dba7fcf5b203, code:README.md@sha256:3b6a9333a73f3b3a189dd855471fad0b823c1513a297d9fc8327a5b5bbcde039
Phase: '1'
Track: user-docs
Blocked-on: null
---
# 225 — The README rule list is generated from the rule table

## What

Replace the README's hand-written list of checks with one generated from the rule table, so it cannot fall behind the binary.

## Why

the audit of 2026-11-15 found the README listing 8 rules as the full rule set while the binary ships 74.

## Done means

- The README's rule summary is produced by the same generator as the rule table, and `make rule-table-check` fails when it is out of date. — evidence: code:scripts/generate-rule-table.py@sha256:8d870a60c25953acf1cb2f01f9ad06e0c8a6883de5ab3c2cc5c71c1e53f0a0ec, code:Makefile@sha256:7b3ad660ab0c84d5eb603cd3f79845f97dda573b8cce8511f329dba7fcf5b203
- The README states the number of rules and families the build ships. — evidence: code:README.md@sha256:3b6a9333a73f3b3a189dd855471fad0b823c1513a297d9fc8327a5b5bbcde039, code:scripts/generate-rule-table.py@sha256:8d870a60c25953acf1cb2f01f9ad06e0c8a6883de5ab3c2cc5c71c1e53f0a0ec

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-15 | Initial record, `Status: Planned`. **Why:** Filed from the audits of 2026-11-15; the maintainer committed to the work in conversation that day. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: scripts/generate-rule-table.py@sha256:8d870a60c259, Makefile@sha256:8f97f1082b39, README.md@sha256:8419329b9c83 Reason: Pinned the generator script, the Makefile target that runs it and the README section it writes, after checking each: the script now also renders the README's rule and family counts and per-family rule ids between readme-rules markers, and --check fails on a stale README as on a stale SPEC-2 table; the README holds that generated block. **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (2 of 2 items resolved) computes to Implemented` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `README.md` 8419329b9c83 -> 0a6a4139c98a. Reason: README.md: the init row's greenfield --types list now names milestone, skill and command (this branch's init milestone profile); the rest of the README, including the generated rule table, is unchanged from main **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `README.md` 8419329b9c83 -> dd0f74eea09f. Reason: README.md: the command table row for the removed urzua audit is deleted (MILE-227); the generated rule summary and everything MILE-225 pins it for are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `README.md` (Realized-by) 0a6a4139c98a and dd0f74eea09f -> e067fb79d9b6, `README.md` (Done means item 2) 0a6a4139c98a and dd0f74eea09f -> e067fb79d9b6; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `README.md` 0a6a4139c98a -> 200b947f977b. Reason: README.md: the generated rule list counts 88 rules and lists section.amendment-dated in the section family (7 rules); nothing else in the file changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `README.md` (Realized-by) 200b947f977b and e067fb79d9b6 -> bf39d4951540, `README.md` (Done means item 2) 200b947f977b and e067fb79d9b6 -> bf39d4951540; the new hash is the merged file's, which is git's automatic merge of the two re-pinned commits. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `README.md` bf39d4951540 -> b5e152f999bf. Reason: Read the diff of README.md: only the generated rule-list block changed, regenerated by make rule-table to count document.resolution (89 rules in 27 families) and list the new document family; the version pins and config example these records cite are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `README.md` b5e152f999bf -> 9bad594243c7. Reason: README.md: the gate example's version v0.4.7 -> v0.4.23 and nothing else; the rule list is untouched **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `Makefile` 8f97f1082b39 -> 7b3ad660ab0c. Reason: Makefile adds the homebrew-formula-test target, which runs scripts/homebrew-formula-test.sh, and lists it in .PHONY and in make ci; no other target changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-15 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `README.md` 9bad594243c7 -> 3b6a9333a73f. Reason: check_integration.rs: the all-rules header-none fixture type gains a Priority field and schedule.priority, require_priority and max_in so the two new schedule rules are examined; table.rs: adds the schedule.priority-missing and schedule.priority-cap rule definitions, default-on entries and Declaration variants; check.rs: declaration_read_by names the two new declarations; catalog.rs: adds the two rule id constants; schedule.rs: Schedule gains require_priority and max_in with load validation; SPEC-3: documents the two keys and bumps Version to 0.212; README.md: rule count 89 to 91 and the schedule family row; SPEC-2: regenerated rule table; no existing behaviour changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
