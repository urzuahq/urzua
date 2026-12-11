---
Stable-Id: 01M7FVTJ4BVJY5D0AEX22774F7
Status: Done
Realized-by: code:scripts/generate-rule-table.py@sha256:8d870a60c25953acf1cb2f01f9ad06e0c8a6883de5ab3c2cc5c71c1e53f0a0ec, code:Makefile@sha256:8f97f1082b39a758df8b334bfe605748b6d74d402a57cd5b6904c591d71202fa, code:README.md@sha256:200b947f977b20f286c52c1b5cae5d051eb7355d63a212e1dc300f39b6dec6a5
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

- The README's rule summary is produced by the same generator as the rule table, and `make rule-table-check` fails when it is out of date. — evidence: code:scripts/generate-rule-table.py@sha256:8d870a60c25953acf1cb2f01f9ad06e0c8a6883de5ab3c2cc5c71c1e53f0a0ec, code:Makefile@sha256:8f97f1082b39a758df8b334bfe605748b6d74d402a57cd5b6904c591d71202fa
- The README states the number of rules and families the build ships. — evidence: code:README.md@sha256:200b947f977b20f286c52c1b5cae5d051eb7355d63a212e1dc300f39b6dec6a5, code:scripts/generate-rule-table.py@sha256:8d870a60c25953acf1cb2f01f9ad06e0c8a6883de5ab3c2cc5c71c1e53f0a0ec

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-11-15 | Initial record, `Status: Planned`. **Why:** Filed from the audits of 2026-11-15; the maintainer committed to the work in conversation that day. | **structural** |
> | 2026-12-10 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 3 file-level, 0 scoped. Evidence: scripts/generate-rule-table.py@sha256:8d870a60c259, Makefile@sha256:8f97f1082b39, README.md@sha256:8419329b9c83 Reason: Pinned the generator script, the Makefile target that runs it and the README section it writes, after checking each: the script now also renders the README's rule and family counts and per-family rule ids between readme-rules markers, and --check fails on a stale README as on a stale SPEC-2 table; the README holds that generated block. **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-10 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `the Done means items (2 of 2 items resolved) computes to Implemented` -- stated `Planned` disagreed with the computed value `Done`. | **structural** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `README.md` 8419329b9c83 -> 0a6a4139c98a. Reason: README.md: the init row's greenfield --types list now names milestone, skill and command (this branch's init milestone profile); the rest of the README, including the generated rule table, is unchanged from main **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `README.md` 0a6a4139c98a -> 200b947f977b. Reason: README.md: the generated rule list counts 88 rules and lists section.amendment-dated in the section family (7 rules); nothing else in the file changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
