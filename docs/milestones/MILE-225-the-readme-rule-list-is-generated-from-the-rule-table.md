---
Stable-Id: 01M7FVTJ4BVJY5D0AEX22774F7
Status: Done
Realized-by: code:scripts/generate-rule-table.py@sha256:8d870a60c25953acf1cb2f01f9ad06e0c8a6883de5ab3c2cc5c71c1e53f0a0ec, code:Makefile@sha256:09b29e5ba3d7a8f16e386b3f346f21fc19a688bba55cd5c62955de6111e7092b, code:README.md@sha256:9bad594243c7a51e250beb2fa023d9fd1dc56e4c623ce207a90578862b453bbd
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

- The README's rule summary is produced by the same generator as the rule table, and `make rule-table-check` fails when it is out of date. — evidence: code:scripts/generate-rule-table.py@sha256:8d870a60c25953acf1cb2f01f9ad06e0c8a6883de5ab3c2cc5c71c1e53f0a0ec, code:Makefile@sha256:09b29e5ba3d7a8f16e386b3f346f21fc19a688bba55cd5c62955de6111e7092b
- The README states the number of rules and families the build ships. — evidence: code:README.md@sha256:9bad594243c7a51e250beb2fa023d9fd1dc56e4c623ce207a90578862b453bbd, code:scripts/generate-rule-table.py@sha256:8d870a60c25953acf1cb2f01f9ad06e0c8a6883de5ab3c2cc5c71c1e53f0a0ec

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
> | 2026-12-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `Makefile` 8f97f1082b39 -> 7998f2ca5e99. Reason: added the test-changed and test-changed-script-test targets, put the latter in make ci, and extended the hooks-install help text; no existing target changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `Makefile` 7998f2ca5e99 -> ed5b5ab0b623. Reason: Makefile: the test-changed target passes TEST_CHANGED_ARGS to the script and its help text names it; the ci target's prerequisites gained test-changed-script-test; no existing target's recipe changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `Makefile` ed5b5ab0b623 -> 09b29e5ba3d7. Reason: Makefile: only the hooks-install help text changed since the last pin (pre-push runs test-changed once the hook change is applied). Correction to the previous row's reason: the change before it was only the test-changed recipe, which now passes TEST_CHANGED_ARGS, and its help text; the ci prerequisite change belongs to the earlier row **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
