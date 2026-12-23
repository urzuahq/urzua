# Agent instructions

For any AI agent in this repository; `CONTRIBUTING.md` is the human-facing equivalent; read both, but this one states things CONTRIBUTING.md doesn't need to. Each rule below is short; the full text, with its reasons and examples, is in `docs/reference/agent-rules.md` (cited as "rules"), and none of it is optional. `docs/specs/SPEC-19-repository-agent-guardrails.md` governs this file, and its revision log is this file's change history: any substantive edit here adds an entry there in the same PR.

## What urzua is, and what it refuses to be

A governance engine for decision records as data, on one claim: **one config-driven implementation instead of every team hand-writing its own linter** (`SPEC-1`; rules, "What urzua is").
- **Config-driven is the whole thesis**: a hardcoded, type-specific assumption in Rust source is a regression (BUG-8/RFC-23/ADR-44).
- **No silent no-op**: report what was examined, not just what was found. **Blank, placeholder and pending are three field states**, never one.
- **Structural presence is not content-scope correctness**: a rule verifies a section's presence and shape, never its meaning.
- **The bar is replacement, not coexistence**: weigh work by whether it moves an adopter toward deleting their own linter.

## The record-type workflow

Seven types, each defined by its own spec: `SPEC-16` adr, `SPEC-17` rfc, `SPEC-18` spec, `SPEC-6` milestone, `SPEC-9` bug, `SPEC-10` waiver, `SPEC-23` condition. Read it before hand-writing a record. An `rfc` proposes; an `adr` decides and is frozen once `Accepted`; a `spec` is living truth, edited in place with a `Version` bump and revision row; a `milestone` is planned work; a `bug` is a found defect whose `Status` follows its `Realized-by` (`ADR-84`); a `waiver` is a reviewed exception with an `Expires` or a permanent category (`ADR-86`); a `condition` is a fact nobody builds. Pointer and narrative fields, the pipeline and each type's purpose: rules, "The record-type workflow".
- **This repository dogfoods urzua** (`ADR-116`): plans, decisions, milestones, bugs and tasks are urzua records (`urzua new` with a type this repository declares, then `urzua check`). Track all work there; never open a GitHub issue. Leave bot issues, such as Renovate's Dependency Dashboard, alone.
- **Use the tool on itself** (rules): track work as a `milestone` or `bug` through `urzua new`, not notes; a bug fixed in its PR is filed `Fixed` with its test in `Realized-by`; check each finding against both this repository's config and the engine; run `urzua check docs/`, `explain` or `graph` before assuming something is untracked; draft records with `/rfc`, `/adr`, `/milestone` and offer them when a proposal, a choice or unbuilt work appears; run the command that computes a field before hand-writing it; `urzua new`'s number is provisional, so `git fetch` and check open PRs; check `.urzua/config.yaml` before hand-writing a header or field.

## Git workflow and the review loop

Never commit to `main`: branch from an up-to-date `origin/main` and open a PR for every change. Never force-push. Reviews (rules, "The review loop"):
1. Run `@coderabbitai review` on the PR, plus any review your own tooling offers.
2. Verify every finding against the actual lines before acting; a reviewer's claim is not verification.
3. Triage each into exactly one: **fix it now** (mechanical, with a planted-violation test), **file it** (needs a decision), or **refute it** (an `Accepted` ADR already decided it).
4. Two findings with one shape mean fix the shared mechanism (`BUG-125`).
5. One PR per round, with a changeset where an adopter cares. An agent may squash-merge its own PR once every required check is green on the head and a second agent reviewed that head with nothing blocking, the PR naming the reviewer and the head (the maintainer's decision 2607). A protected path, a move to `Accepted` or a release is merged by the maintainer.

## Verify before trusting, and before calling anything done

Run the real command on real input. A fix needs a planted-violation test seen failing before and passing after; a test written after its code is proved by breaking the code. Grep the code, not the ADR; grep the corpus for any prose claim you invalidate; a change to how records are read or identified is run read-only on a real corpus too (rules, "Verify before trusting"). Ship the smallest evidenced thing, flag stale compatibility code as a bug, and never widen a config or ignore list to quiet a finding (rules, "Don't build speculative capability", "Don't patch around a finding"). Done means `make ci` passes locally and a changeset with `closes:` exists unless the change is CI config, an internal refactor or docs only (`ADR-29`, `ADR-85`).

## Status, acceptance and Accepted decisions

- **Never silently rewrite an Accepted decision**: add a dated `## Amendment (YYYY-MM-DD): <what changed>` after the Decision, or write a record that narrows or supersedes it, saying so in both; `urzua supersede <OLD> --with <NEW>` writes a replacement, run with `--apply` only when the maintainer asked, their words as `--reason`. `Status` is never silently changed during an otherwise-structural edit.
- **Filing is not deciding**: create records `Draft`/`Open`/`Planned`. Move an ADR or RFC to a decided status only when the maintainer asked, quoting them in a revision row (`ADR-89`, `ADR-102`, 2026-12-11). The PR that fully delivers a milestone sets its `Realized-by` and `Done`; a partial one adds a revision row and no locator. Any row claiming a maintainer decision quotes or cites it; a scope change keeps the item and waives it with the decision quoted; never rewrite the item to fit what was built (`ADR-96`, `ADR-101`). Full text: rules, "A record's Status".
- **Who accepts**: the protected paths, a release, host settings and anything irreversible are the maintainer's. The `authority` table, the edit-time refusal and the accepted-risk routes past the guardrail are in `SPEC-19`, "Who accepts a record in this repository, and the accepted risk"; take none of those routes.
- **Findings and the editor hook**: an `info` finding is not one to silence; when the hook blocks, fix the record and never set an override or fill `Reviewed-by`; re-pin only after reading the pinned file's diff, with `--actor agent`, a reason naming what changed, `--by` naming the human who authorised the re-pin and used only with that person's authorisation, and every re-pin line in the PR body (rules, "Findings, levels and the editor hook"). Reading records over MCP: `docs/reference/mcp.md`.

## The agent harness is frozen while it moves out

`ADR-109` moves the harness to urzuahq/agent-harness-kit (`MILE-431`). Until `MILE-395` is done, build no harness feature here: fix only a defect in shipped behaviour and record the rest as kit work (`MILE-432` to `MILE-437`, or a milestone held on `MILE-395`).

<!-- urzua-harness:begin -->
## urzua harness

This section is written by `urzua harness install` and is rewritten between its markers on every install or update. Do not edit it by hand; change `harness` in `.urzua/config.yaml` instead.

The record-edit guardrails are installed in this repository. What an agent must not do:

- Do not accept or reject a record yourself. Moving a decision record to an accepting status is a person's act. Where the configuration sets `in_session: ask` on the `acceptance` guardrail, your edit that makes such a move prompts the person to approve it, with its receipt, or, where the host shows no prompt, is refused with one question for you to ask the person with the agent's question tool, exactly as given and with no answer filled in; make that edit only when the person asks for the move, and never change a gated status without that answer (not from a shell command, not from a subagent). Never write a receipt row or an approval yourself: they record the person's answer. When the edit is refused, do what the refusal says.
- Do not set a hook override to get a blocked edit through. A named override is recorded for review; it is the maintainer's to take.
- Do not edit the harness itself: the agent's hook settings, `.git-hooks/`, `.urzua/config.yaml` and the CI workflows are protected paths, and so are the files the harness keeps for itself (`.urzua/cache`, `.urzua/harness.lock`, the override log, the whole git directory `.git` and any `.git` pointer file).
- Write records with their drafting commands and `urzua new`, not by hand; run `urzua check` before committing.

Where `authority` is declared, the engine refuses an agent's Write, Edit, MultiEdit or NotebookEdit, or a file-writing MCP tool, that moves a record to a status a gate names or writes a protected path (a hard link to one included), and no override lifts it; a person edits outside the agent harness. Where `protected-paths` names `refuse_at_edit`, only the protected paths it lists and the files the harness keeps are refused, and an edit to any other protected path goes through and is reported after it; do not make one. When urzua cannot run, a hook lets the action through with a `not-run` report and only CI judges the change. Under `in_session: ask` a move to a gated status is instead put to the person through the agent's permission prompt, or, where the host shows none, through one question urzua wrote, whose approving answer the next matching edit uses once; it is refused where the person cannot be asked. That is a guard for the normal case, not a security boundary: the host and its permission layer are trusted to report the person's answer, so a hook or host program that answers in the person's place, or a shell command that writes an approval into the git directory, gets past it. That is the whole claim. Accepted risk, documented by the maintainer on 2026-11-05 and narrowed on 2026-11-06 and 2026-11-07: a shell command that writes a status or edits a guardrail or a file the harness keeps (the post-command check reports it after the command, a gitignored protected file, a record hidden with `git update-index --assume-unchanged` and a commit the same command makes included, when that guardrail is on; it reports a repeat of a change it has already reported only once; nothing stops it), `git commit --no-verify`, a pull request that changes its own workflow, and an agent acting under the maintainer's token (CI proves who authored the pull request, not who decided) all get past it. Do none of these.

The editor hook judges a Write, Edit, MultiEdit or NotebookEdit of a record before it lands. It cannot see a shell command that writes a record, so run `urzua check` after one. Only the verdicts of `urzua harness run` bind; this text is advisory.
<!-- urzua-harness:end -->
