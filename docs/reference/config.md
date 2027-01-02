# The config file

Urzua reads one file, `.urzua/config.yaml`, found by walking up from the current directory. Pass
`--config <path>` to any command to use another. The file is YAML.

An unknown key in the keys listed here is a load error: the command exits 2 with a `not-run` report
naming it. A repository's config is therefore either understood in full or refused, never partly
ignored. A key written twice under `rules:` or `record_types:` is refused the same way, naming the key.
A leading byte order mark is skipped. `urzua doctor` reports the same problems on demand.

This page lists every top-level key and every key of a record type. For the full semantics of a key,
the build-level specification is [`SPEC-3`](../specs/SPEC-3-configuration.md).

## A minimal config

```yaml
schema_version: 2
record_types:
  adr:
    dir: docs/adr
    prefix: ADR
    required_fields: [Status, Date, Author]
    known_fields: [Deciders, Stable-Id]
    header_shape: yaml-frontmatter
rules:
  header.required-fields: error
  filename.identity-pattern: warn
```

## Top-level keys

| Key | Type | What it does |
|---|---|---|
| `schema_version` | number | Required. `2` is the version this build writes. A config at the previous version is read and upgraded in memory (`check` reports `config.schema-version-outdated` if you enable it); `urzua migrate config` rewrites it in place. A version outside what this build reads is refused. |
| `record_types` | map | Required. Record types by name. See below. |
| `rules` | map | Which rules run, and at what level. See below. Absent or empty means no rule runs. |
| `fail_on` | `error` or `warning` | The lowest finding severity that makes `check` exit 1. Default `error`. The `--fail-on` flag overrides it for one run. |
| `check` | map | `form`: `full` (default) or `compact`, the form of the report `urzua check` prints. The `--form` flag overrides it for one run. See [the compact form](check.md#the-compact-form). |
| `embodiment` | map | The vocabulary of evidence states: `drift`, `none`, and `tiers` highest first, each a `state` lifted by one `evidence` category. `test`, `code`, `spec` and `record` are built in; any other `evidence` name (`result`) declares a category every record type may cite in `Realized-by`, pinned like any locator. See [waivers and drift](waivers-and-drift.md#declare-the-evidence-vocabulary). |
| `locator_resolvers` | list | How a `path#Symbol` evidence pin finds the item it pins, per file type. A line-range pin (`#L10-L40`) needs none. |
| `relation_pairs` | list | Pairs of fields declared as inverses of each other, optionally a sequencing relation. |
| `roadmap` | map | `pairs` (the sequencing pairs `urzua roadmap` orders by), `group_by` (fields to group by) and `work_types` (types the roadmap orders). |
| `export` | map | `link_prefix` (optional): text put before a record's repository-relative path to make the `link` each exported record carries. Must start with `https://`, `http://` or `/`. Absent, no record carries a `link`, and the board has no link to a record's file. |
| `new` | map | How `urzua new` numbers records. `check_open_prs` (default `false`) fetches pull request head refs to skip numbers open pull requests took; `pull_ref_patterns` (default `refs/pull/*/head`), `remote` (default `origin`), `fetch_timeout_seconds` (30), `lock_timeout_seconds` (10), `stale_lock_seconds` (5). |
| `waive` | map | What `urzua waive --from-report` writes and is bounded by: `title_max_chars` (default 100), `retakes` (5), `findings_heading` (`Findings`). |
| `migrate` | map | `max_scanned_bytes` (default 2097152): a larger file is not read for citations by `urzua migrate filenames`, which lists it, and every other tracked file it did not search, under `unscanned` with the reason. |
| `discovery` | map | `include_untracked` (default `false`): also read untracked, non-ignored files directly under a record directory, so `check` sees a draft before `git add`. |
| `attestation` | map | Who a tool-written revision row names. `identity` is `gh-verified` (default) or `asserted`; `require_verified` (default `false`) refuses a run with no verified identity. `reason` sets the least a `--reason` must hold for `fix --rebaseline --apply` and `reverify --apply`: `min_words` (default `3`, runs holding a letter or digit) and `min_chars` (default `12`). |
| `harness` | map | The agent harness. See [the agent harness](agent-harness.md). `report_outside_writes` (default `false`) brings back the notice for an allowed write outside the repository. `update_command` and `guardrails.session-start.output.version` (`off`, `info`, `warning`) shape the session-start line that says the installed bundle is newer than this binary; see [the newer-bundle notice](agent-harness.md#the-newer-bundle-notice). Its `limits` map sets the hook timeout and the input caps, each of which may be raised but never lowered below its default; see [limits](agent-harness.md#limits). `guardrails.protected-paths.refuse_at_edit` names the protected paths an agent's edit is refused at; every other protected path is reported after the edit (see [refused at edit time, or reported after it](agent-harness.md#refused-at-edit-time-or-reported-after-it)). `guardrails.protected-paths.judge` (`command`, `timeout_s`, `on_error`) puts an edit the guardrail would refuse to a command first; see [a judge for protected-path edits](agent-harness.md#a-judge-for-protected-path-edits). |
| `authority` | map | Who may accept a record or change a protected path. Read by the harness guardrails and by the `diff.decider-required` rule. Gate `.urzua/config.yaml` itself wherever you use it: `init` may make a deleted configuration again, and a new one declares no gates. See `SPEC-3`, "Who may accept a record". |
| `hooks` | map | What the git hooks `urzua hooks install` wires run: `pre-commit` and `pre-push`, each a list of `check` arguments, `off` (the repository does not wire that hook: `doctor` does not warn for it, `install` writes nothing for it and `hooks run` says it is off) or `{command, managed}` with `managed` `block`, `declared` or `off`; plus `path`, `print_success` and `verify_timeout_seconds`. See `SPEC-3`, "Git hooks". |
| `override_log` | path | A committed log of editor-hook overrides, read by `override.unreviewed`. |
| `block_on` | `introduced` or `all` | Which errors the editor hook blocks on. Default `introduced`. |

## Rules

```yaml
rules:
  header.required-fields: error          # a bare level
  embodiment.consistency:                # a table, when the rule takes options
    level: warn
    drift_grace_days: 7
```

A level is `off`, `info`, `warn` or `error`. `off` is permitted and is reported in `check`'s
`rules_executed` as not enabled, never omitted. A rule that is absent does not run.

Options belong to one rule each, and an option on a rule that does not take it is a load error, so a
setting is never silently ignored. `level` is the one option every rule takes: it is the rule's
severity ceiling.

`scope: changed` is not general. It makes a rule judge only the records a `check --base` diff adds or
changes, and four of the 74 rules accept it:

- `embodiment.locator-promotion-candidate`
- `embodiment.locator-on-back-pointer-path`
- `embodiment.claim-expired`
- `embodiment.claim-renewal-unattested`

On any other rule it is a load error (`rule '<id>' does not take the option 'scope'`). The only value
is `changed`; omit the option to judge every record. On a plain `check` there is no diff, so such a
rule runs and examines nothing; `check --stdin-path` treats the proposed record as the changed one.
The candidates it skips are counted in the rule's population as `deferred_by_scope`, with one `info`
notice. `urzua explain --rule <id>` shows whether a rule has the option.

`types` narrows a rule to the record types it judges (`ADR-104`). It is a list of declared record-type
names, accepted on any rule entry in the map form whose rule judges loaded records:

```yaml
rules:
  status.children-agreement:
    level: error
    types: [milestone]
  header.required-fields: error   # every type, as before
```

A record of a type the list does not name is not judged by that rule: a finding on it is not reported, and
its candidates are counted in the rule's population as `out_of_scope` and in `out_of_types`, present only
when non-zero. The rule still reads every record as context, so a parent is judged against all its
children and a reference against its target whatever their type. Omitted, the rule judges every type. A
name that is not a declared type is a load error naming the rule and the type, and so is an empty list. A
rule that judges the configuration, files that are not records, a diff's changed paths, the run itself or
a type's directory does not take the key (`rule '<id>' does not take the option 'types'`, with the
reason). A listed type the rule never judges, by the rule's own answer to which types it judges (what
`urzua explain --type <name>` lists), loads, and `check` names every such entry in one
`rule-types-never-judged` warning notice, as `<rule> lists '<type>', but none of the declarations it reads
is on that type, so none of its records is judged`. The reason is the same for every entry, whether the type
has no header, is no `part_of: true` target or lacks the `sections` key the rule reads. `types` holds the same way on `check --base`, the editor hook's
`check --stdin-path` and `fix`, composes with `scope: changed` and the rule's other options, and
`urzua explain --rule <id>` shows the declared list.

`citation.issue-exists` takes the structured option `issue_refs` (`snapshot`, `repository`, `forms`, and
optionally `fields` and `workers`). `workers` is how many pages of the issue listing `urzua refs refresh`
requests at once when GitHub names the last page: an integer from 1 to 16, default 4, anything else a
load error. A configuration without it behaves as it did before the key existed.

### Keeping decided records as decided

The opt-in rule `section.decided-body-changed` reports, on a `--base` run, a record whose status at the merge
base was decided and whose body changed other than by an added section matching `appendable_sections` or rows
added to the end of its revision log. It compares words, so a formatter's re-wrapping or re-padded tables are
not changes. `decision_types` (type to decided statuses) and `appendable_sections` (regular expressions for `##` headings) are required. See `SPEC-3`, "Decided records keep their body".

```yaml
rules:
  section.decided-body-changed:
    level: error
    decision_types: {adr: [Accepted, Rejected, Superseded, Retired]}
    appendable_sections: ['^Amendment \(\d{4}-\d{2}-\d{2}[,)]']
```

### Dated amendments

The opt-in rule `section.amendment-dated` reports a decided record whose `##` heading matches an
`amendment_marker` pattern but no `appendable_sections` pattern, so an undated amendment is found in a
whole-corpus run with no `--base`. `decision_types`, `amendment_marker` and `appendable_sections` are
required. See `SPEC-3`, "Amendments are dated".

```yaml
rules:
  section.amendment-dated:
    level: error
    decision_types: {adr: [Accepted, Rejected, Superseded, Retired]}
    amendment_marker: ['^Amendment\b']
    appendable_sections: ['^Amendment \(\d{4}-\d{2}-\d{2}[,)]']
```

### Rule vocabulary

The words rules compare against are options, each defaulting to the list built in before it
(`SPEC-3`, "Rule vocabulary"). A declared list **replaces** the default, except `rejected_values`,
which **adds** to a built-in floor no declaration removes. An empty list, a blank or repeated value,
and a marker without its colon are load errors naming the key.

| Option | Rule | Default | A declared list |
|---|---|---|---|
| `implements_marker` | `embodiment.back-pointer-resolution` | `Implements:` | replaces |
| `verifies_marker` | `embodiment.back-pointer-resolution` | `Verifies:` | replaces |
| `comment_leaders` | `embodiment.back-pointer-resolution` | `<!--` `///` `//!` `//` `/*` `--` `#` `;` `*` | replaces |
| `trailing_comment_leaders` | `embodiment.back-pointer-resolution` | `<!--` `//` `/*` `--` `#` | replaces |
| `closing_verbs` | `claim.status-agreement` | `closes` `fixes` `resolves` | replaces |
| `trailers` | `claim.status-agreement` | none (no commit message is read) | declares the trailer keys read as a claim |
| `rejected_values` | `override.unreviewed` | none | adds to blank, dashes, the placeholder words and `pending` |

`trailers` makes a commit-message trailer a claim, beside a changeset's `closes:`. It is read only
under `urzua check --base <ref>`: each commit on `<merge base>..HEAD` whose declared trailer names a
record that is not at a closing status is a finding, worded as a closing-verb claim and filed under
`commit <hash>`. The engine names no key; with the option undeclared no commit message is read, and
declared without `--base` a notice says none was. The rule's level is set as for any rule.

```yaml
rules:
  claim.status-agreement:
    level: error
    claim_paths: [.changeset]
    closed_statuses: [Done, Fixed]
    trailers: [Closes, Implements]
```

The four back-pointer options are read by every rule and command that reads a back-pointer, so they
are declared once, on `embodiment.back-pointer-resolution`:

```yaml
rules:
  embodiment.back-pointer-resolution:
    level: error
    back_pointer_paths: [src]
    implements_marker: "Realises:"
```

Four more are declared in a record type's configuration: `statuses.placeholders`, a `y-statement` shape's `phrases`,
and, on the suppression type, `rejected_values` and `waiver_fields` (below).

To see what a rule judges, its options and their current values, ask the binary:

```sh
urzua rules                              # every rule this build ships, with a description
urzua explain --rule embodiment.consistency
```

## Record types

```yaml
record_types:
  adr:
    dir: docs/adr
    ...
```

| Key | What it does |
|---|---|
| `dir` | Required. The directory records sit directly in. Nested directories belong to no type unless `recursive` is set. |
| `extra_dirs` | More directories holding records of the same type. They share one id namespace with `dir`, and `new` numbers past the highest id in any of them. |
| `recursive` | `true` makes `dir` and each `extra_dirs` entry hold records in every folder beneath them too, for layouts by year or by team. One id namespace still spans them, so one number in two folders is an `identity.collision`. `new --in <folder>` writes into one of those folders. A recursive directory that contains another declared directory is a load error. Omitted means `false`. |
| `prefix` | The id prefix, for example `ADR`. Used in file names, ids and `new`. |
| `layout` | `file` (default): each record is one markdown file. `folder`: each record is a folder, read from its `entry` file, and every other file in the folder is an attachment of the record (`ADR-111`). A folder in `dir` (or, with `recursive`, beneath it) holding the entry file is one record; its id is read from the folder name, numbered (`SK-7-pdf/`) or, with `identity: {from: name}`, the name itself (`pdf/`). A folder holding a file but not the entry file is a `folder.entry-missing` finding naming it, and so is a path directly in `dir`, outside every record folder (a stray entry file, or a symlinked folder, which is never entered), unless `exclude_files` names it; under `recursive`, a folder holding only folders groups records and a folder inside a record folder belongs to that record. A markdown link (inline, or a reference definition `[r]: scripts/run.py`, percent-decoded) in the entry file or a markdown attachment resolves relative to the file holding it: one naming a file in the folder that is not there is `folder.attachment-missing`, and an attachment that no link, and no path written in prose or code (`scripts/run.py`), names is `folder.attachment-unreferenced` (a warning). The three rules are on by default once a type declares `layout: folder`. `check` reports `examined.attachments`. The editor hook (`check --stdin-path`) judges the entry file and reports `not-run` for an attachment, so a broken link added in an attachment is found only by a full `check`. `new` writes `<dir>/<name>/<entry>`. A `layout: folder` directory that contains another declared directory is a load error. |
| `entry` | The file name a folder record is read from, such as `SKILL.md` or `README.md`: a bare markdown file name. Required by `layout: folder` and refused without it. |
| `identity` | `{from: filename, pattern: <regex>}`. Overrides the default `TYPE-NNNN-slug.md` file name convention. The pattern must capture `prefix` and `number` as named groups (`(?P<prefix>...)`, `(?P<number>...)`). Or `{from: name}`: the id is the file name without `.md`, with no number (`ADR-112`). A name holds lowercase letters, digits and hyphens and is not all digits; another file name has no id and `filename.identity-pattern` reports it. A pointer or citation names the record as the prefix joined to the name (`CMD-done`), read as a reference only for a type that declares name ids. One name in two of the type's directories is an `identity.collision`. `field: <name>` names a header field that must equal the name, reported by `filename.title-consistency`. `new <type> <title> --name <name>` writes `<name>.md` (without `--name`, the name is derived from the title and the report says so); a name the type already holds is refused. `check` reports `examined.name_ids`, the records whose id was read from a name. |
| `exclude_files` | File names directly in `dir` that are not records, such as `README.md`. |
| `header_shape` | `yaml-frontmatter` (default) or `none`. |
| `required_fields` | Fields every record must carry with a real value. `header.required-fields` and `field.quality` read it. |
| `known_fields` | The closed set of fields a record may carry besides `required_fields`. Declare it, even as `[]`, to make the field set a conscious choice. |
| `pointer_fields` | Fields that name other records, resolved by `pointer.resolution`. An entry may be `{name: Parent, targets: [epic]}` to limit the record types the field may name; see below. |
| `field_values` | `{Field: [value, ...]}`: the values a declared field may hold, compared exactly; each element of a comma-separated or list value is checked. Read by `field.value-not-declared`, on by default at `error` once any type declares this key. Not for the status field (`statuses.values`) or a pointer or narrative field. |
| `field_formats` | `{Field: {pattern: <regex>, forbid_pattern: <regex>, max_length: <n>, whole_value: <bool>}}`, at least one of the three: the shape an open-valued declared field must have. `pattern` must match and `forbid_pattern` must not; both are unanchored, so write `^` and `$` to match a whole value. `max_length` counts characters. Each element of a comma-separated or list value is judged, unless the field also declares `whole_value: true`, which judges the whole value as one string (use it for prose, where a comma is not a separator; alone it declares nothing). A blank, placeholder or pending value is left to `field.quality` and `field.pending`. Read by `field.value-format`, on by default at `error` once any type declares this key. An invalid pattern, or a field that is undeclared, the status field, or a pointer or narrative field, is refused at load. |
| `schedule` | `{target: <field>, estimate: <field>, priority: <field>, priority_order: [<value>, ...], require_priority: [<status>, ...], max_in: {<value>: <n>, ...}}`, every key optional: the declared fields that hold a record's target date (`YYYY-MM-DD`), estimate and priority. `priority_order` runs from most to least urgent; a value it omits sorts after those it lists, and with none a numeric priority sorts ascending. `urzua roadmap` orders each wave and the ready set by priority, then target, then id. `schedule.past-target` reports a target before today (or `--as-of`) on a record whose status is not a `success` or `failure` status of its type; on by default at `info` once any type declares `target`. A field that is undeclared, the status field, or a pointer or narrative field, and a `target` or `max_in` on a type with no finishing status, are refused at load. `require_priority` lists the statuses at which a record must state its priority, and `schedule.priority-missing` reports one that does not; `max_in` caps how many records of the type that are not done may hold a priority value, and `schedule.priority-cap` reports a value held by more. Both are opt-in, on at `warn` only where declared, and refuse a status not in `statuses.values`, a value not in `priority_order`, a cap below 1, or either key without `priority`. |
| `narrative_fields` | Fields that name other records without being a dependency. They are resolved like pointer fields and appear in `urzua graph` tagged `narrative`. |
| `spec` | The id of the spec that documents the type (`SPEC-16`). |
| `relation_fields` | Which field plays which role, for the tool: `status`, `embodiment_state`, `embodiment_locator`, `supersession`, `date`, `author`, `title`. `new` fills `date`, `author` and `title`. |
| `companion_fields` | Pairs of fields that must be declared together, such as `[[embodiment_state, embodiment_locator]]`. |
| `statuses` | The status vocabulary. See below. |
| `sections` | Required headings. See below. |
| `revision_log` | How the revision log is found and named. See below. |
| `role` | `suppression` makes this the waiver type. See [waivers and drift](waivers-and-drift.md). |
| `effective_requires` | For a suppression type: fields that must hold a real value before a waiver takes effect. |
| `permanent` | For a suppression type: where a waiver without `Expires` may take effect. |
| `rejected_values` | For a suppression type: whole values (compared without case) that never meet an `effective_requires` field or an `Expires`, added to the built-in placeholder words and `pending`, which cannot be removed. |
| `waiver_fields` | For a suppression type: `{reason: <field>, owner: <field>}`, the fields `urzua waive` writes a draft's reason and owner into; `Reason` and `Owner` by default. `Rule`, `Scope`, `Expires`, `Variant` and `Key-path` are read by name and cannot be renamed. |
| `fields` | `{from: prefix-lines}` (or `yaml-frontmatter`, or `none`): where a record's fields are read from. `header_shape` is the usual way to say it; `fields` exists for a corpus whose headers are bare `Key: value` lines. |

### Target types of a reference field

A `pointer_fields` entry is a field name or `{name, targets}`. With `targets`, a reference to an existing record of
any other type is a `pointer.target-type` error, on by default. A relation pair limits its forward field the same way
with `target_types`:

```yaml
record_types:
  story:
    pointer_fields: [Implements, {name: Parent, targets: [epic]}]
relation_pairs:
  - {name: parent, forward: Parent-of, inverse: Child-of, reciprocity: required, target_types: [story]}
```

Each element of a list is judged; with no target types declared anywhere the rule reports `not-enabled`. A reference that names no record is not this rule's finding but `pointer.resolution`'s, and that rule must be enabled for a dangling link to be reported; a freshly initialised config does not turn it on. Each target type
must be a declared record type, the list must not be empty, and only a `pointer_fields` entry takes `targets`. A pair
with `cross_type: false` may list only types that carry its forward field.

### Containment: `part_of`

A reference with target types does not say "is part of", so containment is its own declaration. Add
`part_of: true` to a `pointer_fields` entry that declares `targets`:

```yaml
record_types:
  step:
    pointer_fields: [{name: In, targets: [stage], part_of: true}]
```

A record naming another through that field is part of it. `urzua export` reads `parent`, `children`,
`children_by_state` and `state_disagrees_with_children` from it, [the board](board.md) draws its tree
from it, and `roadmap.group_by` follows a record that carries no value for a group field to the value of its
nearest parent. A configuration without `part_of` has no tree, and its types are flat groups. `part_of`
requires `targets`, and a type declares at most one.

The opt-in rule `status.children-agreement` holds a parent's `Status` to its children's. Enable it under
`rules:` (`status.children-agreement: error`); it has no options and reads only `part_of` and each type's
`statuses`. On the parent's file it reports a parent that is not started (a status outside its type's
`statuses.progress`) while a child is under way or finished, and a parent that is finished (`statuses.success`) while a
child is neither finished nor dropped. A parent whose children are all finished and that is still under way is not
reported, nor is a dropped parent, a parent of a type that declares no `statuses.progress` (unless it is finished), a parent whose
`Status` its type does not declare, or a record whose `part_of` field names several records. Where the type declares
exactly one progress status, its transitions lead there and no `authority` gate reserves the move, the finding's suggested action sets the parent's
status to it; a gated move is never suggested, and the finding names who may make it. `urzua fix` does not apply it. With
`--base`, a child the change added, or whose status or `part_of` value differs from the merge base's, brings its parent
into the run, so the finding appears on the pull request that caused it. Enabled with no `part_of` field, or with a
parent type that declares no `statuses.progress`, `check` says so in one notice.

### `statuses`

| Key | What it does |
|---|---|
| `values` | The allowed statuses. Each is one line: a line break or another control character is refused. |
| `success`, `failure` | Which values are a good or a bad outcome. |
| `implementable` | Statuses whose records code may legitimately keep citing. |
| `claim_retained` | Statuses that keep a record's evidence claim even though it is no longer current. |
| `superseded` | The one status that means another record replaced this one, such as `Superseded` (`ADR-117`). Opt-in, for a type with a supersession link field (below); without the key nothing changes. |
| `initial` | Statuses a record may be filed in. Declared only with `transitions`; one without the other is a load error. `urzua board` names a type that has statuses between its start and its end but no `statuses.progress` only when `initial` is declared, since without it a start status cannot be told from an in-between one. |
| `transitions` | `{From: [To, ...]}`: the lawful moves. |
| `require`, `forbid` | Lists of `{when: [status, ...], when_field: {Field: [value, ...]}, fields: [field, ...]}`: fields that must, or must not (absent or blank), hold a value when the status is one of `when` and each `when_field` field holds one of its values. Declare `when`, `when_field` or both. `status.required-field-missing` is on at `error` wherever some type declares a `require` entry, and `status.forbidden-field-present` wherever one declares a `forbid` entry; a rule you name under `rules:` keeps the level you give, and `urzua doctor` warns of an entry whose rule you turned off. A finding says whether the field is `missing from the header` or `empty`, and names the values the field may hold when the type declares `field_values` for it. |
| `pending` | The type's placeholder vocabulary: whole values (`unknown`) and `{pattern: <regex>}` entries that count as missing. |
| `placeholders` | Whole values (compared without case) that are unedited template text, replacing the built-in words `name`, `name(s)`, `yyyy-mm-dd`, `tbd`, `todo`, `(project lead)`, `(session author)` for this type. An empty list is a load error. |
| `blocked`, `progress` | Statuses read by the derived `blocked` value and `sequence.status-agreement`. |
| `paused` | Non-terminal statuses a person writes to park work on purpose. A record in one exports `state: paused`, is not `ready`, is left off `urzua roadmap`'s ready list and the board's Ready column, and as a parent does not disagree with finished or started children. Disjoint from `success`, `failure`, `progress` and `blocked`; the export's `state` and `ready` do not read `blocked`. |
| `delivery` | How a status agrees with delivery evidence, including per-item evidence in a list-form "Done means" section (`items`). See [the checklist page](checklist.md) for a complete block and record, and `SPEC-3`, "Done-means items". |

#### Replaced records: `superseded`

```yaml
relation_pairs:
  - {name: supersession, forward: Supersedes, inverse: Superseded-by, reciprocity: required}
record_types:
  adr:
    dir: docs/adr
    required_fields: [Status]
    known_fields: [Supersedes, Superseded-by]
    relation_fields: {supersession: Supersedes}   # a side of the pair above, so the type has two link fields
    statuses:
      values: [Proposed, Accepted, Rejected, Superseded]
      success: [Accepted]
      failure: [Rejected, Superseded]
      superseded: Superseded
      initial: [Proposed]
      transitions: {Proposed: [Accepted, Rejected], Accepted: [Superseded]}
```

The link field is the one `relation_fields.supersession` names (default `Supersedes / Superseded-by`). Alone it
is one two-way field. When it is a side of a `relation_pairs` entry the type carries, the type has two link fields:
the pair's `forward` field is written on the replacement and names the record it replaces, its `inverse` on the
replaced record.

With the key declared, `relation.supersession-status` is on at `error` and reports two things:

- an accepted record (at a `success` status) that an accepted or itself superseded record replaced. With two link
  fields the finding is on the old record. One two-way field does not say which side is old, so two linked records
  that are both accepted are one finding that gives both possible repairs;
- a record at the superseded status whose links lead to no record that was accepted. A chain is followed, so a
  record replaced by one that was itself replaced later is complete when the last one was accepted.

A replacement that is still a proposal, was rejected or was retired leaves the accepted record standing. The
one-sided link of a proposal is `info` from `relation.supersession-reciprocity`, and `urzua fix` does not write the
other side until the proposal is accepted. With one two-way field the editor hook lets the replacement be accepted
while the old record still reads as accepted, since the old one can only move afterwards; `check` reports the two
until it does. Accept the replacement and move the old record in the same commit: one that holds only the acceptance
does not pass.

**Declare `relation.supersession-reciprocity: error` with the key.** The key turns on only
`relation.supersession-status`. With reciprocity off, a link written on the replacement alone is not reported, and on
a `check --base` run an old record whose status was never moved is not reported either: that run examines the changed
records and those that name them, and the old one names nothing. For a type that links with a pair,
`relation.pair-reciprocity` does the same.

Two states are not reported or not repaired for you:

- an accepted record linked by a two-way field to an accepted record of a type that does not declare the key. The old
  one may be the record with no superseded status to move to, so declare the key on both types;
- a claim made in a two-way field on a record whose type has two link fields. The claim does not say which field
  should name it back, so the finding gives both and `urzua fix` writes neither.

Where `transitions` does not allow the move to the superseded status, the finding says so and suggests no edit. The key is refused at load when the status is not in `values` or the type
does not declare the link field; `urzua doctor` suggests it to a type that has a link field and not the key.

[`urzua supersede <OLD> --with <NEW>`](commands.md#supersede) writes the links and the status together. A
configuration `urzua init --types` writes for `adr`, `rfc` or `prd` has all of the above; an existing one is never
rewritten.

A vocabulary and a requirement keyed on another field: `Kind` must be one of three values, and a bug must carry a `Severity`.

```yaml
record_types:
  work:
    dir: docs/work
    required_fields: [Status, Kind]
    known_fields: [Severity, Parent]
    pointer_fields: [Parent]
    narrative_fields: []
    field_values:
      Kind: [feature, bug, chore]          # field.value-not-declared reports `Kind: Bug`
    statuses:
      values: [Open, Done]
      require:
        - {when: [Done], fields: [Parent]}                  # keyed on the status
        - {when_field: {Kind: [bug]}, fields: [Severity]}   # keyed on another field
```

An open value with a shape: a skill's `name` is lowercase and hyphenated, at most 64 characters, and its `description` is at most 1024 characters with no markup tags.

```yaml
record_types:
  skill:
    dir: docs/skills
    required_fields: [Status, name, description]
    known_fields: []
    pointer_fields: []
    narrative_fields: []
    field_formats:
      name: {pattern: '^[a-z0-9]+(-[a-z0-9]+)*$', max_length: 64}   # field.value-format reports `name: PDF_Tools`
      description: {max_length: 1024, forbid_pattern: '<[A-Za-z/]'}
    statuses:
      values: [Draft, Active]
```

A comma splits a value into elements, so a limit on prose that holds a comma applies to each part, not to the whole value.

The forbid form takes the same keys: `forbid: [{when_field: {Kind: [chore]}, fields: [Severity]}]` keeps a chore from carrying a severity (absent or blank).

### `sections`

```yaml
sections:
  from: headings
  depth: 2                 # 1 reads `##` only; 2 also reads `###` as nested sections
  required:
    - {name: Context}
    - {name: Decision, aliases: [Outcome]}
    - {name: Consequences, level: 3, under: Decision}
    - {name: Summary, shape: y-statement, marker: "**TL;DR**"}
    - {name: Options, shape: table-min-rows, min_rows: 2}
  exempt_statuses: [Rejected]
```

`name` is the heading text; `aliases` are other accepted headings; `level` (2 to 6, default 2) and
`under` ask for a nested heading; `shape` is `y-statement` (with an optional `marker`, and
`preamble: true` to find the block outside any section, and an optional `phrases` list replacing the
five default phrases `in the context of`, `facing`, `we decided`, `to achieve`, `accepting`) or
`table-min-rows` (with `min_rows`).
`exempt_statuses` lists statuses whose records are eligible but not examined. `items` (default
`false`) turns on item reading for the done-items rules; see `SPEC-3`. `section.required` and
`section.shape` read this.

Three more keys switch on structure rules for a type, each off by default:

| Key | Read by | What it does |
|---|---|---|
| `unique_headings: true` | `section.duplicate` | The same heading text twice at one level under one parent is an error. |
| `no_skipped_levels: true` | `section.level-skipped` | A section nested more than one level below the one above it is an error. Needs `depth` of at least 2. |
| `order: {from: template}` | `section.order` | A record's sections must follow the order of the headings in `.urzua/templates/<type>.md`. `template` is the only source. |

### `revision_log`

```yaml
revision_log:
  marker: "**Revision log**"   # a whole line; or `heading: "Revision log"` for a markdown heading
  required: true               # default true: `fix --apply` refuses a record with no log; false: it writes with no row and says so
  classes: [substantive, structural]
  class_column: Class
  date_column: Date
  tool_class: structural       # the class tool-written rows carry
  evidence_class: evidence     # optional: the class of re-pin rows (fix --rebaseline, reverify, fix --conflicts);
                               # must be in classes; leave it out of version_bump.classes so a re-pin needs no bump
  narrative_column: Change     # optional: the narrative header of a log fix --rebaseline/--pin creates (default Change; no `|` or line break in any *_column)
```

Give exactly one of `marker` or `heading`. Omitted, the marker is `**Revision log**`. `version_bump:
{field, classes, initial}` names a field that must change when a row of a listed class is added
(read by `revision-log.version-bump-required`), and the value `new` starts it at.

## Choosing what to declare

Start from what `init` writes and add declarations as you need the rule that reads them:

| You want to catch | Declare |
|---|---|
| A missing or placeholder field | `required_fields` |
| A misspelled field | `known_fields` |
| A dangling reference | `pointer_fields` |
| A status typo or a bad status move | `statuses` with `values` and `transitions` |
| A record without its Context section | `sections.required` |
| A decision recorded as built but not | `embodiment` and `Realized-by` |
| A change to code with no record | the `diff.source-requires-record` rule with `source_paths` |

`urzua init` withholds rules that read a declaration it cannot infer, and says which in a
`rule-applicability` notice. Enable such a rule only after declaring what it reads: depending on the
rule, enabling it first is either a load error that names the missing declaration, or a rule that
examines nothing, which `check` shows with `examined: 0`.
`diff.source-requires-record` is a diff rule: it only judges a `check --base` run.
