---
Stable-Id: 01M8REYFR34J0EFDBTRWFBF226
Status: Planned
Phase: '1'
Track: harness
Blocked-on: —
Implements: ADR-105
---
# 388 — Protected paths gain an ask mode: the decider approves an agent's exact edit of a protected file in chat, once

## What

The `protected-paths` guardrail gains `in_session: ask`, as `acceptance` already has. An agent's Write, Edit, MultiEdit or NotebookEdit of a protected path raises the harness challenge a gated status move raises (`ADR-102`, `ADR-105`): the host's permission prompt where it shows one, else urzua's question. The question names the repository, the path, the gate and its group, and the sha256 of the exact content the edit would write. An approving answer lets that one edit through once, for that path and that content in that session; any other content is asked again.

The answer gates the session only. In CI the evidence for the path change is the decider's GitHub approval at the pull request's head (`pr-approver`, decision 509), as decision 627 (d) settled for status moves. `refuse` stays the default. A Bash write to a protected path is reported, never allowed. The harness's own files (`.urzua/cache`, `.urzua/harness.lock`, the override log, the git directory) are never askable.

## Why

`ADR-89` section 4 makes every agent edit of a protected path a refusal that no override lifts: a person edits outside the agent harness. With agents authoring pull requests as an App, every change to `.urzua/config.yaml`, `.garita/` or a workflow becomes manual git work for the maintainer. On 2026-12-01 the maintainer chose, on the org status page (decision 591), "B: approve in chat (docs wait)": urzua adds an ask mode for protected paths, approved in the agent's chat as acceptance is. A downstream repository's records move and its page settings wait on it (decision 936).

`ADR-109` (Proposed) says ask mode inside urzua's guardrail is not built and a challenge driven by garita's policy takes its place. This milestone builds that challenge in urzua's harness ahead of garita's policy query, as an interim the org orchestrator has asked the maintainer to confirm; if it goes ahead, `ADR-109` is amended to say so (`MILE-390`). `ADR-109` keeps the challenge in urzua's harness for both tools and moves the policy of which paths need a person to garita's policy query (`MILE-396`). Until that query exists the path list is `authority.gates`; afterwards the same ask is raised for paths garita's policy answers `ask`.

## Done means

- `harness.guardrails.protected-paths` accepts `in_session: refuse | ask`. `refuse` is the default, and any other value is a load error, as for `acceptance`. `SPEC-24` and the configuration reference document it.
- With `ask`, an agent's edit of a protected path with no answer on file is refused with the challenge. The question names the repository, path, gate and group, shows the change as a unified diff against the file's current content (truncated past a configured size, with the size stated), and carries the proposed content's sha256 the answer binds to. An integration test shows the refusal and the question.
- An approving answer lets the same edit with the same content through once, in the same session. A test shows it, and shows a second edit, a different content, another path and another session each asked again.
- A declining answer, a timeout, free text or an answer pre-filled by the agent lets nothing through, as `ADR-105` requires for status moves. A test covers each.
- A session whose project directory is in another repository is challenged against the repository that holds the file (`BUG-246`). This is tested.
- The harness's own files stay refused under `ask`, and a Bash write to a protected path is still only reported. Tests show both.
- `ADR-89` carries a dated amendment recording the decision with the maintainer's answer quoted. Its original section 4 text is unchanged.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-02 | Initial record, `Status: Planned`. **Why:** the maintainer's answer to decision 591 on the org status page, 2026-12-01, "B: approve in chat (docs wait)"; filed at the org orchestrator's request of 2026-12-02. The CI evidence is the GitHub approval, not a signed answer, per decisions 627 (d) and 509 (a). | **structural** |
