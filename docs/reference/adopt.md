# Adopt an existing corpus

This walkthrough takes a repository that already has decision records (ADRs, RFCs, specs or similar
markdown files in a directory) and puts them under urzua without rewriting any of them.

Every command below prints JSON. Examples are trimmed to the fields that matter; the full shapes are
in [`check` and its JSON output](check.md) and the [command reference](commands.md).

## 1. Check that your records have a header

Urzua reads a record's metadata from YAML frontmatter at the very start of the file:

```markdown
---
Status: Accepted
Date: 2026-01-10
Author: Alex
Deciders: Alex
---
# 1 - Use Postgres

## Context
...
```

The older blockquote (`> Status: Accepted`) and bold-list (`- **Status:** Accepted`) forms are not
read. A record still written that way is reported by `check` as unreadable, naming the form. Convert
those records to frontmatter by hand; `init` counts them for you in a `header-shape` notice so you
know how many there are.

Records with no header at all (the common `0001-title.md` ADR style) are adopted too: see
[Adopting records that have no header block](#adopting-records-that-have-no-header-block). Such a type
has nowhere to store a stable ID, so `urzua new` refuses it and `urzua migrate ids` writes nothing to it.

A repository with no records yet does not need this walkthrough. Choose record types from the
built-in profiles instead, and `init` writes them into the config with a starter template for each:

```sh
urzua init --types adr,rfc,spec --dir docs
```

`--types` takes any of `adr`, `rfc`, `spec`, `prd`, `milestone`, `waiver`, `skill` and `command`; `--dir` is the layout root (default `docs`),
so each type lives in `docs/<type>`. `init` creates each directory with an empty `.gitkeep` so it exists
in a fresh clone; on a repository with no record yet, `urzua doctor` and `urzua check` then pass (`check`
is `ok` with an `empty-corpus` notice, since no record was examined).
With no record there is no backlog to spare, so a rule that finds a broken record (a missing field, a link to
nothing, a status the type does not declare) is written as `error` and the first broken record fails `check`; a
rule that only advises stays at `warn`.
Then continue from step 6 below.

## 2. Preview the config

From the repository root:

```sh
urzua init --dry-run
```

`init` looks at your tree, proposes one record type for each directory that holds numbered markdown
records, and prints the config it would write. It moves, renames and rewrites nothing. The output is:

```json
{
  "status": "ok",
  "dry_run": true,
  "config_path": ".urzua/config.yaml",
  "proposed": [
    {"name": "adr", "dir": "docs/adr", "record_count": 2, "prefix": null, "header_shape": "yaml-frontmatter"}
  ],
  "written": false,
  "config_yaml": "...the file it would write, as one string...",
  "notices": [ ... ]
}
```

For a type with a header, the entry also has `statuses`: the values your records state, which `init` writes as
`statuses.values`, other spellings of them (`accepted` beside `Accepted`), statuses that say more than a state
(`Superseded by ADR-3`), the records with none and, apart from those, the records it could not read. `init` does not guess which value means accepted: say so under
`statuses.success`.

`notices` tell you what `init` could not infer. Three matter most:

- `header-shape`: some records are in a removed header form or have no readable header.
- `rule-applicability`: rules `init` left out because each needs a declaration only you can make
  (for example `required_fields`, `known_fields`, `pointer_fields`). Declare it on the type, then
  enable the rule.
- `no-waiver-type`: the config has no type for [waivers](waivers-and-drift.md), and the command that adds one.

## 3. Write it

```sh
urzua init
```

This writes `.urzua/config.yaml`. It never overwrites one: if the file exists, `init` reports what
exists and exits 2. Run it again with `--dry-run` at any time to see what a fresh adoption would
propose.

The starter config has every record type with `required_fields: []` and the statuses found, and each shipped rule that can
examine your corpus set to `warn`. A rule that reads something `init` does not write (a field list,
status rules, a revision log, a waiver type) is withheld and named in a `rule-applicability` notice with
what to declare, so a rule is never on while it examines nothing. Commit the file.

## 4. Run the first check

```sh
urzua check
```

Expect findings, and expect most of them to be about naming rather than content. For example, urzua
identifies a record from its file name using the pattern `TYPE-NNNN-slug.md`, so a directory of
`0001-use-postgres.md` files produces a `filename.identity-pattern` finding listing the rename to
make for each file. `urzua migrate filenames` makes those renames for you: it renames every record file
to the type's declared filename convention, keeping its number and slug, and rewrites the citations of
the renamed paths. It is a dry run until you add `--apply`.

```sh
urzua migrate filenames          # lists renames, rewritten citations, and anything it leaves alone
urzua migrate filenames --apply  # renames and rewrites; nothing is staged, so `git add` the result
```

Give every record a stable ID first (step 5), so a diff can pair each rename with the old file. A
citation in a file that is not markdown is listed under `unrewritten` rather than edited, and an
evidence pin the rewrite made stale is listed under `stale_pins` for `fix --rebaseline` to re-pin. A tracked file
it did not search for citations (over `migrate.max_scanned_bytes`, unreadable, not UTF-8 text, or not a regular file such as a symlink, a submodule or a directory) is
listed under `unscanned` with its reason, since a record it renames may be cited there.
`init` itself never renames anything; `check` never writes.

`check` exits 0 when nothing blocks. By default a finding blocks only at severity `error`; set
`fail_on: warning` in the config to make warnings block too. See [`check`](check.md).

Work through the findings in this order:

1. Config findings (`config.*`, `type.*`): they say the config does not match your tree.
2. `filename.identity-pattern`: rename files so every record has an identity.
3. `header.required-fields` once you declare `required_fields` for a type.
4. Everything else, rule by rule. `urzua explain --rule <id>` says what a rule judges and which
   options it has; `urzua rules` lists every rule the binary ships.

For findings you cannot fix today, file a [waiver](waivers-and-drift.md) with a reason and an expiry
date rather than turning the rule off. The starter config has no type for them, so add it first:

```sh
urzua init --types waiver
```

This inserts the type, and the rules that judge only it, into the config you have; no other line changes. It
also writes a template and the `docs/waiver` directory. Then `urzua waive --from-report` previews the waivers it would
draft for you, and `urzua waive --from-report --apply` writes them as waiver records with a pending
reason; each suppresses nothing until a person fills in the reason and the date.

Straight after adopting, that command drafts nothing: `init` wrote every rule as `warn`, a warning does not block,
and what does not block needs no waiver. It says so in a `waive.below-fail-on` notice that counts the warnings by
rule. To hold a rule and waive what it finds today, set it to `error` under `rules` (or set `fail_on: warning` to
hold every rule at `warn`), then run it again.

## 5. Give every record a stable ID

A record's file name can change; its `Stable-Id` does not. To add one to every record that lacks it:

```sh
urzua migrate ids          # a dry run: lists the records that would get one
urzua migrate ids --apply  # writes them
```

The file name's number stays as the record's display number, so existing references keep working.

## 6. Declare what you rely on

The starter config checks very little. Over the first week, add what your records already mean:

- `statuses.superseded` and the fields that link a record to its replacement
  ([config](config.md#replaced-records-superseded)), so a replaced decision cannot go on reading as accepted and
  [`urzua supersede`](commands.md#supersede) records a replacement: once while the new record is a proposal, and
  again in the commit that accepts it, since a commit holding only the acceptance does not pass `check`.
- `required_fields` and `known_fields` per type, so a missing or misspelled field is a finding.
- `statuses` per type: which of the values `init` found are successful or failed, and the lawful
  transitions. A gate on who may accept a record needs the type's `statuses.values`. See [the record model](record-model.md).
- `pointer_fields` for fields that name other records (`Implements`, `Derives-from`), so a dangling
  reference is a finding.
- `embodiment` and `Realized-by` evidence, if you want to track whether a decision was built.
  See [waivers and drift](waivers-and-drift.md).

Run `urzua doctor` after each change to the config. It reports configuration problems, including any
key urzua does not recognize, which `doctor` treats as an error.

## 7. Create new records with `new`

An agent starting work in a repository runs `urzua explain --types` first: a short summary of every
record type the configuration declares: prefix, directories, required and optional fields, states
with the initial ones, references, and, for a type that declares them, each gate that names the type
(`gates`), the values a field declares (`field_values`), each condition as one `declared: when ...`
sentence (`conditions`), the revision-log classes (`revision_log_classes`) and a `checklist` marker
(its section, the evidence categories and the tier the configuration declares for each, and the
resolving tiers). These are declarations, not what is enforced: `urzua check` says that.
`urzua explain --type <name>` gives one type in full: field values, allowed moves, each requirement as
one sentence with what counts as missing, gates with who may act, the checklist's evidence categories
beside their tiers, whether `urzua new` can read the type's template, and the configuration line every
entry came from.

```sh
urzua new adr "Use S3 for blobs"
```

This picks the next number (skipping numbers used on other local branches and on remote-tracking
refs, which it lists in the `skipped` field of its JSON), writes the file with a fresh `Stable-Id`, today's date and the
author filled in, and prints its path. Put a template at `.urzua/templates/<type>.md` to give
new records of a type your own sections.

## 8. Run it in CI

Add the gate action so every pull request is checked. See [CI](ci.md). A failing gate stops a merge only once
the host requires that check: see [Make the check required](ci.md#make-the-check-required).

### The pull request that adds urzua

If that pull request also declares `authority` with a gate on `.urzua/config.yaml`, `diff.decider-required`
judges the pull request itself: the base branch has no table yet, so the one being added is used, and the file
being added is a gated path. Setting who may decide needs one of those people to agree, so do one of these:

- **A decider opens it.** The author is a login in the gate's group.
- **A decider approves it.** This counts only when the table says so: `evidence: [pr-author, pr-approver]` under
  `authority`. The default is `pr-author` alone, and then an approval changes nothing.
- **Leave the gates out.** Merge the record types and rules first, and add `authority.deciders` and
  `authority.gates` in a second pull request. Nothing holds that second one to a decider: it is judged by the
  table on the base branch, which `init` wrote with no gate, so it passes whoever opens it. Have a decider review
  it. Every pull request after it is judged by the gates it added.

For the first two the gate step needs `actors: true`, so that the check is told who opened and approved the pull
request.

## 9. Wire the git hooks

Run the check before each commit and push. Which step depends on the hooks you have:

- **No hook yet:** `urzua hooks install` writes both hooks.
- **An existing hook you want urzua to manage:** `urzua hooks install` adds a marked block at its top, so urzua runs
  first and the rest of the hook is unchanged (`urzua hooks uninstall` takes it out again).
- **A hook you do not want:** declare it `off` (`pre-push: off` under `hooks:`). `doctor` stops asking for it,
  `install` writes nothing for it and `urzua hooks run pre-push` says it is off.
- **A hook you maintain yourself** that already calls urzua: declare it in `.urzua/config.yaml`, so urzua does not
  edit it, and prove it reaches urzua:

  ```yaml
  hooks:
    pre-commit: {managed: declared}
    pre-push: {managed: declared}
  ```

  ```bash
  urzua hooks verify --run
  ```

  `verify --run` runs each hook once, for real: urzua's check and everything else in the hook. It reports
  `reached: true` when the hook gets to urzua. Read the hooks first: it executes them.

```bash
urzua hooks install
urzua doctor
```

`install` finds where your hooks live (`.git/hooks`, `core.hooksPath`, husky or the pre-commit framework);
`doctor` then reports both `hook-wired` checks as `ok`. The pre-commit hook runs `urzua check --base HEAD`, which took about 9 seconds with a release build on
urzua's own repository of about 670 records; name a cheaper check under `hooks.pre-commit` in the config if
that is too slow. When urzua is not installed, the hooks warn and let the commit through (CI still checks).
See [Local hooks](ci.md#local-hooks).

**After upgrading from 0.4.30 or earlier,** run `urzua hooks install` again in each clone. A hook written while the
configuration said `hooks.on_not_run: block` keeps refusing commits and pushes when urzua is missing or dies, even
with the key deleted. `urzua hooks status` reports an out-of-date hook as `stale-block`.

## 10. Optional: agent hooks

If agents write records in your repository, install the harness so their edits are judged before they
land. See [the agent harness](agent-harness.md). There are two ways to register its hooks, and they can
be used together.

| | Install once per machine (the plugin) | Commit to the repository (`urzua harness install`) |
|---|---|---|
| What it is | A Claude Code plugin that registers the three hooks and `/amend`, `/done`, `/repin`, `/reverify` (as `/urzua:amend` and so on). It holds no logic: each hook calls `urzua harness hook claude-code <event>`. | Hook entries in `.claude/settings.json`, one drafting command per record type plus the four lifecycle commands in `.claude/commands/`, the instructions block, and `.urzua/harness.lock`. |
| Who it covers | Every session on that machine whose user enabled it, in any repository. | Everyone who opens the repository with Claude Code, with nothing to install but `urzua`. |
| What it adds | Nothing per repository: the rules come from each repository's `.urzua/config.yaml`. | The per-type drafting commands (generated from the configuration), the instructions block, and `status` drift checks against the lock. |
| Needs | `urzua` on `PATH`. | `urzua` on `PATH`. |

A repository that vendors the plugin (keeps a copy of `plugins/claude-code` or a `.claude-plugin`
marketplace file of its own) should list both paths under a protected-path gate, as it does `.claude`:
an agent that can edit the plugin's hooks file can change what the next install registers.

Install the plugin once per machine, at the release tag of the `urzua` you installed:

```sh
claude plugin marketplace add urzuahq/urzua@v0.5.6
claude plugin install urzua@urzua            # user scope; --scope project writes enabledPlugins in .claude/settings.json
```

In a session, `/plugin marketplace add urzuahq/urzua@v0.5.6` then `/plugin install urzua@urzua` does the same.

The tag shown is the release this page documents. Replace it with the tag your binary reports
(`urzua --version` prints `urzua X.Y.Z` for the tag `vX.Y.Z`). Without a tag the plugin comes from the default branch,
whose hooks may call `urzua harness hook claude-code` with an event or argument your release does not have
yet, and a hook that fails refuses edits where a guardrail sets `on_unjudged: deny`. After upgrading the
binary, remove the marketplace (`claude plugin marketplace remove urzua`, which also uninstalls the plugin), add it again at the new tag, then install the plugin again (`claude plugin install urzua@urzua`, or `/plugin install urzua@urzua` in a session).

Commit to the repository:

```sh
urzua harness install
git add .claude .urzua/harness.lock AGENTS.md && git commit -m "Install the urzua harness"
```

The plugin's hooks wait up to 600 seconds, the top of the range of `harness.limits.hook_timeout_seconds`, because a plugin cannot read a repository's configuration; the binary reads it and refuses the edit itself when its own deadline passes. In a repository with no urzua configuration the plugin's hooks say nothing.

Both at once is safe: Claude Code runs both registrations, and the hook judges each call once and prints
the same answer for both. `urzua harness status` reports which is in effect (`registration`).

The known limit, and what the plugin changes about it: a hook in a repository's own settings runs only for
a session opened in that repository. A user-level plugin's hook runs for every session, so a session opened
in another directory that edits this repository's files is judged too: the binary finds the configuration
from the file's path, links resolved, not from the session's directory (tested with the session's directory
and the hook's working directory outside the repository, the engine running and the engine crashing).

With urzua missing or too old, the hook decides from the session's directory only. A session rooted in a
directory with no configuration, or in a repository whose configuration is open, is not stopped from editing a
file in a different, governed repository. Install urzua to close it: with the binary present every edited path is
placed and judged. (Accepted by the maintainer on 2026-11-17 that a file the fallback cannot see is not checked;
deciding from the session alone is the orchestrator's decision of 2026-11-17, pending maintainer review.)

Not verified without a live agent: that Claude Code fires a
user-level plugin's hooks for every session as documented, and how an organization's managed settings can
force the plugin on.

## Adopting records that have no header block

The most common ADR style has no header block: files `docs/adr/0001-record-architecture-decisions.md`,
a heading `# 1. Record architecture decisions`, a line `Date: 2021-03-04`, then `## Status` (body
`Accepted` or `Superseded by ADR 0007`), `## Context`, `## Decision` and `## Consequences`. `urzua init`
proposes a type for such a directory when at least two of its files share a `##` heading that at least
80% of them carry (compared without letter case or a trailing colon), and either one of those headings is
a decision-record heading (`Status`, `Context`, `Decision`, `Consequences`, `Decision Outcome`, `Context
and Problem Statement`, `Decision Drivers`, `Considered Options`) or the directory is named `adr`, `adrs`,
`decisions`, `rfc` or `rfcs`. A numbered directory that fails this, such as tutorial pages sharing `##
Prerequisites`, is named in a notice as ordinary pages; declare it under `record_types` by hand if it does
hold records. For fifteen such records, one of them missing `## Decision`, and a `README.md` index
beside them, it writes:

```yaml
record_types:
  adr:
    dir: docs/adr
    required_fields: []
    header_shape: none
    sections:
      from: headings
      required:
      - name: Status
      - name: Context
      - name: Decision
      - name: Consequences
    exclude_files:
    - README.md
rules:
  # ... the configuration and path rules, then:
  filename.identity-pattern: warn
  section.required: warn
```

The proposal's `notes` (in `urzua init --dry-run`'s `proposed` entry) list the threshold, each file that
lacks a required section, the headings too rare to require, every number more than one file carries, and
the other spellings of a heading, and the files written under `exclude_files` (`README.md`, `index.md`,
and a file with no number and no header beside numbered ones; a numberless file that has a header stays a
record). Remove a name from `exclude_files` if it is in fact a record.

What `check` then checks for these records:

- each required section is present (`section.required`), so a record missing `## Decision` is reported;
- every file name is reported once by `filename.identity-pattern`, with the rename that gives each record
  an identity (`0001-x.md` -> `ADR-0001-x.md`; `urzua migrate filenames` does it);
- the configuration itself, and records outside the declared directories.

What it does not check today, and why:

- **No field is read.** With no header block, `Status:` and `Date:` lines in the body are prose, so no
  field, status or date rule runs; `init` withholds every rule that reads a header and names them in a
  `rule-applicability` notice.
- **`## Status` is checked for presence only.** Its text is not read as the record's status, so a status
  typo or a supersession is not checked (planned: fields read from a section, `MILE-255`).
- **Prose references are not read.** `Superseded by ADR 0099` naming no record is not reported (planned:
  references read from links and spaced ids, `MILE-268`).
- **Duplicate numbers are not reported** while file names carry no type prefix: urzua reads a record's
  number only from a name like `ADR-0006-x.md`, so `init` lists the duplicates it saw in its notes and
  withholds `identity.collision`. Rename the files and declare `prefix: ADR` to turn it on.

To get the full rule set, give the records a YAML frontmatter header (step 1) and rename them.
