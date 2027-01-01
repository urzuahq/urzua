# Command reference

```text
urzua [--config <path>] [--as-of <YYYY-MM-DD>] <command> ...
```

Two flags are accepted by every command:

- `--config <path>` is the config to use. It defaults to the nearest `.urzua/config.yaml` at or above
  the current directory.
- `--as-of <YYYY-MM-DD>` evaluates every date comparison (waiver expiry, claim age, status expiry) as
  of that UTC date instead of today, and echoes it in the report's `as_of`. It is accepted by the
  read-only modes of `check`, `fix`, `reverify` and `waive`; it is refused with `--apply`, where it
  would write a revision row with a false date, and by commands that compare no dates.

Every command prints one JSON object to stdout. Where a command has a `status`, it is one of the
values listed for it. Exit code 0 means the command ran and nothing blocks, 1 means it ran and found
something blocking, and 2 means it could not run (the report then has `"status": "not-run"` and an
`error` and `error_kinds`, an array holding one kind). The kind is `usage` (the arguments were wrong; `error` names the
argument in one sentence, with no usage block), `config` (the configuration could not be read or is
invalid), `environment` (something outside the tool is missing: a repository, a file, a program) or
`internal` (the tool failed; a panic reports this way, under `error`). `urzua --help` lists the commands and `urzua <command> --help` lists the flags; the pages
below were written from that output.

Every report also carries `next_action`, `next_action_argv`, `next_action_reason` and `next_action_inputs`, on every command and on a `not-run`
report, except the verdict of `urzua harness run`, which prints none of the four (nor do `urzua describe` and `urzua harness hook`). `next_action` is one command to run next, as a string quoted for a POSIX shell such as
`urzua fix --apply --ids <record> --actor agent`, or `null` when nothing is better than reading the
findings; `next_action_argv` is the same command as an array of words with no quoting, `null` exactly
when `next_action` is; `next_action_reason` says why, from counts, and is `null` exactly when `next_action` is;
`next_action_inputs` lists the `<...>` placeholders the command carries (each single-quoted in the string, and
`index` the position of its word in `next_action_argv`), and is empty when it runs as
printed. A `--reason`, `--by`, `--name` or title that is still one of those placeholders is refused as a `usage` error, with
nothing written. `new` names `git add -- :/<path>` when untracked records are not examined; a `not-run` report
names a command when one removes the cause (the nearest rule id for a mistyped one, `git fetch` for
a `--base` ref of a configured remote that is not here, `git fetch --unshallow` for a shallow clone) and
`null` when the remedy is an edit or a choice only you can make (an unknown configuration key, a
path outside the repository, a directory that is not a git repository).
[`check`](check.md) describes how it is chosen.

Every report also carries `schema_version`, the integer `1`. It is raised only when one of a
report's existing keys changes meaning, never for a key added, so a reader that knows version `1`
reads every key it knows the same way. `describe` is not a report and has none.

### What uses the network

Almost nothing. `check`, `fix`, `reverify` and `supersede` without `--apply`, `explain`, `graph`, `roadmap`,
`rules`, `describe`, `doctor`, `export`, `board`, `index`, `migrate`, `mcp`, `init` and `harness` make no network call.
Four commands do:

- `urzua refs refresh` fetches issue and pull request numbers from the GitHub REST API (with `curl`).
  It is the only command whose job is to reach the network.
- `urzua new`, `urzua waive` (with or without `--apply`) and `fix --apply`, `reverify --apply` and `supersede --apply`
  (including `fix --rebaseline --apply`) resolve who is acting by running `gh api user`, which asks
  GitHub for the logged-in login. A missing, logged-out or slow `gh` (it is given five seconds) is
  not an error: the command falls back to `--by`, then to `git config user.name`. A verified `gh`
  login takes precedence over `--by`.
- `urzua new` with `new.check_open_prs: true` runs `git fetch` against the configured remote to read
  pull request head refs.

### When a write is done

A command that replaces a file writes the whole new text beside it and renames it into place, so a stopped command leaves
the old file or the new one, never half of one. Before the report is printed, each folder in which the command wrote or removed a
file, or made a folder, is synced to disk. A folder that cannot be synced is named in a `folder-not-synced` warning notice
(`detail.folders`): the change is in place and the exit code does not change, but a power cut soon after could undo it. On a
file system that has no folder sync, as some network and shared ones, there is no warning and the same can happen.

`new` and `waive` create their files without these steps.

### Where a command may write

Every command that writes a file for you (`init`, `new`, `waive`, `fix`, `reverify`, `supersede`, `migrate`, `index`,
`refs refresh`, `board` and `roadmap --format html`) asks the same questions first, of the path you name and of the file its
links lead to:

- **Does a path gate cover it?** The gates are those of the configuration the command runs under and, with
  `--config <other>`, those of the repository's `.urzua/config.yaml` too: the write must pass both. A `.urzua/config.yaml`
  that does not load refuses the write with the reason; repair it, or run `urzua migrate config` on it, first. One that git
  tracks and that is not in the working tree refuses it too: restore it with the command in the message, or commit its
  deletion.
- **Does a status gate cover the record's status?** When the write changes the status, or makes a record, the status gates of
  `.urzua/config.yaml` are asked about the status it writes, as that file's types read it. A command that takes no
  `--actor` is refused. A write that keeps the status passes. `fix --conflicts` is not asked: it takes the status one
  side of the merge decided, and [`check --base`](check.md) judges the result.
- **Is it in the repository?** A link that leads out of it is refused. A file you name with `--config` or `--out` may be your
  own file outside the repository, where no gate applies.
- **Is it in a git directory?** Then it is refused, wherever that directory is.

The files urzua keeps for itself (the lock, the files under `.urzua/cache` and the override log) are never written through a link: when
`.urzua/cache` is one, the commands that need it say so and stop. Remove the link.

### When a command was stopped part way

`fix`, `reverify`, `supersede`, `migrate ids` and `migrate filenames` take the lock `.urzua/cache/fix.lock` with `--apply`, so
two of them never write at once. A command that was killed leaves it. The next one writes nothing, exits 2 and says which command
took the lock, its process id, when it started and when it took the lock, and whether it still runs:

- **It still runs**: wait for it, then run your command again.
- **It no longer runs**: some of its files may be written and others not. Look at them with `git status` and `git diff`. The lock
  file lists the folder the command ran in and its arguments. Remove the file, then run the command again for what is
  missing: `supersede` and `migrate` as they were, `fix` and `reverify` with only the records not yet written in `--ids`. A
  record named to `reverify` twice is renewed twice.
- **It cannot be told**: the lock was taken on another machine, in another container or before a restart, the system does
  not say (only Linux does), or an older urzua wrote the lock. Make sure that no urzua command is running first.

No command removes another's lock. A temporary file the stopped command left beside a record (`.<record>.urzua-tmp-...`)
is removed by the next locked command that writes in that folder, when its process is certainly gone, and named in a
`temporary-removed` notice. Otherwise it stays: delete it by hand. It is never read as a record, and `check` warns
(`temporary-tracked`) when git tracks or has staged one. `git add -A` can also stage the file of a command that is still
writing, so make sure that no urzua command is running before you delete one.

| Command | Does what | Writes? |
|---|---|---|
| [`init`](#init) | Propose and write the config, for an existing corpus or from built-in profiles | `.urzua/config.yaml`, templates |
| [`check`](#check) | Validate the records | no |
| [`new`](#new) | Create a record with a stable ID | a new record |
| [`fix`](#fix) | Detect, and with `--apply` repair, derived fields and stale pins | with `--apply` |
| [`reverify`](#reverify) | Renew an expired evidence claim | with `--apply` |
| [`supersede`](#supersede) | Record that one record replaced another, on both | with `--apply` |
| [`waive`](#waive) | Draft waivers for the current findings | with `--apply` |
| [`mcp`](#mcp) | Serve the corpus to an agent over MCP, read-only | no |
| [`doctor`](#doctor) | Report the health of the config and its wiring | no |
| [`explain`](#explain) | Which records govern a path, what a rule is, or what the configuration declares for its record types | no |
| [`graph`](#graph) | The record relationship graph | no |
| [`roadmap`](#roadmap) | The order of work, computed from the records | no |
| [`board`](#board) | One page showing every record, as a file or served locally | a file under `.urzua/cache` (or `--out`) |
| [`rules`](#rules) | Every rule this build ships | no |
| [`describe`](#describe) | Every command and its arguments, as one JSON object | no |
| [`migrate`](#migrate) | Backfill stable ids, rename files to the filename convention, upgrade the config, preview a new required field | with `--apply` or `config` |
| [`export`](#export) | Emit the records as JSON | no |
| [`index`](#index) | Regenerate declared index files | with `--apply` |
| [`refs`](#refs) | Refresh the issue and pull request number snapshot | the snapshot file |
| [`harness`](#harness) | Install and run the agent harness | settings, hooks, lock |
| [`import`](#import) | Not implemented | no |

## init

```text
urzua init [--dry-run] [--types <name>,...] [--dir <dir>] [--config <path>]
```

Two modes. **Adopt** (the default) proposes one record type per directory of numbered records and
writes `.urzua/config.yaml`. It never moves or rewrites a record. **Greenfield**, for a repository with
no records yet, is selected by `--types`: a comma-separated list of built-in profiles (`adr`, `rfc`,
`spec`, `prd`, `milestone`, `waiver`, `skill`, `command`), each written out into the config as an ordinary, editable `record_types` entry with
its statuses and required fields, plus a starter template at `.urzua/templates/<type>.md` that `new`
fills in. `--dir` is the layout root for `--types` (default `docs`): each type lives in
`<dir>/<type>`. It must be a relative path inside the repository. In a repository with no record directory,
plain `init` refuses and names `init --types` as its next action; it never reads a terminal. An unknown or repeated type name, or `--dir` without `--types` when adopt would run,
exits 2 and writes nothing. Greenfield creates each type directory with a `.gitkeep`. The `adr`, `rfc` and `prd` profiles
declare the fields, the status and the rules [`supersede`](#supersede) needs. In a repository with no record of the
selected types, each rule that finds a broken record is written as `error`; otherwise every rule is `warn`.

Where a config exists and declares none of the named types, `--types` adds them to it: the type and the rules that
judge only it are inserted, and every other line stays as it is (an `init-scan` notice lists both). `urzua init --types
waiver` is how an adopted repository gets a type for [waivers](waivers-and-drift.md). It is refused, with the entry to
paste, for a type that needs `relation_pairs` (`adr`, `rfc`, `prd`, `milestone`), for a config whose `record_types` or
`rules` is written on one line, and where a path gate covers the config or a file it would write. A file it cannot
write is found before any is written.

With `--config <path>` in a repository that has a `.urzua/config.yaml`, the path gates of that one cover each file `init`
writes, and a gated one refuses the whole run (see [Where a command may write](#where-a-command-may-write)).

Otherwise both modes never overwrite an existing config (they report what exists and exit 2), except that a
greenfield re-run whose `--types` and `--dir` would write exactly the config that exists leaves it
(exit 0, `written: false`; a missing template or type directory is still written and named in the notice; an existing
template is kept). With `--dry-run` it prints the config it would write and writes nothing, and is refused wherever the
real run would be, with the same error and exit 2. Over a config the real run leaves alone it still shows the proposal
and exits 0, and a notice gives the real run's refusal.

Output: `status`, `dry_run`, `config_path`, `proposed` (each with `name`, `dir`, `record_count`,
`prefix`, `header_shape`, and for an adopted type with a header `statuses`: `field`, `values`, `other_spellings`, `not_proposed`, `records_without`, and `records_unread` with each `file` and `why`), `written`, `config_yaml` (the file as one string) and `notices`. Greenfield
adds `templates`, each `{type, path, state}` with `state` `written`, `kept` or `would-write`; adopt has
no such key. The starter config sets `authority: {decider_table: base, waivable: never}` and
`harness: {outside_writes: shared}`. Back-filling stable ids is a separate step: [`migrate
ids`](#migrate). See [Adopt an existing corpus](adopt.md).

## check

```text
urzua check [PATHS]... [--base <ref>] [--fail-on error|warning] [--form full|compact]
            [--rules <id>,...] [--stdin-path <path> [--at <rev>]] [--actors <file>] [--actors-expected]
```

Validates the records. Exits 1 when a finding blocks. Every flag and every output field is described
in [`check` and its JSON output](check.md).

## new

```text
urzua new <record-type> [<title>] [--by <name>] [--in <folder>] [--name <name>]
```

Creates a record of a type declared in the config, with a stable id assigned. It never asks you to
choose a number: it takes one past the highest in the type's directories, skipping numbers used on
any local branch or remote-tracking ref (it lists the skipped numbers, with the reason, in the `skipped`
field of its JSON and writes nothing about them to stderr; run `git fetch` first, since refs never
fetched are invisible). With `new.check_open_prs: true` in the config it also
fetches pull request head refs so numbers taken by open pull requests are skipped.

The record is written into the type's `dir`, or into `--in <folder>`: one of the type's directories,
or, for a type declared `recursive`, a folder beneath one (created if missing). Any other folder is
refused with exit 2 before anything is written. Numbering reads every folder of a recursive type.

For a type that declares `identity: {from: name}`, no number is assigned: the record is written as
`<name>.md`, the name taken from `--name` or derived from the title, and the JSON's `name` says which
(`source: given` or `derived`). A name the type already holds is refused, never suffixed; pass
another with `--name`. Agents should always pass `--name`.

The header is built from the type's `required_fields`, with the `Stable-Id`, the date, the author
(from `--by`, `gh`, or `git config user.name`) and the type's declared initial status (or its first status when it declares none) filled in; every other
field is left for you. A field left for you is written empty (`Kind:`), required or optional, never
with the template's text, `—` or `null`. `to_fill` lists each such field as `{field, required, hint, allowed}`:
`allowed` is the type's declared `field_values` for it, and `hint` is that list (`allowed: a, b`) or else
the template's text, or `null`; `next_action_reason` names them. `check` then reports an empty required
field as empty and an empty optional field not at all. If `.urzua/templates/<type>.md` exists, its body (title and sections) is
appended. A type with `header_shape: none` is refused, since it has nowhere to store a stable id.

Output: `status`, `path`, `display_number`, `stable_id`, `pull_refs` (whether the open pull request
fetch ran, and which numbers it skipped and who held them), `skipped`, `to_fill`, `status_from` (where the starting status came from: `statuses.initial[0]` or `statuses.values[0]`, with the other declared initial states) and `notices` (when present: the identity used in place of `--by`, a failed fetch, a type directory that does not exist yet; `new` writes nothing to stderr). `skipped` is always present and empty
when nothing was skipped: one `{number, reason}` per number, with `reason` `local`, `worktree <path>`
or `open-pr <ref>`. When the type's directory does not exist yet, `new` numbers from 1 and creates it,
saying so in a `notices` entry. It resolves an identity with `gh api user` first (see [What uses the
network](#what-uses-the-network)).

## fix

```text
urzua fix [PATHS]... [--apply --ids <path>,... | --force] [--by <name>] [--actor agent|human]
          [--tier 1] [--rebaseline --reason <text>] [--from-commit <rev>] [--base <ref>] [--conflicts] [--stdin-path <path>]
```

Finds fields whose stated value disagrees with what urzua computes. Read-only by default. Tier 1
recomputes `Embodiment` and `Status`; `--tier` accepts only 1, and any other value exits 2 (the one Tier 2 repair, below, runs without it).

With `relation.pair-reciprocity` or `relation.supersession-reciprocity` on, it also lists the missing
other half of a relation (a Tier 2 repair, run by the default command): when A claims a relation with B
and B's inverse field does not name A, the repair adds A's id to B's field (appending to a list, adding
the field when absent, and keeping a flow list, block list or quoted value in its form). It never writes a protected path (a path gate of `authority`; a notice says a decider makes the change), never changes a `Status` (the repair's `inverse.status` says the status move
is a separate, gated step), never overwrites a value that names no record (reported as a notice), and
writes nothing for a target that does not exist or a type the pair does not cover. On a type that declares
`statuses.superseded` it also writes nothing for a supersession claimed by a record that was never accepted. The reciprocity
findings print this command, `urzua fix --apply --ids <B>`.

- `PATHS`: examine only these record files or directories. A path that matches no record is reported
  as a failure.
- `--apply` writes the computed value back. It requires `--ids` (repo-relative record paths) or
  `--force` (every detected repair), and an identity: `--by`, or resolved from `gh`/`git config`.
  Each write changes only that field's line in the header, keeping a comment after the value, and appends a
  structural row to the record's revision log; a record with no revision log is refused, not skipped,
  unless its type declares `revision_log: {required: false}`: then the field is written with no row and a
  `revision-log-absent` notice names the record. The text is read
  back first: a field that is not one `Field: value` line urzua can rewrite is a failure to fix by hand.
- A record that still has the conflict markers a merge left is not written into, by any mode here or by `reverify`,
  `supersede` or `migrate`; the refusal names `urzua fix --conflicts`. Other records are written during the merge.
  Markers quoted at the start of a line count as a conflict unless they are in a code fence, indented or in a quote.
  Without `--apply` such a record with a repair pending is listed under `failed` and the run exits 1.
- The report's `identity` says who was recorded and from which source; a verified `gh` login takes precedence over
  `--by`, with a notice.
- An `--ids` entry names a record by its repo-relative path; the same path written `./`-prefixed, as an
  absolute path inside the repository or with the OS separator is the same entry, in every mode that
  takes `--ids`, `reverify --ids` included. An entry that names no pending repair, or an absolute path outside the repository, is
  a failure naming it: `partial-failure`, exit 1, nothing written, and `next_action` is `urzua fix`
  (`urzua fix --rebaseline` for a re-pin, `urzua fix --conflicts` for `--conflicts`), the dry run that lists what is pending.
- Exit codes: `not-run` exits 2 in every mode (a configuration that fails to load exits as `check`
  does), `partial-failure` exits 1, and `ok`, `repairs-available` and `applied` exit 0.
- `--actor agent|human` records who ran the command in the revision row, beside the identity
  source. It is the caller's claim, not proof. Without it the row records `unspecified`.
- `--rebaseline` re-pins stale `@sha256:` evidence pins instead of repairing `Embodiment`. Without
  `--apply` it lists each stale pin with its recorded and current hash. With `--apply` it needs
  `--ids` or `--force`, `--by` and `--reason` (why the evidence still holds), rewrites the pins and
  appends an attributed revision row. A record with no revision log gets one, in the type's template's
  or declared shape, placed where the template orders its log, with that row first
  (`creates_revision_log: true`, in the listing too). Refused, in the listing and the apply: a record
  with no heading below its header (`next_action` appends one), one ending inside an open code fence,
  and one a committed copy of which had a log: `HEAD`'s, or the copy at the merge base of `--base
  <ref>` (default `origin/HEAD`) and `HEAD`, followed across a rename or by `Stable-Id`
  (`next_action` is the `git show` of that copy, to restore it). With no base ref resolving the
  record's recent history is searched instead and a `fix.revision-log-base` warning says so. `fix
  --pin` takes `--base` and plans the log the same way.
- `--from-commit <rev>` writes the evidence a closing trailer implies. For each record named by a trailer
  of the commit `<rev>` whose key `claim.status-agreement` declares under `trailers`, the files the commit
  changed are added to the record's evidence field as `code:` and `test:` locators, a file under
  `embodiment.back-pointer-resolution`'s `back_pointer_paths` being a test when it is also under
  `test_paths` and code otherwise (a test locator is the whole file). Without `--apply` it lists `added`
  and `pins` per record; with `--apply` it needs `--reason` and an identity, takes no `--ids`, and pins
  through the same `Pinned` row `--pin` writes. It never changes a `Status`: run `urzua fix --apply
  --ids <record>` afterwards. A trailer naming no record is a `failed` entry naming the reference; with
  no trailer declared `status` is `no-trailers-declared`.
- `--conflicts` looks at the records a merge or rebase left unmerged and lists each by `kind`. Kind
  `pin` is a record whose two sides differ only in pin hashes (in the evidence field or in a Done-means
  item's evidence clause), the version field and rows added to the revision log. With `--apply` (and
  `--ids` or `--force`, and an identity) it keeps both sides' rows (the rows of the side the commit
  hook judges against where that side has them, then the other side's: `MERGE_HEAD`'s first in a
  merge, `HEAD`'s first in a cherry-pick, a rebase or a stash pop), takes the higher
  version, recomputes each pin both sides moved from the merged file and appends a row saying the pin
  was recomputed on merge. Any other conflict is `refused` with its reason and left untouched; a record
  whose pinned file is itself still unmerged lists that file under `waits_on`, and `next_action` says to
  resolve and stage it first, then re-run. It does not stage: `git add` the resolved records.
  `status` is `nothing-conflicted`, `no-record-conflicts`, `resolvable`, `resolved` or
  `partial-failure`. An `--ids` entry that matches no unmerged record is a `partial-failure` (exit 1) even when nothing is unmerged.
- `--stdin-path <path>` judges proposed content for one record from stdin without writing. It cannot
  be combined with `PATHS` or any apply flag.

`status` is `ok`, `repairs-available`, `applied` or `partial-failure`. Other output keys: `population`,
`repairs` (`record`, `field`, `line`, `current_value`, `computed_value`, `tier`, `evidence`, and
`inverse` for a Tier 2 repair),
`rebaselines` (`record`, `field`, `line`, `pins` with `locator`, `recorded_hash`, `current_hash`,
and `creates_revision_log` when the write creates the record's log),
`failed_pins`, `failed`, `identity` and `notices`. See [Waivers and drift](waivers-and-drift.md).

## reverify

```text
urzua reverify [--ids <path>,... | --force] [--apply --reason <text>] [--pin-only]
               [--by <name>] [--actor agent|human]
```

Renews an expired evidence claim: re-resolves and re-hashes every locator of a record, refuses to
renew over changed evidence, pins `code:` and `test:` locators that have no pin, and records who
renewed it and why. It needs the `embodiment.claim-expired` rule declared in the config; without it
the command reports `not-run` and says so.

- `--ids` names a record by its repo-relative path, or the same path written `./`-prefixed, absolute inside the repository or with the OS separator (as for `fix --ids`).
- Without `--apply` it reports. With no `--ids` it reviews the records whose claim has expired (with
  `--pin-only`, those with an unpinned locator).
- `--apply` writes. It requires `--ids` or `--force`, `--reason` (one line, without `|`, recorded in
  every row) and an identity. At most `max_batch` records per run (a rule option, default 1).
  `--force` is refused when it would select more than one record.
- `--pin-only` pins the unpinned `code:` and `test:` locators and renews nothing: the attested way to
  pin a corpus for the first time. A pin that has changed is `fix --rebaseline`'s.
- `--actor agent` is refused where the claim period's level is `error`.

Output keys include `status` (`repairs-available`, `applied`, `not-run`, ...), `mode`, `pin_only`,
`population`, `records` (each with `status`, `tier`, `age_days`, `period_days` and per-locator
`resolved`, `pinned`, `current_hash` and `check`), `failed`, `identity` and, with `--apply`, the
`reason`.

## supersede

```text
urzua supersede <OLD> --with <NEW> [--apply --reason <text>] [--by <name>] [--actor agent|human]
```

Records that NEW replaced OLD (`ADR-117`), for a type that declares `statuses.superseded`
([config](config.md#replaced-records-superseded)). OLD and NEW are ids (`ADR-7`) or repo-relative paths, and only
the arguments say which is old: a lower number does not. Without `--apply` it lists the edits and writes nothing.

Run it twice for one replacement:

1. **While NEW is a proposal** only NEW is written: it names OLD. OLD stands until NEW is accepted, and a rejected
   proposal leaves nothing on it.
2. **Once NEW is accepted**, or has since been superseded itself, OLD gets the link and moves to its superseded status.
   Accept NEW and run this in the same commit: a commit that holds only the acceptance leaves OLD reading as
   accepted, and `check` blocks it.

It completes whatever is missing: a record already at the status but with no link gets the link, a second
replacement goes beside the first, and a run with nothing missing writes nothing (`status` is `ok`). Each record's
link goes in the field its own type declares, across types where the configuration allows it.
Records that cite OLD are left as they are: `pointer.target-status`, where you enable it, names them.

- `--apply` writes both records or neither (`partial-failure`, below, is the exception), each with a revision row naming who, on what footing and why. It needs
  `--reason` (one line, without `|`) and an identity, as `fix --apply` does. A record without a log is
  refused, unless its type's `revision_log` is `required: false`: it then takes the edits without a row, and a notice names it.
- That one decision replaces another is a person's call, never a computation. An agent runs `--apply` only when
  the person who decides asked for it, with their words as the reason.
- A move an `authority` gate names, or a file under a path gate, is written only with `--actor human` under a
  `gh`-verified login in the gate's group. The preview names the gate and gives no `next_action`.

It exits 2, with the reason in `error` and no byte written, when: NEW was rejected, or is itself superseded by
nothing; NEW is retired and OLD would have to move; OLD was never accepted, or its `transitions` do not allow the
move; the links already say OLD replaced NEW; OLD's type declares no `statuses.superseded`, or computes its status
from items (`urzua fix` writes those); NEW is a proposal of a type without the key; the configuration does not let
the two types link; a record is unknown, shares its id with another, is named twice or still has conflict markers; the
two are one file, reached through a symbolic link; a record changed after the command read it; or a header value would
not read back as written.

Output: `status` (`repairs-available`, `applied`, `ok`, `partial-failure` or `not-run`), `mode` (`detect` or
`apply`), `old` and `new` (each `id`, `record` and the `status` it had), `proposal`, `writes` (each `record`, `id`
and `edits` of `field`, `line`, `current_value` and `value`), `failed`, `notices` and, with `--apply`, `reason` and
`identity`. `partial-failure` (exit 1) means one of two things. The second file was not written and the first is not put
back: that failed, or another program changed the file after this command wrote it, and its edit is kept. Or both were
written, and another program then saved over one and took the command's edits out. `failed` names the record and says what
to do, and `writes` lists only edits the files hold. Other programs do not take urzua's lock, so do not edit the two
records while the command runs: an edit saved in the moment before a write is still lost, and a save after the command's
last look at the files is not seen.

## waive

```text
urzua waive --from-report [--rule <id>,...] [--path <path>]... [--by <name>] [--apply]
```

Drafts one waiver per rule and file for the current unwaived findings, in your repository's own
waiver format. Without `--apply` it previews and writes nothing (`mode` is `dry-run`). With `--apply`
it writes each draft as a new record the way `new` does: numbered past the highest id, a fresh
`Stable-Id`, today's date, and under the same numbering lock (`mode` is `apply`). A second `--apply`
writes nothing, because the findings its drafts name are then `already-waived`. The written files are
untracked: `git add` them, or `check` will not read them. `--as-of` is refused with `--apply`.

`--from-report` is required and selects the source: a `check` run in process over the whole corpus.
`--rule` narrows to the named rules (a rule id this build does not ship exits 2). `--path` narrows to
a file or a directory (a path, not a glob; repeatable). `--by` names who ran it in each draft's
revision log; it defaults to the git identity.

A draft has `Rule` and `Scope` copied from the finding and a pending `Reason`, with no `Expires`, so
it suppresses nothing until a person fills in the reason and the date: once the files are tracked,
`check` reports the original finding as before and, where `waiver.matches-nothing` is enabled, one
more finding per draft saying it is not in effect, until they do. The command refuses to run
(exit 2, nothing written) where a draft would take effect on its own: the waiver type must list
`Reason` in `effective_requires`, and either declare `permanent` or list `Expires` in
`effective_requires` too.

Output: `status` (`ok`, `partial-failure` or `not-run`), `mode`, `pending_value`, `pending_source`,
`drafts` (each with `path`, `stable_id`, `rule`, `scope`, `findings` and `written`; `stable_id` is
`null` in a preview), `skipped`, `unmatched_filters` and `notices` (when present: the identity used in place of `--by`, what numbering reported, and `waive.below-fail-on`, which counts by rule the warnings that got no draft because they do not block, when nothing was drafted; nothing is written to stderr). A `skipped` entry is `{rule, file, reason}`
(plus `waiver` when one exists) for a finding that gets no draft; `reason` is one of
`already-waived` (a waiver for the same rule and file exists and has not expired, but is not yet
filled in), `expired`, `unwaivable`, `no-file`, `matches-nothing`, `waiver-record`,
`resolved-by-drafts` or `resolved-by-own-draft`. A finding that a filled-in, unexpired waiver already
covers is not a candidate and is not listed. Exit 0 whenever it ran; 2 when it could not run, or an
`--apply` failed before writing any draft; 1 when an `--apply` failed after writing some
(`partial-failure`). See [Waivers and drift](waivers-and-drift.md).

## doctor

```text
urzua doctor
```

Reports on urzua's own configuration and wiring, not on record content: whether there is a config,
whether it parses (an unrecognized key is an error here), whether each record type's directory
exists, whether a CI workflow invokes `urzua check` or the gate action, whether git pre-commit and
pre-push hooks run it, and the harness and authority declarations.

Output: `status` (`ok`, `warn` or `error`) and `checks`, each with `check`, `status` (`ok`, `info`,
`warn` or `error`; `info` never changes the report's `status`) and `message`.
A `hook-wired` check also carries `layer`, `state`, `hook_layout` (`default`, `hooks-path`, `husky` or
`pre-commit-framework`) and, when the hook is not wired, `fix`: the command that wires it,
usually `urzua hooks install`. The report's `next_action` is the first such command.
The `check` ids include `config-exists`, `config-parses`, `record-type-dir`, `ci-wired`, `hook-wired`,
`authority-host` (whether the declared authority gates anything), `authority-decider-table`,
`authority-waivable`, `harness-config` (the declared harness, and any key of it this build does not
recognize), `declared-value-vocabulary` (a declared status or `field_values` value that a placeholder or pending vocabulary also reads as a marker: `info`, or `warn` when the type lists it in its own `statuses.placeholders` or `statuses.pending`) and `template-sections` (whether a type's starter template has a heading for each section
the type requires).
Exit 0 for `ok` and `warn`, 1 for `error`, 2 when there is no config to read.

## explain

```text
urzua explain <path>
urzua explain --rule <rule-id>
urzua explain --types [--full]
urzua explain --type <name>
```

With a path (a file, directory, glob, or `path#scope`): every record whose `Realized-by` names it as
evidence, in `governing_records` (each with `record`, `record_type` and `via`). A path that is
neither in the repository nor cited by a record exits 2.

With `--rule`: what the rule is. Its `rule` object has `id`, `description`, `scope`, `judges`,
`population_unit`, `spec`, the `level` your config sets, `waivable`, its `options` with their current
values and its `actions`.

With `--type <name>`: the type's declarations in full (see `--types --full`) and `rules_judging`, the enabled rules
that judge records of the type. Each entry has the rule's `id`, its `level`, `level_source` (`set` by the
configuration, with its line in `level_at`, or `default` for a rule that is on without an entry), `declared_by`
(each key path that brings the type in, with its line in `at`) and `only_under_base`, true for a rule that reads
the type's records only on `urzua check --base`. The answer comes from each rule's own code, so a rule that reads a
type is never missing from it and none is listed that does not.

With `--types`: a summary, one compact entry per declared record type in name order (`name`, `at`,
`prefix`, `dirs`, `cannot_create` when `urzua new` refuses the type, `required` and `optional` field
names, `states`, `references` with `"any"` for an unconstrained field and `none` when no type
satisfies every declaration), then `path_gates` as declared; a default keeps its marker object;
`next_action` is `urzua explain --type '<name>'` when a type is declared. Each of these keys is printed
for a type only when the type declares it, copied from the same declaration `--type` shows:

- `conditions`: the `declared: when ...` sentence of each `statuses.require` and `statuses.forbid` entry.
- `gates`: each `authority.gates` entry naming the type, as its own entry with its `to` and `by` as
  declared, in declaration order; no logins. Entries are not merged and no rule for combining them is
  stated.
- `field_values`: each field that declares `field_values`, with its values.
- `revision_log_classes`: the classes the type declares under `revision_log.classes`.
- `checklist`: the type declares `statuses.delivery.items`: its `section`; `categories`, the evidence
  categories the engine accepts before a locator's path; `tiers`, for each category that a tier under
  `embodiment.tiers` declares (`evidence:`), that tier's state (a category absent from `tiers` has no
  tier declared for it; that says nothing about whether it may be cited); and `resolving_tiers`.

The summary also carries one `note` (when a type is declared): these are declarations, whether a gate
or a condition is acted on depends on what the configuration enables, which `--types --full` and
`urzua check` show, and `--type <name>` says what counts as a missing value for a condition.

The summary prints each array of scalars and each object whose values are all scalars or arrays of
scalars on one line; `--full`, `--type` and every other command print one element per line.

With `--types --full`, or `--type <name>` for one type (always full; `--type <name> --full` and
`--full` alone exit 2 and name the command to run): every declaration, each with `at`
(`key.path:line`): `create_command` (shell-quoted) or `cannot_create`, `prefix`, `dirs`, `template`
(the conventional path `.urzua/templates/<type>.md`, a default, with `readable_when_run`: whether
`urzua new`'s own read of that file, the one it uses to scaffold, returned text when the command ran;
a file that is absent or cannot be read as UTF-8 is not used by `urzua new`; and `option_defaults`, the
`{field, value}` pairs `urzua new` starts at the first option of the template's line for the field,
present only when there are some), `header_fields` (a `pointer` gives its own `targets`, each pair's `target_types` with the pair's name,
and `effective_targets`; a field a relation pair declares lists that pair as declared), `states`
(with `new_writes`, the status `urzua new` writes, and `expiry`, the claim periods with the rule
setting's level as written), `conditions` (keys, a `declared: ...` sentence, `counts_as_missing` for a
requirement), `checklist` (when the type declares `statuses.delivery.items`: the `section` and
`evidence_marker`, the engine's `evidence_categories`, for each category the tier an
`embodiment.tiers` entry declares for it with its line, or `tier: null` with a `note` that no
`embodiment.tiers` entry declares that category, the `resolving_tiers` declared or, marked as a
default, the type's `delivered_tiers`, side by side and not joined, and a `note` that `urzua check`
says which items of a record resolve; no resolution rule is described), `gates` (only gates declared for the type by name), `aliases` (each alias with its
anchor's line, once per alias), and every other declared key raw under its own name.
`create_command` can still be refused for the given title (the identity pattern is fitted to the real
number and title) or by a path gate; `urzua new` says why.
`--types --full` adds `rules_set_in_configuration`, `path_gates` and `repository`, every other
declared top-level key (relation pairs among them); `--type <name>` adds a one-sentence `note` on
enforcement.

`path_gates` lists each gate declared by path, once, as declared. A path gate declares who may change
paths matching its patterns, whatever the type; `urzua new`, the edit hook and the pull request check
act on it where they are enabled (`--full` repeats this as a note).

`rules_set_in_configuration` is the rules set in the configuration, as written under `rules:`, in
written order. Rules on by default or by a declaration do not appear there; `urzua check` reports
every rule that ran and how many records each examined. The command does not say which rules apply
to a type, nor whether a declared condition is enforced: each rule decides in its own code which
records it judges, so a list kept outside the rules would drift from them.

Entries not declared are marked `"default": true` with a `source`. An undeclared `--type` exits 2.

## graph

```text
urzua graph
```

Every relationship edge between records, as data. Each edge is `{from, relation, to, kind, dangling}`
with `kind` either `pointer` or `narrative` and `dangling` true when the target does not exist. The
edges come from the fields the config declares as `pointer_fields` and `narrative_fields`, the
forward and inverse fields of every declared `relation_pairs` entry (tagged `pointer`), plus
`Supersedes` and `Superseded-by`.

## roadmap

```text
urzua roadmap [--repo <path>]... [--ref <rev>]
urzua roadmap [--repo <path>]... [--ref <rev>] --format html [--out <path>]
urzua roadmap [--repo <path>]... [--ref <rev>] --format html --serve [--port <n>] [--allowed-host <name>]...
```

The order of work, computed from the records: waves, the ready set, the critical path, what each
record blocks and a grouping. It reads the sequencing pairs declared under `roadmap.pairs` in the
config and stores nothing. A repository that declares none gets a note (`no-sequencing-pair`), not an
empty roadmap. Output: `status` and `roadmap` with `schema`, `pairs`, `waves`, `ready`,
`critical_path`, `records`, `groups`, `needs_replan`, `cycles` and `notes`.
A type that declares `schedule` (see [config](config.md)) has its records ordered within each wave and the
ready set by priority, then target date, then id, and each record carries the `target`, `estimate` and
`priority` the type names.

`--format html` (JSON is the default) draws the roadmap as one self-contained page: each wave in order
with each record's id, title, status, priority, target and estimate, the ready set by `roadmap.group_by`,
the critical path and the blocked records with what they wait on. A record whose declared target is
before today while its status is not one its type declares `success` or `failure` is marked `past
target`, by the same test as `schedule.past-target`. A repository with no pair gets a page that says so.
Without `--serve` it writes `--out` (default `.urzua/cache/roadmap.html`) and prints `status`, `file`,
`bytes`, `record_count` and `wave_count`. A page under a path gate of the repository, or of one `--repo` names, is refused
(see [Where a command may write](#where-a-command-may-write)). With `--serve` it listens on 127.0.0.1 as [`board --serve`](#board)
does (same `--port`, `--allowed-host`, `Host` check and re-read on every request, and `GET /stamp`) and
answers `GET /` with the page; `/check` and `/record/<id>` are 404. `--out` and `--serve` without
`--format html` are usage errors.

`--repo <path>` (repeatable) merges other repositories' roadmaps into the current one's, and works
with JSON, `--format html` and `--serve` alike (a served page re-reads every repository on each
request). Each repository is read under its own `.urzua/config.yaml` (`-c` applies to the current one
only): its own types, status vocabulary, pairs and schedule fields. A merged roadmap names each
repository by its directory and qualifies every id as `<name>:<id>`, so two repositories' `MILE-1`
never collide; each record carries `repository`. A dependency written `<name>:<id>` in a
sequencing field (`Depends-on: beta:TASK-1`, or `Blocks:` on the cited side) resolves to that record
in a repository that is read, and orders waves, the ready set, the critical path and `blocks` across
them; whether it is finished is judged by the cited record's own repository. A citation of a
repository that is not read, of a record it lacks, or of a type the pair does not carry orders
nothing and is an `unresolved-claim` note, as an unresolvable reference is without `--repo`. The
roadmap gains `repositories`: for each repository read, `records_examined` and the `open_work` it
contributes, so one that contributed nothing shows. Priority ranks compare as each repository's
`priority_order` ranks them. Two repositories with one directory name, or one named twice, are a
usage error.

`--ref <rev>` reads the records and the configuration from git objects at that revision instead of the
working tree (the same checkout `check --at` uses): a record changed only in the working tree does not
appear. The output gains `read_at` with the `rev` as given and the full `commit` it resolved to. A
`<rev>` that does not name a commit is a usage error naming it, never an empty roadmap. With `--serve`
the revision is resolved again on every request, so the page follows a ref that moves. `--ref`
excludes `--repo` and `--config`, because the configuration is the revision's. urzua never fetches: to follow
a remote, run `git fetch` outside it, on a schedule, and serve a remote-tracking ref:

```text
*/5 * * * * git -C /srv/repo fetch --quiet origin
urzua roadmap --format html --serve --ref refs/remotes/origin/main
```

## board

```text
urzua board [--ref <rev>] [--out <path>]
urzua board [--ref <rev>] --serve [--port <n>] [--allowed-host <name>]...
urzua board --prompt
```

One HTML page of every record, laid out only from the configuration; see [the board](board.md). Without
`--serve` it writes the file (default `.urzua/cache/board.html`) and prints `status`, `file`, `bytes`,
`record_count`, `read` and any `notices`; a page under a path gate is refused (see [Where a command may
write](#where-a-command-may-write)). With `--serve` it writes no file and listens on 127.0.0.1 (a free port unless `--port` names one),
prints one JSON line with `listening`, `address` and `port`, and answers `GET` until interrupted (the page refreshes itself from `GET /stamp`; see [the board](board.md)). `--port`
and `--allowed-host` (a `Host` name to answer besides `localhost` and `127.0.0.1`; others get 403) need `--serve`, and `--out` excludes it. The page is a file or a response, never stdout.
`--prompt` writes no page: it prints `status` and `prompt`, the text to give a coding agent to build a custom view from `urzua export --format json`, written from this repository's configuration (its record types with their fields and statuses, and the keys the export carries); it excludes `--serve`, `--out`, `--port`, `--allowed-host` and `--ref`.

`--ref <rev>` reads the records and the configuration at that revision, as `roadmap --ref` does (see
[roadmap](#roadmap) for the scheduled `git fetch` that pairs with `--ref refs/remotes/origin/main`): the file's
answer gains `read_at` (`rev` and the `commit` it resolved to), a revision that does not resolve is a usage
error naming it, and `--serve` resolves it again on every request. `GET /check` runs `check` over the
revision's records.

## mcp

```text
urzua mcp [--root <dir>]
```

A read-only Model Context Protocol server on stdio, so an agent can read the corpus without a shell. It
speaks newline-delimited JSON-RPC 2.0 on stdin and stdout until stdin closes, and stdout carries protocol
frames only. `--root` is the repository to serve; without it the server uses the repository holding the
current directory. It exits 2, with a JSON could-not-run on stderr, when it cannot read the config.
`--as-of` is refused.

Five tools, each returning the report its command prints as `structuredContent` and as the same JSON in
one text block, and each advertised read-only:

- **`urzua_check`** takes optional `paths`, `base` and `rules` and returns the `check` report.
- **`urzua_list_records`** takes an optional `type` and optional `status` list and returns each matching
  record's id, type, path and header fields, without its text. Rejected and superseded decisions are
  `type: "adr"` with `status: ["Rejected", "Superseded"]`.
- **`urzua_show_record`** takes an `id` and returns that record in full and the relation edges that touch it.
- **`urzua_get_findings_for_path`** takes a `path` and returns the `explain` report.
- **`urzua_get_graph`** takes nothing and returns the `graph` report.

No tool writes. A call to any other tool name is refused. Register it in your agent's MCP configuration
with `command: urzua` and `args: ["mcp"]` (add `--root` when the agent does not start it in the repository);
`harness install` does not write MCP configuration. [The MCP server](mcp.md) has the details.

## rules

```text
urzua rules
```

Every rule this build ships, each with `id`, `description`, `scope`, `judges`, `population_unit`,
`spec` and `actions`, and a top-level `status` of `ok` like every other command's report. It reads no config: it says what the binary supports, not what your repository
enabled. Use [`explain --rule`](#explain) for one rule's options and your current level.

## describe

```text
urzua describe
```

Every command that runs, with its arguments (`name`, `kind`, `type`, `required`, `repeatable`,
`means` and the relations between them), its profile, whether it is safe to run, and what it reads on
standard input; also the environment variables urzua reads and its
configuration file. It is not a report: it has no `status` and no `schema_version`, and exits 0. It reads no configuration.
[`describe`](describe.md) has every key.

## migrate

```text
urzua migrate ids [--apply]
urzua migrate filenames [--apply]
urzua migrate config [--actor <agent|human>]
urzua migrate schema --report --field <name>
```

- **`ids`** backfills a `Stable-Id` into every record lacking one, keeping the file name's number as
  the display number so existing references keep resolving. A dry run unless `--apply`. Output:
  `status`, `apply`, `missing` (the records that lack one).
- **`filenames`** renames every record file whose name does not match its type's filename convention
  (the type's `identity.pattern`, else `TYPE-NNNN-slug.md`) and rewrites the citations of the renamed
  paths, so a corpus named `0001-use-postgres.md` becomes `ADR-0001-use-postgres.md`. The number and
  slug are kept, so a record's `Stable-Id` and id do not change. A dry run unless `--apply`. Output:
  `status`, `apply`, `renames` (`record_type`, `from`, `to`), `rewrites` (`file`, `line`, `from`, `to`),
  `unrewritten` (a citation in a tracked file that is not markdown, which it reports and does not edit),
  `stale_pins` (evidence pins whose file the rewrite changed; `fix --rebaseline` re-pins them),
  `skipped` (a file it leaves alone, with a `reason` such as `no-number`, `pattern-rejects`,
  `target-exists`, `number-collision` or `folder-record`) and `notices`. Run `migrate ids --apply` first: without a
  `Stable-Id` a diff cannot pair a rename with the old file, and the command says so in a
  `stable-id-missing` notice. It uses the filesystem, not `git mv`, so nothing is staged; a second
  applied run finds nothing to rename.
- **`config`** rewrites the config from the previous schema version to the current one, in place,
  keeping comments, and reports every key it added, changed, renamed, moved or dropped. When the
  config is current it reports `outcome: nothing-to-do`. A version outside what this build reads is
  refused. A config under a path gate of its own `authority` table, or of the repository's `.urzua/config.yaml`, is
  rewritten only with `--actor human` and a `gh`-verified login in the gate's group. A `.urzua/config.yaml` that links
  to a file outside the repository is refused: name that file with `--config` to upgrade it where it is.
- **`schema --report`** previews which existing records lack a real value for `--field`, before the
  field is added to the config as required. `--assist-waivers` and `--apply` are not implemented.

## export

```text
urzua export --format json
```

Every record as plain JSON data. Output: `status`, `record_count`, `types`, `type_roles`, `read` and
`records`, each record with `id`, `type`, `path`, `stable_id`, `header`, `header_readable`, `preamble`,
`sections` and `raw_text`, and what a view of the records needs: `title`, `fields`, `status`, `state` and
`state_decided_by`, `waiting_on`, `ready`, `gated_moves`, `parent`, `children`, `children_by_state`,
`state_disagrees_with_children`, `refers_to`, `unresolved_refs`, `referred_by` and, when the configuration
declares an `export.link_prefix`, `link`. Records are in numeric order within a type. `--no-raw-text`
leaves `raw_text` out of every record. The format must be named. `--format agdr` is not implemented and
exits 2. [The board](board.md) is built from these keys alone; so can your own view be. `state_disagrees_with_children` is the fact the opt-in `check` rule `status.children-agreement` reports, so a script that failed on the key can be replaced by enabling the rule.

```text
urzua export --format json --no-raw-text
urzua export --format json --no-text --no-checklist-items
```

`--no-raw-text` leaves each record's `raw_text` out. `--no-text` leaves out `raw_text` and each section's `content` as well,
which is most of an export's size (this repository's 22 MB export is about 3.6 MB with it, against 12.6 MB under
`--no-raw-text` alone). `--no-checklist-items` skips judging every declared checklist item's evidence against the tree, which is
about 1.3 of the export's 1.7 seconds here (release build), and leaves `items` out of the sections. Defaults are unchanged; the board reads
`raw_text` and the items, and not the sections' `content`.

`state` is one of `finished`, `dropped`, `under-way`, `not-started`, `paused`, `open` or `none`, read from the type's
`statuses.success`, `failure`, `paused` and `progress` lists, and `state_decided_by` names the declaration that
decided it. A type that declares no `statuses.progress` cannot say work has begun, so its records that are neither
finished nor dropped are `open`; `not-started` needs a declared progress set the status is not in. `waiting_on` is separate from it: a record can be under way and waiting. A record whose header cannot be read has
state `none` (`state_decided_by` `header-unreadable`), is never ready and has no tree.
`ready` means work someone can pick up: a record of a work type that has not begun (`not-started` or `open`), whose type
declares statuses, and that waits on nothing. A `paused` record is a status a person wrote to park the work (`statuses.paused`): it is never ready, and `children_by_state` counts it under `paused`, a key present only when some record type declares `statuses.paused`. `statuses.blocked` is not read here: `state` and `ready` come from the lists above and `roadmap.pairs`. It is not `roadmap.ready`, which lists the open work records the declared pairs
reach that sit in the first wave with every dependency finished: that includes records already under way and leaves out
records no pair reaches; the export's `ready` leaves out the former and includes the latter. Neither counts a free-text
wait (a narrative field naming a record), only the declared pairs. The board lists the ready records that have no children.
The ids in `waiting_on`, `refers_to`, `referred_by`, `parent` and `children` are the records' own; `roadmap` and `graph` print
an id as the referring header wrote it. `parent` and
`children` exist only where a `pointer_fields` entry declares `part_of: true` (see
[config](config.md#containment-part_of)). `read` names the commit, the branch, whether a record file has
uncommitted changes (`uncommitted_record_changes`), whether the configuration file has (`uncommitted_config_changes`, `null` when the file cannot be placed inside the repository or git cannot be asked), and the time, to the second. The full contract is in `SPEC-1`.

## index

```text
urzua index [--apply]
```

Regenerates the index files declared under the `index.freshness` rule's `indexes` option from the
records. It reports which artifacts differ and writes nothing; `--apply` writes them. Without a
declared index it reports `not-run`.

## refs

```text
urzua refs refresh
```

Fetches every issue and pull request number of the declared repository from the GitHub REST API and
rewrites the snapshot file that `citation.issue-exists` checks citations against. It is the only
command whose job is to reach the network (`check` never does; [which commands do](#what-uses-the-network)).
It reads `GITHUB_TOKEN` or `GH_TOKEN` when set and needs `curl`. When GitHub's first answer names the last page, the other pages are requested `issue_refs.workers` at a time (default 4, 1 to 16); the output is the same either way. A failed fetch writes nothing and exits 2. Commit the snapshot afterwards.

## judge

```text
urzua judge < query.json
```

Judges a proposed write: one judge query on stdin (the agent CLI contract's RFC-7: `schema`, `query:
"judge"`, `base` as a full commit id or null for the work tree, `person`, and `paths` with each file's
proposed content in base64), one judge report on stdout with `findings`, `examined` and a `verdict` of
`allow`, `ask` or `refuse`, which is the editor hook's own verdict for the same edit (nested as
`harness_verdict`). Exit 0 for `allow`, 1 for `ask` or `refuse`, 2 for `not-run`. It writes nothing,
and a query that asks for an override is refused. [`judge`](judge.md) has every key.

## harness

```text
urzua harness install [--adapter <name>] [--dry-run]
urzua harness status
urzua harness update [--force] [--dry-run]
urzua harness uninstall [--dry-run]
urzua harness adapters
urzua harness limits
urzua harness run <edit | session-start | post-command | question | answer>
urzua harness hook <adapter> <edit | post-command | session-start | question | answer>
urzua harness record <new | finish | amend-finish | repin | reverify | done> ...
```

Installs and runs the agent harness. `hook` is what the agent's hook command calls: it reads the agent's hook event on stdin and prints the agent's hook output. `run` is one guardrail core without the adapter: a neutral request on stdin, a verdict on stdout; `question` and `answer` run before and after the question that asks a person to approve a gated move. `record` holds the steps the generated drafting and lifecycle commands run; each step prints one JSON report and nothing on stderr: `status` (`not-run`, exit 2, when it refuses), the reports of the commands it ran in `reports`, and the lines for the pull request body in `pull_request_lines` (`SPEC-2`). See [the agent harness](agent-harness.md) for what each does.

## hooks

```text
urzua hooks install [--dry-run] [--write-config]
urzua hooks status
urzua hooks uninstall [--dry-run]
urzua hooks verify [<pre-commit | pre-push>] [--run] [--allow-outside]
urzua hooks run <pre-commit | pre-push>
```

Wires the git hooks `doctor` reports. `install` finds where the hooks live (`.git/hooks`, a
`core.hooksPath` inside the repository, husky's `.husky/`, or the pre-commit framework) and makes the
pre-commit hook run `urzua hooks run pre-commit` and the pre-push hook `urzua hooks run pre-push`. A
missing hook is created; an existing shell hook gets a block between `# >>> urzua-hooks begin` and
`# <<< urzua-hooks end` at its top (after the shebang, comments and a husky v8 source line), so urzua runs
first and the rest of the hook is unchanged; a hook declared under `hooks.<hook>.managed: declared` is not
written. When `hooks.path` names the directory the hooks are committed in, `install` first sets this clone's
`core.hooksPath` to it, refusing (and naming the value's scope and origin) when `core.hooksPath` already names
another directory, with the line to add at the top of each hook there to keep that value, or the directory resolves outside the repository; `uninstall` leaves the committed files and
unsets the local value when it is that directory; `status` reports `not-pointed` until then. It
refuses, writing nothing and printing the line to add, a Node or Python hook, a hook without the execute bit,
a symlinked or hard-linked hook file, and a hooks directory that resolves outside the repository and its git directory or
cannot be written. With the pre-commit
framework it writes no hook file: the report's `stanza` is the `repo: local` entry to add, and
`--write-config` appends it to `.pre-commit-config.yaml`.

`run` is what the hooks call: it runs the arguments `hooks.pre-commit` or `hooks.pre-push` names in the
config (default `check --base HEAD` and `check`; only `check` may be named). When a finding
blocks, it prints that check's own report on stderr, one JSON object on one line, and nothing else. The report is
the [compact form](check.md#the-compact-form) unless the hook's arguments name a `--form`. A clean run
prints nothing (`hooks.print_success: true` prints its report the same way). A blocking
finding always stops the commit or push. When urzua is missing, is a release without `hooks run`, or
cannot run, the hook prints the `not-run` report, one JSON object saying the records were NOT checked, how to
install or upgrade urzua and that CI will check them, and lets the commit through. See
[CI](ci.md#local-hooks).

Output: `status` (`ok`, `drift` from `status` when a hook is `missing`, `not-wired`, `not-executable`,
`unmanaged-call` (urzua is mentioned outside the managed block, which text cannot prove runs), `stale-block`, `duplicated`, `declared-missing`, `declared-not-executable` or `declared-no-call`; a declared hook
that is plausible is `declared`, which counts as wired), `not-run` when `install` or `uninstall` refused),
`action`, `dry_run`, `layout`, `items` (`{hook, path, state}`), `stanza`, `problems`. `uninstall` removes
only the blocks, restoring the file byte for byte, deletes only a hook file it created, and refuses where
`install` would. Exit 0, 1 (`status` found a hook not wired) or 2 (refused).

`verify` proves a hook reaches urzua by running it. Without `--run` it runs nothing and says that `--run`
executes the repository's hooks. With `--run` it runs each hook once, for real, as git runs it (`git hook
run`): urzua's check runs with its real result, and everything else in the hook happens (a formatter
rewrites files). Any urzua the hook starts records in a probe directory that it was reached and otherwise
behaves exactly as it always does. pre-push gets the remote `urzua-verify urzua-verify://not-a-remote` and
empty stdin; a hook running longer than `hooks.verify_timeout_seconds` is stopped and reported; a
`core.hooksPath` outside the repository needs `--allow-outside`. Output: `status` (`explained`, `ok`,
`unreached`, `not-run`), `run`, `hooks` (`{hook, path, managed, reached, exit_code, timed_out, invocation,
urzua_output, note}`, `urzua_output` being the reports urzua printed in the hook's output). Exit 1 when a hook is not reached or timed out.

## import

```text
urzua import --format <json|agdr> [PATHS]...
```

Not implemented. It exits 2.
