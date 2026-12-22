---
Stable-Id: 01MAF6TXMHKBB573YGCCABFMA6
Status: Open
Found-in: 'pull request 900 (2026-12-21), opened by an agent with the maintainer''s gh login'
Realized-by:
Implements:
---
# 302 — An agent that opens a pull request with a maintainer's login passes the decider gate, because authorship counts as approval

## What was wrong

`diff.decider-required` clears a gated change when the pull request's author is in the decider group. This
repository declares `evidence: [pr-author, pr-approver]`, so authorship by the maintainer counts as the
maintainer's approval. An agent that opens a pull request with the maintainer's `gh` login, not as the
`urzuahq-agents` App, therefore passes the gate with nobody having approved anything.

It happened. On 2026-12-21 an agent opened pull requests 894 to 897 and 899 to 904 with plain `gh pr create`,
which on that machine is the maintainer's login. Pull request 900 then changed
`.github/workflows/checks.yml`, a gated path at the time. Its `authority gate (base branch build)` passed at
head c832b33 with no review on the pull request. The change itself was the maintainer's own Apply, and 900
was not merged on that verdict. Of the ten, only 900 touched a gated path.

Nothing behind the gate catches it for `.urzua/config.yaml`, which holds the authority table: it is gated
here but has no line in `.github/CODEOWNERS`, so the ruleset's code-owner review does not apply to it.

## Why nothing caught it

`ADR-89` records that `pr-author` "proves nothing about who accepted" while agents share the maintainer's
token, and describes a distinct agent identity as a future option, not decided there. The App exists since 2026-12-01, but nothing makes
an agent use it: the maintainer's login is still the default `gh` account on the machines agents run on, and
no check compares who opened a pull request with who wrote it.

## Fix options (not chosen)

1. **Recommended: `evidence: [pr-approver]` in this repository.** The maintainer's approval of the head is
   then the only thing that clears a gated change, whoever opened the pull request. The cost falls on a pull
   request the maintainer opens by hand: GitHub lets nobody approve their own, so a gated change in one needs
   the ruleset's organisation-admin bypass. Those are rare, since the maintainer's changes arrive by Apply on
   a branch an agent opened. The same goes for a gated pull request an agent opens with the maintainer's login
   by mistake: it can no longer pass quietly, and has to be reopened as the App. `ADR-89` says a
   single-maintainer repository "cannot use `pr-approver`", because every pull request there was the
   maintainer's own; it holds no longer where agents open theirs as the App. It is one line in
   `.urzua/config.yaml`, which is the maintainer's to change.
2. **Take the maintainer's `gh` login off the machines agents use,** or make the App the default account
   there. This is the only option that also stops an agent from submitting the approval itself: whoever holds
   that login can approve as the maintainer, so option 1 stops the accident and not a deliberate act. It is
   the maintainer's to do, and other tools on those machines use the login.
3. **Leave `pr-author`, and add `.urzua/config.yaml` to `CODEOWNERS`.** The code-owner review then backs the
   gate for that file. The gate itself still reports a pass that means nothing.

Options 1 and 2 together close it. The engine needs no change: `evidence` is already configuration. Its
default, `pr-author` alone, is `BUG-247`'s subject.

## References

- `.urzua/config.yaml`, `authority`: `evidence` and the comment naming the App.
- `ADR-89` section 4 and its accepted risks; `SPEC-19`, "Who accepts a record in this repository".
- `BUG-247`: the opposite failure, author-only evidence locking an App-authored pull request out.
- Pull request 887: the gate becoming its own required check.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-22 | Filed `Open`. **Why:** the org orchestrator asked on 2026-12-22 (reply to 4392) whether the gate should count a pull request's author as an approver "when an agent can open PRs with the maintainer's login", and for a bug record with a recommendation. Choosing an option is the maintainer's. | **structural** |
> | 2026-12-22 | Option 1's cost now covers a gated pull request an agent opens with the maintainer's login, and `ADR-89`'s line against `pr-approver` is quoted and answered. **Why:** the independent review of head a44d196 on pull request 908. | **structural** |
