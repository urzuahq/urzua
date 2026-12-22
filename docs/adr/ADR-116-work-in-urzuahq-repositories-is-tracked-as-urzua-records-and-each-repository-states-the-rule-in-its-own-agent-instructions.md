---
Stable-Id: 01MACWH13EPV6F25GWGPS1QA55
Status: Accepted
Date: 2026-12-21
Accepted-on: 2026-12-22
Author: beauwilliams
Deciders: beauwilliams
Embodiment:
Supersedes / Superseded-by:
---
# 116 — Work in urzuahq repositories is tracked as urzua records, and each repository states the rule in its own agent instructions

## Context

The maintainer decided on 2026-12-21 (decision 4455) that urzuahq does not use GitHub issues: work is
tracked as urzua records. Agents had filed GitHub issues across the org because no repository rule said
otherwise; on 2026-12-21, 24 were open (14 in podio, 9 in garita, 1 in urzua), not counting Renovate's
Dependency Dashboard. This repository's `AGENTS.md` says to track work as a `milestone` or `bug`, but never
names GitHub issues. The maintainer asked for a plain rule in each repository's instructions, not in
the podio orchestration kit, which stays generic.

## Options considered

| Option | Pros | Cons |
|---|---|---|
| A. One line in each urzuahq repository's `AGENTS.md` (proposed) | Plain; works now; each repository owns it | Prose in six places; nothing enforces it |
| B. urzua's harness bundle or adopter template ships the text | Reaches every adopter | It is urzuahq's practice, not urzua's: an adopter may rightly take reports through issues; the bundle is harness code, frozen by `ADR-109` |
| C. Turn GitHub Issues off per repository | Enforced | A host setting, the maintainer's per repository; stops Renovate's Dependency Dashboard where Renovate runs |
| D. An org-wide issue template in `urzuahq/.github` (`ISSUE_TEMPLATE/config.yml` with `blank_issues_enabled: false` and a link to the records) | One file covers every repository without its own template; Renovate is unaffected | Steers only the web form: an agent filing through the API or `gh issue create` is not stopped; a change to the org's host configuration, the maintainer's |

## Decision

In the context of urzuahq's repositories, facing agents that filed GitHub issues because no rule said
not to, the maintainer directed (decisions 4455, 4460 and 4461) and this record proposes that each
urzuahq repository that uses urzua carries this text in its `AGENTS.md`, citing this record:
"This repository dogfoods urzua: plans, decisions, milestones, bugs and tasks are urzua records
(`urzua new` with a type this repository declares, then `urzua check`). Track all work there; never open a GitHub issue. Leave bot issues, such as
Renovate's Dependency Dashboard, alone." The aim is that an agent sees the rule where
it reads its instructions, accepting that nothing enforces it. A repository without an `AGENTS.md`
creates one with it. Accepting this record is the maintainer's act. GitHub Issues stay on: the maintainer rejected option C
in decision 4464 and option D in decision 4470. Option B stays out of urzua's product; a later harness may
offer it as configuration (agent-harness-kit, held on `MILE-395`).

## Amendment (2026-12-22): where the rejection of option D comes from, and seven repositories

Nothing decided changes. Two statements in the text above need a source or a correction:

- **Option D.** The quotation in the revision log, "we don't have to turn off issues", is about switching
  Issues off, which is option C. Dropping option D, the organisation-wide issue template, was the org
  orchestrator's reading of those words (its message 4470). The maintainer then accepted this record with
  option D stated as rejected, and that acceptance is what the rejection rests on. The template was never set
  up.
- **Seven repositories, not six.** The options table counts six places. ui-kit has since adopted urzua and
  carries the text, without product names, as that repository's own rules ask.

## Reversibility

Easy: one short text per repository.

## Consequences

- This repository's `AGENTS.md` gains the text under "The record-type workflow", with a `SPEC-19` revision
  row.
- podio, garita, platform and agent-cli-kit have no `AGENTS.md` and create one; decision-agent-kit adds
  the text to its own. ui-kit adopts urzua (decision 4466) and adds the text in the same
  pull request.
- An issue an agent still files is found by a person or a sweep.

## References

- Decision 4455 (the maintainer, relayed by the org orchestrator on 2026-12-21).
- `ADR-109` and `MILE-395`: the harness freeze and the move to agent-harness-kit.
- `SPEC-19`: this repository's agent guardrails, which govern `AGENTS.md`.
- `BUG-301`: the issue (280) this repository moved into a record under decision 4455.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-21 | Filed `Proposed`, with options A to D and a recommendation (C). **Why:** the org orchestrator relayed the maintainer's decision 4455 on 2026-12-21, which says urzuahq tracks work as urzua records and never GitHub issues, and asked for a decision record in the repository and a mechanism delivered through each repository's instructions. The choice among the options is the maintainer's. | **structural** |
> | 2026-12-21 | Narrowed to one `AGENTS.md` line per repository, with the line's text, and three options. Option B (urzua ships the line to adopters) is kept out of urzua's product. **Why:** the org orchestrator relayed the maintainer's narrowing on 2026-12-21 (decision 4460): "a plain AGENTS.md rule in each repo ... Keep the ADR small". | **structural** |
> | 2026-12-21 | The per-repository text now says the repository dogfoods urzua and lists what is a record (plans, decisions, milestones, bugs, tasks). **Why:** the maintainer asked for it, relayed by the org orchestrator on 2026-12-21 (decision 4461): "include a dogfooding instruction in the same AGENTS.md text". | **structural** |
> | 2026-12-21 | Gave the open-issue count as measured (24, not counting Renovate's dashboard) and added option D, an org-wide issue template. **Why:** the independent review of head 33e4df2 on pull request 903 found the count overstated and the `.github` route missing. | **structural** |
> | 2026-12-21 | The text names no record type (only decision-agent-kit declares `task`); the Decision states that this record proposes and the maintainer accepts; ui-kit is out of scope until it adopts urzua. **Why:** the independent review of head e09a45c on pull request 903. | **structural** |
> | 2026-12-21 | Recorded that the maintainer rejected option C (GitHub Issues stay on) and left option D open; "line" reads "text" throughout. **Why:** decision 4464, the maintainer in chat on 2026-12-21, relayed by the org orchestrator: "the user accepts ADR-116 option C in chat, and GitHub Issues stay on (D rejected)". The relay used the option letters of the version filed first, where C was this record's option A and D was its option C. The review of head ee271aa asked for the wording. Acceptance itself is the maintainer's commit. | **structural** |
> | 2026-12-21 | Recorded that option D is rejected too and that ui-kit adopts urzua. **Why:** decisions 4466 and 4470, the maintainer, relayed by the org orchestrator on 2026-12-21: ui-kit "adopts urzua", and of option D, "we don't have to turn off issues". | **structural** |
> | 2026-12-22 | `Status: Accepted`, set by the maintainer from the org status page (commit 2e83ec9, task 4470). **Why:** decision 4464, the maintainer in chat on 2026-12-21, relayed by the org orchestrator: "the user accepts ADR-116 option C in chat", option A in this record's lettering. | **structural** |
> | 2026-12-22 | Amendment of 2026-12-22: the source of option D's rejection, and seven repositories where the table says six. **Why:** the independent review of pull request 906 found that the quoted words name option C, not D. The decided text is unchanged. | **structural** |
