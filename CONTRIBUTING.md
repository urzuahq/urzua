# Contributing

Released for use, actively maintained — issues and PRs are triaged. The record schema and CLI
output contract are largely decided (see `docs/adr/` for what's `Accepted`), but a handful of open
questions remain in `docs/rfc/` (RFC-11 §6's scope-as-glob-vs-subject question, in particular) —
changing the schema after real adopters exist is a migration, not a docs edit, so treat those as
genuinely open rather than settled.

## Clone to productive

```sh
git clone https://github.com/urzuahq/urzua && cd urzua
make build     # builds the binary and wires the git hooks (core.hooksPath=.git-hooks)
make ci        # exactly what CI runs: fmt-check, clippy, build, test
```

`core.hooksPath` is set per clone, so each fresh clone is wired once: `make build` or `urzua hooks install`
(this repository's configuration names its hook directory, `hooks.path`). The first `make build` of a clone wires the versioned hooks: `pre-commit` runs `urzua check --base HEAD` (`MERGE_HEAD` during a merge, as CI judges a pull request against its base)
and `pre-push` runs fmt, clippy and `urzua check`, and runs `make test-changed` once the hook change that calls it is applied (`MILE-429`). `make hooks-install` does only the wiring. When
the binary is not built, or `check` cannot run, the commit hook prints a `NOT RUN` banner on stderr
and lets the commit through, because CI is the guarantee (ADR-71); blocking findings stop the
commit. In Claude Code an editor hook (`.claude/settings.json`, ADR-69) also judges a `Write` or
`Edit` of a governed record before it is written and blocks an error the edit introduced. `urzua doctor` reports each hook's state. If you already use a `core.hooksPath` of your own,
the build leaves it alone and says so.

`make help` lists every target. Native `cargo` commands work fine inside `rust/` for anyone who
prefers them; `make ci` is the thing CI actually runs, so it's the one to trust before pushing.

CI also fails a pull request when `urzua fix --rebaseline` lists a stale evidence pin; re-pin it with a per-file reason (`.claude/commands/repin.md`).

## When your branch's re-pins conflict

Two branches that each re-pin the same record conflict in the record's pin hashes and revision log
when one merges. Resolve it in this order, and never edit a pin hash by hand: a hash you typed
carries no reason and fails `diff.pin-changed-unattested`.

1. Merge `origin/main` into your branch (`git merge origin/main`); do not rebase a shared branch.
2. Run `urzua fix --conflicts` to see each unmerged record, then `urzua fix --conflicts --apply
   --ids <record,...> --actor agent` (or `--force` for all of them) and `git add` what it resolved. For
   a record whose sides differ only in evidence pins, version and added revision-log rows it keeps
   both sides' rows, takes the higher version (and raises it by one more when the rows the merge
   combines are of a class that requires a version bump and the higher version would equal a
   side's) and recomputes each pin from git's merge of the pinned file, adding a row that says the
   pin was recomputed on merge. A pinned file git itself left conflicted, once you have merged it by hand
   (no conflict markers left, staged or not), is pinned from the file as you merged it, and the row says
   so. A record that conflicts in its real content, or whose pinned file still carries conflict markers,
   is listed and left alone with the reason; resolve those by hand first (a file git merged without a
   conflict and you then edited, or that a merge driver such as `merge=union` merged to something a plain
   `git merge-file` would not give, needs the sequence in `SPEC-8`, "When a pinned file was merged by hand"). `urzua fix --conflicts --apply` with neither `--ids` nor `--force` writes nothing and lists the
   conflicted records and the command that resolves them.
3. Run `urzua fix --rebaseline`. It lists every pin that is still stale; re-pin each with
   `urzua fix --rebaseline --apply --ids <record> --actor agent --reason "<what changed in the pinned code>"`,
   after reading the diff of the pinned file. The reason says what changed, not that the pin was stale.
4. Run `urzua check` and `urzua check --base refs/remotes/origin/main`; the second lists every pin recomputed on
   merge so a reviewer can confirm it.

A pin scoped to the symbol a record is about (`path#symbol`) goes stale only when that symbol
changes, so it conflicts far less often than a whole-file pin. Prefer it when you cite code
(`SPEC-8`, "Scoped pins").

## Adding a rule to `urzua check`

Every rule lives in `rust/crates/urzua-core/src/rules.rs`, returns a `(RuleExecution, Vec<Finding>)`
pair, and reports the number of records it actually examined — not just whether it ran. **Every rule
ships with a planted-violation test**: construct the exact defect the rule exists to catch, and
assert it's caught. A rule without one is unverified, not trusted, per RFC-11 §5.

## Running the corpus acceptance suite

`cargo test -p urzua-cli --test acceptance` (also part of `make ci`) runs the cases under
`rust/crates/urzua-cli/tests/acceptance/corpora/`; a new corpus needs only a directory (records,
`manifest.yaml`, `expectations/*.yaml`), no code. A case marked `known_gap` documents a defect not yet
fixed and turns red once it is, as a reminder to remove the marker. To also run corpora kept outside
this repository, set `URZUA_ACCEPTANCE_EXTRA` to a `:`-separated list of directories laid out the same
way; unset, the runner prints that it skipped them. See SPEC-4.

## What's useful right now

- **Reading the RFCs and filing an issue with a specific objection.** "RFC-11 §6 — here's a case
  where the glob form breaks against a real rename" is far more useful than a general comment.
- **Running `urzua check`/`urzua init` against your own decision-record corpus** and filing what
  breaks — see [`docs/specs/SPEC-4-the-corpus-acceptance-suite.md`](docs/specs/SPEC-4-the-corpus-acceptance-suite.md)
  for the documented bug classes this project already tests against.

## Documenting a change

If your PR is something a person installing `urzua` would care about — a new command, a behavior
change, a bug fix — add a changeset: a markdown fragment in `.changeset/` describing it, written now
while the change is fresh rather than reconstructed later at release time (ADR-29).

A release deletes every fragment, so no record may cite a `.changeset/` file as evidence. A Done item
that says "a changeset is added" is waived as a `process-outcome` instead; the release notes carry it.

```markdown
---
default: minor
closes: []
---

# Add `urzua new`

Creates a record from the configured template with a fresh stable ID assigned. Never asks you to
pick a number.
```

`default` is the package identifier (there's one package in this repo); the value is `major`,
`minor`, or `patch`. `closes` lists, on one line, the records the change closes (`closes: [BUG-60,
BUG-61]`, one id, or `closes: []` when it closes none); every fragment carries it, and `urzua check`
fails a fragment that lists a record still open, an id that names no record, or a value that is not
a one-line list (a block list is rejected by the release tool as well). It is a claim made as data:
a record the change merely mentions is not listed, and a mention in the text is never read as a
claim. The release tool ignores the key, so the records a release closes do not reach `CHANGELOG.md`;
a release note that wants them says so in the text (ADR-85). Everything after the closing `---` is the changelog entry itself — written for
the person installing the tool, not a restatement of the commit. Create one with `knope
document-change` (interactive) or write the file by hand, named anything ending in `.md`. CI fails a
PR with neither a changeset nor the `no-changeset` label (for changes with nothing to tell an
installer — CI config, internal refactors, docs fixes).

Every push to `main` that carries a changeset opens or updates the release pull request: it consumes
every fragment, bumps the version and compiles `CHANGELOG.md`. A maintainer cuts the release by merging
that pull request; `publish-release.yml` tags and publishes from there (`ADR-45`).

**Before it is merged, read five finished records** to see whether their claims are still true. This is a
step for whoever prepares the release, person or agent, not a gate: no check looks for it. Draw them from
the `Done` milestones and `Fixed` bugs, in a throwaway clone of `main`:

```sh
seed=$(git tag --sort=-v:refname | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | head -1); echo "seed $seed"
[ -n "$seed" ] && git grep -lE '^Status: (Done|Fixed)$' -- docs/milestones docs/bugs | while read -r f; do
  echo "$(printf %s "$seed:$f" | git hash-object --stdin) $f"; done | sort | head -5 | cut -d' ' -f2-
```

The seed is the last release's tag, so another commit changes the five only where a record it finished is among
them. An empty seed means the clone has no tags: run `git fetch --tags`. Note the seed, the five and what you
found in a comment on the release pull request.

Reading is not re-running the record's tests: those already pass in CI. Look for what was added since that
the claim's words cover and its tests don't. `MILE-267` said "each built-in profile" and had a test for
each one there was; it became false when two profiles were added, and every test still passed.

A claim that no longer holds becomes a `bug`. It doesn't stop the release unless the defect itself should.

## Ground rules

- **Start every record with `urzua new <type> "<title>"`** (or `/rfc`, `/adr`, `/milestone` in
  Claude Code). It writes the YAML-frontmatter header and the section skeleton from
  `.urzua/templates/`; an RFC keeps Summary / Motivation / Proposal / Open questions / Non-goals /
  References.
- **Open questions stay open.** Don't smooth over uncertainty to make a proposal look more decided
  than it is.
- **A `Status` value is never silently rewritten** during an otherwise structural edit. Substantive
  changes get called out as substantive.
- **A waiver, not an ignore list.** If `urzua check` flags something in your own corpus that's a
  reviewed exception, see SPEC-10 for the waiver record shape — don't reach for a config-level
  exclusion.

## Tests before a push

`make test-changed` (`scripts/test-changed.sh`) runs only what a push can have broken, against the
merge-base of `origin/main` and each commit being pushed (every pushed ref, once each; a delete-only push runs nothing). It is run by the `pre-push` hook once the hook
change that calls it is applied (`MILE-429`); until then run it by hand. It runs:

- the unit tests (`--lib --bins`) of each crate whose files changed and of the crates that depend on them;
- the integration test files the push itself changed (`crates/*/tests/<name>.rs`), and
  `acceptance_bug_gate` for a change under `tests/acceptance/`;
- the `fn_length_ratchet` guard when Rust or `rust/fn-length-ceilings.tsv` changed;
- the release-invariant scripts when `.changeset/`, `rust/Cargo.toml` or the release scripts changed.

A change to `Cargo.lock`, the workspace manifest `rust/Cargo.toml`, `rust/.cargo/` or the toolchain file runs the unit tests of
every crate. The rest of a crate's integration tests, the `acceptance` corpus runner and the doctests stay
in CI, and a changed shared helper under `tests/common/` is only named, since CI runs its dependents. A
records-only or docs-only push runs no tests. When the selection itself cannot be made (no merge-base in a
shallow clone, `cargo metadata` failing), it says why and runs the unit tests of every crate and the guards,
never nothing. A pushed commit that is not the checked-out `HEAD` is tested in a temporary detached worktree sharing this tree's cargo target directory, so what runs is what is pushed; at `HEAD` the run is in place and says when uncommitted changes are included. The tests run without the hook's `GIT_*` variables, so fixture repositories never touch the
repository being pushed.

`TEST_CHANGED_ARGS=--dry-run make test-changed` prints the selection; `URZUA_TEST_BASE=<ref>` sets the base.
`URZUA_PREPUSH_TESTS=skip git push` skips the tests, and only the tests, and prints that it did; fmt,
clippy and `urzua check` still run, and CI runs the full suite either way.
