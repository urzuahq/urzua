---
Stable-Id: 01M25Z28TWN477D6XASYT4TKW7
Status: Shipped
Embodiment: Verified
Realized-by: code:.github/workflows/ci.yml@sha256:a023f610d5389bf006b9223becef574c5b13f6f6907ddf1c92f0ff8cb90aea02, code:.github/workflows/checks.yml@sha256:95c32708b292efdd58440c16f95c1ca9c1b482f0b36127d9be6077017d746f23, code:.github/workflows/prepare-release.yml@sha256:feeb1717a47e3c3a037051446600256345c95b62db3aba3849977f121731e105, code:.github/workflows/publish-release.yml@sha256:b1eef1b1e6cf6b4b87cf91e7e1cd543d3d297ebf3ed45864622ef245c1298e50, test:.github/scripts/release-guard.test.sh@sha256:5fca6fe029d9bc486b023e4a401d0ae297f0e4e57ed9bb7a4f54fe62f9ceb82f, test:.github/scripts/release-invariants.test.sh@sha256:bad4e928f6ec418e1ddd6595b734597841c20ad2cef881359898e5899f44dad7, test:.github/scripts/test-no-leak.test.sh@sha256:36c44d3cd4c56c6483e31d10e31ce44b29db039518446a3f305a1f1f4a2bce9d, test:.github/actions/urzua-gate/test.sh@sha256:f5af91596a809d0d7b6b8d1ac8d779f7dbf3daa2e15468ac52da5712d4f599f1, code:scripts/install.sh@sha256:bdf702391dd9184a10013e1305cf870c12813920c74678f4e7f70ac450878c95, test:scripts/install-test.sh@sha256:cd8b216d2a197c9e9e18585fae8f55730e2c83c1ae2c608efaa18e2c491e37f1, code:.github/scripts/base-authority-gate.sh@sha256:0158097b2958d1f719d924b2b9e61c96717e9a69b9545bd29e782e7d7615f409, test:.github/scripts/base-authority-gate.test.sh@sha256:8c2d6c776450b6a3d928e642543e3598fd3e08a49e05ecb1713c39ea8f6b4931
Date: 2026-09-10
Version: '0.44'
Author: beauwilliams
Subject: 'This repo''s own CI/CD pipeline -- gating, release cutting, and distribution, as one buildable reference.'
Implements: ADR-13, ADR-45
Parent: —
---
# SPEC-20 — CI/CD pipeline

## Purpose

This repo's own continuous integration and release pipeline, governed as one coherent feature area
(ADR-41's own "coherent feature area, decided editorially" principle applied here for the first
time to infrastructure rather than a record type): what gates a PR, how a release is cut, and how
binaries reach a user. Previously spread across several ADRs (`ADR-13`, `ADR-28`, `ADR-29`, `ADR-45`)
and four workflow files with no single document naming the whole shape. Not a schema spec — nothing
here is a `record_type`; this is process, realized entirely in `.github/workflows/*.yml` and
`knope.toml`.

## `ci.yml` and `checks.yml` — the PR/push gate

`ci.yml` runs on `pull_request` (`opened`, `synchronize`, `reopened`, exactly the set RFC-1 R2's
workflow lint allows), `merge_group` and `push` to `main`. No label type and not `edited`: a label or a
title edit changes nothing the workflow checks, and under the old rule any second event for the same commit
(in `BUG-222`, a `labeled` one) cancelled a correct run. The `changeset` job reads its label live
(`BUG-34`), so a label applied after a run started takes effect on a re-run or the next push (`BUG-15`). So an edit starts
no run and neither does a base-branch change (push a commit to re-check), and there is no `workflow_dispatch`: a manual
run on a PR branch lands in its own concurrency group and can post a green `ci` over a failed changeset
gate (`BUG-223`). It is deliberately unfiltered (no
`branches:`/`paths:` restriction) — a filtered required check can fail to report on a PR that doesn't
touch the filtered paths, deadlocking a merge that requires it. Concurrency is per job, not per workflow:
each job's group is the workflow, the job, its matrix index and the pull request number (the commit off a
pull request), so a push to `main` or a merge-queue entry gets its own groups and one run never holds the
`ci` job behind another. Each group names its job literally, because `github.job` is empty in a
job-level group. A pull-request event cancels the job in progress in its group, and since only a new commit,
an open or a reopen starts a run, a label never cancels a correct run (`BUG-222`); a push to `main` and a
merge-queue run are never cancelled, so they always finish.

Lanes (RFC-1 R13). A `changes` job runs platform's `changes` unit over a full-history checkout. A pull
request takes the fast lane: the rust tests run only over the workspace packages it touches. The unit
falls back to the full lane for `Cargo.lock`, the toolchain, `.github/**`, shared configuration, a package
other members depend on, a deletion or rename, or more than thirty files; `ci.yml` adds one more fallback,
any changed path outside `rust/crates/<package>/`, because the rust tests read the records, the
configuration and the release tree. The merge queue and a push to `main` always take the full lane. The
other jobs run in both lanes. **`full.yml`** runs every check except `changeset` and the `decider` workflow, with
the rust tests on `ubuntu-latest` and `macos-latest`, nightly and on `workflow_dispatch`; its aggregate job
is `full`, never `ci`, so it never satisfies the required check.

The required check is the aggregate job **`ci`**. It `needs` every other job, runs `if: always()`, and
runs platform's `ci-gate` unit, which fails when any of them failed, was cancelled or was skipped; the one
allowed skip is `changeset` outside a pull request; `changes` is a need like any other. The unit also fails
a pull request into any branch but the default one, such as one stacked on another pull request: retarget
it to the default branch, then push or reopen it, since a re-run keeps the old base. `ci` judges
the build, the tests and that base only, never who may make a change: that is the second required check,
**`decider gate`** (below), so a red `ci` is a defect or a pull request into another branch, and a ruleset
needs no bypass for a change waiting on a person's approval (`BUG-295`). `ci` and `decider gate` are the only names a ruleset should
require; the jobs nested inside a called workflow have unstable names (`ADR-95`).

Shared units. The aggregate gate, the changeset gate, the workflow lint and the knope install are the
org's shared CI units, `urzuahq/platform/ci/actions/<unit>`, pinned by commit sha; the workflow files name
each sha and its version. The nextest, cargo-deny and cargo-machete installs are pinned inside platform's reusable `rust.yml`
(below), which this repository pins by its own sha. Their own tests (the gate's planted-violation cases and
the one-place tool pins) run in that repository's CI; this one trusts the pinned shas, and a bump is a
change to those shas alone. **`workflow-lint`** runs the org standard's workflow lint (RFC-1 R1, R2, R4, R5) over every
workflow file.

- **`rust`** calls the reusable workflow `checks.yml` (`ADR-47`), with `pull-requests: write` so the gate
  can post its one updating comment. `publish-release.yml` calls the same workflow against the commit it is
  about to tag, so there is one definition of the gate rather than two that can drift. `checks.yml` runs
  its work as jobs that run side by side, so the slowest one, not their sum, sets the wall-clock time
  (`ADR-98`, Accepted). Every job of `checks.yml` that checks out the tree, and the test job of `rust.yml`, does so with
`fetch-depth: 0` (`embodiment.consistency`'s drift check
  (`ADR-32`) reads git blame/log history on locators, and a shallow checkout makes it silently unable to
  detect anything, not an error):
  - **`rust`**: calls platform's reusable `rust.yml`, pinned by commit sha, which
    runs its own lint and test jobs. Lint: `cargo fmt --check`, `cargo clippy -- -D warnings`, and
    `cargo machete` and `cargo deny check` as pinned prebuilt binaries verified by checksum. Build:
    `cargo build --workspace --locked`. Test: the
    pinned, checksummed cargo-nextest runs `--partition count:i/3` over every test target except
    `acceptance` (the filter `not binary(acceptance)`), under platform's leak guard with the prefix
    `urzua-` (a fresh `TMPDIR` that must be empty of `urzua-*` entries afterwards, `BUG-193`); shard 1 also
    runs `cargo test --doc`, which nextest skips. The caller's inputs give the tests full history
    (`fetch-depth: 0`), the pinned `everystate@0.4.5` on `PATH` (`MILE-382`), line-table debug info, and
    `URZUA_BUG_LISTS_MAY_GROW` from the `bug-lists-grow` label (`SPEC-4`, "Bug coverage gate");
  - **`scripts`** (`release scripts and leak guard`): the pinned, checksummed knope install (the
    `install-knope` unit, below) and `knope-closes-compat.test.sh`; the planted-violation cases of
    `release-guard.test.sh` and `release-invariants.test.sh`, then `release-invariants.sh` on the ref being
    checked; and the leak guard's own planted-violation cases, `test-no-leak.test.sh`;
  - **`build`**: `cargo build --release --locked`; `make rule-table-check` (the `SPEC-2` rule table is
    current); a fetch of the pull-request head refs into a private namespace, which
    `identity.open-pr-collision` reads (`ADR-93`; `check` never fetches); the **urzua gate** action over
    the binary just built: `urzua check`, and on a pull request `urzua check --base refs/remotes/origin/<base>`, with
    `skip-rules: diff.decider-required`: the `--base` run is narrowed with `--rules` to every rule the
    whole-tree run enabled except that one, which `decider gate` judges with the base branch's build
    (`BUG-265`, `BUG-295`). Findings are reported as annotations and one updating comment. `base-ref` is the
    base branch on a pull request and the branch a queued commit will land on in a merge queue
    (`merge_group`), so the diff rules run for the commit about to merge; it is empty on a push and on a
    tag, where only the whole-tree check runs. The workflow's `comment` input (default `"true"`) lets a
    caller keep the gate from commenting; then `urzua harness status` (the installed hooks and commands have
    not drifted); then platform's **agent CLI contract** action (`agent-cli-contract`,
    pinned by commit sha) over the binary just built: it checks the vendored schemas in
    `rust/crates/urzua-cli/tests/fixtures/agent-cli-contract` against the kit's tag that `VERSION` names, then
    runs the kit's conformance runner with `--require-run`. It accepts a final tag only; vendoring a release
    candidate again needs its `allow-prerelease` input (`MILE-369`). `make conform` runs the same runner
    locally, as part of `make ci`;
  - `.github/scripts/ci-tests.sh` defines the acceptance commands below for the workflow and the test
    commands `make ci` runs locally; CI's nextest and doctest runs are platform's `rust.yml`;
  - **`acceptance`** and **`acceptance-gate`**: the corpus acceptance runner (`SPEC-4`) is one custom-harness
    process (`harness = false`), which nextest cannot list or partition. It takes its own shard switch,
    `URZUA_ACCEPTANCE_SHARD=i/n`: the cases, in discovery order, are dealt round-robin and each shard runs
    its own, still under the leak guard, with every case's mutation proof and corpus-and-case scratch
    directory unchanged. Four shards run in parallel. A shard cannot judge the suite-wide coverage gate,
    so it writes what it proved to a file (`URZUA_ACCEPTANCE_PROVEN_OUT`) and uploads it;
    `acceptance-gate` downloads every file and runs `URZUA_ACCEPTANCE_MERGE=<dir>`, which judges the
    gate over the union and fails when a shard's file is missing, repeated, or from a different
    discovery, or when the shards ran fewer cases than were discovered;
  - **`result`** (`rust (fmt, clippy, test, build)`): needs every job above, runs `if: always()` and
    runs the `ci-gate` unit, which fails unless every needed job's result is `success`. A failure, a
    cancellation, a skip (a shard that never started), a missing result and a pull request into a branch
    other than the default one are all red.

  Caches: one `rust-cache` key per kind of work (`release` and `test` in `checks.yml`, the second used by
  the acceptance jobs; platform's `rust.yml` keeps its own for lint, build and test, and a cache of the
  `cargo-install` tools), written only by runs on `main`
  (`save-if`); a pull request restores it and never writes, so a branch cannot evict it. Test builds keep
  line tables only (`CARGO_PROFILE_DEV_DEBUG=line-tables-only`).
- **`changeset`** (`changeset required`, the platform `changeset` unit): requires a `.changeset/*.md` fragment added in the diff, or
  the `no-changeset` label (`ADR-29`) — never a silent skip. Runs on `pull_request` only, and **only asks
  at all when the PR touches a path declared in `.github/release-paths`** (`rust/`, `README.md`,
  `LICENSE` — `ADR-49`). A PR touching none of them cannot affect what an installer receives, so it is
  not asked for a judgement the repository's structure already determines; it passes with a log line
  saying so. That set is deliberately not `publish-release.yml`'s packaging list: this names paths whose
  *change* can affect the archive, that one names files copied *into* it. When the gate does apply, the
  label is read from **the PR's current state, not from `github.event`** (`BUG-34`): a payload is a
  snapshot taken when the event fired, and a re-run replays the same stale snapshot. The job therefore
  always starts and reports why it skipped, rather than being skipped by a job-level `if:`. The
  `labeled`/`unlabeled` triggers (`BUG-15`) start a run when a human labels a PR after opening it. That
  run cancels nothing and waits behind the run in progress for the same commit, so a label added mid-run
  starts a second full run instead of cancelling the first (`BUG-222`).
- **`release-invariants`**: the planted-violation cases and the invariants themselves, on a full-history
  checkout with tags (`BUG-93`). A manifest version ahead of the newest tag while fragments are pending
  fails, and so does a non-`major` fragment that opens a line with `Breaking:`.
- **`gate-action`**: the gate action's own tests (`.github/actions/urzua-gate/test.sh`): recorded-fixture
  rendering, update-in-place commenting, the history precondition and the installer's refusals.
- **`test-changed-script`**: `scripts/test-changed-test.sh`, the tests of the script that picks which tests a
  push runs locally.
- **`install-script`** and **`homebrew-formula`**: `scripts/install-test.sh` and
  `make homebrew-formula-test`, the install script's and the Homebrew formula renderer's tests.
- **`gate-released`** (`gate (pinned release)`): the pinned release, installed through the same unit an
  adopter uses (checksum and attestation verified), run over this repository's corpus as of that release
  tag, judged as of a day those records check clean on (`as-of`): they never change, so under today's clock
  each claim in them expires for good (`BUG-326`). `as-of` is only for records that are themselves frozen; on
  others it hides every claim and waiver that has expired since. The action prints a notice naming the date, and
  records a date that is not one, or lies ahead, as not run. The job is written in both
  `ci.yml` and `full.yml`, with the same values; its version, sha256, ref and `as-of` are bumped together by hand, in
  both files, when a release is cut.
- **`decider gate`** (the `decider` workflow, `BUG-265`, `BUG-295`): its own workflow and its own
  required check, never a need of `ci`. It runs on a pull request (`opened`, `synchronize`, `reopened`),
  on a review (`pull_request_review`: `submitted`, `dismissed`) and in a merge queue, so the decider's
  approval of the head commit turns it green without a push, a dismissal turns it red, and a push makes
  an earlier approval stale. It judges `diff.decider-required` with a build the pull request cannot
  change. The `rust` job's gate runs the pull request's own build, and `rust/` is not a protected path,
  so a pull request could change the rule's code and pass its own authority gate. This job checks out the
  base branch (the event's `pull_request.base.ref`, which a review event carries where `github.base_ref`
  is empty) at the workspace root and the pull request's head commit (`pull_request.head.sha`, not the
  event's merge ref) under `head/`, builds the base branch's urzua (`cargo build --release --locked`,
  restoring the `release` cache without writing it), copies the base branch's `.urzua/config.yaml` out of
  the checkout, and runs `.github/scripts/base-authority-gate.sh` on the head checkout: `urzua --config
  <base config> check --base refs/remotes/origin/<base> --rules diff.decider-required,<the record-reading rules>`, with
  the pull request's actors file (none in a merge queue, so a gated change is judged unproven). A run
  whose checkout is not the head the actors file names (a push landed after the event) fails; the newer
  head's own run decides. The head's configuration is never loaded, so one the base build cannot parse is
  still judged, and changing it is itself a protected-path change. The record-reading rules
  (`identity.record-symlink-escapes`, `identity.collision`, `header.required-fields`,
  `header.case-variant-key`, `header.field-case-mismatch`, `status.undeclared-value`,
  `filename.identity-pattern`) are selected because the rule judges only a record it can read; their
  non-info findings block on a path the pull request changes, or with no path, and their waivers are not
  honoured, since the pull request can add one. An unwaived non-info `diff.decider-required` finding
  blocks. It fails closed: exit 2, never a pass, when there is no base build or configuration, the base
  ref is not in the checkout, `check` could not run, the report is not JSON, or a selected rule did not
  run. The verdict script and its planted cases (`base-authority-gate.test.sh`, run first) are taken from
  the base branch; only before the script exists there is the head's copy used, with a warning. The
  base branch's `decider-gate.test.sh` then runs `actors.sh` and the verdict script with the base build
  over a clone of the base: an agent's protected-path change fails with no approval, passes with the
  decider's approval of the head and fails after a later push. Every run has a concurrency
  group of its own, so a push's run and a review's never cancel each other: GitHub counts a cancelled
  required check as failed even beside a later success (`BUG-305`). A pull request that changes its own
  workflow is still run with that workflow (`ADR-89` section 4's accepted risk).

Concurrency is workflow-level, so a new commit on a pull request cancels the whole superseded run, and no
other event does. GitHub's documented behaviour is that a queued run replaces the pending run in a group
whatever `cancel-in-progress` says, so a third event for one commit, queued behind a running and a waiting
run, replaces the waiting run. Only whether that leaves a failed or missing required `ci` is unverified
(`BUG-226`).

- **The install script** (`scripts/install.sh`, `MILE-217`) is how a user installs a release: it maps the
  platform to one of the two published targets, downloads `urzua-<target>.tar.gz` over https, and installs
  nothing until the archive has verified, by its build provenance attestation (`gh attestation verify`
  pinned to `publish-release.yml`) or a sha256 the caller supplied, and only after the binary reports
  exactly the requested version. Its documentation names it by release tag, so the script a user runs is the
  one that release ships. Its tests, `scripts/install-test.sh` (`make install-script-test`, part of `make ci`),
  run under bash and dash against a stubbed `curl`, `wget`, `gh` and `uname`, with no network. `ci.yml`'s and
  `full.yml`'s `install-script` jobs run them.

**`make ci`** runs the checks of this section that can run on a laptop (the tests through the same
`ci-tests.sh`, unsharded; without nextest installed it falls back to plain `cargo test` and says so, and
with `CI` set it fails instead), including `check --base
refs/remotes/origin/main` (after fetching the pull-request refs) and the knope pin test. It does not run the changeset
label gate, the pinned-release gate (a download with an attestation check) or the `--actors` file, which
need the GitHub API; CI runs all three, and the target says so rather than claiming to be everything CI
runs.

## `prepare-release.yml` / `publish-release.yml` — the two-step release (`ADR-45`)

- **`prepare-release.yml`** runs on every push to `main`, guarded against re-triggering on its own
  release-prep commit message. It force-pushes a `release` branch built from `main`, running knope's
  `prepare-release` workflow (`PrepareRelease` → `cargo check` → `harness update` → commit → push →
  `CreatePullRequest` → label), which compiles every accumulated `.changeset/*.md` fragment into a version
  bump and `CHANGELOG.md` section. **Fragments are the only trigger** — `ignore_conventional_commits`
  is set, because a commit prefix infers "releasable" from a message with no knowledge of which tree
  changed, and only `rust/` produces the released artifact (`ADR-48`, `BUG-35`). The job
  installs the pinned toolchain and a cargo cache first, because that `cargo check` needs both
  (`BUG-27`). **No `continue-on-error`**: swallowing every failure hid a six-day release outage once.
  Instead the step tolerates **one documented error by name** — knope's `releases::no_release`, which
  a merge carrying no changeset legitimately produces (`BUG-33`) — emits a `::notice::` saying so,
  and fails on anything else with its original exit code, except that `release-guard.sh` turns a
  `no_release` with fragments still present into a failure (`BUG-48`). Tolerating the error by name rather
  than counting fragments up front also survives `ADR-48`: the count and the trigger now agree, but the
  step does not depend on their agreeing.
- **The release PR is opened by a GitHub App, not `GITHUB_TOKEN`** (`ADR-95`, which builds part of `RFC-30`;
  the ADR is `Proposed` and `RFC-30` stays `Draft`). GitHub starts no workflow run from a `GITHUB_TOKEN`
  event, so a PR opened that way never gets its `ci` run, and `ci` could not be a required check on `main`.
  The job mints an installation token with `actions/create-github-app-token` from the App's client id
  (`RELEASE_APP_CLIENT_ID`) and private key (`RELEASE_APP_PRIVATE_KEY`), both repository secrets, requesting
  only `contents: write` and `pull-requests: write`, and fails with an explicit error when either secret is
  unset (there is deliberately **no fallback** to `GITHUB_TOKEN`). It uses the token for the checkout, the
  `release` branch push, `CreatePullRequest` and the label. The job holds no write grant on its own
  `GITHUB_TOKEN`, because nothing uses one, and the token is narrower than the App's installation because the
  job runs repository code (`cargo check`, `harness update`) with it in `.git/config`. Once the App and secrets
  are set, the release PR is an ordinary pull request whose `ci` run executes without approval. The App, the
  secrets and the ruleset on `main` are repository settings, not files in this repository, and the steps to
  set them are in `docs/reference/release-app-setup.md`. **The ruleset is required and not yet applied:**
  nothing yet makes `ci` a required check on `main`. It will target `main` only (not `release`, not `v*`
  tags), require a pull request with 0 approvals and the `ci` check, block force pushes and deletions, and have
  an empty bypass list. Until the secrets are set, `prepare release` fails on every push to `main`.
- The `cargo check` step exists because `PrepareRelease` only regex-bumps `Cargo.toml`'s
  version line — it has no knowledge of `Cargo.lock`, which independently records each workspace
  member's resolved version and goes stale the instant `Cargo.toml` changes without it (`BUG-14`,
  found on this mechanism's first real run: every `--locked` build/test/clippy invocation in this
  repo failed against the resulting PR). Not `--offline`: that needs an already-populated registry
  the release job doesn't have on a cold cache, and fails resolving external deps rather than doing
  the local-only refresh it was meant to (`BUG-27`). Not `--locked` either — the lockfile is stale by
  construction at that point, which is the whole reason the step exists. The committed `Cargo.lock`
  still pins every external version, so the check rewrites workspace members and nothing else. The
  `harness update` step re-pins `.urzua/harness.lock` to the bumped version in the same commit, so
  `urzua harness status` does not go red on the release PR.
- The resulting PR **is** the reviewable release artifact — the actual version bump and compiled
  changelog, visible as a real diff, not trusted sight-unseen inside a single dispatched job. Covered
  by the `no-changeset` label: it consumes fragments, it doesn't add one.
- **`publish-release.yml`** runs when that specific PR (head branch `release`) merges into `main`,
  and owns the entire publish: tag, binaries, GitHub Release. Detailed below.
- **One knope pin.** `prepare-release.yml` and `checks.yml` install knope through the
  platform `install-knope` unit, the only place the version, URL and checksum are written; platform's own
  CI fails when a workflow carries a download of its own. `knope-closes-compat.test.sh` runs on every CI
  run against the knope that unit installed, so a knope upgrade, a bump of the unit's sha, is tested
  where it lands.

## `publish-release.yml` — the whole publish, in one workflow

Four jobs in sequence. **One workflow rather than two deliberately** (`BUG-28`): the tag is pushed
with `GITHUB_TOKEN`, and GitHub never triggers a workflow from a `GITHUB_TOKEN` event, so a separate
tag-triggered build workflow silently never runs — publishing a release with no binaries and no
error. `release.yml` previously held the last three jobs and is deleted.

- **`verify`**: calls `checks.yml` (`ADR-47`) against the merge commit (`merge_commit_sha`: for a
  squash merge, the commit created on `main`, which is the commit tagged below), so the tree being
  released is the tree that was just checked. It runs only for a merged PR whose head branch is `release`
  in this repository. It does not ask whether a `ci` run happened elsewhere: a cross-workflow query
  could only report whether someone approved a held run, and the merge commit's own `ci` run races this
  workflow. `tag` `needs` it, so a red `verify` publishes nothing. The gate's pull-request comment is
  switched off here (`comment: "false"`): the event is the merged release PR, whose comment would be
  rewritten for a tree nobody is reviewing, and the job still holds `pull-requests: write` because the
  called job asks for it.
- **`tag`**: creates the tag `v<version>` on that merge commit through GitHub's API, reading the version
  from the same anchored `rust/Cargo.toml` line `knope.toml` bumps. A re-run finds the tag and fails if it
  names another commit. It is a job of its own, before the builds, because `release-invariants.sh` fails
  other pull requests while the manifest leads the newest tag. It creates no release.
- **`build`**: builds `aarch64-apple-darwin` (on `macos-latest`) and `x86_64-unknown-linux-gnu`; there is no
  Intel Mac build. Checks out the **tag**, not a branch head, so a push
  landing on `main` mid-publish cannot produce binaries that disagree with their release. The Linux
  target builds inside a digest-pinned `rust:<channel>-bullseye` container (glibc 2.31) whose Rust
  matches `rust/rust-toolchain.toml`, not on the runner, whose glibc would become the binary's floor
  (`BUG-259`). A step after the build reads the binary's dynamic symbols and fails if any needs a
  `GLIBC_` version newer than 2.31, so the stated floor (Ubuntu 20.04, Debian 11, RHEL 9) is checked
  on every release rather than assumed.
- **`publish`**: the only job that touches the GitHub Release, and it runs once every build has passed
  (`BUG-220`). It creates the release as a **draft**, with the version's own `CHANGELOG.md` section as its
  notes, uploads both archives, reads the draft back and makes it public only if it carries exactly those
  two, each fully uploaded. A draft is not what `releases/latest` resolves to, so a build that fails or
  waits for a runner leaves the previous release as the latest one. The release becomes the latest only if
  its tag is the newest `v*` tag. A re-run finishes a draft it finds; it never changes a public release,
  whose archives and digests people pin, and only checks that it is whole.
- Only the release pull request's run uses the workflow's shared concurrency group. GitHub keeps one waiting
  run per group, so another closed pull request in that group could cancel a waiting release.
- GitHub Release binaries only (`ADR-13`) — not published to crates.io; `Cargo.lock` is committed for
  this reason (a binary, not a library other crates depend on).

**No manual step remains** beyond merging the release PR, which is `ADR-45`'s deliberate act. The
release PR's own `ci` run executes, because a GitHub App opened it (`ADR-95`), and the merge into `main`
is gated by the ruleset's required `ci`. `verify` still re-runs the checks against the merge commit, so
nothing relies on the pull request's run having happened.

**If a publish run stops**, use "Re-run failed jobs" on that run. Until `publish` finishes, no job has made
anything public:

| Stopped at | What exists | What to do |
|---|---|---|
| `verify` | no tag, no release | Fix the cause and re-run. Until the tag exists, `main` carries the bumped version and `release-invariants.sh` fails every pull request with pending fragments (`BUG-92`). |
| `tag` | perhaps the tag | Re-run. If GitHub refuses the workflow's token because a workflow file changed on `main` since, a maintainer pushes the tag at the merge commit and the re-run accepts it. A tag on any other commit stops the run. |
| `build` | the tag | Re-run; the archives already built are kept. A failure no re-run can clear is fixed by the next version; the tag stays without a release. |
| `publish` | the tag, perhaps a draft | Re-run; it finishes the draft. If two drafts exist, delete one first. |
| `publish`, after the release is public | the whole release | Re-run; it only checks the release. |

The changeset gate once failed on the release PR because a re-run replayed the **stale `opened` payload**,
taken before knope's own labelling step (`BUG-34`). The gate now reads the PR's current labels at run time
rather than from the payload, which makes staleness unrepresentable — including on a re-run, which
replays the original payload.

## `rerun-no-runner.yml` — a job that no runner picked up

GitHub cancels a job that no hosted runner picks up, which leaves a run red with nothing wrong with the commit. After a
failed `full` run (nightly or started by hand), or a failed `publish release` run of the release pull request, this workflow re-runs only
such a job and the jobs that need it, on the same commit, for at most 10 attempts. It leaves the run alone when any job
was cancelled for another reason. The unit is `urzuahq/platform`'s, pinned by commit. It holds `actions: write` and
`checks: read` and checks out nothing. A late re-run of `publish` finishes a draft and never changes a public release.
`rerun_workflow_integration.rs` fails when a workflow it waits for is renamed.

## `homebrew-tap.yml` — the Homebrew formula (`MILE-217`)

Writes `Formula/urzua.rb` in `urzuahq/homebrew-tap` for one release. It runs on `workflow_run` after
each completed `publish release` run, and by hand (`workflow_dispatch` with a `tag`) to backfill a
release. `publish-release.yml` does not call it, so a failure here cannot touch a release, and
`workflow_run` always runs `main`'s copy of the file, which is what lets the `homebrew-tap` environment
be limited to `main` and so gate a dispatch from any other branch. Three jobs, so the App token never shares a runner with repository code:

- **`resolve`**: mirrors `publish-release.yml`'s own condition. A `workflow_run` is considered only when
  the run succeeded, came from a `pull_request` event on the `release` branch of this repository; every
  other run (a closed feature pull request, whose `publish release` run is skipped) skips the whole
  workflow. The tag is `v` plus `rust/Cargo.toml`'s version at the run's head commit, read through the
  API rather than checked out. A successful run always creates its release, so a release that cannot be
  read is an error, not a no-op; a draft or prerelease is refused, and so is a release whose tagged tree
  is not the head commit's tree. A dispatched tag
  must be exactly `vX.Y.Z` and name a release.
- **`render`** (`contents: read`, `attestations: read`): for `aarch64-apple-darwin` and
  `x86_64-unknown-linux-gnu` it requires the sha256 digest the release publishes for the archive,
  downloads it and verifies its build provenance with `scripts/install.sh`'s `gh attestation verify`
  flags plus `--source-ref refs/heads/main` and `--source-digest` set to the tagged commit. `scripts/homebrew-formula.sh` then checks each archive against its digest and
  renders the formula; a missing archive or digest, a malformed digest or a mismatch refuses the
  render (`scripts/homebrew-formula-test.sh`, `make homebrew-formula-test`). The formula serves Apple
  Silicon macOS and x86_64 Linux and refuses other CPUs through `depends_on arch:`.
- **`publish`** (no `GITHUB_TOKEN` permissions, `environment: homebrew-tap`): mints a token for the
  tap App limited to `homebrew-tap` and `contents: write`, and writes the formula through the contents
  API on the tap's default branch. A formula identical to the rendering is left alone; one for the same
  version with different content is overwritten; one naming a newer version, or no version at all, is
  refused.

**One-time setup** ([release App setup](../reference/release-app-setup.md#homebrew-tap)): create the
`homebrew-tap` environment, limit its deployment branches to `main`, and move
`HOMEBREW_TAP_APP_CLIENT_ID` and `HOMEBREW_TAP_APP_PRIVATE_KEY` from the repository into it. Until
then the first run creates the environment unprotected and the job reads the repository-level secrets,
so the workflow runs, but a dispatch from any branch can reach the token.

## `knope.toml` / `.changeset/*.md` — the fragment format (`ADR-29`)

- `[package].versioned_files` is an explicit, anchored-regex list (`(?m)^version = "..."$` for
  `rust/Cargo.toml`) — an unanchored pattern would also match every `{ version = "...", ... }`
  dependency pin in `[workspace.dependencies]` and `rust-version` itself, silently corrupting them on
  the next bump (verified against a live dry run before trusting it).
- One named workflow, `prepare-release`. There is no `[github]` table and no `release` workflow: knope makes
  no GitHub call, because `prepare-release.yml` opens the pull request and `publish-release.yml` creates the
  tag and the release (`ADR-45`, amendment of 2026-12-23).
- A fragment (`.changeset/*.md`) is the sole release trigger (`ADR-48`) and is real changesets
  format: `default: major | minor | patch`
  frontmatter plus a Markdown body, one per user-visible PR. On a pre-`1.0.0` package, a `major`
  fragment bumps the minor version position per standard semver pre-1.0 convention (knope's default),
  never jumps straight to `1.0.0` on its own.
- A `README.md` with no changesets frontmatter inside `.changeset/` fails the release step outright
  if knope tries to parse it as a fragment — caught in a dry run before it shipped (`ADR-29`).

## What's deliberately not built

- **A hosted knope GitHub App** (`bot.releases`) — knope offers this as an alternative to running the
  CLI directly in a workflow; not adopted here, since the existing pinned-checksum CLI install
  already works. The App that does exist is this repository's own, minted per run for the release PR
  (`ADR-95`), not a hosted knope service.
- **Per-workspace-member versioning** — one version covers the whole product (`[package]`, not
  Cargo-workspace auto-detection); a multi-package release is not a shape this repo's binary-only
  distribution model needs.
- **crates.io publishing** — `ADR-13`'s own decision; GitHub Release binaries only.

## References

- ADR-13 — GitHub Release binaries, not crates.io; the reason `publish-release.yml` cross-compiles
  at all and `Cargo.lock` is committed.
- BUG-28 — why the build and upload jobs live in `publish-release.yml` rather than a separate
  tag-triggered workflow.
- ADR-28 — the original rejection of a Node-based changelog tool; `ADR-29`'s reasoning for choosing
  `knope` still stands on this.
- ADR-29 — changesets via `knope`; the fragment format and versioned-files config, superseded in its
  single-dispatched-job sequencing only by `ADR-45`.
- ADR-32 — the git-blame drift detection `ci.yml`'s `fetch-depth: 0` exists to support.
- ADR-45 — the two-step `prepare-release`/`publish-release` split this spec documents.
- ADR-47 — `publish-release.yml` verifies the tree it ships through the shared `checks.yml`.
- ADR-95 — the release PR is opened by a GitHub App token and `main` requires `ci` (`Proposed`).
- RFC-30 — the proposal `ADR-95` builds part of; still `Draft`.
- ADR-93 — the pull-request refs fetch and `identity.open-pr-collision`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-09-10 | Initial spec. **Why:** the CI/CD pipeline had real decisions spread across four ADRs and three workflow files with no single buildable reference — found live while building `ADR-45`'s two-step release flow, the same "coherent feature area, decided editorially" gap `ADR-41` already named for record types, here applied to infrastructure for the first time. | **structural** |
> | 2026-09-10 | Documented two fixes found on this mechanism's first real run, same-day as `ADR-45` merged: `BUG-14` (`prepare-release`'s missing `Cargo.lock` regeneration) and `BUG-15` (`ci.yml`'s changeset gate missing `labeled`/`unlabeled` trigger types). **Why:** this spec's own standing purpose is to stay the accurate, buildable reference — leaving it describing the pre-fix mechanism the same day it changed would be the exact doc-drift gap this project's own `AGENTS.md` now explicitly guards against. | **substantive** |
> | 2026-09-16 | Corrected three claims, all disproved by the `v0.2.1` run: the `no-changeset` no-op (`BUG-33`), `verify-ci`'s "it gated the merge" justification (`main` is unprotected), and the manual gate being one step rather than two (`BUG-34`). **Why:** this spec's standing purpose is to be the accurate, buildable reference, and each of these read as settled while being false -- the kind of claim that survives precisely because it is written down. | **substantive** |
> | 2026-09-16 | Rewrote the release section: `publish-release.yml` now owns the whole publish (tag, release, binaries, upload) and `release.yml` is deleted. Documented the previously-undocumented manual approval the release PR's own `ci` run requires. **Why:** `BUG-28` -- the tag is bot-pushed, GitHub never triggers a workflow from a `GITHUB_TOKEN` event, so the separate tag-triggered build workflow silently never ran and `v0.2.0` published with zero binaries. This spec described a coupling that did not exist. | **substantive** |
> | 2026-11-02 | Bumped to `0.4`. `Implements` no longer lists `ADR-29`. **Why:** `ADR-29` is Superseded by `ADR-45`, which was already listed and carries forward `knope`, the fragment format and the versioned-files config unchanged; `pointer.target-status` flagged the stale target. The body still cites `ADR-29` in prose for the fragment format and the changeset gate, which is lineage, not a claim to implement it. | **structural** |
> | 2026-11-04 | Bumped to `0.5`. The `rust` job also runs `cargo machete` (unused dependencies) and `cargo deny check` (advisories, bans, licenses, sources; `rust/deny.toml`), both pinned prebuilt binaries verified by checksum; `make deny` and `make ci` run them locally. **Why:** `MILE-176` -- `yaml_serde` is a young single-supplier crate, and nothing failed on an unused dependency. | **substantive** |
> | 2026-11-05 | Bumped to `0.6`. Realized-by names the implementing code and tests, ready for `Shipped` (`MILE-7`). **Why:** the maintainer approved moving this spec to `Shipped`, which requires `Embodiment` and `Realized-by`. | **structural** |
> | 2026-11-05 | Tool-authored (by beauwilliams): recomputed `Embodiment` from `Realized-by: code:.github/workflows/ci.yml, code:.github/workflows/publish-release.yml, test:.github/scripts/release-guard.test.sh, test:.github/scripts/release-invariants.test.sh, test:.github/actions/urzua-gate/test.sh` -- stated `Not started` disagreed with the computed value `Verified`. | **structural** |
> | 2026-11-05 | Bumped to `0.7`. Status changed from Accepted to Shipped. **Why:** Maintainer decision, 2026-11-05: its Realized-by evidence computes Verified and an independent review judged it sound. | **substantive** |
> | 2026-11-05 | Bumped to `0.8`. The `rust` job runs the tests through `.github/scripts/test-no-leak.sh`, under a fresh `TMPDIR`, and fails when a run leaves any `urzua-*` entry behind; `make ci` does the same (`make test-no-leak`). **Why:** `BUG-193` -- fixture directories accumulated on every run until the disk filled, and nothing measured it. | **substantive** |
> | 2026-11-07 | Bumped to `0.9`. Rewrote the pipeline sections to match the workflows: the gate is `checks.yml`, called by `ci.yml`'s `rust` job and by `publish-release.yml`'s `verify` job (there is no `verify-ci` job; `ADR-47` deleted it); `ci.yml` also has `release-invariants`, `gate-action`, `gate-released` and the aggregate `ci` job, the one required check; the release PR is opened by a GitHub App token, so its `ci` run executes (the claim that it never runs, and that `RFC-30` was the only mitigation, is removed); added the recovery when `verify` fails after the release PR merged. `Realized-by` gains `checks.yml` and `prepare-release.yml`. **Why:** the maintainer decided on 2026-11-05 to protect `main` with `ci` required and open the release PR with an App token (`ADR-95`), and the spec still described a deleted job and a run that never executes, which would mislead anyone debugging a red release PR or setting the ruleset. | **substantive** |
> | 2026-11-07 | Bumped to `0.10`. Documents the follow-up hardening of the release workflows: the App token is minted from the client id and requests only `contents` and `pull-requests` write, with no write grant on the job's own `GITHUB_TOKEN`; knope is installed through one `install-knope` action that `knope-pin.test.sh` guards, instead of a pin copied into three workflows and checked in one; the gate takes the queued commit's base branch in a merge queue, so the diff rules run there; `checks.yml` takes a `comment` input that `publish-release.yml` sets to `"false"`; `upload` passes `--clobber` so a re-run after a partial upload completes; `make ci` runs `check --base` and the knope pin test and names the three checks it leaves to CI. `Realized-by` gains the action and the pin test. **Why:** an independent review found the App token broader than its job, the knope pin copied into three workflows and checked in one, and a required check that ran no diff rules in a merge queue; `make ci` claimed to be everything CI runs. | **substantive** |
> | 2026-11-07 | Bumped to `0.11`. The release-App paragraph no longer reads as though the ruleset on `main` is applied: it says the ruleset is required and not yet applied, states its scope (`main` only, 0 approvals, `ci` required, empty bypass list), says `prepare release` is red on every push until the secrets are set, and points to `docs/reference/release-app-setup.md`. **Why:** an independent review of `ADR-95` could not see a ruleset on the repository, and the spec said the merge was gated by it. | **substantive** |
> | 2026-11-07 | Bumped to `0.12`. The single `rust` job of `checks.yml` is now parallel jobs (`lint`, `build`, three nextest `test` shards, four `acceptance` shards, `acceptance-gate`) joined by `result`; the `ci` aggregate runs `ci-gate.sh` and fails on a skip as well as a failure or cancellation; the nextest and cache pins, the acceptance shard-and-merge protocol and `make ci`'s use of `ci-tests.sh` are documented. **Why:** the single job took 14 to 15 minutes against a 15-minute timeout (`ADR-98`, Proposed). | **substantive** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 10 locators pinned, 10 file-level, 0 scoped. Evidence: .github/workflows/ci.yml@sha256:3d22f5501990, .github/workflows/checks.yml@sha256:4afa5fe0db59, .github/workflows/prepare-release.yml@sha256:0e4d28280d1a, .github/workflows/publish-release.yml@sha256:530bdeeececf, .github/actions/install-knope/action.yml@sha256:ace7ea7ca992, .github/scripts/knope-pin.test.sh@sha256:2c13f4fc3ca3, .github/scripts/release-guard.test.sh@sha256:5fca6fe029d9, .github/scripts/release-invariants.test.sh@sha256:8fc2b5758338, .github/scripts/test-no-leak.test.sh@sha256:36c44d3cd4c5, .github/actions/urzua-gate/test.sh@sha256:2d9fb3612a1d Reason: Pinned the files as they are now after checking each against the record it evidences: config.yaml and the own-config test still declare the adr, rfc, spec and condition types that SPEC-16, SPEC-17, SPEC-18 and SPEC-23 describe, with spec_shipped_integration.rs, rules/roadmap.rs, condition_type_integration.rs and work_types_integration.rs behind them, check.rs, rules.rs, check_integration.rs and fail_on_integration.rs still implement urzua check (SPEC-2), the workflows, the install-knope action and the release and gate test scripts still make up the pipeline SPEC-20 describes, the Makefile and checks.yml still dispatch the repository layout of SPEC-21, the harness modules, the bundled hook script and the harness integration tests still implement the request, verdict and adapter layout of SPEC-24, config.rs and the own-config and field-levels tests still implement SPEC-3, and acceptance.rs and acceptance_property.rs still implement SPEC-4. **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-08 | Bumped to `0.13`. The `code:` and `test:` locators of `Realized-by` are now hash-pinned by `urzua reverify --pin-only` (the `Pinned` row above) and, where the record stated `Drift detected`, its `Embodiment` was recomputed (the tool-authored row above); no behaviour this spec describes changes. **Why:** `MILE-129`, `ADR-97` section 10: a claim is renewed only over pinned code and test evidence, so the corpus is pinned once before expiry is enabled. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 3d22f5501990 -> a2b830397530, `.github/workflows/checks.yml` 4afa5fe0db59 -> 3bd0a6795184. Reason: Read the diff of each pinned file since the pin taken earlier in this branch (the changes main landed in ADR-98's sharded CI and the milestone Kind amendment) and the claim still holds. ci.yml: the required-check job now passes the toJSON of every needed job to .github/scripts/ci-gate.sh (a failure, a cancellation and a skip all fail it, only changeset may skip on a pull request) where it counted failures and cancellations inline, and the jobs and triggers the record names are unchanged; checks.yml: the single rust job became parallel lint, build, three nextest test shards, four acceptance shards, an acceptance-gate and a result job (ADR-98), and every step the record relies on (fmt, clippy, deny, the records gate, the release guards, the rule table check, the gate action tests and harness status) is still run. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Bumped to `0.14`. The pipeline description now says `ADR-98` is Accepted, not Proposed. **Why:** `ADR-98` was accepted on 2026-11-08 and this spec still called it Proposed; no behaviour of the pipeline changed. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 3bd0a6795184 -> a201f4e57f5f, `.github/actions/install-knope/action.yml` ace7ea7ca992 -> 7890ed184b08. Reason: install-knope/action.yml: the only change is the knope download curl, which gained --retry 5 --retry-all-errors --retry-delay 5 (#441); URL, version and checksum are unchanged; checks.yml: the only change since the pinned version is the four tool-download curl lines (cargo-deny, cargo-machete), which gained --retry 5 --retry-all-errors --retry-delay 5 and changed -sSLfo to -sSLf with a separate -o (#441); no step, job or check changed, so the evidence still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-09 | Bumped to `0.16`. Re-pin rows in this revision log were reworded to name who re-verified, matching the tool's wording since 2026-11-09; hashes, reasons and dates are unchanged. **Why:** Maintainer decision, 2026-11-09. | **structural** |
> | 2026-11-09 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: unspecified): re-pinned `.github/actions/urzua-gate/test.sh` 2d9fb3612a1d -> 41938df777f1. Reason: Read the diff against the pin. test.sh: two post-comment cases added (only a bot-authored comment is taken for the gate's own; the filter skips a person's marker comment); existing cases unchanged. **Why:** the pinned evidence changed and the attesting actor re-verified that the claim still holds. | **structural** |
> | 2026-11-09 | Bumped to `0.17`. The pin this spec's `Realized-by` holds on the gate action's `test.sh` was re-baselined (the `Re-baselined` row above) after two `post-comment.sh` cases were added; the pipeline this spec describes is unchanged. **Why:** the version-bump rule requires a bump beside a structural revision-log row. | **structural** |
> | 2026-11-09 | Bumped to `0.18`. States that a merge-queue run writes no actors file and that an actors API outage passes the gate unless `require_evidence` is on. **Why:** `ADR-89` amendment (rename pairing); documentation of existing behaviour. | **substantive** |
> | 2026-11-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` a201f4e57f5f -> ad6ab57882df. Reason: checks.yml gained one additive, report-only step in the build job (no stale evidence pins: runs fix --rebaseline without --apply and fails unless the report status is ok); no existing step changed, so the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-10 | Bumped to `0.19`. The re-baseline row above records a structural change, which requires a version bump; the Decision and the pinned claim are unchanged. **Why:** the new stale-pin guard step changed the pinned `checks.yml`, so this record was re-pinned in the same pull request. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` ad6ab57882df -> 0a3547c3f12a. Reason: Read the diff of checks.yml since the pin: the only change is one env entry on the test job, URZUA_BUG_LISTS_MAY_GROW, set from the bug-lists-grow pull request label for acceptance_bug_gate.rs; no step, job, trigger or ordering changed, so the claim about the workflow still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Bumped to `0.21`. The `build` job names `macos-latest` instead of `macos-14` for the macOS target, sets `MACOSX_DEPLOYMENT_TARGET=11.0` for it, and drops the `x86_64-apple-darwin` build (maintainer decision, 2026-11-14); a release carries two archives. **Why:** GitHub retired the `macos-14` image and pinned images get retired; the deployment target, not the runner, decides which macOS versions the binary supports, so the `0.4.1` macOS builds were cancelled at start and no binaries were attached; the cross-compile of `x86_64-apple-darwin` from the arm64 runner is unchanged. | **substantive** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/publish-release.yml` 530bdeeececf -> 0a1fc6e498fb. Reason: the macOS build runner image changed from macos-14, which GitHub retired, to macos-latest, with MACOSX_DEPLOYMENT_TARGET 11.0 set for the macOS build; the Intel Mac build was dropped so a release carries two archives; install.sh now fails clearly on an Intel Mac; nothing else changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` a2b830397530 -> b738f035984a. Reason: ci.yml: the gate (pinned release) job's ref, version and sha256 moved from v0.3.0 to v0.4.2 (checksum of the v0.4.2 Linux archive); no other line changed, so the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 0a3547c3f12a -> e166badec9b1. Reason: checks.yml: the stale-pin step's suggested re-pin command now includes --actor (agent or human), required under a gh-verified identity; the rest of the workflow this record cites is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Bumped to `0.23`. The stale-pin step's suggested re-pin command names `--actor` (the evidence pin on `checks.yml` is re-baselined in the row above); the specification text is unchanged. **Why:** `fix --rebaseline --apply` requires `--actor` under a gh-verified identity (`ADR-101`). | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` b738f035984a -> d6fdad2c5ec6. Reason: the pinned release moves from v0.4.2 to v0.4.4 in this file (version, ref and the linux archive sha256 in the pinned-release gate job, and the version named in the action's examples); nothing else in the file changed and the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Bumped to `0.25`. Describes the install script and its tests, and states that no CI job runs those tests yet. **Why:** `MILE-217` adds `scripts/install.sh`; the specification of the release pipeline names how a user installs a release, and a missing CI job is stated rather than implied. | **substantive** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` d6fdad2c5ec6 -> fe22a1814fb9, `scripts/install.sh` 7df133889e5e -> beaaf0ac9f23, `scripts/install-test.sh` c4d07691942a -> 7775c1f4517b. Reason: ci.yml gains the install-script job, which runs scripts/install-test.sh, and the ci job now requires it; the jobs this record relies on are unchanged; install.sh wraps its body in a main function called on the last line, adds download timeouts, refuses a musl system and an empty --sha256, and stages with mktemp; install-test.sh drops a stray -- that made three checks vacuous; the tampered-archive refusal the claim rests on is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` fe22a1814fb9 -> 4ea9e5c7cf7d. Reason: the pinned release moves from v0.4.4 to v0.4.5 in this file (version, ref and the linux archive sha256 in the pinned-release gate job, the version named in the action's examples, the README's gate example); nothing else in the file changed and the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 4ea9e5c7cf7d -> 0912db414050. Reason: the pinned release moves from v0.4.5 to v0.4.6 in this file (version, ref and the linux archive sha256 in the pinned-release gate job, the version named in the action's examples, the README's gate example); nothing else in the file changed and the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-17 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 0912db414050 -> d967686a9762. Reason: ci.yml: the pinned-release gate job's ref, version and linux archive sha256 move from v0.4.6 to v0.4.7; nothing else changed. The claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-23 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `scripts/install-test.sh` 7775c1f4517b -> deea59418d7d. Reason: scripts/install-test.sh gained a check that fails when a documented install command pipes a download into a shell; no installer behaviour or existing scenario changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-23 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `scripts/install-test.sh` deea59418d7d -> 23a366374a00. Reason: scripts/install-test.sh: the no-pipe scan's regex also matches a pipe into sudo and into a path-qualified or dash/zsh shell; no other line changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-23 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `scripts/install-test.sh` 23a366374a00 -> cd8b216d2a19. Reason: scripts/install-test.sh: the no-pipe scan also matches a pipe continued onto the next line, with a comment saying why a bare trailing pipe is not matched; no other line changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-24 | Bumped to `0.26`. `ci.yml` no longer lists `edited` or `workflow_dispatch`, and only a new commit on a pull request cancels a run; a push to `main` is never cancelled and a base-branch change starts no run. A later edit of the same day clarifies why `edited` is gone, that a `labeled` run waits behind the run in progress, and that the third-event case is tracked in `BUG-226`. **Why:** `BUG-222` (a same-commit sibling event cancelled a correct run, leaving a failed required `ci`) and `BUG-223` (a manual run could leave a green `ci` over a failed changeset gate); this spec described the pre-fix triggers. | **substantive** |
> | 2026-11-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` d967686a9762 -> d7e1bf9840e8. Reason: ci.yml: the pull_request types drop edited, workflow_dispatch is removed, and cancel-in-progress is true only for a pull_request synchronize event, with comments updated; no job, step or gate script changed, so the claim about the jobs this record cites still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-28 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/test.sh` 41938df777f1 -> 38574e3fdf95. Reason: The gate action's base-ref input is now resolved by a new first step and resolve-base.sh (a merge_group event with an empty input takes the queue's base), and test.sh gained cases for it; the install, history, run, report and verdict behaviour this record evidences is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-28 | Bumped to `0.27`. `ci.yml`'s concurrency group is per commit on a push to `main` and stays per ref on a pull request. **Why:** the maintainer's change on this branch, so that a push queued behind two others cannot replace the waiting run and leave a `main` commit with no result. | **substantive** |
> | 2026-11-28 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` d7e1bf9840e8 -> a3d931b50eb4. Reason: ci.yml: the concurrency group is per commit on a push to main (github.sha) and stays per ref otherwise, with a two-line comment saying why; on:, cancel-in-progress, permissions and every job are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` a3d931b50eb4 -> 15b503e22758, `.github/workflows/checks.yml` e166badec9b1 -> de9860167c3a, `.github/workflows/publish-release.yml` 0a1fc6e498fb -> 5e64e08cc31c. Reason: Read the diff of each pinned workflow; no step's behaviour changes. checks.yml: the test and acceptance steps pass matrix.shard to ci-tests.sh through env SHARD instead of an inline expression. ci.yml: the changeset job passes the base ref, pull request number and repository through env instead of inline expressions, and the release-invariants checkout sets persist-credentials: false. publish-release.yml: matrix.target reaches the install, build and package steps through env TARGET, and the build and upload jobs gain timeout-minutes 20 and 5. All for platform workflow-lint R4. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-29 | Bumped to `0.28`. The aggregate gate, the changeset gate, the workflow lint and the knope, nextest, cargo-deny and cargo-machete installs are platform's shared CI units at `v0.6.0` (`21886db0`); the local `ci-gate.sh`, its test, `install-knope`, `install-nextest`, `knope-pin.test.sh` and `nextest-pin.test.sh` are removed, and `Realized-by` drops the two locators that named removed files. **Why:** decision 135, adopting the org's shared CI. | **substantive** |
> | 2026-11-29 | Pinned locator removed (attested by beauwilliams, identity: gh-verified, actor: agent): `.github/actions/install-knope/action.yml`@sha256:7890ed184b08dbc99d465a61b46f6bef28ea8fd37a2eba69f05484c44ee3826b. Reason: The file is removed: knope is installed by the platform install-knope unit, and the one-place pin test runs in platform's CI **Why:** the evidence a claim rests on changed and a person or agent attested why, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-29 | Pinned locator removed (attested by beauwilliams, identity: gh-verified, actor: agent): `.github/scripts/knope-pin.test.sh`@sha256:2c13f4fc3ca389b738f6f0a913e45696023f38236868bae27d5a9a352ad40a8d. Reason: The file is removed: knope is installed by the platform install-knope unit, and the one-place pin test runs in platform's CI **Why:** the evidence a claim rests on changed and a person or agent attested why, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 15b503e22758 -> 8d213fec3d19, `.github/workflows/checks.yml` de9860167c3a -> d4fcd668bc26, `.github/workflows/prepare-release.yml` 0e4d28280d1a -> a916acc46c55, `.github/workflows/publish-release.yml` 5e64e08cc31c -> 65c8a4f2489d. Reason: Read the diff of each pinned file; adopting the org's shared CI units (platform v0.6.0, 21886db0) changes no gate's verdict. ci.yml: the changeset job runs the platform changeset unit (same release-paths, fragment and live-label rule), a workflow-lint job is added and the ci aggregate needs it, and the aggregate runs the platform ci-gate unit with the same allow-skipped changeset off pull requests. checks.yml: lint installs cargo-deny 0.19.4 and cargo-machete 0.9.1 through install-cargo-tools and knope through install-knope, and drops the knope-pin, nextest-pin and ci-gate planted-violation steps, which run in platform's CI; test installs nextest 0.9.151 through install-nextest; result runs the ci-gate unit. prepare-release.yml and publish-release.yml: knope 0.23.0 through the platform install-knope unit. Makefile: drops the ci-gate-test, knope-pin and nextest-pin targets from make ci. Same tool versions throughout. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-01 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` d4fcd668bc26 -> e39e4ba33053. Reason: Read the diff of each pinned file: checks.yml's test job caches and installs everystate 0.4.5 (cargo install --locked, actions/cache v6.1.0 pinned by sha) after the nextest install, for MILE-382's lifecycle model tests; no existing step, gate or tool version changes. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` e39e4ba33053 -> 661d3e662868. Reason: checks.yml gains one step, the informational check --stdin-path benchmark (MILE-398, decision 1060, continue-on-error); no existing step changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Bumped to `0.29`. `checks.yml`'s `lint` and `test` jobs are replaced by a `rust` job calling platform's reusable `rust.yml` at `v0.9.0` (`206fff26`), which runs the same fmt, clippy, machete and deny checks and the same three nextest shards plus doctests under its leak guard (prefix `urzua-`); the release-script and leak-guard planted-violation cases move to a `scripts` job; `result` needs `rust`, `scripts`, `build`, `acceptance` and `acceptance-gate`. **Why:** #750, the maintainer's Apply (status page todo 1553): "urzua: CI calls platform's rust.yml v0.9.0 (MILE-4 step 5)". | **substantive** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 661d3e662868 -> 409e401e9501. Reason: checks.yml (#750, the maintainer's Apply): the lint and test jobs are replaced by a rust job calling platform's reusable rust.yml at v0.9.0 (206fff26), which runs the same cargo fmt --check, clippy -D warnings, machete and deny, and the same three nextest shards (every target but acceptance) plus doctests under its leak guard with prefix urzua-, with fetch-depth 0, everystate 0.4.5 and the bug-lists-grow env as inputs; the knope, release-guard, release-invariants and leak-guard planted-violation steps move to a scripts job; the build, records gate, acceptance, acceptance-gate and result jobs are unchanged except that result needs rust and scripts. Every gate the record cites still runs on the pull request **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/prepare-release.yml` a916acc46c55 -> 65ffb0718664. Reason: prepare-release split (decision 1612): knope commits the release locally and a later job pushes it and opens the PR; the pinned files moved with that change **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 8d213fec3d19 -> 4ef37910a5fc. Reason: ci.yml adds the authority-base job (builds the base branch's urzua and judges diff.decider-required and the record-reading rules with the base config) and makes ci need it, allowing it to skip only on push; the existing jobs, triggers, concurrency and changeset gate this record cites are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-08 | Bumped to `0.30`. `ci.yml` gains `authority-base`, which judges `diff.decider-required` and the record-reading rules with an urzua built from the base branch and the base branch's configuration, fails closed, ignores those rules' waivers and is required by `ci` (skipped only on a push). **Why:** `BUG-265`, a pull request could change the rule's code and pass its own authority gate; the job is the maintainer's apply in PR #757. | **substantive** |
> | 2026-12-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: .github/scripts/base-authority-gate.sh@sha256:efaf0decd7a2, .github/scripts/base-authority-gate.test.sh@sha256:86a6825d0f18 Reason: the authority-base job in ci.yml runs base-authority-gate.sh, taken from the base branch, with the base branch's build and config; base-authority-gate.test.sh runs first in the job and plants the verdict cases (blocking, info and waived decider findings, read-rule findings on changed and unchanged paths, with no path and waived, a rule that did not run, a run that could not run, non-JSON output, a missing base ref) **Why:** a claim is renewed only over pinned code and test evidence. | **evidence** |
> | 2026-12-08 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.30 by this merge, the next number above the higher side's 0.29, because `version_bump` requires a new version for the rows this merge combines. A row added on a branch states version 0.29, which was true there and is superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
> | 2026-12-07 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/publish-release.yml` 65c8a4f2489d -> 4fae5fc9402e, `scripts/install.sh` beaaf0ac9f23 -> bdf702391dd9. Reason: publish-release.yml: the x86_64 Linux build runs in a rust:1.87.0-bullseye container pinned by digest (glibc 2.31) and a guard step fails the job when the binary needs a glibc newer than 2.31 or no versioned symbol is found; install.sh: the stated glibc minimum is 2.31; nothing else in either file changed (BUG-259) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-07 | Bumped to `0.31`. The Linux release binary builds in a digest-pinned Debian bullseye container (glibc 2.31) and a step after the build fails if it needs a newer `GLIBC_` symbol version. **Why:** `BUG-259`; the maintainer's answer to decision 1265 (2026-12-07): "b: glibc built in an older Debian container (glibc 2.31; same speed; not RHEL 8 or Alpine)". | **substantive** |
> | 2026-12-08 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.31 by this merge, the next number above the higher side's 0.30, because `version_bump` requires a new version for the rows this merge combines. A row added on a branch states version 0.30, which was true there and is superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
> | 2026-12-11 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/prepare-release.yml` 65ffb0718664 -> f1c1a61778b5, `.github/workflows/publish-release.yml` 4fae5fc9402e -> 8d8decd29082, `.github/scripts/release-invariants.test.sh` 8fc2b5758338 -> bad4e928f6ec. Reason: release identity fix (task 3114): prepare-release.yml commits as github-actions[bot] in the secret-free job and re-authors as the App's linked <slug>[bot] identity in the token job, checking tree, parent, message and branch are unchanged; publish-release.yml drops its unused local git identity step (knope tags through the API); release-invariants.sh/.test.sh add the check and cases that every workflow git identity is linked to an account. The behaviour each record pins (when a release PR is prepared, what publish verifies and uploads, the version/changeset invariants) is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/test.sh` 38574e3fdf95 -> 9c840c120c72. Reason: BUG-245: action.yml's run urzua check step moves into run-check.sh (set +e; a step that cannot start records exit 2) and report findings gains if: always() && dir != ''; test.sh adds four run-step tests under bash -e -o pipefail. Base resolution, installer, actors, rendering and commenting are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Bumped to `0.32`. `ci.yml` and `checks.yml` move to platform `v0.11.0` (`736dd7eb`) and its merge-queue model: a `changes` job picks the fast lane on a pull request (rust tests over the touched packages, full when a path lies outside `rust/crates/<package>/`) and the full lane in the queue and on `main`; concurrency is per job and cancelled only on a pull request, whose types drop `labeled`/`unlabeled` (RFC-1 R2; `BUG-15` now relies on the live label read); `full.yml` runs every check with macOS tests nightly and on demand under the aggregate `full`. **Why:** PR #800, MILE-5's apply of platform v0.11.0. | **substantive** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 4ef37910a5fc -> 675acc9288ee, `.github/workflows/checks.yml` 409e401e9501 -> 5346fe7fe610. Reason: checks.yml (platform v0.11.0, 736dd7eb): rust.yml, install-knope and ci-gate move from v0.9.0/v0.6.0 to v0.11.0; the workflow takes mode, packages and os inputs passed to rust.yml (fast runs the touched packages' tests on ubuntu as one shard, full is the default and unchanged); the scripts, build, acceptance and acceptance-coverage jobs gain a per-job concurrency group cancelled only by a new pull-request commit; every step, the records gate, the acceptance shards and the result aggregate are otherwise unchanged and run in both lanes; ci.yml (platform v0.11.0, 736dd7eb): the workflow-level concurrency group becomes a per-job group (workflow, job, matrix index, pull request number or commit) still cancelled only by a pull-request synchronize; a changes job (platform changes unit, full history, plus a step that forces the full lane for any path outside rust/crates/<package>/) feeds checks.yml's mode and packages and is a need of ci; changeset and workflow-lint use the v0.11.0 units; the triggers (opened, synchronize, reopened, labeled, unlabeled, merge_group, push to main, no workflow_dispatch), the changeset gate's live label read, authority-base and the ci aggregate's allow-skipped are unchanged. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 675acc9288ee -> 98390948ea89, `.github/workflows/checks.yml` 5346fe7fe610 -> cbff6b3f0854. Reason: checks.yml: each job-level concurrency group names its job literally (checks-scripts, checks-build, checks-acceptance, checks-acceptance-gate) instead of github.job, which is empty in a job-level group and put every job of a run in one group so they cancelled each other; no step, input or gate changed; ci.yml: each job-level concurrency group names its job literally instead of github.job, which is empty in a job-level group and put every job of a run in one group so they cancelled each other, with the header comment saying so; triggers, jobs, the changeset gate and the ci aggregate are unchanged. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 98390948ea89 -> 31e4ea715791, `.github/workflows/checks.yml` cbff6b3f0854 -> 4588537c32c1. Reason: checks.yml: cancel-in-progress of the scripts, build, acceptance and acceptance-gate groups returns to github.event_name == 'pull_request' (RFC-1 R2's workflow lint refuses any other expression); no step, input or gate changed; ci.yml: the pull_request types return to opened, synchronize, reopened and every job's cancel-in-progress to github.event_name == 'pull_request', both required by platform v0.11.0's workflow lint (RFC-1 R2), with the header comment saying a later label takes effect on a re-run (BUG-15, BUG-34); no job, step or gate changed. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 31e4ea715791 -> 0a3b3814accd, `.github/workflows/checks.yml` 4588537c32c1 -> b6c9c0deaaad. Reason: ci.yml and checks.yml: every urzuahq/platform reference (changes, changeset, workflow-lint and ci-gate in ci.yml; rust.yml, install-knope and ci-gate in checks.yml) moves from v0.11.0 (736dd7eb) to v0.11.1 (9682b81b), whose only changes to these units are rust.yml's lint, build, shards and test jobs spelling their job in their concurrency groups instead of the empty github.job (so they no longer cancel each other) and workflow-lint's R2.no-github-job and spelled-out-job-id checks, which this repository's workflows pass; no input, output, job, step or gate in either file changed. The claim this record pins still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/test.sh` 9c840c120c72 -> fd033360713f. Reason: test.sh: added run-step cases that run run-check.sh with a fake urzua and assert --actors-expected reaches check --base on every pull-request run (actors on/off, API failure, unrunnable helper) and not on a merge-queue run (MILE-419); existing cases unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-12 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/test.sh` fd033360713f -> a8aad8eb9938. Reason: run-check.sh and test.sh: one comment each drops its '(MILE-375)' citation (published path; adopters cannot resolve our record ids); no code or test case changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-13 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/prepare-release.yml` f1c1a61778b5 -> feeb1717a47e. Reason: prepare-release.yml: the check-the-release-commit step admits M docs/reference/adopt.md and holds it to the release tag (unchanged with urzuahq/urzua@v<semver> tokens normalised, every token v<version>) (BUG-279); its error message names the adopt page; nothing else in the workflow changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-14 | Bumped to `0.33`. Documents `homebrew-tap.yml`, which writes the Homebrew formula to `urzuahq/homebrew-tap` on `workflow_run` after each successful `publish release` run of a merged release pull request, or by hand for a tag; the archives' digests and build provenance (pinned to `main` and the tagged commit) are checked before rendering, and the token job runs in the `homebrew-tap` environment, with its one-time setup; `ci.yml` and `full.yml` gain a `homebrew-formula` job running the renderer's tests, and the install-script paragraph no longer says no CI job runs `install-test.sh` (the `install-script` job does). **Why:** `MILE-217`'s last item asks for a Homebrew formula. `workflow_run` runs `main`'s copy of the workflow, which lets an environment limited to `main` gate a dispatch from any other branch. The workflow ships as a patch for the maintainer to apply, since `.github/workflows` is a protected path, and this spec describes it as that patch writes it. | **substantive** |
> | 2026-12-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 0a3b3814accd -> 0e38f4632eef. Reason: ci.yml gains a homebrew-formula job (checkout, then make homebrew-formula-test) and lists it in the ci job's needs; no other job changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Bumped to `0.34`. `diff.decider-required` leaves `ci`: the `authority-base` job becomes the `decider` workflow's `decider gate`, its own required check, re-run on a review submitted or dismissed and judging the pull request's head commit; the records gate passes `skip-rules: diff.decider-required` to the gate action, which narrows `check --base` to every other enabled rule. **Why:** a decider failure is expected on every agent pull request that touches a protected path, so with `ci` the only required check those were merged through the ruleset's admin bypass, which merged #876 and #882 past failing tests (`BUG-295`). | **substantive** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 0e38f4632eef -> f6abad180727, `.github/workflows/checks.yml` b6c9c0deaaad -> 67df7e015296, `.github/actions/urzua-gate/test.sh` a8aad8eb9938 -> bdf072195e2b. Reason: ci.yml: the authority-base job is removed from the workflow, the ci job's needs and allow-skipped list; decider.yml carries the decider gate; checks.yml: the records gate's urzua-gate step no longer passes actors: true and sets skip-rules: diff.decider-required, so decider.yml judges that rule; test.sh: four added skip-rules cases **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-16 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 0e38f4632eef -> e6ff7b6bd493. Reason: ci.yml gained the test-changed-script job (runs scripts/test-changed-test.sh) and its entry in the ci job's needs list, and main's homebrew-formula job landed; the pinned gate and concurrency logic is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-22 | Pin recomputed on merge (attested by beauwilliams, identity: gh-verified, actor: agent): both merged sides re-pinned, `.github/workflows/ci.yml` (Realized-by) e6ff7b6bd493 and f6abad180727 -> ba50a67ea0be; the new hash is the merged file's, which is the pinned file as merged by hand in the working tree, because git could not merge the two re-pinned commits of it automatically. No person wrote a reason for the merged state. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a reviewer of the pull request should confirm the merged pin. | **evidence** |
> | 2026-12-22 | Bumped to `0.35`. The `build` job of `checks.yml` runs platform's `agent-cli-contract` action (`v0.11.2`) after `urzua harness status`, so the agent CLI contract conformance that `make conform` ran by hand is part of the required `ci` gate. `ci.yml`'s job list names `test-changed-script`, which pull request 886 added. **Why:** agent-cli-kit's `MILE-6` asks for urzua's CI, not a manual run, to show conformance to contract 1.3; the org orchestrator relayed it on 2026-12-21 (decision 4413, item 3). The workflow edit is the maintainer's, by Apply. | **substantive** |
> | 2026-12-22 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 67df7e015296 -> 28bae836044b. Reason: checks.yml's build job gains one step after urzua harness status, which runs the agent CLI contract conformance action over the release binary the job already builds; no other step, job, trigger or permission changed **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-22 | Bumped to `0.36`. The conformance step drops `allow-prerelease`, since `VERSION` names the contract's final `v1.3.0`, and `make ci` runs `make conform`, which fetches the runner at the vendored commit. **Why:** contract 1.3 is final, on the release candidate's commit; `MILE-369` asks that a contributor can run what CI runs. | **substantive** |
> | 2026-12-22 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/checks.yml` 28bae836044b -> 3bae80e7eea0. Reason: checks.yml's contract conformance step no longer passes allow-prerelease, and the Makefile's conform target fetches the vendored commit itself and joins make ci, which docs/reference/ci.md now says; VERSION names v1.3.0 on the same commit as before; one contract test also checks next_action_argv **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-23 | Bumped to `0.37`. `publish-release.yml` is `verify`, `tag`, `build`, `publish`: the GitHub Release is created last, as a draft, and becomes public only with both archives; the recovery text covers each stopping point; knope no longer tags or creates the release. **Why:** `BUG-220`: `v0.5.0` was public and the latest release with no archives while its macOS build waited for a runner, so an unpinned install failed. | **substantive** |
> | 2026-12-23 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/publish-release.yml` 8d8decd29082 -> b1eef1b1e6cf. Reason: publish-release.yml: jobs are verify, tag, build, publish; the workflow makes the tag and the release itself, and the release is a draft until both archives are attached; the build job, its glibc check and the verify job are unchanged. knope.toml: the [github] table and the release workflow are removed; versioned files, changelog, changeset rules and prepare-release are unchanged (BUG-220) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/scripts/base-authority-gate.sh` efaf0decd7a2 -> 57e12f714320, `.github/scripts/base-authority-gate.test.sh` 86a6825d0f18 -> 95c212fee414. Reason: base-authority-gate.sh compares the changed paths byte for byte in the shell instead of through jq, and fails when the report's findings are not a list it can read (BUG-313); which rules it judges, and by whose build and configuration, is unchanged; its test gains the cases **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-23 | Bumped to `0.38`. Every run of the decider gate has a concurrency group of its own. **Why:** `BUG-305`: a review's run cancelled the push's run, and the cancelled check blocked an approved pull request whose checks were green. | **substantive** |
> | 2026-12-24 | Bumped to `0.39`. `make ci` checks against the full ref. **Why:** `BUG-318`: a short name can mean another ref. | **substantive** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/scripts/base-authority-gate.sh` 57e12f714320 -> c20c64df89bd, `.github/scripts/base-authority-gate.test.sh` 95c212fee414 -> 8c2d6c776450. Reason: base-authority-gate.sh names the base by its full ref in its three git and urzua calls, and its test expects that command line; what the gate judges and when it fails is unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/scripts/base-authority-gate.sh` c20c64df89bd -> 0158097b2958. Reason: base-authority-gate.sh: one comment reworded; the script does the same **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-25 | Bumped to `0.40`. The gate action and the base authority gate name the base branch in full, `refs/remotes/origin/<base>`; both commands above say so. **Why:** a tag or a branch with the short name makes 0.5.2 refuse the run (`BUG-318`); the maintainer applied the action's change on 2026-12-25. | **substantive** |
> | 2026-12-25 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/actions/urzua-gate/test.sh` bdf072195e2b -> 0cea617c1ea1. Reason: the gate action passes the base branch as refs/remotes/origin/<branch> instead of origin/<branch>: run-check.sh and action.yml, the name test.sh expects, and ci.md where it quotes the command; the steps, inputs and results these records describe are unchanged **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-27 | Bumped to `0.41`. The gate action takes `as-of`, and `gate-released` passes the day its frozen records are judged by. **Why:** `BUG-326`: a claim in the records of `v0.4.7` expired on 2026-12-27, and they cannot be renewed. | **substantive** |
> | 2026-12-27 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` ba50a67ea0be -> 949b97b74ac3, `.github/actions/urzua-gate/test.sh` 0cea617c1ea1 -> f5af91596a80. Reason: ci.yml: the gate (pinned release) job passes as-of 2026-11-20 and its comment says why; no other job, trigger or step changed; test.sh: cases for the as-of input added; the existing cases are unchanged (BUG-326). What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-28 | Bumped to `0.42`. `gate-released` passes the same `as-of` in `full.yml` as in `ci.yml`. **Why:** `BUG-326`'s fix gave the date to `ci.yml` alone, so the nightly run would have failed on the same expired claim. | **substantive** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `.github/workflows/ci.yml` 949b97b74ac3 -> a023f610d538, `.github/workflows/checks.yml` 3bae80e7eea0 -> 95c32708b292. Reason: checks.yml, ci.yml and full.yml: only the platform SHA moved, v0.11.1 (agent-cli-contract v0.11.2) to v0.11.8; no job, trigger, step or input changed. The final gate is stricter by one case, a pull request into a branch other than the default one. What this record claims of the file still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-29 | Bumped to `0.43`. `ci-gate` also fails a pull request into a branch other than the default one, and the text no longer repeats the shared units' versions, which the workflow files name. **Why:** platform v0.11.8 added that case, and the versions given here were out of date after each bump. | **substantive** |
> | 2026-12-24 | Bumped to `0.39`. Describes `rerun-no-runner.yml`. **Why:** the maintainer applied it (task 5002) after `v0.5.0`'s macOS build found no runner. | **substantive** |
> | 2026-12-25 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.41 by this merge, the next number above the higher side's 0.40, because `version_bump` requires a new version for the rows this merge combines. Rows added on the branches state versions 0.39 and 0.40, which were true there and are superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
> | 2026-12-30 | Version set on merge (attested by beauwilliams, identity: gh-verified, actor: agent): `Version` is set to 0.44 by this merge, the next number above the higher side's 0.43, because `version_bump` requires a new version for the rows this merge combines. Rows added on the branches state versions 0.41 and 0.43, which were true there and are superseded by this merge. **Why:** `urzua fix --conflicts` resolved a conflict that lay only in re-pin lines; a person's row is never rewritten. | **evidence** |
