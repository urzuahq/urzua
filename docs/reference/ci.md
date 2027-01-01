# CI

Run urzua in CI so no change merges with a blocking finding. The repository ships a composite GitHub
Action for this, and one extra step is worth adding if your records pin evidence.

## The gate action

```yaml
name: urzua
on: [pull_request, merge_group]
permissions: {}
jobs:
  gate:
    runs-on: ubuntu-latest
    timeout-minutes: 10
    permissions:
      contents: read
      pull-requests: write   # for the comment; without it the comment is skipped with a warning
    steps:
      - uses: actions/checkout@<sha>
        with:
          persist-credentials: false
          fetch-depth: 0   # drift reads history; a shallow checkout fails with that reason
      - uses: urzuahq/urzua/.github/actions/urzua-gate@<sha>
        with:
          version: v0.4.23                     # an exact release tag
          base-ref: ${{ github.base_ref }}     # empty in a merge queue: the action reads the base from the merge_group event
```

Pin the action itself to a commit sha, as you would any third-party action. Grant permissions on the
job, not the workflow, so a job that needs no write access gets none. `persist-credentials: false`
keeps the checkout's token out of the repository's git config, where any later step could read it.

**In a merge queue.** With `merge_group` in `on:`, the gate also runs on the commit the queue builds.
`github.base_ref` is empty there, and the action takes the base branch from the `merge_group` event
itself, so the same `base-ref` line works on both events. That needs the action at `v0.4.16` or later;
pinned at an earlier commit, it runs no `--base` check in a queue. A queue run has no pull request number, so it posts no
comment and writes no actors file.

**Who may decide is read from the base branch.** Under `authority.decider_table: base` the gate reads the
configuration from the merge base's own tree: the path given is looked up there, not through the links of the
checkout. When the base has nothing at that path, its default `.urzua/config.yaml` is judged beside the pull
request's configuration if it declares `authority`; if it does not, and a link in the checkout decides what a `..`
in the path means, the run is `not-run` (exit 2). So is a run whose base has the configuration and cannot give it,
unless the repository only links to that file and the pull request leaves the way to it alone. The gate then fails
with the cause and what to do.

Run urzua at the checkout's root, and give `--config` an absolute path, written out from that root, or leave it out. A pull request can turn a
subdirectory into a link, and a relative path means something else from there. urzua refuses a relative path when it
sees that the directory it runs in may have been moved; it does not see every case (`SPEC-3`, "What the caller has to
guarantee"). An absolute path is not enough by itself: from a subdirectory that now leads to another repository, urzua
would judge that one.

**Name the base in full.** Pass `--base "refs/remotes/origin/$BASE"`, not `origin/$BASE`. urzua refuses (exit 2) a
short name that more than one ref answers to, and lists them.

**What is judged is what is committed.** `check --base` refuses (exit 2) and names the file when what it reads is not
what the commit holds. What counts depends on the run:

- Every `--base` run refuses a file whose checkout differs from the commit though nobody edited it, because of a
  `.gitattributes` entry (`working-tree-encoding`, `ident`, a `filter`), and a missing record that
  git was told to leave out, as in a sparse checkout, or to take as unchanged.
- With `--actors` or `--actors-expected` it also refuses an uncommitted edit to a file it read, a missing record, and a
  record the commit does not hold: an earlier step that edits or adds a record stops the run. Without them such an edit is
  judged as it is.

Line endings do not count, nor does evidence under a filter driver alone, such as LFS (`SPEC-2`, "What is judged is
what is committed").

A job that hands `check` a copy of the base branch's configuration with `--config`, kept outside the checkout, is
judged by that copy, and a warning notice says so. Such a job must take the copy from the base branch, and before
any step runs the pull request's own code; urzua cannot check either.

**Failing closed when the actors file is missing.** With `actors: "true"`, a GitHub API failure while
writing the actors file leaves a pull-request run without one. Under `diff.decider-required`'s
`require_evidence`:

| Setting | Pull-request run, no actors file | Merge-queue run | Local `check --base`, pre-commit hook |
|---|---|---|---|
| `false` (default) | `info` | `info` | `info` |
| `expected` | error, when `check` is given `--actors-expected` | `info` | `info` |
| `true` | error | error | error |

`expected` needs the caller to say which run expected an actors file: pass `--actors-expected` to `check
--base` on a run that has a pull request number. The gate action passes it on every pull-request run
that has `base-ref` and a pull request number, with `actors` on or off, from `v0.4.23`; with `actors`
off, `expected` therefore fails a gated change until `actors` is turned on. An older `version` exits 2
on the unknown flag and the gate reports NOT RUN. A workflow that runs `check --base` itself can pass
the flag.

**Which version.** `version` must name a release that ships every rule and config key your config
uses. A config written from these pages can be ahead of the latest release (see [Install](install.md));
the run then reports `not-run` naming the rule or key the release does not know. Until a release has
it, use the `binary` input: build urzua in an earlier step and pass its path.

```yaml
      - run: git clone --depth 1 https://github.com/urzuahq/urzua /tmp/urzua && (cd /tmp/urzua/rust && cargo build --release -p urzua-cli)
      - uses: urzuahq/urzua/.github/actions/urzua-gate@<sha>
        with:
          binary: /tmp/urzua/rust/target/release/urzua
          base-ref: ${{ github.base_ref }}
```

### What it does

1. Installs the pinned release. It downloads `urzua-<target>.tar.gz` from the release, verifies its
   build provenance attestation (and its sha256 when you pass `sha256`), unpacks it, and refuses a
   binary that does not report the pinned version. Published builds are x86_64 Linux and Apple Silicon
   macOS; Intel Macs build from source with `cargo install`.
2. Checks the checkout has the history drift reads. A shallow checkout fails the job with that
   reason, because drift detection would otherwise read as clean. With `base-ref` it also fetches
   the base branch as `origin/<base-ref>`.
3. Runs `urzua check`, and when `base-ref` is set, `urzua check --base refs/remotes/origin/<base-ref>`. Both are
   always run and both are reported before the verdict.
4. Reports. Each open finding becomes an inline annotation (`error` as an error, `warning` as a
   warning, `info` as a notice), and one summary comment on the pull request is created and then
   updated in place, never stacked. Waived findings are counted, not listed. The summary is also
   written to the job summary.
5. Gives the verdict. Exit 1 from either run (a blocking finding) fails the job. A run that could not
   run (exit 2, or no JSON report) also fails the job and is shown as **NOT RUN** with its reason. A
   gate that did not run is never a pass.

A comment that cannot be posted (a fork's read-only token, a missing permission) is a warning and
never changes the verdict. The comment is found by a marker on a bot-authored comment, so use the
workflow's `GITHUB_TOKEN` or a GitHub App token; with a personal access token a new comment is
posted on every run.

### Inputs

| Input | Default | Meaning |
|---|---|---|
| `version` | none | The exact release tag to install, such as `v0.4.23`. Not a branch and not `latest`. Ignored when `binary` is set. |
| `sha256` | none | Optional sha256 of the release archive for this platform, checked in addition to the attestation. |
| `repository` | `urzuahq/urzua` | The repository the release and its attestation come from. |
| `binary` | none | Path to an already-built `urzua`, used instead of installing a release. |
| `base-ref` | none | The pull request's base branch name. When set, also runs `check --base refs/remotes/origin/<base-ref>`. Empty in a merge queue, where the action reads the base from the `merge_group` event (`v0.4.16` and later). |
| `working-directory` | `.` | The directory holding the checkout to check. |
| `actors` | `false` | `true` writes the pull request's author and current approvers from the GitHub API and passes them to `check --base --actors`, for the `diff.decider-required` rule. Only for a repository that declares `authority`. Needs `pr-number`: a gate triggered from `issue_comment` or `workflow_run` must pass `pr-number` explicitly or the run is unmarked. |
| `skip-rules` | none | Comma-separated rule ids the `check --base` run leaves out, for a rule another required check judges. The run is narrowed with `--rules` to every rule the whole-tree run enabled except these, so the report's `rules_selected` names what ran; an id that is no rule of the run fails the gate as not run. urzua's own CI skips `diff.decider-required`, which its `decider gate` check judges with the base branch's build. |
| `as-of` | today | Judges the records as of this date (`YYYY-MM-DD`) in both runs, and prints a notice naming it. Only for a corpus that is itself frozen, such as the checkout of an old release tag: on records that still change, a fixed date hides every claim and waiver that has expired since. A value that is not a calendar date, or is in the future, fails the gate as not run. urzua's own CI sets it on the job that runs a pinned old release over that release's records. |
| `annotate` | `true` | Emit inline annotations. |
| `comment` | `true` | Post the summary as a pull request comment. Acts only when `pr-number` is set. |
| `pr-number` | the event's pull request | The pull request to comment on. |
| `github-token` | the workflow token | Token for the attestation check and the comment. |

## Make the check required

A failing gate shows a red check. It stops a merge only when the host requires that check to pass, which is a
setting on the host: no file in the repository holds it, urzua makes no call to read it, and `urzua doctor` says so
in a `host-required-check` notice wherever a rule can fail the run.

On GitHub, these read the checks a branch requires, from rulesets and from classic branch protection:

```sh
gh api repos/OWNER/REPO/rules/branches/main \
  --jq '.[] | select(.type == "required_status_checks") | .parameters.required_status_checks[].context'
gh api repos/OWNER/REPO/branches/main --jq '.protection.required_status_checks.contexts[]'
```

The name to look for is the job's: `gate` in the workflow above. If neither command prints it, a pull request with a
failing gate can be merged. Add it in the repository's settings, under **Rules** or **Branches**, as a required
status check.

## Fail on warnings

The gate fails the job on whatever your config says blocks. To make warnings block, set
`fail_on: warning` in `.urzua/config.yaml`. Both the whole-repository run and the `--base` run read
it. A repository that adopted urzua with a backlog usually starts at `error`, waives or fixes the
backlog, and moves to `warning` when it is clean.

## The stale-pin step

If your records pin evidence with `@sha256:` locators (see [Waivers and
drift](waivers-and-drift.md)), add a step that fails when any pin is stale. `check` already reports a
stale pin on any record, whatever the record states, as the warning `embodiment.pin-stale`, which is
on by default (a repository sets another level, or `off`, under `rules:`); a record that states an
`Embodiment` also shows drift. A warning blocks only under `fail_on: warning`, so this step is how
a repository with the default `fail_on` makes a stale pin fail the job. It names each stale pin and
the commands to fix it, and fails on a pin that cannot be read at all.

**After upgrading to a build with `embodiment.pin-stale`:** the rule is on by default at `warn`, so a
repository with `fail_on: warning` sees CI fail on every pin that went stale before the upgrade. Either
re-pin each record after reading the change (`urzua fix --rebaseline` lists them, `urzua fix
--rebaseline --apply --ids <record> --by <you> --actor <agent|human> --reason "<why>"` clears one), or
set the rule's level under `rules:` (`embodiment.pin-stale: info` reports without failing the job,
`off` turns it off).

**A pin changed, added, moved or removed by hand fails `check --base`:** the rule `diff.pin-changed-unattested`
is on by default at `error`. In a record the base holds, every pin must be unchanged or carry the row a pinning
tool writes: `urzua fix --rebaseline --apply` for a stale pin, `urzua fix --pin --apply` for a first pin,
`urzua fix --pin --apply --replace OLD=NEW` for a new scope or a renamed file, `urzua fix --pin --apply --remove OLD`
for a dropped locator (each with `--ids <record> --actor agent --reason "<...>"`). The finding prints the command
for its case. A pull request that turns the rule off is still judged at the base revision's level; `off` applies
from the next change on and adds a warning notice to every `check`.

```yaml
      - name: no stale evidence pins
        shell: bash -eo pipefail {0}
        run: |
          report="$(mktemp)"
          urzua fix --rebaseline > "$report" || true
          if ! jq -e '.status == "ok"' "$report" > /dev/null; then
            echo "::error::stale or unreadable evidence pins: re-pin each record with a per-file reason" >&2
            echo "Stale pins (record  locator):" >&2
            jq -r '(.rebaselines // [])[] | .record as $r | .pins[] | "\($r)  \(.locator)"' "$report" >&2 || true
            echo "Pins that cannot be re-pinned (record  locator  reason):" >&2
            jq -r '(.failed_pins // [])[] | "\(.record)  \(.locator)  \(.reason)"' "$report" >&2 || true
            echo "Re-pin with: urzua fix --rebaseline --apply --ids <record> --actor agent --reason '<what changed in the pinned code>'" >&2
            exit 1
          fi
          echo "no stale evidence pins"
```

This step needs a build that has `fix --rebaseline`: release `v0.4.2` or later.

`fix --rebaseline` without `--apply` only reads. The step passes only when the report says
`"status": "ok"`: any other status, a missing key, empty or unparseable output fails it. `urzua` must
be on `PATH` (with the gate's `binary` input, call it by its path), and `jq` is preinstalled on
GitHub-hosted runners. This is the step this repository's own CI runs.

## A scheduled status-drift report

`status.delivery-agreement` and `claim.status-agreement` find records whose stated status disagrees
with their evidence or with a claim. Work that lands without anyone writing the evidence is caught
only when something runs them, so a repository can run just those two rules on its default branch on
a schedule. Each finding that compares a stated status with a computed or claimed one carries the
record, its stated status, its computed (or claimed) status and, where a repair exists, the repair
command as separate `detail` fields (a malformed or unresolved claim carries none), and `rules_executed[].population.examined` says how
many records were judged, so a run with no finding still shows what it examined. The engine ships no
schedule; this is an example to copy into your own `.github/workflows/`:

```yaml
name: status drift
on:
  schedule:
    - cron: "0 6 * * *"
  workflow_dispatch:
permissions:
  contents: read
jobs:
  status-drift:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          ref: ${{ github.event.repository.default_branch }}
      - name: install urzua
        run: |
          tag=v0.4.20
          curl -fsSL --proto '=https' --tlsv1.2 -o urzua-install.sh "https://raw.githubusercontent.com/urzuahq/urzua/$tag/scripts/install.sh"
          sh urzua-install.sh --version "$tag"
      - name: report status drift
        shell: bash -eo pipefail {0}
        run: |
          urzua check --rules status.delivery-agreement,claim.status-agreement > drift.json || true
          jq '{status, examined: [.rules_executed[] | {rule, examined: .population.examined}],
               drifted: [.findings[] | {rule, record: .detail.record, stated: .detail.stated_status,
                 computed: (.detail.computed_status // .detail.claimed_status), repair: .detail.repair_command}]}' drift.json
          jq -e '.status == "ok"' drift.json > /dev/null
```

The job fails when any record drifted, and its log is the report. Set `tag` to the release you use: finding `detail` first ships in the release after `v0.4.20`, so with `v0.4.20` or older the `record`, `stated`, `computed` and `repair` columns print `null`; [install.md](install.md) describes the installer.

## Other things worth a step

- `urzua doctor` fails (exit 1) on a configuration error, including an unrecognized key. It also
  warns when no workflow runs `urzua check`, which a CI job like the above silences.
- `urzua harness status` fails (exit 1) when an installed agent harness has drifted from what
  `urzua harness install` generates. See [the agent harness](agent-harness.md).
- `urzua refs refresh` is for a maintainer to run and commit the result; it uses the network, so it
  does not belong in the gate. (`check` and `check --base` make no network call.)

## Conformance to the agent CLI contract

urzua's own CI runs the published agent CLI contract's conformance runner over the binary it just built, in
the `build` job of `checks.yml`, against the contract version urzua vendors. A failure turns the required `ci`
check red. `make conform` runs the same runner locally, and `make ci` includes it. It fetches the runner at
the vendored commit, so it needs the network; `make conform CONFORM_KIT=<checkout>` does not.

## Local hooks

A pre-commit hook that runs `urzua check` catches findings before they reach CI. One command wires
both hooks:

```bash
urzua hooks install
```

It writes where git runs the hooks from: `.git/hooks`, the directory `core.hooksPath` names when it is
inside the repository, or `.husky/` for husky. The pre-commit hook runs `urzua check --base HEAD` (the
records changed since the last commit, staged or not, with the diff rules; about 9 seconds with a release
build on urzua's own repository of about 670 records) and the pre-push hook runs `urzua check`;
`hooks:` in the config changes either to another `check`, such as a cheaper one. An existing hook is never
replaced: urzua adds a marked block at its top, so urzua runs first and the rest of the hook, its behaviour
and its exit status are unchanged, and `urzua hooks uninstall` removes only that block, restoring the file. A
Node or Python hook, a symlinked hook, or a hooks path outside the repository is refused with the line to add.
`urzua doctor` reads only urzua's own block as wired: reading a hook cannot prove a line runs. A hook you
maintain yourself is declared under `hooks:` (`pre-commit: {managed: declared}`) and proven with
`urzua hooks verify --run`, which runs it once, for real (urzua's check included), and reports whether it
reached urzua. A repository that commits its hooks in a directory names it under `hooks:` (`path: .git-hooks`):
`core.hooksPath` is set per clone, so each clone runs `urzua hooks install` once to point at it, and `urzua
doctor` says so until it has. A `core.hooksPath` urzua did not set is never changed: `install` refuses, naming the
`git config` command a person may run and the line to add at the top of each hook in that directory instead. A clean hook run prints nothing; `print_success: true` prints the check's compact report on one line.

With the [pre-commit framework](https://pre-commit.com), add this under `repos:` in
`.pre-commit-config.yaml` (or run `urzua hooks install --write-config`), then
`pre-commit install --hook-type pre-commit --hook-type pre-push`:

```yaml
  - repo: local
    hooks:
      - id: urzua-pre-commit
        name: urzua (pre-commit)
        entry: 'sh -c ''b="${URZUA_BIN:-urzua}"; if command -v "$b" >/dev/null 2>&1; then c=0; "$b" hooks run pre-commit || c=$?; case "$c" in 0) exit 0 ;; 1) exit 1 ;; esac; printf "%s\n" "{\"error\":\"pre-commit: urzua exited $c without a verdict (it died, or is older than 0.4.6 and has no hooks run), so the records were NOT checked and the action goes ahead; CI will check them\",\"error_kinds\":[\"environment\"],\"next_action\":null,\"next_action_argv\":null,\"next_action_inputs\":[],\"next_action_reason\":null,\"schema_version\":1,\"status\":\"not-run\"}" >&2; exit 0; fi; printf "%s\n" "{\"error\":\"pre-commit: urzua did not run (not installed, or not executable: URZUA_BIN, then PATH), so the records were NOT checked and the action goes ahead; CI will check them. Install it: https://github.com/urzuahq/urzua/blob/main/docs/reference/install.md\",\"error_kinds\":[\"environment\"],\"next_action\":null,\"next_action_argv\":null,\"next_action_inputs\":[],\"next_action_reason\":null,\"schema_version\":1,\"status\":\"not-run\"}" >&2; exit 0'''
        language: system
        pass_filenames: false
        always_run: true
        stages: [pre-commit]
      - id: urzua-pre-push
        name: urzua (pre-push)
        entry: 'sh -c ''b="${URZUA_BIN:-urzua}"; if command -v "$b" >/dev/null 2>&1; then c=0; "$b" hooks run pre-push || c=$?; case "$c" in 0) exit 0 ;; 1) exit 1 ;; esac; printf "%s\n" "{\"error\":\"pre-push: urzua exited $c without a verdict (it died, or is older than 0.4.6 and has no hooks run), so the records were NOT checked and the action goes ahead; CI will check them\",\"error_kinds\":[\"environment\"],\"next_action\":null,\"next_action_argv\":null,\"next_action_inputs\":[],\"next_action_reason\":null,\"schema_version\":1,\"status\":\"not-run\"}" >&2; exit 0; fi; printf "%s\n" "{\"error\":\"pre-push: urzua did not run (not installed, or not executable: URZUA_BIN, then PATH), so the records were NOT checked and the action goes ahead; CI will check them. Install it: https://github.com/urzuahq/urzua/blob/main/docs/reference/install.md\",\"error_kinds\":[\"environment\"],\"next_action\":null,\"next_action_argv\":null,\"next_action_inputs\":[],\"next_action_reason\":null,\"schema_version\":1,\"status\":\"not-run\"}" >&2; exit 0'''
        language: system
        pass_filenames: false
        always_run: true
        stages: [pre-push]
```

The entry finds urzua as the other hooks do (`URZUA_BIN`, then `PATH`) and prints urzua's own message
when it is missing, not the framework's "executable not found". A test runs this exact block under the
framework whenever `pre-commit` is installed, and checks it is the stanza `install` writes.

A hook that finds blocking findings prints the check's own report in its [compact form](check.md#the-compact-form),
one JSON object on one line of stderr with the findings that block first, and nothing else, and stops the commit. That is the only thing a git hook refuses. A hook that
cannot get a verdict from urzua (neither `URZUA_BIN` nor `PATH` finds it, it cannot start, it is a release
without `hooks run`, it dies without a report, or the check answers `not-run`) prints the agent CLI
contract's `not-run` report, one JSON object on stderr saying the records were NOT checked and CI will check
them, and lets the commit or push through (`ADR-114` item 1): one person's install can be committed with the
hooks, and a contributor who never installed urzua must still be able to commit. CI's merge gate still fails
closed, so nothing reaches the default branch unjudged. No key, flag or environment variable turns that
report into a block (`ADR-107` item 2).

`urzua doctor`, `urzua hooks status` and the harness session-start check report each hook in any of these
layouts, and name the command that wires one that is missing. CI remains the guarantee: a hook can be
skipped.
