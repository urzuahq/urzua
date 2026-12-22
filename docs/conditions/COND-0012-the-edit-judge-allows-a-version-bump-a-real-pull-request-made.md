---
Stable-Id: 01MAFADRFAJ8JC86NCQCDMT05D
Status: Open
---
# COND-0012 — the edit judge allows a version bump a real pull request made

## Signal

Met when a release of the edit judge later than 0.3.0 answers `allow` to a pull request's whole change to a
gated file, where that change only moves the pin of a tool the repository installs to a released version, and
the pull request was really merged. The file is replayed as it was before and after. The edit judge is the
external command meant for `harness.guardrails.protected-paths.judge` (`MILE-439`, `SPEC-24`). Whoever runs the
replay records it in a milestone or a bug and names that record in `Met-by`.

Until then, turning the key on saves the maintainer nothing, and its rollout is paused.

## What was measured on 2026-12-22

The judge, at 0.3.0, was asked about every change to a gated file in the pull requests merged from 2026-11-22
to 2026-12-22, in this repository and six others. It allowed none of the 152.

| Where | Pull requests | Gated file changes | Allowed |
|---|---|---|---|
| This repository, with the gates pull request 888 left | 28 | 31 | 0 |
| Six other repositories | 76 | 121 | 0 |
| **Total** | **104** | **152** | **0** |

Most of the 152 should need a person. Only 9 do nothing but move a version, a commit or a checksum, and those 9
are the changes a judge could take off the maintainer's hands. None of the 9 is in this repository, where no
edit refused at edit time today is one the judge could allow.

None of the seven installs the judge in its CI, so it clears no approval there either.

**Method.** For each merged pull request, the squash commit's parent gives the file before, the squash commit
the file after, and git the diff. Those three, the gate entry, `urzua_version` 0.4.30 and the released
versions from `CHANGELOG.md` make one `urzua.judge/1` object (`SPEC-24`), given to the judge on stdin. The
payload left out `harness_update`: no gated path is a file `urzua harness update` writes. Pull requests came
from the host's list, or from the git history of the gated path where that list was cut off.

**Why real bumps are refused:**

- Of the 152, 33 change a file that configures the gates, which the judge always escalates.
- It reads pins only in `.github/workflows/*.yml`. Real bumps are also made in a composite action's
  `action.yml`.
- It knows only urzua's own pins. Any other tool's pin matches no rule.
- A real bump also moves a `version:` or `sha256:` value beside the pin, which no rule reads.

**The judge itself works.** In a scratch clone with it turned on, a made-up edit moving a urzua pin from 0.4.29
to 0.4.30 in a gated workflow was allowed through the editor hook. The same edit with a wrong commit was
refused, and so was the same edit with the judge not installed.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-22 | Filed `Open` with the replay of 152 gated file changes. **Why:** the org orchestrator paused the judge rollout on 2026-12-22 (decision 4392) and asked for the replay to be kept as a record "so it isn't redone". | **structural** |
