---
Stable-Id: 01M8RF61DEV9FPXXQ8685AYFFK
Status: Accepted
Accepted-on: 2026-12-15
Date: 2026-12-01
Author: beauwilliams
Deciders: beauwilliams
Embodiment:
Supersedes / Superseded-by:
---
# 109 — urzua owns decisions and records and whether a change honours them; garita owns which paths need a person; one harness enforces both

## Context

`ADR-101` says urzua "makes sure only the right person can accept a decision". `ADR-89` section 4 carried that out with two kinds of gate in `authority`:
- status gates: an ADR or RFC moving to `Accepted`;
- path gates: `.github/workflows`, `.claude`, `.urzua/config.yaml` and the rest of the protected list.

Path gates are not about records. They say which files need a person, which is risk policy, and garita already declares that. Its `risk` section names classes, their approval counts and a protected set, matched against the merge base (garita `RFC-3`, `RFC-9`).

This repository states the overlap twice. `.garita/config.yaml` lists "urzua's protected paths" beside its own, and `.urzua/config.yaml`'s `authority.gates` lists them again (garita's set is wider, `.github/**` where urzua names three directories under it). A path added to one and not the other is gated by one tool only.

An "ask mode" on urzua's `protected-paths` guardrail, requested the same day, would have grown that duplicate. The maintainer, relayed verbatim by the org orchestrator on 2026-12-01: "Yeah, I think the cleaner line is better and that means it should move to Garida [sic, garita] policy. So, yeah, I think we should do this."

## Options considered

| Option | Pros | Cons |
|---|---|---|
| A. Keep path gates in urzua and add ask mode there | Works within one tool, now | Two policies for the same paths; urzua grows a risk engine its mission does not name |
| B. Path policy in garita; urzua keeps records and status gates; one harness asks the person for both | Each fact declared once; urzua stays a records engine | garita needs a per-path policy query, GitHub must enforce the same paths, and the harness must read garita's policy |

## Decision

*In the context of two tools that both gate what an agent may change, facing the same protected paths declared in both, we decided on option B, to achieve one declaration per fact, accepting that asking about a path in the agent session waits on garita's policy query.*

Under option B:
- **urzua owns** decisions and records, and whether a change honours them.
- **garita owns** risk: which paths need a person, and whom.
- **One harness**, urzua's, raises the challenge in the agent session for both. For a path it asks garita's policy whether a person is needed, and who. It reaches urzua and garita only through their JSON command lines, so the seam is a process boundary, and it moves out of urzua to agent-harness-kit once garita's judge query is wired.
- **The person's answer in the session gates the session only** and writes its receipt. The evidence in CI is the GitHub approval. No signed attestation is shared between the tools.
- **garita is the one reader of GitHub's computed approvals** for every content-based need, a status move included. urzua reports which decider group a gated move needs, with the logins its base revision's `authority` table names, and stops judging who approved once garita's reader lands.

Scope of urzua's features:
- **Core** (records and decisions): record types, fields, statuses and relations as configuration, with every `check` rule over them. Evidence and drift: `Realized-by` pins, `fix`, `reverify`, `status.delivery-agreement`. Status gates and `diff.decider-required` for status moves. The `acceptance` guardrail with its in-session challenge and receipts. Waivers and the override log. `new`, `waive`, `explain`, `graph`, `roadmap`, `board`, `export`, `index`, `refs`, `migrate`, `init`. The JSON report contract and the read-only MCP server.
- **Supporting**, shipped by urzua for the core: the agent harness (editor hook, session-start, post-command reporting of record and status changes, the agent plugin), the gate action, `hooks`, `doctor`, `describe` and `rules`. The harness's challenge machinery serves both tools.
- **Out**, moving to garita's policy: path gates in `authority.gates` and the policy half of the `protected-paths` guardrail, which is which paths need whom. Ask mode inside urzua's guardrail is not built; a harness challenge driven by garita's policy takes its place.

Unchanged: the harness's own files (`.urzua/cache`, the harness lock, the override log, the git directory) stay refused to an agent by urzua, since they protect the harness itself, not a risk class. A Bash write is not prevented: the post-command check reports one to a protected path, and not one to the files the harness keeps.

## Amendment (2026-12-16): the harness judges each protected-path edit instead of refusing it outright

Maintainer direction, 2026-12-16 (chat, relayed by central): "Whether an edit to a protected path is safe
(is this just a version update? then allow) is a judgement call; it belongs in a separate harness kit that
judges each edit with garita checks and the decision agent kit: allow safe updates, escalate the rest."

What this changes, read against the Decision above:
- The harness's blanket refusal or report of a protected-path edit is not core urzua. In agent-harness-kit
  the harness judges each protected-path edit through `garita judge` and the decision agent kit: a
  version-only update (the lock, the hook files and the agent-instructions block equal to what a released
  version writes, or a pinned urzua bumped to a released version) is allowed, and anything else is escalated.
- "Unchanged: the harness's own files ... stay refused to an agent by urzua" holds until the kit replaces it.
  After that, a version-only update of those files is allowed by the judge, and any other edit of them is
  escalated, not silently allowed.
- `.urzua/config.yaml` stays protected in urzua until the kit replaces that protection, and the kit's
  replacement must keep the guarantee it gives: an agent cannot turn off or weaken the acceptance gate.
- urzua's harness is frozen (decision 3885), so urzua changes only what this needs: one judge call in the
  seam (`MILE-392`) and the evidence a judge needs to call a change version-only. The policy itself is the
  kit's.

## Amendment (2026-12-16): decision 4282 builds the judge call in urzua's harness now

This narrows the amendment above. Decision 4282 (2026-12-16, the maintainer, relayed by central): "judged
protected-path edits NOW, not kit 0.2. Freeze lifted for this. Build in urzua's harness." So the judge call
does not wait for agent-harness-kit:
- urzua's harness takes an optional `harness.guardrails.protected-paths.judge` command. Where the guardrail
  would refuse an agent's edit to a protected path, `.urzua/config.yaml` included, urzua runs that command
  on the edit (payload `urzua.judge/1`, which carries what `harness update` of the running released version
  writes to that path). It lets the edit through on `allow`, with a report line, and refuses it on
  `escalate` or `refuse`. Without a judge, nothing changes.
- The policy is the configured command's, written in decision-agent-kit, not urzua's. The harness's own
  files and the git directory are never judged and stay refused by urzua.
- The freeze of decision 3885 is lifted for this feature only. The move to agent-harness-kit (`MILE-395`)
  is unchanged, and the call moves with the rest of the harness.

## Reversibility

Moderate. Until garita's policy query exists and GitHub's rulesets enforce the same paths, the path gates stay in urzua and nothing is removed. If garita's side never lands, option A remains open, with the work done for status moves unchanged.

## Consequences

- garita needs:
  - a per-path policy query cheap enough for a hook, read from the merge base;
  - GitHub's rulesets and code owners requiring the approval for the same paths;
  - a reader of GitHub's computed approvals that settles urzua's "needs decider group X" findings as well as its own path needs.
- urzua's harness gains a policy source for paths: garita's answer when garita is configured. Without one, it refuses as today.
- `authority.gates` path entries and `diff.decider-required`'s path half are removed from urzua once garita's policy and GitHub's rulesets enforce the same paths. This repository's duplicate list goes with them.
- urzua emits a needs-decider-group finding for a gated status move (`MILE-391`) and drops its own approver check, `authority.evidence` and the gate action's actors file once garita's reader lands (`MILE-393`).
- The harness calls urzua and garita only through their JSON command lines (`MILE-392`), then moves to agent-harness-kit and urzua drops its `harness` commands (`MILE-395`).
- `ADR-101`'s "only the right person can accept a decision" now reads as decisions, meaning records. `ADR-89` section 4's path gates are superseded by garita's policy in the same step.

## References

- `ADR-101`, mission and principles.
- `ADR-89` section 4 and its amendments: authority and the guardrails.
- `ADR-102` and `ADR-105`: the in-session challenge.
- garita `RFC-3` (risk classes) and `RFC-9` (protected by default).

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Drafted, `Status: Proposed`. **Why:** the maintainer, relayed verbatim by the org orchestrator on 2026-12-01: "Yeah, I think the cleaner line is better and that means it should move to Garida [sic, garita] policy. So, yeah, I think we should do this." Acceptance is the maintainer's. | **substantive** |
> | 2026-12-01 | Evidence aligned with two answers given before acceptance: no shared signed attestation, and garita verifies no approvals; the in-session answer gates the session and the GitHub approval is the CI proof. **Why:** the maintainer's answer "c: GitHub counts" to status page decision 643 (via: page), and the maintainer in the org orchestrator's thread on 2026-12-01, relayed verbatim: "So yeah, I think chart [sic, chat] gating the session and GitHub approval CI is good. Yeah." | **substantive** |
> | 2026-12-02 | garita is the one reader of GitHub's computed approvals, urzua emits which decider group a move needs and stops judging approvers once that reader lands, and the harness seam is the JSON command lines with a later move to agent-harness-kit (Decision and Consequences). This replaces the second row's wording that garita verifies no approvals. **Why:** the org orchestrator's decision log, relayed on 2026-12-01: decision 784 amends the answer to 643 so that garita is the one reader of GitHub's computed approvals for content-based needs and urzua emits 'needs group X' and stops judging approvers; decision 785 (a) keeps the harness in urzua with an explicit seam and moves it to agent-harness-kit once garita's judge query is wired. The maintainer approved that plan in the orchestrator's thread, relayed verbatim: "in terms of the plan, I think everything looks good ... the approvals file get rid of it project [sic, reject] it. Yeah, I'm happy with the direction of everything." `Status` unchanged; acceptance is the maintainer's. | **substantive** |
> | 2026-12-15 | `Status: Accepted`. **Why:** decision 3885, the maintainer in chat on 2026-12-15: "Let's pull the harness kit out. Let's do it. I authorize that." The decision also freezes new harness features in urzua (fixes only) and starts the move to agent-harness-kit (`MILE-395`). | **structural** |
> | 2026-12-16 | Amendment added: the harness judges each protected-path edit (allow a version-only update, escalate the rest) in agent-harness-kit instead of refusing it outright; `.urzua/config.yaml` stays protected until the kit keeps its guarantee. The Decision text is unchanged. **Why:** maintainer direction, 2026-12-16 (chat, relayed by central), quoted in the amendment. | **substantive** |
> | 2026-12-16 | A second amendment of 2026-12-16 records decision 4282: the judge call is built in urzua's harness now, as an optional configured command (`protected-paths.judge`, payload `urzua.judge/1`), with the freeze lifted for that feature only. The Decision text is unchanged. **Why:** decision 4282, the maintainer, relayed by central on 2026-12-16: "judged protected-path edits NOW, not kit 0.2. Freeze lifted for this. Build in urzua's harness." | **substantive** |
