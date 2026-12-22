---
Stable-Id: 01MAF7HA065QVG1B4K7AGQQGFZ
Status: Open
---
# COND-0011 — decision-agent-kit's edit judge allows a version bump a real pull request made

## Signal

Met when a decision-agent-kit release later than 0.3.0 answers `allow`, through `dak judge edit`, to a pull
request's whole change to a gated file, where that change only moves a urzua or garita pin to a released
version and the pull request was merged in a urzuahq repository. The file is replayed as it was before and
after. platform's pull requests 55, 59 and 63 are ready cases. Whoever runs the replay records it in a milestone or a bug and names that record in
`Met-by`.

Until then, turning on `harness.guardrails.protected-paths.judge` (`MILE-439`) saves the maintainer nothing,
and its rollout is paused in every urzuahq repository.

## What was measured on 2026-12-22

decision-agent-kit 0.3.0 was asked about every change to a gated file in the pull requests merged from
2026-11-22 to 2026-12-22. It allowed none of the 152. Most of them should need a person: only 9 of the 152 do
nothing but move a version, a commit or a checksum, and those 9 are the changes a judge could take off the
maintainer's hands:

- three urzua pins and one garita pin, in platform's pull requests 55, 59 (both) and 63;
- platform's pins of its own actions, in its pull request 9;
- decision-agent-kit's own version in its plugin manifests, two files each in its pull requests 112 and 120.

| Repository | Pull requests | Gated file changes | Allowed | Refused at edit time today |
|---|---|---|---|---|
| urzua (gates as pull request 888 left them) | 28 | 31 | 0 | release workflows only |
| platform | 29 | 56 | 0 | nothing: no urzua hook |
| garita | 32 | 45 | 0 | nothing: no urzua hook |
| decision-agent-kit | 6 | 9 | 0 | all 6 pull requests |
| podio | 3 | 5 | 0 | nothing: no urzua hook |
| agent-cli-kit | 0 | 0 | 0 | nothing: no path gate |
| taskmarket (daydreamsai) | 6 | 6 | 0 | all 6 pull requests |
| **Total** | **104** | **152** | **0** | |

No repository installs `dak` in its CI, so the judge clears no approval there either.

**Method.** Merged pull requests came from `gh pr list`; for taskmarket, whose list is cut off after six days,
they came from the git history of its one gated path. For each, the squash commit's parent gives the file
before, the squash commit the file after, and git the diff. Those three, the gate entry, `urzua_version` 0.4.30 and the released
versions from `CHANGELOG.md` make one `urzua.judge/1` object (`SPEC-24`), given to `dak judge edit` on stdin.
The payload left out `harness_update`: no gated path is a file `urzua harness update` writes.

**Why real bumps are refused:**

- Of the 152, 33 change `.urzua/config*` or `.garita/`, which the judge always escalates.
- It reads pins only in `.github/workflows/*.yml`. platform's bumps (its pull requests 55, 59 and 63, and 66,
  open when this was measured) are in `ci/actions/install-*/action.yml`.
- It knows only urzua's pins. A garita pin matches no rule.
- A real bump also moves a `version:` or `sha256:` input. decision-agent-kit's pull request 47, whose file is
  not gated, is allowed once its `version:` line is left out, and escalated as merged.

**The judge itself works.** In a scratch clone with it turned on, a made-up edit moving a urzua pin from 0.4.29
to 0.4.30 in a gated workflow was allowed through the editor hook. The same edit with a wrong commit was
refused, and so was the same edit with no `dak` installed.

When the signal is met, platform is the first repository to try. It would also need the urzua hook, or `dak`
in its CI.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-22 | Filed `Open` with the replay of 152 gated file changes. **Why:** the org orchestrator paused the judge rollout on 2026-12-22 (decision 4392) and asked for the replay to be kept as a record "so it isn't redone". | **structural** |
> | 2026-12-22 | The signal names which bumps count and which releases; the text says that 9 of the 152 changes are version bumps, and how taskmarket's pull requests were found. **Why:** the independent review of head a9de006 on pull request 909. | **structural** |
