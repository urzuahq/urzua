---
Stable-Id: 01M6R3NK5N2PD9ZYBJPZHN05W7
Version: '0.36'
Date: 2026-08-20
Status: Shipped
Embodiment: Verified
Realized-by: code:rust/crates/urzua-cli/tests/acceptance.rs@sha256:d30450fb0c2943900c244bf5deb1404eebda504ede7fc08d6eb3997fb95bd766, test:rust/crates/urzua-cli/tests/acceptance_property.rs@sha256:776f499ed6f76ab895ab380e38f62e1bacba4613b5dcd49074f31b99662d248e
Author: beauwilliams
Subject: 'The corpus acceptance suite -- documented bug classes `check` must reproduce against real corpora.'
Parent: SPEC-1
---
# SPEC-4 — The corpus acceptance suite

## Purpose

A validator is only as trustworthy as the defects it has been shown to catch. Propose an executable
acceptance suite built from documented, anticipated bug classes — each with a known-correct
outcome — run against synthetic corpora designed to exercise real corpus variance (irregular
formatting, wrapped fields, mixed header shapes) rather than only clean, hand-crafted fixtures.
`Parent`'s target, `SPEC-1`, lists the bug classes this suite must reproduce.

This spec turns that bug-class catalog into an executable suite, and is a prerequisite for
SPEC-2's criterion 3.

**It is deliberately not on the bootstrap path.** SPEC-2 Phase A closes the self-hosting loop
against this repository's own `docs/` — corpus zero — which needs nothing here. The synthetic
corpora take real engineering effort to build well; the fastest deliverable must not queue behind
the slowest one. This is Phase D.

## Structure

```
corpora/
  <corpus-id>/
    records/          synthetic record files, engineered to exhibit specific variance
                      (and any other fixture directory a case needs, such as src/)
    manifest.yaml     what irregularity each fixture was built to exhibit
    .urzua/           the config this corpus is validated under
    expectations/
      <case-id>.yaml  one per acceptance case
```

Corpus ids are opaque (`corpus-a` to `corpus-l`; `corpus-zero` is this repository, held in place). Nothing in `corpora/` may name an
organization, repository, product, or person — a corpus is a synthetic fixture engineered to exhibit
specific variance, not a record of anything real.

## Realistic variance, engineered deliberately

The hard requirement: **build fixtures with the same irregularity real corpora accumulate, without
claiming to represent any real one.**

The variance *is* the test. A regex invalidated by irregular formatting, a status value carrying
trailing free-text, a header interrupted by a blockquote, a multi-line wrapped field — a suite of
clean, hand-crafted fixtures will never exercise these, because a fixture built to be readable is
built to avoid exactly the mess a real corpus produces by accident.

Rules:

- Substitute identifiers **consistently within a corpus**. A name becomes a stable pseudonym, so
  reciprocity and back-pointer relationships still resolve.
- **Never reflow, reformat, or normalize a fixture once it's built to exhibit a specific defect.**
  Whitespace, wrapping, and punctuation are the material under test.
- Prefer relative date intervals over absolute ones where a case tests a grace window or claim age —
  relative intervals are load-bearing for that class of test; absolute dates rarely are.
- `manifest.yaml` records what irregularity each fixture was built to exhibit, so a failing case can
  be reasoned about without guessing at intent.

## Acceptance cases

Each case is a corpus, a config, an invocation, and an expected result:

```yaml
id: "blank-field-is-not-absent"
corpus: "corpus-d"
invocation: ["check"]
expect_exit: 1
expect_findings:
  - rule: "field.quality"
    file: "records/ADR-0002-blank-author.md"
    severity: "error"
    message_contains: "'Author' is empty"
```

The suite is red before the rule exists and green after. A case that passes against a build with the
rule removed is not a case.

### Field-quality and structural cases

The bug classes below are the catalog the suite was proposed from. The right-hand column says where each is
exercised now, by `corpus/case-id`. Some are exercised by the nearest case the built corpora hold, and a few
are not an acceptance case at all; those say so.

| Case | Built as |
|---|---|
| Blank-field misdetection | `corpus-d/blank-field-is-not-absent` |
| Provisional-status misclassification | `corpus-d/pending-field-is-not-blank` and `corpus-d/accepted-requires-its-declared-fields` (the nearest cases) |
| Reciprocity-checker data loss | `corpus-d/one-sided-supersession-is-reported`; `corpus-b/check-reports-one-sided-supersession` holds the bare-number variant, which `check` answers with rename guidance |
| Decoy-corpus silent no-op | `corpus-d/mistyped-dir-beside-a-working-type-is-reported`, `record-in-a-subdirectory-is-not-silently-ungoverned`, `all-rules-run-over-a-real-population` |
| Regex invalidated by realistic corpus variance | `corpus-d/wrapped-field-value-is-read-whole`, `lower-case-key-is-a-case-mismatch`, `untrimmed-value-is-reported` |
| Filename/title mismatch | `corpus-d/filename-and-title-number-must-agree` |
| Enum completeness against corpus prose | `corpus-d/status-with-free-text-tail-is-undeclared` covers a status outside the declared enum; the completeness of an enum against prose is not an acceptance case |
| Check exists vs check wired | Not an acceptance case: `doctor`'s CI-wired check is tested in `check_integration.rs` |
| Discovery scoped to VCS, not filesystem | Not an acceptance case: `discovery_untracked_integration.rs` |
| Pre-retrofit reverse-reference scan | Not built |
| Structural presence vs content scope (permanent ceiling, asserted as *not* mechanically closable) | `corpus-h/structure-without-content-is-not-closable` |
| Header field satisfied by a body bullet | `corpus-d/body-bullet-does-not-satisfy-a-header-field` |
| Multi-line continuation silently truncated | `corpus-d/wrapped-field-value-is-read-whole` |
| Header slice truncated at the first heading | `corpus-d/header-is-not-cut-at-a-hash-line` |
| Machine channel reports `ok` while prose says "nothing to compare" | `corpus-g/shallow-clone-is-a-notice-never-a-clean-zero` (the nearest case); `corpus-g/a-scope-changed-rule-judges-nothing-on-a-plain-check-and-says-why` |
| Agent invents a schema field mid-edit | `corpus-d/invented-field-is-undeclared` |
| Gate reports drift while exiting 0 | `corpus-g/drift-is-reported-with-a-blocking-exit` |
| A derived value computed by a near-neighbour query | `corpus-g/neighbouring-file-change-is-not-drift-of-the-cited-file` |
| A number holding no decision fails checks presupposing one | Not built |

The last two catalog entries are the strongest cases in the suite as proposed, because both produce **well-formed, plausible,
confidently wrong output** rather than an error, the class no smoke test catches. The first is built; the second is not.

### Silent zeros from a derived rule

Four cases, one shape: the rule runs, examines every record, and returns a clean zero because the
**evidence it reasons over** was empty. None raises an error, and three of the four pass a
files-examined / rules-executed report — which is why SPEC-2's no-silent-no-op criterion was
tightened to report each rule's input population.

| Case | What the rule reports | Built as |
|---|---|---|
| History query stops at a rename (`git log` without `--follow`) | 0 of 91 records had readable prior state; corpus reported fully clean | `corpus-g/renamed-record-keeps-its-prior-state` |
| `-S` (occurrence count) used where `-G` (line content) was needed | Every value-only edit invisible, so no field change was ever detected | `corpus-g/value-only-edit-of-a-cited-file-is-drift` |
| A record's *filename* pattern reused to resolve *references* | A reference written in prose matched nothing; the rule could not fire | `corpus-d/prose-citation-of-a-missing-record-is-reported` |
| Defined identifiers collected by mention rather than by definition | A typo'd back-pointer **defined its own target** and validated against itself | `corpus-g/dangling-back-pointer-is-not-defined-by-a-mention` |

The last is the most instructive: gathering "which identifiers exist" by scanning for the identifier
pattern makes the validation circular, so the rule can never fire for anyone. Definitions must be
recognised by syntactic role — a heading, a table's key column — not by the identifier appearing.

### Architecture claims, not behaviours

One case tests whether a *design* holds rather than whether an input produces an output.

| Case | What it asserts |
|---|---|
| The Nth record type costs a declaration, not a checker | Declare a throwaway record type as data and nothing else; it must receive the full rule set, with planted violations firing, and **no code change** (`corpus-e/nth-record-type-costs-a-declaration-not-a-checker`) |

This is the only executable test of RFC-1 §1a's "profiles are declared, not enumerated by the
tool". The claim is otherwise asserted and unfalsifiable; running it converts the claim into an
observation. If adding the next type is not cheap, the profile mechanism is not finished.

### Corpus zero — this repository

`docs/` is a corpus with the property none of the synthetic ones have: it is live, and its defects
are found by the tool as they are introduced rather than reconstructed after the fact. It is run in place
(`corpus: "@repo"`) under this repository's own `.urzua/config.yaml`; its cases are listed under "Added by
MILE-170" below.

The two seed cases this section once listed, three header formats in one corpus and `Implements:` pointers
at `Draft` records, no longer exist: every record here is now YAML frontmatter, and the corpus is held at
zero unwaived findings, so neither defect can be shown on it. A corpus with no defects cannot demonstrate
that a checker works, which is why the synthetic corpora carry the planted violations and corpus zero
carries the assertion that the real rules run over a real population and find nothing.

### Property: no input is ever silently ignored

Most defects found in a mature governance linter are not wrong answers. They are
*absences* — a field the matcher could not see, a reference read as prose, a rule
that returned empty because its input moved. A suite of example cases cannot find
these, because the missing report looks identical to a clean corpus.

One generative property covers the class:

> For any generated field name, header shape, or relation value, the checker's
> output is either a recognised-and-accepted result or a report. Never neither.

Concretely, for each record profile:

- **Field names.** Generate names from a wide alphabet — including underscores,
  punctuation, and non-ASCII. Each must be accepted as declared or reported as
  undeclared. A name that produces no output at all is a failure, and it is the
  failure that a narrow matcher produces.
- **Header location.** Wrap arbitrary content in every fence variant (backtick
  and tilde, three or more, indented, nested) and in comments, before and after
  the header. The verdict must not change. This is the inverse direction and it
  fails on *correct* input, so both are needed.
- **Relation values.** Generate lists of references with annotations that
  themselves contain references and delimiters. The claims must round-trip to the
  references that begin each entry, and no annotation reference may ever appear.

**Mutation is what makes these trustworthy.** Reintroduce each defect the suite documents and
confirm the property fails. A property test that has never been observed failing is
indistinguishable from one whose generator produces nothing interesting — a mutation can appear to
*pass* only because the module under test contained a duplicate definition and the mutation was
applied to the copy that never ran, which is exactly the false confidence this guards against.

## First runner (MILE-101)

The narrow first version is a Rust integration test, `rust/crates/urzua-cli/tests/acceptance.rs`
(`harness = false`, so its report always prints), run by `cargo test` and therefore `make ci`. Corpora
live in `rust/crates/urzua-cli/tests/acceptance/corpora/<corpus-id>/` with the layout above. What is
built, and where it differs from the sketch:

- A case's `invocation` runs with the corpus copied into a throwaway git repo as its working directory,
  so paths are relative to the corpus root and the configuration is whatever the corpus holds. Pass an
  alternate config with the global `--config` flag. Optional `setup` is a list of invocations run first
  (e.g. `init`). Optional `stdin` is what the invocation reads on standard input, for a command that takes a
  request or a proposal there (`urzua harness run edit`, `check --stdin-path`).
- `corpus: "@repo"` runs in place against this repository (corpus zero); nothing is copied.
- Expectations: `expect_exit`, `expect_stdout_contains`, `expect_json` (`at` is a JSON pointer, with
  `equals` or `gt`), `expect_findings` / `expect_no_findings` (match on `rule`, `file` as a path suffix, `severity` and `message_contains`; also `suggested_action`, a subset the finding's action must contain, `no_suggested_action` and `unwaived`, which skips a finding a waiver suppresses).
- `manifest.yaml` is read: every fixture file must be listed with a non-empty irregularity and every
  listed path must exist, so the record of intent cannot rot.
- `known_gap: {ref, reason}` marks a case whose expectation is the correct behaviour that does not
  hold yet. It still runs; failing is the expected outcome and is reported `KNOWN-GAP`. Passing fails
  the suite until the marker is removed, so a gap cannot go stale and a fix flips the case visibly.
- `bugs: [BUG-n]` lists the bug records a case reproduces. The runner reads nothing from it; the bug
  coverage gate below does. A case lists a bug only when it fails on a build that has the bug: for a
  bug whose fix is a rule, that is the mutation proof (the case fails with the rule off); for any other
  bug, the case is run red against the fix's absence and the PR body says how.
- **Private corpora.** `URZUA_ACCEPTANCE_EXTRA` is a `:`-separated list of directories, each either one
  corpus (it has `expectations/`) or a root of corpus directories, laid out as above. They run in
  addition to the checked-in ones. Unset, the runner prints a one-line skip note rather than staying
  silent. This lets a maintainer run fixtures that cannot be published against the same runner.

### Added by MILE-170

- **Mutation proof.** Every case names the rules it proves: the rules in its `expect_findings` and
  `expect_rules_ran`, plus any listed in `proves`. After the case passes, the runner re-runs it with
  each of those rules set to `off` in the config the case runs under (after `setup`, so an `init`ed
  config is mutated too) and the case must then fail. This is "a case that passes against a build with
  the rule removed is not a case", executed on every run. A mutation that makes the config invalid
  (exit 2) is a harness failure, not a proof. A case that asserts something no single rule produces
  (a positive control, a config error, `init` output) gives `mutation_exempt` a reason instead; a case
  with neither is rejected. `expect_rules_ran` asserts the same thing for each rule it lists (status
  `ran` over a non-empty population), so only its first rule is switched off; the others count once that
  held, which keeps a case over corpus zero to two runs.
- **Coverage report.** An unfiltered run states, for every rule in `ALL_RULES`, how far the suite
  proves it, in three tiers that are never added together. A rule has a **failing case** when a case
  names it in `expect_findings` and fails with the rule off: the suite shows the rule can fire. A rule
  **ran clean only** (`ran-only  <rule>`) when its sole proof is `expect_rules_ran` or `proves`: a case
  shows the rule executes over a population, and none expects it to report anything, so the suite does
  not show it can fire. A rule with **no case** is listed as `uncovered  <rule>`. The count of rules with
  a failing case is the number the suite proves; the other two are what it does not. A rule
  with no failing case here may still have a unit or integration test that plants its violation; this
  report is about the acceptance layer only.
- **Coverage gate.** The same unfiltered run fails when a rule in `ALL_RULES` has no failing case and is
  not on the committed allow-list, `tests/acceptance/coverage-allowlist.yaml` (decided 2026-11-07). Each
  entry is a `rule` id and a `reason`; an entry with no reason fails. The list only shrinks: the gate
  holds a fixed ceiling of the ids the list may name (`CEILING` in `tests/acceptance/coverage_gate.rs`),
  so an entry for any other rule is refused, and a rule the table gains has to come with a failing case
  rather than a listing. An entry is stale, and fails, once its rule has a failing case or has left the
  rule table, so the entry is deleted in the same change that earns or removes it. A name-filtered run
  does not run the gate, for the same reason it does not report coverage. `acceptance_coverage_gate.rs`
  tests the gate, including that a new rule without a failing case fails it.
- **Bug coverage gate.** `tests/acceptance_bug_gate.rs` holds every Fixed record under `docs/bugs/` to
  the suite (decided 2026-11-14, MILE-101). It runs no corpus and no binary, so it is fast and exact: it
  reads the bug records, the case files and three committed lists. A Fixed bug is tagged by at least
  one case's `bugs:`, or it is on exactly one of two lists. A **lane gap file**
  (`tests/acceptance/bug-gaps-<lane>.yaml`, one per lane: `a` for `new`, `init` and `doctor`; `b` for
  `claim_paths`, scope, waivers and config; `c` for silent zeros, the examined population, `header: none`
  and `fix`; `d` for filename, title, locator, drift, section and field bugs) holds a corpus-shaped bug
  whose case is still to be written. The gap files only shrink: a bug may sit in one only if
  `tests/acceptance/bug-gap-ceilings.tsv` lists it under the same lane, the ceiling holds the bugs
  that had no case when the gate was introduced, and a line whose bug has left every gap file is stale
  and is deleted in the same change. A bug fixed after that has to be tagged or ledgered. The
  **ledger** (`tests/acceptance/bug-ledger.yaml`) holds a bug no corpus run can show, a release or CI
  workflow, a refactor with identical output, a comment, a performance change or documentation wording,
  with a one-line reason saying why no case can reproduce it; its `Realized-by` is the evidence instead.
  The gate also fails when a case tags an unknown bug or one that is not Fixed, when a bug is both
  tagged and listed, and when an entry has no reason. **The lists cannot grow.** The gate compares the
  gap files, the ceiling and the ledger with the merge base's copies (`HEAD` against
  `URZUA_BUG_GATE_BASE`, default `refs/remotes/origin/main`) and fails on any entry the change adds. The override
  is explicit: `URZUA_BUG_LISTS_MAY_GROW=1`, which CI sets for a pull request carrying the
  `bug-lists-grow` label. A base that has none of the files is the change that introduces them. In CI
  (`CI` set) a base that cannot be read fails the gate rather than skipping it.
  `acceptance_bug_gate.rs` tests each of these with a planted case.
- **Scratch names.** A case's temporary repository and its mutated config are named by process, corpus
  and case id. Cases run on several threads, and two corpora (a private one merged in through
  `URZUA_ACCEPTANCE_EXTRA`, say) may each declare a case with one id, so a name keyed on the id alone would
  be a directory the second case deletes from under the first. The runner fails a run in which two queued
  cases would share one, and `corpus-c` and `corpus-m` carry a case of the same id to exercise it.
- **More expectations.** `expect_rules_ran`, `expect_mirrored` (two path prefixes whose findings name
  the same non-empty set of rules), and `message_contains` on a finding matcher. Cases run on a few
  threads and an identical read-only run over `@repo` is made once.
- **A population that a release empties.** `empty_population_ok_without` (a list of `rule`, `under`,
  `extension` and an optional `with_key`) lets a rule of `expect_rules_ran` run over an empty
  population when no `*.<extension>` file sits directly under `<under>` that the rule would examine;
  with `with_key`, only a file whose frontmatter lists a non-empty value under that key is one. The
  rule must still run, and while such a file exists the population must be non-empty. The claim rule
  examines one claim per id a changeset lists under `closes`, so its case declares `with_key: closes`:
  `knope prepare-release` deletes the fragments, and a fragment with `closes: []` adds no claim. `URZUA_ACCEPTANCE_REPO` points the `@repo` cases at another checkout, which
  `release_tree_integration` uses to run two own-corpus cases over a fragment-deleted worktree.
- **Corpora.** `corpus-d` plants one irregularity per field-quality and structural rule (blank,
  pending, untrimmed and case-variant fields, an undeclared status, a body bullet standing in for a
  header field, a wrapped value, a comment line inside the header, a one-sided supersession, an
  annotation that cites references, a missing section, a prose citation and a cited path that do not
  resolve, a record one directory below its type's `dir`, a mistyped `dir` beside a working type).
  `corpus-e` is the "Nth record type" case. `corpus-f` covers the shape, forbidden-field,
  case-variant-key and cross-type rules. Corpus zero has one case per rule family (`own-config-<family>-rules-run`), each asserting
  that the family's enabled rules run over a non-empty population and that the whole check is clean,
  and two more: its `docs/` has no unwaived error, and its findings that declare no action carry none.
- **The "Nth record type" case.** `corpus-e` declares a throwaway type, `gizmo`, named nowhere in the
  source, beside `adr`. The same planted violations sit in both type directories and must be met by the
  same rules; the control run with the declaration removed examines none of the gizmo files.
- **The generative property** is `rust/crates/urzua-cli/tests/acceptance_property.rs`, run by
  `cargo test`. A fixed-seed generator makes it reproducible. Field names from a wide alphabet are each
  accepted as declared or reported by name; wrapping a fake header in a record's body in every fence variant, a comment
  or a quote leaves the verdict unchanged (the wrapped content follows the real header; content before the header is not generated); relation values with annotations that cite references
  round-trip to the reference that begins each entry. Each property is also run with its rule off (or,
  for invariance, against an input that really changes the verdict) and must then fail.

### Added by the rest of MILE-170

- **Commits, `--base` and shallow runs.** A case may list `commits`, each writing, renaming, removing or
  symlinking (`symlink`, path to target) files and committing; the fixture commit is tagged `base`, so `check --base base` gives the changed-path
  rules a diff. `shallow: true` runs the case in a `--depth 1` clone made after the commits. A commit may name a `branch` to be cut from `base` instead of from the previous commit, and a case's `merge` names a branch to merge into the checked-out one after the commits; git must list an unmerged file afterwards, or the case is an error, and `merge` is not allowed with `shallow`, so a case can run over a repository left unmerged (`urzua fix --conflicts`).
  `expect_notices` matches the report's notices by `subject` and `message_contains`. Git history is part
  of the fixture, so a case's commits are written in its own file, not in the corpus.
- **`corpus-g` (git history).** A shallow clone yields the `embodiment-drift-git` notice and not a clean
  zero; a value-only edit of a cited file (same length, same token counts, so invisible to an
  occurrence-count query) is drift; a renamed record keeps its prior state; drift at warning severity under
  `fail_on: warning` is a blocking exit, never exit 0; a change to `src/queue.rs.bak` and `src/queue_ext.rs`
  is not drift of the cited `src/queue.rs` (the derived-value case: a near-neighbour query computes a
  plausible wrong answer); a `Implements:` back-pointer to an identifier that only a record's prose
  mentions is dangling (identifiers are defined by role, not mention); a locator two records cite is a
  promotion candidate.
- **`corpus-h` (gates and ceiling).** `diff.source-requires-record` (including its decision gate, `MILE-133`) and `diff.source-and-records-mixed`
  over a second commit; `boundary.published-path-reference`; `citation.issue-exists` against a snapshot
  checked into the corpus (no network); `status.delivery-agreement` in both directions; and the permanent
  ceiling: a required `Context` section holding off-topic text passes `section.required`, because no
  mechanical check can say the text is about the decision. That case records the limit; it does not claim
  the gap is handled.
- **`corpus-i` (one namespace across directories).** One `adr` type declaring `extra_dirs`: a pointer
  resolving into the other directory, an id shared by records in both (`identity.collision`), a file
  with no identity in the extra directory, a declared extra directory that does not exist, and
  `urzua new` numbering past the highest id in either (`MILE-130`). urzua's own `.urzua/config.yaml`
  has no type spanning directories, so no natural own-config use exists and the corpus is the exercise.
- **Coverage.** Every rule in `ALL_RULES` had a case whose mutation proof held when `MILE-170` finished,
  but 22 of them held it through `expect_rules_ran` or `proves` alone, so the count of 57 of 65 overstated what the
  suite showed: it counted a rule that ran as a rule that can fire. Later rules were added with no case at
  all. The report now keeps the tiers apart (see "Coverage report"). Rules with a failing case grew from 35
  of 65 to 58 with `corpus-m` to `corpus-t` (see "Added by the hardening of CI and release tests"). Rules with a failing case are now 60 of 65, with
  `corpus-u` (`narrative-field.stale`, `waiver.matches-nothing`). Five rules remain on the allow-list (see
  "Coverage gate"): `claim.status-agreement` and `embodiment.back-pointer-decision-accepted` ran clean only;
  `index.freshness` has no mutation-provable case, because switching the rule off leaves its `indexes`
  option on a disabled rule and the config is rejected; `config.schema-version-outdated` has a failing case
  that cannot be mutated, because a version-1 config has no `rules` table to switch the rule off in; and
  `identity.open-pr-collision` has none, because a case cannot create the pull-request refs it reads. Each
  has a planted-violation test at the integration or unit level. The counts are the run's output when this was written; the coverage report is authoritative.

### Added since

- **`corpus-j` (status transitions).** The declared transition graph: an allowed edge is clean, an edge the
  graph does not list is reported, a terminal status cannot be left, a new record must start at an initial
  status, a renamed record keeps its committed status, a whole-repository run judges no transition, a status
  no edge reaches is reported and a graph naming an undeclared status is refused.
- **`corpus-k` (schema version).** The current configuration schema version loads clean, the previous one
  loads with one warning, a version newer than the current or older than the window is a structured error,
  and `migrate config` reports every key it touched and does nothing on a second run.
- **`corpus-l` (sequencing).** The roadmap over a declared acyclic pair: a cycle, including one across two
  declared pairs, is reported and never looped on, a claim that resolves to nothing is reported, a pair no
  record carries a value for is reported, a dependency in a failure terminal keeps its dependents out, the
  critical path is the smallest id sequence among the longest chains, and a repository with no acyclic pair
  has no roadmap.
- **`corpus-a`, `corpus-b`, `corpus-c`.** The bold-list and blockquote header shapes were removed (`MILE-85`),
  so `corpus-a` now holds the cases that name the removed form: `check` and `init` say so, and a
  configuration that declares it is rejected at load. `corpus-b` holds the rename guidance `check` gives a
  bare-numbered corpus. `corpus-c` is the clean YAML frontmatter positive control.

Not built: mutation of a defect reintroduced into the source rather than a rule switched off, and the
"silent zeros" cases whose defect lives in a git query this build does not make (the rename case is covered
through the record's blame history; the `-S`/`-G` case through the value-only edit).

### Added by the hardening of CI and release tests

Failing cases for rules that had only a clean run or no case, each with a mutation proof that holds:

- **`corpus-m` (sequencing).** A three-record cycle in an acyclic `Depends-on` pair (`sequence.cycle`),
  a dependency on a record that does not exist (`sequence.unresolved-blocker`) and an `InProgress`
  record blocked by an unfinished dependency (`sequence.status-agreement`).
- **`corpus-n` (version bump).** Two specs each gain a substantive revision row after the base commit;
  only the one that leaves `Version` alone is reported (`revision-log.version-bump-required`).
- **`corpus-o` (who decides).** (Two cases commit a submodule's pointer, under a gated path and in place of the record
  directory, with a commit's `submodule` map of path to commit id. One leaves a record out of the checkout, with the case's `left_out` list of
  paths, which a sparse checkout then excludes. One runs with a folder it can write in and not open, with the case's
  `write_only` list, so urzua cannot sync it. One case writes a configuration with the `acceptance` and `protected-paths` guardrails
  and gives `harness run edit` a write to a record that is a link to a protected file.) A move to `Accepted` authored outside the deciders group, read from an
  actors file in the corpus, is reported, and the same move authored by a decider is not
  (`diff.decider-required`).
- **`corpus-p` (override log).** An override row with no reviewer is reported on the log
  (`override.unreviewed`).
- **`corpus-q` (configuration declarations).** One config per rule, each selected with `--config`:
  a companion pair with one side undeclared, a relation role naming an undeclared field, a header-less
  type with required fields, a type with no `known_fields`, a pointer field the type does not know, a
  pointer list without a narrative list, a field in both lists, and a declared directory whose only file
  carries no identity (`config.scope-matches-nothing`).
- **`corpus-r` (field values and dates).** A value starting with a reserved YAML indicator
  (`field.leading-reserved-indicator`) and an acceptance dated before the record
  (`date.field-order`).
- **`corpus-s` (relations and pointers).** A supersession claim the other record does not return
  (`relation.pair-reciprocity`), a pointer to a record in a status the rule rejects
  (`pointer.target-status`), a pointer to a record whose type declares no status
  (`relation.target-status-undeclared`), prose in a pointer field (`header.pointer-field-clean`) and a
  type with no declared spec (`type.no-declared-spec`).
- **`corpus-t` (locators).** A locator naming a file that does not exist (`embodiment.locator-exists`)
  and an embodiment stated before the record is accepted (`embodiment.requires-accepted-status`).
- **`corpus-w` (revision-log vocabulary and columns).** A type that declares its own classes and
  names its class and date columns, with a reordered `Class | Date | Change` table; a class outside
  the vocabulary, a header lacking the declared column and one repeating it
  (`revision-log.change-class-required`), and a version bump that follows the declared class column
  (`revision-log.version-bump-required`).

## CI shard protocol (`ADR-98`)

The runner is one custom-harness process (`harness = false`), so nextest cannot partition it. CI runs it
as several processes instead, controlled by three environment variables, which `.github/scripts/ci-tests.sh`
sets and `.github/workflows/ci.yml` runs as the `acceptance` shards and the `acceptance-gate` job
(`SPEC-20`):

- **`URZUA_ACCEPTANCE_SHARD=i/n`** (`1 <= i <= n`): the cases are dealt round-robin in discovery order
  and this process runs the ones at position `p` where `p mod n = i - 1`. Every case keeps its own
  mutation proof and its corpus-and-case scratch directory, so a case behaves the same alone or in a
  shard. An unset variable runs every case, as before.
- **`URZUA_ACCEPTANCE_PROVEN_OUT=<file>`**: a shard cannot judge the coverage gate (a rule's failing case
  may live in another shard), so it writes what it proved: a header line `shard i/n discovered D ran R`,
  then one `rule<TAB>detects|ran-only` line per rule whose mutation proof held.
- **`URZUA_ACCEPTANCE_MERGE=<dir>`**: reads every shard file in the directory and judges the coverage gate
  (the allow-list and its shrink-only ceiling) over the union, where a rule with a failing case in any
  shard counts as detected. The merge fails closed: a set that is not exactly shards `1..n` of one
  discovery is refused, so a shard file that is missing, repeated, from a different shard count or
  discovered-case count, or an empty directory, and a total of cases run that differs from the cases
  discovered, are each an error naming the cause.

The protocol lives in `rust/crates/urzua-cli/tests/acceptance/sharding.rs`.

## Cases over this repository's own corpus pin the evaluation date

A case with `corpus: "@repo"` runs `check` over this repository's live records. Whether a claim has expired
(`ADR-97`) is judged by the records gate (`make records`, the CI build job), on the real clock, and by nothing
else. That gate fails on the lapse of a decision or a spec and only lists one of a finished milestone or bug (`ADR-97`,
amendment of 2026-12-28); here a lapse that fails would turn every one of these cases red with no code change. So the runner hands them this
repository's configuration with one rule, `embodiment.claim-expired`, at `info`. It still runs over every claim,
which `own-config-embodiment-rules-run` asserts, and never blocks. A finding of any other rule still does.

Each case also starts its invocation with the global `--as-of @own-corpus-date`. The runner puts the day of the
newest renewal there: the latest `Last-audited` in the records' headers, never before 2026-11-09 and never after
today. A fixed date would fail, because `embodiment.consistency` reads a `Last-audited` after the date it judges by
as an error (`BUG-326`); a date after today is passed over so that `check` still reports it.

`tests/common/mod.rs` holds both, for the runner and for the integration tests that judge this repository's
records. `every_own_corpus_acceptance_case_pins_the_evaluation_date` in `check_rules_selection_integration.rs` fails
when an own-corpus case lacks the date. A case over a fixture corpus needs neither.

## Success criteria

1. Every case in the suite is executable and named in `expectations/`. A catalog entry marked "Not built" is
   not yet part of the suite.
2. Each case that proves a rule has been observed failing with that rule switched off, on every run (the
   mutation proof). A case that proves no rule, such as a positive control or a config error, says why in
   `mutation_exempt`.
3. Adding a corpus requires no code change — only a directory and a config, which is the same
   claim SPEC-3 makes, tested from the other side.

## Open questions

- **How is a corpus refreshed** once new defect classes are found? A refresh must diff expected
  results against the previous run, not just regenerate records, or a silent change in expectations
  could pass unnoticed.
- **Does the permanent-ceiling case belong in an executable suite at all?** It asserts something is
  *not* mechanically detectable. Encoding it as a passing test risks reading as "handled".

## References

- SPEC-1 — the acceptance suite as originally listed.
- SPEC-2 — criterion 3 depends on this.
- RFC-11 §5 — planted-violation requirement for absence assertions.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-08-20 | Split out of SPEC-1 §"Acceptance test". | **structural** |
> | 2026-09-08 | Bumped to `0.2`. **Why:** MILE-74 decided `Author` is a required `spec` field, matching the accountability argument already applied to `adr`/`rfc` (MILE-78) -- backfilled with the real handle, not a placeholder. | **substantive** |
> | 2026-09-09 | Added the new required `Subject` field (`MILE-91`): a one-line summary of what this spec covers, readable without opening `Purpose`. | **structural** |
> | 2026-09-17 | Config moves from `.urzua/config.toml` to `.urzua/config.yaml` (`ADR-52`, shipped in the same change). The described mechanism changes, not just its rendering. | **substantive** |
> | 2026-09-18 | Stays `Draft`, deliberately. **Why:** unlike `SPEC-1`/`2`/`3`, this spec's subject does not exist. No code reads `manifest.yaml` or a per-case `<case-id>.yaml`, and the only test files in the workspace are `check_integration.rs`, `new_integration.rs` and `purity.rs`. `Draft` is the accurate status, and flipping it with the others would have been the bulk edit `BUG-26` warned against. | **structural** |
> | 2026-11-02 | Bumped to `0.4`. **Why:** MILE-101 built the first runner; the spec now records the shape that met a real case: the runner location, the case fields actually supported, `known_gap` markers, a read `manifest.yaml`, and the `URZUA_ACCEPTANCE_EXTRA` private-corpus hook. | **substantive** |
> | 2026-11-04 | Bumped to `0.5`. **Why:** `MILE-170` built the rest of the harness: mutation proof of every case, the coverage report of rules with no case, the "Nth record type" case, the generative property, corpora `corpus-d` to `corpus-f` and one corpus-zero case per rule family. Recorded under "Added by MILE-170"; the success criteria are unchanged and criterion 2 now holds for every case by construction. | **substantive** |
> | 2026-11-04 | Bumped to `0.6`. **Why:** `MILE-170` finished the harness: cases can make commits, pass `--base` and run shallow; `corpus-g` and `corpus-h` add the git-history, drift, derived-value, diff-gate, boundary, issue-snapshot, delivery and permanent-ceiling cases; every shipped rule now has a proven case. Recorded under "Added by the rest of MILE-170". | **substantive** |
> | 2026-11-04 | Bumped to `0.7`. `corpus-i` (one type over two directories) added: pointer resolution, collision, identity filename and missing-directory cases, and `urzua new` numbering across both. **Why:** `MILE-130` -- urzua's own repository has no type spanning directories, so the corpus is where the feature is exercised. | **substantive** |
> | 2026-11-05 | Bumped to `0.8`. `corpus-h` gains the declared-boundary cases: a published boundary whose declared severity beats the rule's level, a back-pointer inside a generated boundary (and a plain id there that is not reported), a vendored boundary that prohibits nothing, an ignore marker that suppresses nothing, and an exclude and a boundary path that match nothing. **Why:** `MILE-125`; each case names `boundary.published-path-reference` and its mutation proof holds. | **substantive** |
> | 2026-11-05 | Bumped to `0.9`. `corpus-h` gains the decision-gate cases of `diff.source-requires-record`: a source change beside a Proposed decision is held, and one beside an Accepted decision, a milestone implementing one or a bug record is released. **Why:** `MILE-133`. | **substantive** |
> | 2026-11-07 | Bumped to `0.10`. Checked against `acceptance.rs`, `acceptance_property.rs` and the corpora, and corrected: the example case uses the matcher fields the runner reads (it had `line`, which the runner rejects) and a real case; the catalog tables say where each bug class is built and which are not, so success criterion 1 no longer claims every catalog entry is a case; the corpus zero section no longer lists two seed cases that cannot exist on a corpus held at zero findings; the coverage statement says rules without a mutation-proof case exist and that the run's report, not the spec, holds the count and the list, where it claimed none were missing; `corpus-j`, `corpus-k`, `corpus-l` and the other matcher fields are documented. **Why:** the maintainer approved moving this spec to `Shipped` (2026-11-07), which required verifying each section against the built suite. | **substantive** |
> | 2026-11-07 | Bumped to `0.11`. Status changed from Draft to Accepted. **Why:** Maintainer decision, 2026-11-07: the maintainer approved moving this spec to `Shipped`, and the lifecycle moves one step at a time (`Draft` to `Accepted` to `Shipped`). | **substantive** |
> | 2026-11-07 | Bumped to `0.12`. Realized-by names the implementing code and tests, ready for `Shipped` (`MILE-7`). **Why:** Maintainer decision, 2026-11-07: moving this spec to `Shipped` requires `Embodiment` and `Realized-by`. | **structural** |
> | 2026-11-07 | Tool-authored (by beauwilliams, identity: gh-verified, actor: agent): recomputed `Embodiment` from `Realized-by: code:rust/crates/urzua-cli/tests/acceptance.rs, test:rust/crates/urzua-cli/tests/acceptance_property.rs` -- stated `Not started` disagreed with the computed value `Verified`. | **structural** |
> | 2026-11-07 | Bumped to `0.13`. Status changed from Accepted to Shipped. **Why:** Maintainer decision, 2026-11-07: its `Realized-by` evidence computes `Verified`, and each section was checked against the built code and tests. | **substantive** |
> | 2026-11-07 | Bumped to `0.14`. The coverage report keeps three tiers apart: rules with a failing case, rules that ran clean only (`ran-only`) and rules with no case (`uncovered`), and no longer adds them into one figure; the "Coverage" claim that every rule has a case and none is uncovered is replaced by the count, and the seven rules without a failing acceptance case are named. Scratch repositories and mutated configs are named by corpus as well as case, and the runner fails a run in which two cases would share one. `corpus-m` to `corpus-t` add failing cases for 23 rules. **Why:** the report said 57 of 65 rules were proven, but 22 of them were counted from `expect_rules_ran` or `proves`, which show a rule runs and not that it can fire, so the figure overstated the proof and the spec claimed more than the suite showed; and a case id shared by two corpora made concurrent cases delete each other's repository. | **substantive** |
> | 2026-11-07 | Bumped to `0.15`. The coverage report is now a gate: an unfiltered run fails when a rule has no failing case and is not on the committed allow-list, each entry carrying a rule id and a reason, and the list may only shrink (an entry outside a fixed ceiling is refused, and an entry for a rule that gained a case or left the table is stale). The allow-list holds the five rules still without a failing case; `corpus-u` adds failing cases for `narrative-field.stale` and `waiver.matches-nothing`. **Why:** maintainer decision, 2026-11-07: the report only reported, so a rule could be added with no failing case and CI stayed green. | **substantive** |
> | 2026-11-07 | Bumped to `0.16`. `corpus-w` (revision-log vocabulary and columns) is added: a type declaring its own classes and a reordered `Class \| Date \| Change` table, a class outside the vocabulary, a header lacking or repeating the declared column, and a version bump read from the declared class column. **Why:** `MILE-213`, the build of `ADR-94`; this repository's own config declares today's values, so only a corpus with another vocabulary exercises the declared path. | **substantive** |
> | 2026-11-08 | Pinned (attested by beauwilliams, identity: gh-verified, actor: agent): 2 locators pinned, 2 file-level, 0 scoped. Evidence: rust/crates/urzua-cli/tests/acceptance.rs@sha256:5268644d3380, rust/crates/urzua-cli/tests/acceptance_property.rs@sha256:776f499ed6f7 Reason: Pinned the files as they are now after checking each against the record it evidences: config.yaml and the own-config test still declare the adr, rfc, spec and condition types that SPEC-16, SPEC-17, SPEC-18 and SPEC-23 describe, with spec_shipped_integration.rs, rules/roadmap.rs, condition_type_integration.rs and work_types_integration.rs behind them, check.rs, rules.rs, check_integration.rs and fail_on_integration.rs still implement urzua check (SPEC-2), the workflows, the install-knope action and the release and gate test scripts still make up the pipeline SPEC-20 describes, the Makefile and checks.yml still dispatch the repository layout of SPEC-21, the harness modules, the bundled hook script and the harness integration tests still implement the request, verdict and adapter layout of SPEC-24, config.rs and the own-config and field-levels tests still implement SPEC-3, and acceptance.rs and acceptance_property.rs still implement SPEC-4. **Why:** a claim is renewed only over pinned code and test evidence. | **structural** |
> | 2026-11-08 | Bumped to `0.17`. The `code:` and `test:` locators of `Realized-by` are now hash-pinned by `urzua reverify --pin-only` (the `Pinned` row above) and, where the record stated `Drift detected`, its `Embodiment` was recomputed (the tool-authored row above); no behaviour this spec describes changes. **Why:** `MILE-129`, `ADR-97` section 10: a claim is renewed only over pinned code and test evidence, so the corpus is pinned once before expiry is enabled. | **structural** |
> | 2026-11-08 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/acceptance.rs` 5268644d3380 -> ae174f312e28. Reason: Read the diff of each pinned file since the pin taken earlier in this branch (the changes main landed in ADR-98's sharded CI and the milestone Kind amendment) and the claim still holds. acceptance.rs: acceptance.rs gained sharding (URZUA_ACCEPTANCE_SHARD, URZUA_ACCEPTANCE_PROVEN_OUT and a merge run under URZUA_ACCEPTANCE_MERGE) so each shard proves its cases and the coverage gate is judged over their union, and the cases, the mutation proof and the gate are unchanged. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-08 | Bumped to `0.18`. Added the "CI shard protocol" section: `URZUA_ACCEPTANCE_SHARD`, `URZUA_ACCEPTANCE_PROVEN_OUT` and `URZUA_ACCEPTANCE_MERGE`, how the cases are dealt, what a shard file holds, and what makes the merge refuse a set. **Why:** the protocol was built by `ADR-98` and described only in `SPEC-20` and an ADR, while this spec, which owns the runner and its coverage gate, did not say that the gate is now judged over merged shard files. No behaviour of the runner changed. | **substantive** |
> | 2026-11-09 | Bumped to `0.19`. Added "Cases over this repository's own corpus pin the evaluation date": every `corpus: "@repo"` case passes `--as-of 2026-11-09`, and a test enforces it. **Why:** a review found those cases, and the integration tests over the repository root, would fail on 2026-12-23, when the first claim expires, with no code change; claim expiry is the records gate's job under the real clock. | **substantive** |
> | 2026-11-09 | Bumped to `0.20`. Re-pin rows in this revision log were reworded to name who re-verified, matching the tool's wording since 2026-11-09; hashes, reasons and dates are unchanged. **Why:** Maintainer decision, 2026-11-09. | **structural** |
> | 2026-11-14 | Bumped to `0.21`. Documents `empty_population_ok_without` and `URZUA_ACCEPTANCE_REPO`. **Why:** the 0.4.0 release pull request failed `own-config-claim-rules-run`, whose rule examines the changeset fragments the release deletes; the case now accepts an empty population only when no fragment exists, and the release tree is tested before the release. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/acceptance.rs` ae174f312e28 -> 6bc5217cec95. Reason: Read the diff of acceptance.rs against main: repo_root now honours URZUA_ACCEPTANCE_REPO, a case gains the optional empty_population_ok_without list (rule, directory, extension) that lets an expect_rules_ran rule run over an empty population only when no file of that extension sits under the directory, and the non-empty check consults it. No other runner behaviour changed, so each claim this record makes about the runner still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Bumped to `0.22`. Added the `bugs:` case field and the "Bug coverage gate": every Fixed bug record is tagged by a case, listed in one of four shrink-only lane gap files, or listed in a ledger of bugs no corpus run can show, and the lists cannot grow against the merge base without a label. **Why:** `MILE-101`'s remaining half is "every documented bug reproduces", and nothing linked a bug record to a case, so the count of reproduced bugs was a hand classification; the gate makes the gap a number that only falls. | **substantive** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/acceptance.rs` 6bc5217cec95 -> e037aece9053. Reason: Read the diff of acceptance.rs since the pin: Case gained an optional bugs list (tags read by acceptance_bug_gate.rs, never by the runner), a doc paragraph, and bug_tag_problem, which fails a case whose tag is not BUG-<number> or that is a known_gap. How a case is run, mutation-proven, sharded or gated is unchanged, so the claim still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/acceptance.rs` e037aece9053 -> 88011c208cad. Reason: Read the diff of acceptance.rs against the previous commit: a case's empty_population_ok_without entry gains an optional with_key, and the runner now moves the directory scan into acceptance/population.rs, where a file counts as part of the population only when its frontmatter lists a non-empty value under that key (so a fragment with closes: [] is not one). Case behaviour with no with_key is unchanged. No other runner behaviour changed, so each claim this record makes about the runner still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Bumped to `0.24`. A case's `commits` may create symlinks (`symlink`); `corpus-d` gains the case for `identity.record-symlink-escapes`. **Why:** `ADR-89` amendment of 2026-11-14 added that rule. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/acceptance.rs` 88011c208cad -> f96453567b7c. Reason: Pinned file(s) changed by the symlinked-record refusal: acceptance.rs: a case's commits may create symlinks. The record's claim is unaffected by these changes. (Re-applied after merging main.) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-14 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/acceptance.rs` f96453567b7c -> 5e48c899ec5f. Reason: Pinned file(s) changed by the symlinked-record refusal: acceptance.rs: a case's commits may create symlinks. The record's claim is unaffected by these changes. (Re-applied after the config change and merging main.) **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **structural** |
> | 2026-11-17 | Bumped to `0.25`. The example case for `field.quality` expects `'Author' is empty`, the wording a finding about a field present with no value now has (an absent field is `missing from the header`). **Why:** `MILE-327`. | **substantive** |
> | 2026-11-20 | Bumped to `0.26`. A case's commit may name a `branch` cut from `base`, and a case's `merge` merges a branch into the checked-out one and must stop on a conflict; `corpus-aj` holds the first case over an unmerged repository. Builds the case `BUG-210` needs, under the maintainer's decision of 2026-11-20 recorded in `SPEC-8` (option "Auto-resolve (Recommended)"). **Why:** `BUG-210`'s defect shows only in a repository a merge left unmerged, which no case could build. | **substantive** |
> | 2026-11-20 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/acceptance.rs` 5e48c899ec5f -> 64fb50b17a24. Reason: acceptance.rs: Commit gained an optional branch (checked out from the base tag before the commit) and Case an optional merge (a branch merged into the checked-out one after the commits, an error when it does not stop on a conflict); how a case is run, mutation-proven, sharded or gated is otherwise unchanged, so the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-11-20 | Bumped to `0.27`. A case's `merge` is an error unless git lists an unmerged file afterwards (not any non-zero exit), and is refused beside `shallow`. **Why:** review of the pull request: a merge that failed for another reason would have passed as the expected conflict. | **structural** |
> | 2026-11-20 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/acceptance.rs` 64fb50b17a24 -> 455eee13210d. Reason: acceptance.rs: a case's merge now errors unless git ls-files -u lists an unmerged file afterwards (it accepted any failed merge), and a case with both merge and shallow errors; how a case is run, mutation-proven, sharded or gated is otherwise unchanged, so the claim still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-10 | Bumped to `0.28`. The reciprocity bug-class row names `corpus-b/check-reports-one-sided-supersession` and says `check` answers the bare-number variant with rename guidance; the own-corpus evaluation-date test is named in `check_rules_selection_integration.rs`; the `corpus-a`/`corpus-b` bullet says `check`, not `audit`, gives the rename guidance. **Why:** `MILE-227` removes `audit`; the acceptance case it ran now runs `check` and the test file that held the date guard is renamed. | **substantive** |
> | 2026-12-24 | Bumped to `0.29`. A case may give its invocation standard input (`stdin`). **Why:** `BUG-314`: the edit gate reads its request there, so no case could show a defect of it, and the bug would have grown the ledger. | **substantive** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/acceptance.rs` 455eee13210d -> d6e12ca68d01. Reason: acceptance.rs lets a case give its invocation standard input; a case without it runs as before (BUG-314). What this record claims of it still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Bumped to `0.30`. A case's commit may add a submodule's pointer (`submodule`). **Why:** `BUG-315`, which no corpus without one can show. | **substantive** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/acceptance.rs` d6e12ca68d01 -> 513beade0457. Reason: acceptance.rs lets a case commit a submodule's pointer; a case without one runs as before (BUG-315). What this record claims of it still holds. **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-24 | Bumped to `0.31`. `URZUA_BUG_GATE_BASE` defaults to the full ref. **Why:** `BUG-318`: a short name can mean another ref. | **substantive** |
> | 2026-12-24 | Bumped to `0.32`. A case may leave files out of the checkout (`left_out`). **Why:** `BUG-320`, which no corpus with a full checkout can show. | **substantive** |
> | 2026-12-24 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/acceptance.rs` 513beade0457 -> f1492230b65f. Reason: acceptance.rs: a case may leave files out of the checkout; a case without that key runs as before. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-27 | Bumped to `0.33`. The own-corpus cases run at the day of the newest renewal in the records instead of at 2026-11-09. **Why:** `BUG-326`: the first renewal is dated after a fixed date, and `check` reads that as an error. | **substantive** |
> | 2026-12-27 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/acceptance.rs` f1492230b65f -> 0da811c901f3. Reason: acceptance.rs: @own-corpus-date in the invocation of a case over this repository is replaced by the day of the newest renewal; every other case runs as before (BUG-326). What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-27 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/acceptance.rs` 0da811c901f3 -> d217f6279eeb. Reason: acceptance.rs: a case over this repository runs with embodiment.claim-expired at info, and an identical run is shared between cases before its config is written; every other case runs as before (BUG-326). What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-27 | Bumped to `0.34`. The own-corpus cases run `embodiment.claim-expired` at `info`. **Why:** `BUG-326`: a lapsed claim is the records gate's finding, and here it failed every pull request until it was renewed. | **substantive** |
> | 2026-12-28 | Bumped to `0.35`. Says which lapsed claims fail the records gate: a decision's or a spec's, not a finished milestone's or bug's. The cases are unchanged. **Why:** The maintainer's decision 6443 (the project's page, 2026-12-28), option "(A) Only list them", recorded in `ADR-97`'s amendment. | **substantive** |
> | 2026-12-29 | Bumped to `0.36`. A case may close folders to reading for its run (`write_only`). **Why:** `BUG-328`, which no corpus with open folders can show. | **substantive** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/acceptance.rs` d217f6279eeb -> 7efb8d83d943. Reason: acceptance.rs: a case may list folders it closes to reading while its command runs (write_only), for BUG-328; every case without that key runs as before. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
> | 2026-12-29 | Re-baselined (attested by beauwilliams, identity: gh-verified, actor: agent): re-pinned `rust/crates/urzua-cli/tests/acceptance.rs` 7efb8d83d943 -> d30450fb0c29. Reason: acceptance.rs: a case that closes folders is skipped, saying so, where permission bits do not bind the user, and fails there in CI (BUG-328); every other case runs as before. What this record claims of it still holds **Why:** the pinned evidence changed and an agent re-verified that the claim still holds, to be confirmed by a reviewer in the PR. | **evidence** |
