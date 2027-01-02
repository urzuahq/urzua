# Urzua

[![ci](https://github.com/urzuahq/urzua/actions/workflows/ci.yml/badge.svg)](https://github.com/urzuahq/urzua/actions/workflows/ci.yml)
[![release](https://github.com/urzuahq/urzua/actions/workflows/publish-release.yml/badge.svg)](https://github.com/urzuahq/urzua/actions/workflows/publish-release.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![CodeRabbit Pull Request Reviews](https://img.shields.io/coderabbit/prs/github/urzuahq/urzua?utm_source=oss&utm_medium=github&utm_campaign=urzuahq%2Furzua&labelColor=171717&color=FF570A&link=https%3A%2F%2Fcoderabbit.ai&label=CodeRabbit+Reviews)](https://coderabbit.ai)

urzua is an ADR tool and a policy gate in one, but general-purpose. You define your record types (decisions, specs, incidents, a backlog) as files in your repo. urzua validates them, and fails a pull request when a decision or evidence your rules require is missing. It runs as a CLI, a git hook and a CI check, and returns JSON an agent can act on.

The governance engine for coding agents: decisions, who accepted them and their evidence are records in your repository, checked against the rules you declared, with the same answer for the same records. It checks that a change's evidence exists and is linked, not that the code is right.

Two words carry most of the weight. A record is **accepted** when its `Status` reaches a value your configuration names as decided (for an ADR, `Accepted`), and your configuration names who may move it there. **Evidence** is what shows the work exists: locators in a record's `Realized-by` field (`code:path`, `test:path#name`), optionally pinned to the file's hash with `@sha256:`; a change to the cited code is noticed from the pin or from git history.

## A failing pull request

A milestone marked `Done` whose Done-means items cite no evidence fails the check. This is an excerpt of `urzua check` on such a record (some top-level fields omitted, the message and a path shortened):

```json
{
  "status": "findings-present",
  "blocking": true,
  "findings": [
    {
      "rule": "status.delivery-agreement",
      "severity": "error",
      "file": "docs/milestones/MILE-415-urzua-roadmap-serve-and-board-serve-read-records-at-a-git-ref-with-ref.md",
      "line": 28,
      "message": "MILE-415 is Done but Done means item 1 \"...\" is unresolved: no evidence clause; ...",
      "suggested_action": {
        "kind": "edit-field",
        "op": "set",
        "target": { "file": "docs/milestones/MILE-415-...md", "field": "Status" },
        "value": "Planned"
      },
      "detail": { "record": "MILE-415", "stated_status": "Done", "computed_status": "Planned" }
    }
  ]
}
```

`blocking: true` fails the CI step. An agent reads `findings[]`, applies `suggested_action` or adds the evidence, and runs the check again.

## Who accepts, and where

The `authority` section of `.urzua/config.yaml` names the deciders and what only they may do: move a decision record to an accepted status, or change a protected path. The rule is enforced in two places. While an agent works, the editor hook judges an agent's edit-tool write: a move to a decided status is put to the person at the agent's prompt (or refused where no one can be asked), and a write to a protected path is refused or reported, as configured. A shell command can get past the editor hook; the [accepted risks](docs/reference/agent-harness.md) are listed. In CI, `diff.decider-required` fails a pull request that makes it unless the author or an approver of that exact head is a named decider. That proves who authored or approved, not who decided: an agent working under a decider's token passes it.

## What a general policy engine doesn't do

A general policy engine evaluates rules you write in its language against documents you feed it. urzua already knows what a record is. It knows which fields point at other records and whether those records exist and are still current, which statuses are decided and who may set them, whether a `Done` is backed by evidence, and when the cited code has changed since that evidence was given. You declare record types in configuration instead of writing policy code, and the same records always give the same answer.

The mission and the principles every decision is judged against are recorded in [`ADR-101`](docs/adr/ADR-101-urzua-s-mission-and-the-principles-every-decision-is-judged-against.md).

**Your agent just wrote a record of a decision it made. Is it structured data, or prose that happens to have a `Status:` line at the top?**

Urzua is a machine-native engine for structured records: decision logs, specs, incident reviews, a project's own backlog, and any record type with a lifecycle and relationships to other records. Every command returns a `status` and a list of typed `findings`: `"status": "findings-present"` is a value an agent branches on, `findings[]` is a list it loops over and filters by `severity`, and `next_action` is the one command to run next (or `null`). Nothing needs interpreting first, and there's no guessing whether "3 issues" means stop or continue.

That same contract is what lets other tooling compose on top of it: a harness that chains `check` into `fix` into a PR comment, a CI gate that reads `status` and nothing else, an agent that treats Urzua as one step inside a longer plan. None of them re-interpret what happened; they read the same fields Urzua already computed.

It's a record engine, not a record format: you declare what a record type looks like (its fields, its header shape, its required relationships), and Urzua validates, tracks, and repairs against that declaration. It doesn't assume you're writing ADRs, and it isn't limited to decisions. This repo proves it on itself: `milestone` and `bug` were added after the fact, as ordinary config, with zero changes to the engine. The same tool that validates this project's decisions also tracks its own backlog and defects.

**Using urzua:** the user documentation starts at [`docs/reference/`](docs/reference/README.md): [use cases, as a demo script](docs/reference/use-cases.md), [install](docs/reference/install.md), [adopt an existing corpus](docs/reference/adopt.md), the [config file](docs/reference/config.md), the [command reference](docs/reference/commands.md) and [CI](docs/reference/ci.md).

## Who uses urzua

- **[urzua](https://github.com/urzuahq/urzua)** itself: its decisions, specs, bugs and backlog are urzua records under [`docs/`](docs/), checked on every pull request by the gate in this repository's CI.
- **[decision-agent-kit](https://github.com/urzuahq/decision-agent-kit)**: tooling that lets a coding agent's harness ask a decision model whether the work is really done. Its work is three record types its own configuration declares, a task that points at a milestone that points at an epic. A finished task must cite evidence for each acceptance check, and accepting a decision is reserved for a named decider.
- **taskmarket** ([daydreamsai/taskmarket](https://github.com/daydreamsai/taskmarket), private): its decision records are checked by the urzua gate in CI.

The board below is decision-agent-kit's plan, laid out by about forty lines of script from one file, the output of `urzua export --format json`: each epic, the milestones under it, and each milestone's tasks, with what is ready and what waits on what taken from the order of work the export carries. It is a plan in progress, so its records have changed since the picture was taken and will change again. None of those three types, their names or their fields is built into urzua; that repository's [`.urzua/config.yaml`](https://github.com/urzuahq/decision-agent-kit/blob/main/.urzua/config.yaml) declares them.

![decision-agent-kit's epics, milestones and tasks, laid out from its urzua records](docs/assets/decision-agent-kit-board.png)

## What a record looks like

A record's header is YAML frontmatter: real structured data, deserialized rather than a set of text lines a regex pulls apart.

```markdown
---
Status: Accepted
Embodiment: Verified
Realized-by: "code:rust/crates/urzua-core/src/header.rs, test:rust/crates/urzua-core/src/header.rs"
Derives-from: RFC-10
---
# 16 — A header shape, declared per profile

## Context
...
```

The older blockquote (`> Key: Value`) and bold-list (`- **Key:** Value`) header forms are no longer read. A config that declares either fails to load with an error naming the shape, and a record still written in one is reported by `check` as unreadable with the form named, so neither is mistaken for a record with no header. `init` counts those records when it proposes a config. See [`docs/rfc/RFC-16-yaml-frontmatter-as-the-generated-record-header.md`](docs/rfc/RFC-16-yaml-frontmatter-as-the-generated-record-header.md) for why YAML frontmatter is the header. `Realized-by`'s own value is still a flat `type:locator` string today. [`docs/rfc/RFC-5-embodiment-realized-by-claim-graph.md`](docs/rfc/RFC-5-embodiment-realized-by-claim-graph.md) designs the fuller graph-shaped version this release deliberately ships a narrower first slice of.

## Why now

Governance records used to be written and read exclusively by humans: one architect, one meeting, one document a person kept consistent by hand. The writer is now at least as often an agent, and the reader needs to be a program too:

- **Records are machine-authored at machine speed**, and nothing validates them as data until a human notices something's wrong, usually much later.
- **A record's relationships rot silently.** `Implements: RFC-1` still parses as valid text long after RFC-1 is deleted, renamed, or superseded.
- **"Was this actually built" and "was this decided" get conflated.** A record can say `Accepted` and `Implemented` in the same header with nothing distinguishing a real decision from a stale claim about the code.
- **Every team reinvents the same validator**, badly, once per repo, because there's no portable engine, just a format convention and whatever regex someone wrote against it last time.

The evidence backs it up:

- Refactored code fell from 25% of changed lines (2021) to under 10% (2024) across 211M lines analyzed. Output is up, discipline is down. ([GitClear, 2025](https://www.gitclear.com/ai_assistant_code_quality_2025_research))
- 46% of developers don't trust AI output's accuracy, up from 31% a year earlier; 45% call debugging AI-generated code their top frustration. ([Stack Overflow, 2025](https://stackoverflow.co/company/press/archive/stack-overflow-2025-developer-survey/))
- "The same decision gets restated in `CLAUDE.md`, `AGENTS.md`, a README, and a wiki page, and the four copies disagree within a few months." ([Kennedy, 2026](https://www.actual.ai/blog/agent-optimized-adrs))
- Nothing "keeps the decision log connected," so teams accumulate "outdated ADRs, duplicated decisions, and uncertainty about the current architecture." ([Khan, 2025, LinkedIn](https://www.linkedin.com/pulse/agentic-ai-living-architecture-enhancing-adrs-llms-decision-khan-5gpgc))
- A spec "only stops drifting when it is connected to the work instead of sitting beside it." ([Ong, 2026](https://canery.ai/articles/why-specs-drift))

Even Google's own [AIP process](https://google.aip.dev/1) (200+ API decisions through a real review workflow) is a hand-maintained convention, not a mechanically checked one. Urzua replaces the reinvented validator with one engine, a declared schema, and evidence-backed claims instead of prose someone promises is still true.

## What Urzua actually checks

Real rules, running against this repository's own `docs/` in CI on every commit. See [status](#status) for what's implemented versus designed but not yet built.

<!-- readme-rules:start -->
This build ships 94 rules in 27 families. A rule's id starts with its family. Each rule's description is in the [rule table](docs/specs/SPEC-2-urzua-check.md) and in `urzua rules`.

| Family | Rules | Rule ids |
|---|---|---|
| `boundary` | 1 | `boundary.published-path-reference` |
| `citation` | 3 | `citation.issue-exists`, `citation.path-exists`, `citation.resolution` |
| `claim` | 1 | `claim.status-agreement` |
| `code` | 1 | `code.dangling-bug-reference` |
| `config` | 9 | `config.companion-declaration-missing`, `config.header-none-has-no-required-fields`, `config.known-fields-declaration-missing`, `config.pointer-declaration-missing`, `config.pointer-field-not-known`, `config.pointer-narrative-overlap`, `config.relation-field-not-known`, `config.schema-version-outdated`, `config.scope-matches-nothing` |
| `date` | 2 | `date.field-order`, `date.field-valid` |
| `diff` | 4 | `diff.decider-required`, `diff.pin-changed-unattested`, `diff.source-and-records-mixed`, `diff.source-requires-record` |
| `document` | 1 | `document.resolution` |
| `embodiment` | 10 | `embodiment.back-pointer-decision-accepted`, `embodiment.back-pointer-resolution`, `embodiment.claim-expired`, `embodiment.claim-renewal-unattested`, `embodiment.consistency`, `embodiment.locator-exists`, `embodiment.locator-on-back-pointer-path`, `embodiment.locator-promotion-candidate`, `embodiment.pin-stale`, `embodiment.requires-accepted-status` |
| `evidence` | 1 | `evidence.accepted-uncited` |
| `field` | 6 | `field.leading-reserved-indicator`, `field.pending`, `field.quality`, `field.untrimmed-value`, `field.value-format`, `field.value-not-declared` |
| `filename` | 2 | `filename.identity-pattern`, `filename.title-consistency` |
| `folder` | 3 | `folder.attachment-missing`, `folder.attachment-unreferenced`, `folder.entry-missing` |
| `header` | 6 | `header.case-variant-key`, `header.field-case-mismatch`, `header.field-set-consistency`, `header.pointer-field-clean`, `header.required-fields`, `header.scaffold-mismatch` |
| `identity` | 3 | `identity.collision`, `identity.open-pr-collision`, `identity.record-symlink-escapes` |
| `index` | 1 | `index.freshness` |
| `narrative-field` | 1 | `narrative-field.stale` |
| `override` | 1 | `override.unreviewed` |
| `pointer` | 3 | `pointer.resolution`, `pointer.target-status`, `pointer.target-type` |
| `relation` | 5 | `relation.cross-type-disallowed`, `relation.pair-reciprocity`, `relation.supersession-reciprocity`, `relation.supersession-status`, `relation.target-status-undeclared` |
| `revision-log` | 3 | `revision-log.change-class-required`, `revision-log.row-removed`, `revision-log.version-bump-required` |
| `schedule` | 3 | `schedule.past-target`, `schedule.priority-cap`, `schedule.priority-missing` |
| `section` | 7 | `section.amendment-dated`, `section.decided-body-changed`, `section.duplicate`, `section.level-skipped`, `section.order`, `section.required`, `section.shape` |
| `sequence` | 3 | `sequence.cycle`, `sequence.status-agreement`, `sequence.unresolved-blocker` |
| `status` | 10 | `status.children-agreement`, `status.decider-group-needed`, `status.delivery-agreement`, `status.done-items-shape`, `status.forbidden-field-present`, `status.required-field-missing`, `status.transition-allowed`, `status.undeclared-value`, `status.unreachable-state`, `status.waived-item-stale` |
| `type` | 3 | `type.dir-matches-nothing`, `type.no-declared-spec`, `type.record-outside-declared-dir` |
| `waiver` | 1 | `waiver.matches-nothing` |
<!-- readme-rules:end -->

The `embodiment` rules are the part most linters don't have at all: a record can name what realizes it (a spec, a source file, a test), categorized by strength of evidence, and `check` computes whether the record's own claim still matches. Disagree, and it's a finding, not a stale comment nobody re-reads.

Every command's stdout is one JSON object, always, on every invocation (ADR-23/26). An agent branches on `status`, loops over `findings`, and acts on each one by `severity`, with nothing to translate first:

```
$ urzua check docs/
{
  "status": "findings-present",
  "files_examined": 322,
  "examined": { "files": 322 },
  "rules_executed": [
    {
      "rule": "header.required-fields",
      "population": { "unit": "field", "eligible": 1063, "examined": 1063, "out_of_scope": 0 }
    },
    {
      "rule": "embodiment.consistency",
      "population": { "unit": "field", "eligible": 77, "examined": 39, "out_of_scope": 0 }
    }
  ],
  "findings": [
    {
      "rule": "embodiment.locator-promotion-candidate",
      "severity": "warning",
      "file": "docs/adr/ADR-16-...md",
      "message": "locator 'rust/crates/urzua-core/src/header.rs' is cited by 2 records -- consider promoting to a shared claim record"
    }
  ]
}
```

## Repair, not just detect

`urzua fix` closes the loop `check` opens: where a field's correct value is mechanically derivable (not authored, not judged, just computed), Urzua can write it back, gated hard.

```
$ urzua fix
{
  "status": "repairs-available",
  "population": { "unit": "record", "eligible": 322, "examined": 39, "out_of_scope": 0 },
  "repairs": [
    {
      "record": "docs/adr/ADR-42-example.md",
      "field": "Embodiment",
      "current_value": "Not started",
      "computed_value": "Verified",
      "tier": 1,
      "evidence": "Realized-by: code:src/lib.rs, test:tests/it.rs"
    }
  ]
}

$ urzua fix --apply --ids docs/adr/ADR-42-example.md --actor agent
```

Every applied write touches only the one field's line, byte-for-byte preserving the rest of the record; requires a resolved identity (`gh api user`, or `git config user.name`, or `--by <name>`) and, when `gh` verifies the login, `--actor agent` or `--actor human` saying who ran it; and appends a structural entry to the record's own revision log. It refuses outright, per-record, if that log doesn't exist, rather than writing somewhere it can't be audited. Rationale, alternatives, and every hand-authored sentence stay permanently off-limits: this is a cache of a computation, never an editor.

A pinned locator (`code:src/a.rs@sha256:...`) whose file changed is cleared the same way, by review: `urzua fix --rebaseline` lists each stale pin with its recorded and current hash, and `urzua fix --rebaseline --apply --ids <record> --actor agent --reason "<what changed in the pinned file>"` re-pins it and logs who attested and why.

A claim can also expire. A repository that declares `embodiment.claim-expired` gives each record type, status and evidence tier a period; a claim older than its period is a finding, and `urzua reverify --ids <record>` lists what renewing it would re-check, locator by locator. `urzua reverify --apply --ids <record> --actor agent --reason "<what you checked>"` re-hashes the evidence, refuses a pin that changed (that is `fix --rebaseline`), pins `code:` and `test:` locators that have no pin, dates the claim, and logs who renewed it and why. See `SPEC-8` and `SPEC-3`.

## Run the gate in CI

This repository ships a composite action that installs a pinned release (checksum and build provenance verified), checks the checkout has the history drift reads, runs `urzua check` and, on a pull request, `urzua check --base`, and reports the findings as inline annotations and one pull request comment that is updated in place:

```yaml
permissions:
  contents: read
  pull-requests: write # for the comment; without it the comment is skipped with a warning
steps:
  - uses: actions/checkout@<sha>
    with:
      fetch-depth: 0 # drift reads history; a shallow checkout fails with that reason
  - uses: urzuahq/urzua/.github/actions/urzua-gate@<sha>
    with:
      version: v0.4.23 # an exact release tag
      base-ref: ${{ github.base_ref }} # empty outside pull requests
```

A run that could not run fails the job and is shown as NOT RUN; it is never a pass. Published builds are x86_64 Linux and Apple Silicon macOS; Intel Macs build from source with `cargo install`.

## Adopt without a rewrite

Install a release binary first: [`docs/reference/install.md`](docs/reference/install.md) has a one-line install script that verifies the download, and the manual steps; nothing needs compiling.

```sh
cd /path/to/your-repo
urzua init --dry-run # preview .urzua/config.yaml from what's already there
urzua init           # writes it; never moves or rewrites a single record
urzua check docs/    # validates against it
```

No records yet? Pick the types from built-in profiles instead (written out into the config, with a
starter template each; without `--types`, `init` in a repository with no records refuses and
suggests it):

```sh
/path/to/urzua/rust/target/release/urzua init --types adr,rfc,spec --dir docs
```

`init` reads your existing directories and header conventions and proposes a config. It never renumbers, never rewrites, never moves a file. Nothing about your corpus changes until you accept what it found. When you want the file names to follow the type's convention, `urzua migrate filenames` renames them and rewrites the citations of the renamed paths (a dry run until `--apply`). Confirm this yourself rather than trust it: `make ci` in this repo runs the same `urzua check docs/` against Urzua's own corpus, and [`ci.yml`](.github/workflows/ci.yml) runs it on every push and pull request.

## The schema is declared, not assumed

A record type is whatever `.urzua/config.yaml` says it is. Urzua ships no hardcoded notion of "an ADR" or "an RFC."

```yaml
schema_version: 2
record_types:
  adr:
    dir: docs/adr
    required_fields: [Status, Date, Author, Deciders]
    header_shape: yaml-frontmatter # or "none" for a type with no header

  incident-review: # any record type your org actually uses
    dir: docs/postmortems
    required_fields: [Status, Severity, Owner]
    header_shape: yaml-frontmatter
```

The header shape is declared, not guessed: YAML frontmatter, or `none` for a type whose metadata lives in prose. A record that does not match fails loud (`no header-shaped region found`, naming a removed blockquote or bold-list form when that is what it is written in), never a silent match on the wrong lines.

This repo's own `.urzua/config.yaml` declares `milestone` and `bug` alongside `adr`/`rfc`/`spec`: two record types added after the fact, with zero changes to `urzua-core`, to track this project's own backlog and defects using the same engine that validates its decisions.

## Lineage between record types is also declared, not assumed

Fields aren't just data — some of them are pointers to other records, and which fields mean that, and which direction they point, is a config-time choice, not something Urzua hardcodes any more than it hardcodes "an ADR."

A single record can point backward at more than one other record — `Implements`/`Derives-from` are comma-separated, so this is a graph, not a chain. This repo's own [`SPEC-8`](docs/specs/SPEC-8-urzua-fix.md) implements four ADRs at once (`Implements: ADR-15, ADR-18, ADR-19, ADR-20`, bundling four related decisions into one buildable reference), and nothing stops a spec from pointing straight at an RFC and skipping the ADR stage entirely, if that's how a given decision actually happened.

The simplest real path in this corpus still illustrates the shape clearly, so it's worth walking end to end:

```
RFC-1 (proposal)  <--Derives-from--  ADR-10 (decision)  <--Implements--  SPEC-16 (buildable spec)
```

Concretely: [`RFC-1`](docs/rfc/RFC-1-unified-record-schema-core-and-profiles.md) proposed a unified core-plus-profile schema. [`ADR-10`](docs/adr/ADR-10-unified-record-schema-core-and-profiles.md) decided it, and its header carries `Derives-from: RFC-1` — "I'm deciding the thing that RFC proposed." [`SPEC-16`](docs/specs/SPEC-16-the-adr-record-type.md) is the buildable detail of what ADR-10 decided, and carries `Implements: ADR-10` — "I'm the built-out reference for what that ADR decided." Each points backward at the thing it came from, never forward at what came later, since the later record usually doesn't exist yet when the earlier one is written.

`urzua check` resolves every one of these pointers against the real corpus (`pointer.resolution`): a typo'd or dangling reference is a finding, not a silent broken link. `urzua graph` dumps the whole thing as edges — every field a type declares in its config (`Implements`/`Derives-from`/`Parent`/...), plus `Supersedes`/`Superseded-by`, across every record, each tagged `kind: "pointer" | "narrative"` and `dangling: bool` — so the graph shape (who points at whom, and how many times) is a query, not something you infer by reading every file:

```
$ urzua graph
{"edges": [
  {"from": "SPEC-8",  "relation": "Implements",  "to": "ADR-15", "kind": "pointer", "dangling": false},
  {"from": "SPEC-8",  "relation": "Implements",  "to": "ADR-18", "kind": "pointer", "dangling": false},
  {"from": "SPEC-16", "relation": "Implements",  "to": "ADR-10", "kind": "pointer", "dangling": false},
  {"from": "ADR-10",  "relation": "Derives-from", "to": "RFC-1", "kind": "pointer", "dangling": false}
]}
```

None of `Implements`, `Derives-from`, or the graph's shape is special-cased in `urzua-core` — they're plain field names an org declares in `known_fields` (so the field is recognized at all) and in `pointer_fields` or `narrative_fields` (so it's actually resolved, checked, and graphed — `known_fields` alone only gets a field past field-set validation), resolved generically by one rule that doesn't know or care what "RFC" or "ADR" means. A different org could:

- Skip the RFC stage entirely and decide directly (this repo's own `milestone`/`bug` types do exactly that — `ADR-34`/`ADR-35` with no RFC upstream of either).
- Point an `incident-review` type at a `runbook` type instead of an ADR at an RFC — same mechanism, different vocabulary.
- Add a field like `Feeds-into` that points *forward* instead of back, if that org's workflow genuinely needs to know downstream consumers from the source record — nothing in the engine assumes lineage only flows one direction, or one-to-one, only that whatever edges you declare get checked for resolution.

The chain above is one path through this repo's own graph, documented here because it's concrete — not a schema Urzua expects every adopter to reproduce.

## Status

**Self-hosting.** Real and validated against this repository's own `docs/` on every commit. This table describes `main`, which can be ahead of the latest published release (see [`docs/reference/install.md`](docs/reference/install.md)). Every command and flag is in [`docs/reference/commands.md`](docs/reference/commands.md).

| Command | State |
|---|---|
| `check` | Real: full rule set above, always JSON on stdout (ADR-23) |
| `explain <path>` | Real: every record whose `Realized-by` names this file as evidence (ADR-24) |
| `graph` | Real: the full `Implements`/`Derives-from`/`Supersedes` relationship graph, as data, dangling edges flagged (ADR-24) |
| `init` | Real: adopt mode proposes config from an existing corpus and never moves files; greenfield mode (`--types adr,rfc,spec,prd,milestone,skill,command`, `--dir`) writes built-in profiles into the config with a starter template each |
| `fix` | Detect mode (Embodiment, Tier 1) and apply mode, both real |
| `migrate ids` | Real: backfills a collision-free stable ID ([ULID](docs/adr/ADR-21-ulid-as-the-stable-id-encoding.md)) into every record lacking one |
| `migrate filenames` | Real: renames record files to the filename convention the type declares and rewrites citations of the renamed paths; dry-run unless `--apply` |
| `migrate schema --report` | Real: previews which records lack a real value for a proposed new required field, before it's ever added to config |
| `migrate config` | Real: rewrites a config from the previous `schema_version` to the current one, in place, reporting every key it added, changed, dropped, renamed or moved ([ADR-77](docs/adr/ADR-77-config-schema-versions-have-a-declared-support-window-and-a-migration-path.md)) |
| `doctor` | Real: reports on the tool's own configuration health, not record content |
| `new <type> [title]` | Real: fills a checked-in template (or synthesizes YAML frontmatter if none exists) with a fresh stable ID, never asking for a number ([ADR-27](docs/adr/ADR-27-urzua-new-fills-the-template-in-not-the-decision.md)) |
| `export --format json` | Real: every record as plain JSON data |
| `waive --from-report` | Real: previews, and with `--apply` writes, one pending waiver per rule and file for the current findings; a draft suppresses nothing until a person fills in the reason and the date |
| `mcp` | Real: a read-only MCP server over stdio, five tools ([`docs/reference/mcp.md`](docs/reference/mcp.md)) |
| `supersede <OLD> --with <NEW>` | Real: records that one record replaced another, link and status on both or neither; read-only without `--apply` ([`docs/reference/commands.md`](docs/reference/commands.md#supersede)) |
| `reverify` | Real: renews an expired evidence claim, or pins unpinned locators with `--pin-only`; read-only without `--apply` |
| `fix --rebaseline` | Real: lists, and with `--apply` re-pins, stale `@sha256:` evidence pins |
| `harness` | Real: `install`, `status`, `update`, `uninstall`, `adapters` and `run` for the agent harness |
| `roadmap` | Real: the order of work, computed from the declared sequencing pairs |
| `rules` | Real: every rule this build ships, with its description |
| `index` | Real: regenerates declared index files; read-only without `--apply` |
| `refs refresh` | Real: rewrites the issue and pull request number snapshot from the GitHub API |
| `migrate schema --assist-waivers`/`--apply`, `export --format agdr`, `import` | Not implemented yet: exit 2 |

See [`CHANGELOG.md`](CHANGELOG.md) for what shipped when, and [`docs/rfc/`](docs/rfc/) / [`docs/adr/`](docs/adr/) for what's designed but not yet built, including the fuller claim-graph model (AND/OR composites, cross-record-shared claims) this release's Embodiment tracking deliberately ships a narrower slice of first.

## Where this is going

Destination: **the checkable specification layer for agent-authored change.** The engine governs
the record a change traces back to. It checks that the record's evidence exists and is linked, not the quality of the change.

| | Diff-level review | Urzua |
|---|---|---|
| Object | the change: diff, PR, shipped codebase | the record the change claims to implement |
| Standard | config authored alongside the review tool | accepted records: status, lineage, evidence |
| Question | does this change meet the bar, and how risky is it? | does an accepted decision exist, did it precede the code, does its claim still hold? |
| Runs | on a PR, as a service | offline, deterministic, in CI or a hook |

Urzua reads no diffs, scores no risk, and calls no model.

The premise in one line: independent verification requires a standard defined outside the
generation process, and such a standard is worth checking against only if it is itself
verifiable — accepted by a named human, carrying evidence of what realizes it, re-checked as the
code moves underneath it. The first half is the
[agentic change management](https://www.coderabbit.ai/guides/what-is-agentic-change-management)
framing; the second half is this engine.

[RFC-27](docs/rfc/RFC-27-urzua-s-position-in-agentic-change-management-one-engine-one-philosophy.md)
(`Accepted`) is that position as a record, including the boundary test separating engine scope from a
deferred ecosystem of tools built *around* the engine. The engine stays complete with none of that
ecosystem built.

**Built since these RFCs were written.** [RFC-7](docs/rfc/RFC-7-agent-enforcement-harness-not-just-agent-instructions.md)
argued that enforcement must fire independent of an agent's compliance, because an `AGENTS.md`,
`CLAUDE.md` or Cursor rule is a request, not a guarantee. Its parts are decided in
[ADR-69](docs/adr/ADR-69-a-record-edit-is-judged-by-urzua-before-it-is-written-and-the-harness-hook-only-relays-the-verdict.md),
`ADR-70`, `ADR-71` and `ADR-78` and built (MILE-12, Done): the editor hook, drafting commands, the
layered gate, the override log, and the `authority` table that reserves `Accepted` for a named person
(`ADR-89`, MILE-200). The RFC itself is still `Draft`. See [the agent harness](docs/reference/agent-harness.md).

**Designed, not built.** Each is `Draft`, with a milestone holding the decision open:

| RFC | Proposes | State |
|---|---|---|
| [RFC-12](docs/rfc/RFC-12-the-decision-before-implementation-gate.md) | Code back-pointing at a record that isn't accepted cannot merge. Refuses the merge, never the edit: implementing while a decision is pending is often what reveals the decision was wrong. | Partly built: this repository's own gate holds a source change until a decision, fix or link changes. No ADR yet decides the RFC itself (MILE-14, in progress). |
| [RFC-9](docs/rfc/RFC-9-agentic-repair-tier.md) | A second repair tier for the prose the mechanical tier permanently can't fix. The agent never writes; every hunk is mechanically re-verified before a human sees it. | Not started, and blocked on the maintainer's answer to the RFC's question 2 (MILE-13, COND-1). |

Agent-facing surface: `urzua mcp` is a read-only MCP server over stdio (`ADR-99`, `SPEC-26`); five read-only tools
(`docs/reference/mcp.md`). Also unbuilt: a guarded edit command on `fix --apply`'s write path (MILE-79).

**Out of scope permanently:** diff review, risk scoring, reviewer routing, a model anywhere in the
mechanical tier, telemetry, and any hosted dependency. SPEC-1's "mechanical, offline, and
deterministic" is a boundary, not a stage to grow out of.

**Unproven, stated plainly:**

- **One corpus in daily use — its own.** "Config-driven, not hardcoded" has been run against a
  third-party ADR corpus (MILE-51, Done: it found the gaps that became the declared document model),
  but no other repository has switched to urzua yet. Running green in a second real codebase
  (MILE-100) and replacing a hand-written linter outright (MILE-102) are Planned; the corpus
  acceptance suite (MILE-101) is in progress.
  [BUG-8](docs/bugs/BUG-8-readme-overstates-pointer-field-genericity-implements-derives-from-parent-blocked-on-are-hardcoded-not-config-declared.md)
  is what that gap looked like the last time it reached this README.
- **Acceptance is enforced, with a ceiling.** A repository that declares `authority` has the harness
  refuse an agent's move of a record to a status reserved for a person, and `diff.decider-required`
  fails the CI gate when the pull request's author and approvers, as GitHub reports them, are not in
  the decider group. Under a shared token that proves who authored and approved the change, not who
  typed it; a distinct agent identity is a future option, not configured
  ([RFC-25](docs/rfc/RFC-25-realized-by-s-identity-is-attribution-not-attestation.md), MILE-18,
  MILE-19).

## Maintenance

Released for use, actively maintained: this is a real tool being built in the open, not published only for reference. Issues and PRs are triaged. The schema and CLI contract may still change before `v1.0.0`; `CHANGELOG.md` calls out anything breaking. `CHANGELOG.md` itself is compiled from per-PR changesets (`.changeset/`, [ADR-29](docs/adr/ADR-29-changesets-via-knope-supersedes-lockstep-verification.md)). See [`CONTRIBUTING.md`](CONTRIBUTING.md) for the format.

Build with `make`, not `cargo` directly. `make build` / `make test` / `make ci` work without
knowing which languages are involved, though native commands work inside `rust/` too. `make help`
lists every target.

## Contributing

See [`CONTRIBUTING.md`](CONTRIBUTING.md).

## Telemetry

Urzua collects nothing and phones home never. It reads the files you point it at and writes to
stdout/stderr and the paths you configure. No analytics and no crash reporting. `check` makes no
network call. The commands that do are `refs refresh` (the GitHub API, with `curl`); `new`, `waive`
and the `--apply` modes of `fix`, `reverify` and `supersede`, which ask `gh api user` who is acting and fall back to
`--by` and `git config user.name`; and `new` with `new.check_open_prs`, which runs `git fetch`
([the list](docs/reference/commands.md#what-uses-the-network)).

## License

[MIT](LICENSE).
