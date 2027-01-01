# `check` and its JSON output

`urzua check` validates the records against the rules your config enables and reports what it found.
It never writes.

```sh
urzua check                      # every tracked record
urzua check docs/adr             # only the records below a directory
urzua check docs/adr/ADR-3-x.md  # one file
urzua check --base refs/remotes/origin/main   # only what changed since the merge base with a ref
```

## What is examined

By default `check` examines the records git tracks (and staged files) under the declared record
directories. An untracked file is not examined; instead `check` adds an `info` notice named
`discovery.untracked-skipped` that lists up to 20 of them. Run `git add` on a new record, or set
`discovery.include_untracked: true` in the config, to have it examined before it is staged. A file
you name directly on the command line is always examined. A temporary file of an urzua command beside a record is
never one; a `temporary-tracked` warning names it when git tracks or has staged it. Make sure that no urzua command is
running before you delete it (see [When a command was stopped part way](commands.md#when-a-command-was-stopped-part-way)).

`check` needs a git repository with the history the config's rules read. Drift detection reads
history, so a shallow checkout cannot detect drift; the CI gate refuses a shallow checkout for that
reason (see [CI](ci.md)).

## `check <path>`

A run with a path and no `--base` examines only the records at those paths, and reads only the source
files its source-reading rules need, so it is faster on a large repository. The three rules that read source comments,
`embodiment.back-pointer-resolution`, `embodiment.back-pointer-decision-accepted` and
`code.dangling-bug-reference`, judge the files under the requested paths, plus any other file whose
`Implements:` or `Verifies:` comment cites a record in scope. The result is a whole-corpus run's
findings restricted to those paths, plus the findings about the records in scope. A finding in a
source file outside the paths is not listed under a scoped run.

The files not judged are counted in each rule's `population` as `deferred_by_scope` (present only when
non-zero), with one `info` notice per rule naming how many were not judged. A run with no path, and a
`--base` run, read every file as before. Rules that declare `scope: changed` ([config](config.md#rules))
are likewise counted as `deferred_by_scope` when there is no diff.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Ran, and nothing blocks. Findings below the `fail_on` threshold, `info` findings and waived findings do not block. |
| 1 | Ran, and at least one unwaived finding is at or above the threshold. `"blocking": true`. |
| 2 | Could not run: no config, an unparseable config, not a git repository, an unknown rule in `--rules`, a bad `--base`. The report has `"status": "not-run"` and an `error`. A run that read the repository and established nothing (a path argument that names no record, a `--rules` selection that no rule can answer) is `not-run` too, with a warning notice that says why in place of an `error`. |

The threshold is `fail_on` in the config (`error` by default; `warning` makes unwaived warnings
block too), and `--fail-on error|warning` overrides it for one run. The threshold moves the exit code and
`blocking` with it and nothing else: `blocking` is `true` exactly when the run exits 1, so under
`fail_on: warning` an unwaived warning gives `"blocking": true`, and the same run under `--fail-on error`
gives `false` and exit 0.

## `check --base <ref>`

`--base` reports on only the records changed between the merge base of `<ref>` and `HEAD`, including
staged and unstaged edits. It is what a pull request gate runs, so a legacy backlog never blocks a
change that did not touch it.

- **Dependents are included.** An unchanged record that refers to a changed or deleted one (names its
  id, cites its evidence, or shares an evidence locator) is examined too, so deleting a target cannot
  hide the dangling reference it leaves behind.
- **References still resolve against the whole tracked corpus**, not just the changed files.
- **A change to the config examines every record.** `scope.whole_corpus_reason` says so.
- **The base's configuration is read from the base, or the run refuses.** When the base has the configuration and it
  cannot be read, the report is `not-run` (exit 2) and names the cause, whether or not anything is gated. A file the
  repository only links to (outside it, or in a submodule) is judged as it is while the change leaves the way to it
  alone. Text that can be read but does not load refuses only where the head or the base may gate something. A base
  with nothing at the `--config` path is judged by its default configuration beside the head's, where that declares
  `authority`. A base with no configuration, or no `authority`, is judged by the head's table, and a `--config` file
  outside the repository is judged as given. The notices that say so appear only when the head's configuration
  declares `authority` or enables `diff.decider-required`. `SPEC-3`, "Reading the base's configuration", has every step.
- **Run at the repository's root and give `--config` an absolute path.** A relative one is refused when the change may
  have moved the directory urzua runs in or a place on the way to the file, and not every such change can be seen.
- **A base name has to mean one thing.** A short name such as `origin/main` that more than one ref answers to, or a ref
  and a commit id, is refused (exit 2) with the matches listed. A full ref (`refs/remotes/origin/main`) and a whole
  commit id always mean what they say; use one of them in scripts.
- **What is judged is what is committed.** The run is `not-run` when a file it read is checked out with other content
  than its commit, though nobody edited it, because of a git attribute. The error names the file and the reason.
  Line endings do not count, and neither does evidence under a filter driver of which only the hash is taken (LFS).
  A missing record that git was told to leave out of the checkout, as a sparse checkout does, or to take as unchanged is
  refused the same way, with the git command that puts it right.
  With `--actors` or `--actors-expected` the run judges a pushed commit, so an uncommitted edit to a file it reads is
  refused too; leave both out to judge edits.
- **A record directory made a submodule or a symbolic link** gives a `record-directory-replaced` warning notice with the
  directory and how many records it held, since none of them is examined any more.
- **An empty diff is `ok`**, with an info notice (subject `scope`) saying no record was examined, not `not-run`.
  When a diff rule judged a changed path that is not a record (a protected path under an `authority` gate, say),
  the notice says how many, and `files_examined` counts them: the run examined those files.
  So is a repository with no record yet whose declared record directories all exist (the state `urzua init`
  leaves): `ok`, `files_examined: 0`, and an `empty-corpus` info notice.
- **Diff rules only judge here.** Rules that compare a change with its base, such as
  `status.transition-allowed`, `diff.source-requires-record` and `diff.decider-required`, are
  `not-applicable` on a plain `check` and run on `--base`.
- `--actors <file>` hands `diff.decider-required` the pull request's author and approvers as JSON
  (`{"schema": 1, "pr_author": LOGIN, "approvers": [LOGIN, ...]}`). The CI gate writes this file;
  urzua never fetches it. It cannot be combined with `--stdin-path`.
- `--actors-expected` marks a `--base` run that should have an actors file, a pull-request run. Under
  `require_evidence: expected` a gated change with no `--actors` file is then an error; without the
  flag (a merge-queue run, a local run, the pre-commit hook) it is `info`, and its message says the rule is
  `expected` and the run was not marked. It needs `--base`.

## Other ways to scope a run

- `--rules <id>[,<id>...]` runs only those declared rules. It narrows and never enables: an id the
  config does not declare is an error (exit 2). The report names the filter in `rules_selected` and
  omits the others from `rules_executed`.
- `--stdin-path <path>` reads proposed content for one record from stdin and judges it without
  writing. The path need not exist yet. It is what an editor hook calls. It cannot be combined with
  paths or `--base`.
- `--at <rev>`, with `--stdin-path`, judges the proposal against the commit `<rev>` names: its
  configuration, `authority` table, the record's committed copy and every record it links to are read
  from that commit, never from the work tree. `scope.at` names the full commit id. It cannot be
  combined with `--config`.
- `--as-of YYYY-MM-DD` evaluates every date comparison (waiver expiry, claim age) as of that UTC
  date, echoed in `as_of`.

## The JSON report

```json
{
  "status": "findings-present",
  "as_of": {"date": "2026-11-13", "source": "clock"},
  "files_examined": 2,
  "examined": {"files": 2},
  "records_read_by_any_rule": 2,
  "rules_executed": [
    {
      "rule": "header.required-fields",
      "population": {"unit": "field", "eligible": 6, "examined": 6, "out_of_scope": 0, "unreadable": 0},
      "status": "ran"
    },
    {"rule": "pointer.resolution", "status": "not-enabled"}
  ],
  "rules_selected": null,
  "scope": {
    "source": "tracked-sweep",
    "base": null,
    "record_types": ["adr"],
    "include_untracked": false,
    "untracked_included": 0
  },
  "blocking": true,
  "findings": [
    {
      "rule": "header.required-fields",
      "severity": "error",
      "file": "docs/adr/ADR-0002-use-queue.md",
      "line": null,
      "message": "missing required header field 'Deciders' for record type 'adr'",
      "suggested_action": {
        "kind": "edit-field",
        "op": "set",
        "target": {"file": "docs/adr/ADR-0002-use-queue.md", "field": "Deciders"}
      }
    }
  ]
}
```

| Field | Meaning |
|---|---|
| `status` | `ok` (no findings), `findings-present`, or `not-run` (could not run; see `error`, or the warning notice when there is no `error`). Branch on this, and on `blocking`. |
| `error` | Present when `status` is `not-run` because the run could not start: why. A run that started and established nothing has no `error`; its reason is a warning notice (subject `scope` for a path argument that matched no record, `not-run` for the rest). |
| `as_of` | The date comparisons were made against: `date`, and `source` (`clock`, or the `--as-of` flag). |
| `files_examined` | How many distinct files the run examined: the record files it loaded, plus the changed paths a diff rule (one whose population unit is `changed-path`, such as `diff.decider-required`) judged on a `--base` run, each file counted once (`ADR-106`, amendment of 2026-12-11). On a run without `--base` it is the record files loaded. |
| `examined` | What the run examined as one count per unit, added beside `files_examined`, which stays (`ADR-106`). `check` counts `files`, and `examined.files` always equals `files_examined`. A `not-run` report that could not start (it carries `error`) has neither key; one that started and selected nothing has both at `0`. |
| `records_read_by_any_rule` | How many distinct records at least one rule examined. Records only: a changed path that is not a record is never counted here, so on a `--base` run it can be lower than `files_examined` without any record going unjudged. |
| `rules_executed` | One entry per rule this build ships (a rule that judges a second population, such as `citation.resolution` with `non_reference_field`, has a second entry, so the list can be longer than the rule count), each with its `status`, so a check that found nothing is distinguishable from a check that ran on nothing. |
| `rules_executed[].status` | `ran`; `not-enabled` (the rule is off or not declared); `not-applicable` (enabled but the run cannot supply what it judges, for example a diff rule without `--base`). |
| `rules_executed[].population` | For a rule that ran: its `unit` (`record`, `field`, `section`, `record-type`, ...), how many things were `eligible`, how many `examined`, how many were `out_of_scope` and how many `unreadable`. `eligible` greater than `examined` means the rule could not look at some, and the difference is not a pass. `deferred_by_scope`, present only when non-zero, counts candidates left unjudged on purpose by a path-scoped run or a `scope: changed` rule; it is part of the difference, with a notice saying why. |
| `rules_selected` | The ids from `--rules`, or `null`. |
| `scope` | What was selected. `source` is `tracked-sweep` (including a tracked record named directly), `argv` (a named file outside the tracked set that git does not list), `git-diff` (`--base`) or `stdin`. `base` is the ref for `git-diff`, else `null`. `record_types`, `include_untracked` and `untracked_included` are always present. A `git-diff` run adds `changed_paths`, `dependents` and `whole_corpus_reason`. A `stdin` run given `--at` adds `at`, the full id of the commit it was judged against. |
| `blocking` | `true` exactly when the run exits 1: an unwaived error, or under `fail_on: warning` (or `--fail-on warning`) an unwaived warning. A client with no exit code, such as the MCP server's, reads this. |
| `schema_version` | `1`, an integer. Raised only when one of the report's existing keys changes meaning, never for a key added. On every urzua report, not only `check`'s ([command reference](commands.md)). |
| `next_action` | One command to run next, as a string quoted for a POSIX shell, or `null` when nothing is better than reading the findings. On every urzua command's JSON, not only `check`'s ([command reference](commands.md)). `check` picks, in order: `git add -- :/<paths>` when records under a declared directory are untracked and so were not examined; `git fetch --unshallow` when the clone is shallow; then, from the unwaived error and warning findings that offer a `run-command`, `urzua fix --apply --ids <records> --actor agent`, the re-pin listing `urzua fix --rebaseline --ids <records>`, the renewal listing `urzua reverify --ids <records>`, `urzua index --apply`, `urzua migrate config`. A command whose `next_action_inputs` is empty runs as printed (it resolves who is applying from `gh` or `git config user.name`; where neither is set it exits 2 asking for `--by`, so append `--by <name>`; a person running it passes `--actor human`). A write that needs a reason is never offered directly: the listing is, and the listing's own `next_action` is the apply form with its placeholder. |
| `next_action_argv` | The same command as an array of words with no shell quoting (`["urzua", "fix", "--apply", ...]`); `null` exactly when `next_action` is. The string is these words joined and quoted for a POSIX shell, so splitting it as a shell does gives the array. |
| `next_action_reason` | Why, from counts: `repairs 3 of 5 findings`. `null` exactly when `next_action` is. |
| `next_action_inputs` | Always an array. Empty when `next_action` runs as printed. Otherwise one entry per word in `next_action` an agent must replace before running it: `placeholder` (the word as printed, always written `<...>`, single-quoted in the command), `index` (its position in `next_action_argv`), `flag` (the option it belongs to, such as `--reason`) and `means` (what to put there). Example: `fix --rebaseline --ids <record>` prints `urzua fix --rebaseline --apply --ids <record> --actor agent --reason '<what changed in the pinned file>'` with one input for `--reason`. Read the pinned file's diff before filling it. |
| `findings` | The findings, below. |
| `notices` | Present when the run has something to say that is not a finding (an untracked record skipped, an empty diff, a path argument that matches no record, a section alias in use, ...). Each has `severity`, `subject`, `message` and sometimes `detail`. A notice never changes the exit code. |

### A finding

| Field | Meaning |
|---|---|
| `rule` | The rule id. `urzua explain --rule <id>` says what it judges. |
| `severity` | `error`, `warning` or `info`. `info` is reported and counted and never blocks. |
| `file` | The record, or the config file, the finding is about. |
| `line` | The line, or `null`. |
| `message` | What is wrong, in a sentence. |
| `waived` | Present only on a finding a [waiver](waivers-and-drift.md) covers: the waiver record's path. A waived finding stays in the report and does not block. |
| `detail` | Present on a finding whose rule computed values worth reading apart from `message`. `status.delivery-agreement` and `claim.status-agreement` carry `record`, `stated_status`, `computed_status` (or `claimed_status`) and, where the finding offers one, `repair_command`. |
| `needs` | On `diff.decider-required` findings of a `--base` run: `group`, `logins` and `resolved_at`, who must approve the change. See [below](#who-must-approve-needs). |
| `suggested_action` | Present when the fix is mechanical enough to name: a `kind` (`edit-field`, `edit-config`, `edit-section`, `run-command`, ...), an `op` (`set`, `add`, ...) and a `target` saying which file, field, section or config key. A program can act on it without reading `message`. |

### A gated status move: `status.decider-group-needed`

`status.decider-group-needed` (`ADR-109`, `MILE-391`) reports every status move an `authority`
status gate names, and who must decide it. It never judges who approved: that is the reader of the
host's approvals. Its severity is `info`, so it never sets `blocking`; `diff.decider-required` is
unchanged beside it. It runs on a `--base` run and a `--stdin-path` run, and is `not-applicable`
on a plain sweep, which has no committed copy to move from.

The group's logins are read from a committed `authority` table, never from the change being
judged: under `--base` from the base revision, under `--stdin-path` from the commit `--at` names,
and under `--stdin-path` with no `--at` from `HEAD`'s committed configuration, even when the work
tree's configuration differs. A gate the head declares and that revision does not is not reported;
where that revision declares no `authority`, or the configuration is a file outside the repository, the
rule is `not-applicable`. A `--base` revision whose configuration exists and cannot be read refuses the
run (exit 2), except for a file the repository only links to and the change leaves the way to alone, where the
rule is `not-applicable` too.

The same revision decides what a record is: its type (by the directories that revision's
configuration gives each type) and its status field come from that configuration too, so a change
that renames a type or its status field cannot move a record out of a gate. Where that
configuration does not load, the head's types and status field are used and a warning notice says
so. The rule's own level comes from the change's configuration, and the type, field and gates do
not: a configuration that sets `status.decider-group-needed: off` silences the rule. The rule is
listed in a report only where the configuration declares `authority`: under `decider_table: head`,
deleting `authority` in the change hides this rule, as it does `diff.decider-required`; under
`decider_table: base`, the committed table still applies.

```json
{
  "rule": "status.decider-group-needed",
  "severity": "info",
  "file": "docs/adr/ADR-0007-use-queue.md",
  "line": null,
  "message": "docs/adr/ADR-0007-use-queue.md: Status moved from 'Proposed' to 'Accepted' (gate: type adr to Accepted, Rejected); it needs a login in the decider group 'maintainers' (alice, bob)",
  "detail": {
    "record": "ADR-7",
    "field": "Status",
    "from": "Proposed",
    "to": "Accepted",
    "gate": "type adr to Accepted, Rejected",
    "group": "maintainers",
    "logins": ["alice", "bob"],
    "authority_rev": "3f1c0d2e9b7a4c5d6e8f0a1b2c3d4e5f60718293"
  }
}
```

| `detail` key | Meaning |
|---|---|
| `record` | The record's id, or its path when it has no id (`file` is its path). |
| `field` | The status field the type declares. |
| `from` | Its committed value; omitted for a record that is new (or whose committed copy could not be read). |
| `to` | Its value in the change. |
| `gate` | The gate, as `diff.decider-required` names it. |
| `group` | The gate's `by`: the decider group's id. |
| `logins` | That group's logins, in the order the table lists them. |
| `authority_rev` | The full commit id the table was read from. |

One gated move a record makes under two gates is two findings. A consumer reads `detail` and
never parses `message`.

### Who must approve: `needs`

Every `diff.decider-required` finding of a `--base` run says who must approve the change, with or without
`--actors`:

```json
"needs": {
  "group": "maintainers",
  "logins": ["alice", "bob"],
  "resolved_at": "3f1c0d2e9b7a4c5d6e8f0a1b2c3d4e5f60718293"
}
```

`resolved_at` is the full id of the commit the `authority` table was read from: the merge base for the base's
table, `HEAD` for the head's, when it holds that table at the path you gave. Under `decider_table: both` one gate can give two findings, and each names its
own table's commit. A path under two gates gives a finding for each group.

There is no `needs` where no commit holds the table that was judged: one with an uncommitted edit, or one
from a file outside the repository or that git does not track. An uncommitted edit elsewhere in the configuration
file leaves the table as the commit has it, so `needs` stays.

`urzua judge` prints the same object on `status.decider-group-needed` ([judge.md](judge.md)).

## The compact form

`urzua check --form compact` prints the same run as one line of JSON for a reader that pays for every
byte. `check: {form: compact}` in the config makes it the default, and `--form full` overrides that for one
run. The full form is the default otherwise. The exit code, `status`, `blocking` and the `next_action` keys are
the same in both forms. `SPEC-2`, "The compact form", has a table of what becomes of every field. A report with an `error` has one form only.

| Field | Meaning |
|---|---|
| `form`, `full_form` | `compact`, and how to get the full form. The full form has neither key. |
| `findings` | The unwaived findings, whole. The ones that block come first, so output that is cut short still shows them. |
| `blocking_findings` | How many of `findings`, counted from the first, block. |
| `finding_counts`, `waived_counts` | The unwaived and the waived findings, each as `error`, `warning` and `info` counts. Waived findings are not listed. |
| `rules` | How many entries of `rules_executed` are `ran`, `not-applicable` and `not-enabled`. |
| `notices` | One entry for each kind and severity, warnings first: `kind`, `count`, and the `severity`, `subject` and `message` of the first one. `kind` is the notices' subject, or `file` for every notice whose subject is a path. A message longer than 300 characters is cut and ends in `…`. |
| `rule_gaps` | How many rules judged less than they were handed, by cause: `unreadable`, `examined_nothing`, `out_of_scope`, `deferred_by_scope`, `excused_lines`, `no_heading_matched`. Always present. |
| `unreadable` | Present when a rule could not read something, such as a record whose header does not parse, so `ok` does not cover it: the `rule` that could not read the most, its `unit`, the `count`, and in `see` where the full form counts the rest. |
| `scope` | As in the full form, with `record_type_count`, `changed_path_count` and `dependent_count` in place of the lists. |
| `baseline` | As in the full form, without the list of records. |

`files_examined`, `examined`, `records_read_by_any_rule`, `rules_selected`, `as_of` and `schema_version` are as in
the full form. `rules_executed`, and a notice's `detail`, are only in the full form, so a script that reads them (the
gate action's `skip-rules` does) needs the full form: pass `--form full`, or leave `check.form` out of the config.
`urzua mcp` always returns the full form.

## Reading a report in a script

```sh
urzua check > report.json; code=$?
case $code in
  0) echo "clean" ;;
  1) jq -r '.findings[] | select(.waived == null and .severity == "error") | "\(.file): \(.message)"' report.json ;;
  *) jq -r '.error' report.json; exit 2 ;;
esac
```

A gate should treat exit 2 as a failure to run, never as a pass.
