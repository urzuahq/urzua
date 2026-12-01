---
Stable-Id: 01M8RDYMFCDP5BHXYBVVYNRRTP
Status: Fixed
Found-in: "urzua 0.4.18, this repository's own authority table on 2026-12-01: once agents opened pull requests as an App, the change adding pr-approver to evidence had to be authored by the maintainer by hand"
Realized-by: test:rust/crates/urzua-cli/tests/authority_integration.rs#an_app_authored_gated_change_approved_by_a_decider_passes_with_the_default_evidence@sha256:f30685baa7bedaad11a96cfc33ed37d463bbea179dda9bce00603fc4afba1424, test:rust/crates/urzua-cli/tests/authority_integration.rs#an_app_authored_gated_change_is_refused_under_an_explicit_author_only_evidence@sha256:79d790da6854068b2639b00da7ecda189561234fd825c0fbc224470c2f7db707, code:rust/crates/urzua-core/src/authority.rs@sha256:980e3176e2f1e47121f8f3974e353b8418752067fa4a34016de64106db9c598f
---
# 247 — With author-only evidence an App-authored pull request cannot change a gated path, the authority table included, so only a hand-authored pull request gets out

## What was wrong

`diff.decider-required` clears a gated change (a status move a gate names, or a change under a gated path) only on host evidence that names a decider. `evidence` defaults to `pr-author` alone (`authority.rs`, `AuthorityDecl::from_value`), and with `decider_table: base` the evidence kinds are read from the base revision's table as well as the deciders (`decider.rs`, `judged_tables`).

Once agents open pull requests as an App, which is no decider, no agent pull request can change a gated path, and the authority table is one of them (`.urzua/config.yaml` is gated here). A decider's review approval does not help: the base table accepts only authorship. The pull request that would fix the table, by adding `pr-approver`, is judged by the table it is trying to fix, so it is refused too. The only way out is a pull request the decider authors by hand outside the agent flow, or an administrator's bypass of branch protection.

This repository hit it on 2026-12-01. Its agents are configured to author pull requests as the `urzuahq-agents` App and its release pull requests as `urzua-release`. The change that added `evidence: [pr-author, pr-approver]` (commit `a49bec0a`) was authored by the maintainer directly, because nothing else could pass.

The person's say exists in the agent session, but it does not reach CI. Under `in_session: ask` the decider approves the move in the chat (`ADR-102`, `ADR-105`), and urzua writes a receipt row. CI never reads receipts: `DeciderEvidence` uses them only where there is no actors file, and lowers the finding to `info` there. The approval is given where the decider is asked, and then given again, as a git or host step, before CI will accept it.

## Why nothing caught it

The default and the receipts were designed while agents ran under the maintainer's own token. Under that token every pull request an agent opened was authored by a decider, so `pr-author` always passed (the rule's own doc comment says so). No test or doctor check covers an App author with author-only evidence, and nothing checks that the authority table can still be changed under its own rules.

## Fix options (not chosen)

1. **An in-chat approval becomes CI evidence.** When the decider answers the harness challenge, urzua writes an attestation that the decider rule accepts. The attestation names the decider's `gh`-verified login and the move, and is bound to the commit or tree. A cheaper form: urzua submits the approval as the decider's review of the pull request's head, through `gh`, so CI reads it as `pr-approver` with no new format.
   - *Cost:* the largest. It needs an attestation format and storage that CI can read, binding to a commit that does not exist yet when the edit is approved, or a pull request that exists at answer time, and revocation once the head moves.
   - *What a pull request could grant itself:* nothing new through the pull request. But the attestation is only as trustworthy as the machine that writes it. Anything that can run `gh` as the decider there (a Bash command, an agent holding that token) can write one or submit the review. That is the same trust as the receipt and the permission prompt today (the accepted risk of `ADR-89` section 4), now carried into CI.
   - *It is the only option where the decider's say arrives as a prompt in the agent's chat.*
2. **Safer defaults.** When the actors file shows a bot or App author and `evidence` is undeclared, the default includes `pr-approver`; or `urzua init` asks which evidence to use. A `urzua doctor` warning for a workflow that opens pull requests as an App while `evidence` is author-only goes with it.
   - *Cost:* small. A default that depends on who opened the pull request is harder to explain, and it does not help a table that already declares `evidence: [pr-author]`.
   - *What a pull request could grant itself:* nothing under `decider_table: base` or `both`; a base decider must still approve. Under the default `head` a pull request can already name its own author a decider, whichever option is chosen. The decider's say is still a host review, not a chat prompt.
3. **A base decider's current approval always counts for a change to the authority table itself**, whatever `evidence` says. The deciders are still read from the base revision.
   - *Cost:* small and narrow. It is a special case in the rule, and the table's own `evidence` no longer fully describes what clears it.
   - *What a pull request could grant itself:* nothing a base decider did not approve. But the approval clears every change the pull request makes to the table, deciders and gates included. Other gated changes in the same pull request still need the declared evidence. It guarantees a repository can always get out of the lockout by approval. It does not bring the say into the chat.

## Fix

Option 2, safer defaults, chosen under the maintainer's decision 627 (d) of 2026-12-01, relayed by the org orchestrator: "So yeah, I think chart [sic, chat] gating the session and GitHub approval CI is good. Yeah." The option agreed: "d: chat gates the session, the GitHub approval is CI proof".

- The in-chat answer gates the agent session and writes its receipt. The GitHub approval is the evidence in CI.
- With `evidence` undeclared the default is `[pr-author, pr-approver]` (`authority.rs`, `DEFAULT_EVIDENCE`), so a decider's approving review clears a pull request an App or bot opened. An explicit `evidence:` is read as written, and `evidence: [pr-author]` still refuses that pull request.
- The `urzua doctor` warning planned in `MILE-387` is for an explicit `evidence: [pr-author]` only.
- No in-chat approval is CI evidence. Option 1 is not built; its parked branch `engine/session-approval-evidence` is the starting point for the milestone filed in pull request #699 (approving a gated move with a touch key).

## References

- `rust/crates/urzua-core/src/rules/decider.rs`: `judged_tables`, `DeciderEvidence` and the evidence text.
- `rust/crates/urzua-core/src/authority.rs`: the `pr-author` default and `effective_mode`.
- `.urzua/config.yaml`, `authority`: `decider_table: base`, `evidence` and the comment naming the App.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Open`. **Why:** the maintainer, relayed by the org orchestrator on 2026-12-01: "file a bug because this is a bug"; the fix is left open with three options for the maintainer to choose from. | **structural** |
> | 2026-12-01 | Added `## Fix`: option 2, the default `evidence` becomes `[pr-author, pr-approver]`. **Why:** the maintainer's decision 627 (d) of 2026-12-01, relayed by the org orchestrator: "So yeah, I think chart [sic, chat] gating the session and GitHub approval CI is good. Yeah." | **substantive** |
> | 2026-12-01 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 3 locators pinned, 1 file-level, 2 scoped. Evidence: rust/crates/urzua-cli/tests/authority_integration.rs#an_app_authored_gated_change_approved_by_a_decider_passes_with_the_default_evidence@sha256:f30685baa7be, rust/crates/urzua-cli/tests/authority_integration.rs#an_app_authored_gated_change_is_refused_under_an_explicit_author_only_evidence@sha256:79d790da6854, rust/crates/urzua-core/src/authority.rs@sha256:b7bdf2fa4f40 Reason: Pinned the tests that show an App-authored gated change cleared by a decider's approval under the default evidence and refused under an explicit evidence: [pr-author], and authority.rs, which holds DEFAULT_EVIDENCE **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-01 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Status` from `Realized-by computes to Verified` -- stated `Open` disagreed with the computed value `Fixed`. | **structural** |
> | 2026-12-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-core/src/authority.rs` b7bdf2fa4f40 -> 980e3176e2f1. Reason: Read the diff of authority.rs since the pin: cargo fmt wrapped the assert_eq! of the unit test a_table_reads_back_with_the_default_evidence over four lines; DEFAULT_EVIDENCE and every other line are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
