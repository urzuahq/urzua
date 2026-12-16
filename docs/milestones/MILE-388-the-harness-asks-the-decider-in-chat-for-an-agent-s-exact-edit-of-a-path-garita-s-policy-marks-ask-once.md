---
Stable-Id: 01M8REYFR34J0EFDBTRWFBF226
Status: Planned
Phase: '1'
Track: harness
Blocked-on: garita's path-policy query, with its ask mode (garita RFC-12), is not built yet
Implements: ADR-105, ADR-109
Depends-on: MILE-396
Priority: P3
---
# 388 — The harness asks the decider in chat for an agent's exact edit of a path garita's policy marks ask, once

## What

For a path garita's policy answers `ask` (`MILE-396`), urzua's harness challenges the edit as it challenges a gated status move. An agent's Write, Edit, MultiEdit or NotebookEdit of a protected path raises the harness challenge a gated status move raises (`ADR-102`, `ADR-105`): the host's permission prompt where it shows one, else urzua's question. The question names the repository, the path, the gate and its group, and the sha256 of the exact content the edit would write. An approving answer lets that one edit through once, for that path and that content in that session; any other content is asked again.

The answer gates the session only. In CI the evidence for the path change is the decider's GitHub approval at the pull request's head (`pr-approver`, decision 509), as decision 627 (d) settled for status moves. A path garita's policy does not mark `ask` is refused or allowed as that policy says. A Bash write to a protected path is reported, never allowed. The harness's own files (`.urzua/cache`, `.urzua/harness.lock`, the override log, the git directory) are never askable.

## Why

`ADR-89` section 4 makes every agent edit of a protected path a refusal that no override lifts: a person edits outside the agent harness. With agents authoring pull requests as an App, every change to `.urzua/config.yaml`, `.garita/` or a workflow becomes manual git work for the maintainer. On 2026-12-01 the maintainer chose, on the org status page (decision 591), "B: approve in chat (docs wait)": urzua adds an ask mode for protected paths, approved in the agent's chat as acceptance is. A downstream repository's records move and its page settings wait on it (decision 936).

`ADR-109` (Proposed) says ask mode inside urzua's guardrail is not built and a challenge driven by garita's policy takes its place. The maintainer chose on 2026-12-02 (decision 996) to build this ask after garita's policy exists, and to use the orchestration page's Apply action for protected edits until then: "b: use page Apply now; build the ask after garita policy". So the challenge stays in urzua's harness, as `ADR-109` says, and is raised for a path when garita's policy query (`MILE-396`) answers `ask` for it.

## Done means

- For a path garita's policy answers `ask`, the harness raises the challenge below; for `refuse` it refuses as today, and for `allow` it lets the edit through. A test with a stub policy shows all three. `SPEC-24` documents it.
- With `ask`, an agent's edit of a protected path with no answer on file is refused with the challenge. The question names the repository, path, gate and group, shows the change as a unified diff against the file's current content (truncated past a size urzua's harness configuration sets, with the full size stated), and carries the proposed content's sha256 the answer binds to. An integration test shows the refusal and the question.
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
> | 2026-12-02 | Sequenced after garita's path policy: `Depends-on: MILE-396`, the ask raised where garita's policy answers `ask` instead of a urzua-side `in_session` setting. **Why:** the maintainer's answer to decision 996 on the org status page, 2026-12-02: "b: use page Apply now; build the ask after garita policy". | **substantive** |
